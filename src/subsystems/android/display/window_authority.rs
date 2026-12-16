//! Per-display authority for the accepted input scene, focus and channel lifetime.
//! WMS still decides Activity placement. Only the compositor owns submitted frames.
use super::{
    DisplayConfiguration, scene,
    window_focus::{Focus, WindowFocus},
};
use crate::subsystems::android::binder::host_service::{HeldHandle, HostService};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct WindowAuthority<'a> {
    focus: WindowFocus,
    scene: scene::Scene,
    // The transport allocates monotonically increasing nodes for this display.
    // Neither a recycled pid nor a previous connection authorizes a new node.
    clients: BTreeMap<u64, (u32, u32)>,
    last_client: u64,
    revoked: bool,
    endpoints: BTreeMap<scene::LayerId, [Option<HeldHandle<'a>>; 3]>,
}

impl<'a> WindowAuthority<'a> {
    pub(super) fn connect(&mut self, node: u64, pid: u32, uid: u32) -> bool {
        if self.revoked || pid == 0 || node <= self.last_client || self.clients.len() >= 32 {
            return false;
        }
        self.last_client = node;
        self.clients.insert(node, (pid, uid));
        true
    }

    pub(super) fn owns(&self, node: u64, pid: u32, uid: u32) -> bool {
        self.clients.get(&node) == Some(&(pid, uid))
    }

    pub(super) fn disconnect(&mut self, node: u64) {
        // SurfaceControl references have independent Binder lifetimes.
        self.clients.remove(&node);
    }

    pub(super) fn latch(
        &mut self,
        id: scene::LayerId,
        display: DisplayConfiguration,
    ) -> Result<(), scene::Error> {
        if self.revoked {
            return Err(scene::Error::Owner);
        }
        self.scene.latch(id, display)
    }

    pub(super) fn scene(&self) -> &scene::Scene {
        &self.scene
    }

    pub(super) fn create(
        &mut self,
        node: u64,
        pid: u32,
        uid: u32,
        creation: scene::Creation,
    ) -> Result<scene::LayerId, scene::Error> {
        if !self.owns(node, pid, uid) {
            return Err(scene::Error::Owner);
        }
        self.scene.create(pid, creation)
    }

    pub(super) fn retire_producer(&mut self, id: scene::LayerId) {
        self.focus.release(id);
        self.scene.retire_producer(id);
    }

    pub(super) fn release(&mut self, id: scene::LayerId) {
        self.focus.release(id);
        self.scene.release(id);
        self.focus.reconcile(&self.scene.windows);
        self.endpoints.remove(&id);
    }

    pub(super) fn cancel_focus(&mut self) {
        self.focus = WindowFocus::default();
    }

    pub(super) fn revoke(&mut self) {
        self.revoked = true;
        self.clients.clear();
        self.cancel_focus();
        self.scene.revoke();
        self.endpoints.clear();
    }

    pub(super) fn deliver_focus(
        &mut self,
        acknowledged: impl FnOnce(&std::sync::Arc<Vec<scene::InputWindow>>) -> bool,
        submit: impl FnOnce(&Focus) -> std::io::Result<()>,
    ) -> std::io::Result<bool> {
        self.focus
            .deliver(|| acknowledged(&self.scene.windows), submit)
    }

    // Placement and token ownership outlive a dead producer. Neither alone
    // authorizes new input or presentation. Queue ownership stays in the compositor.
    pub(super) fn presentation_target(
        &self,
        package: &str,
        queued: impl Fn(scene::LayerId) -> bool,
    ) -> Option<&scene::InputWindow> {
        if self.revoked {
            return None;
        }
        self.scene.windows.iter().find(|window| {
            let sink = &window.sink;
            !window.hidden
                && window.alpha == 1.
                && sink.uid == 10009
                && sink
                    .endpoint
                    .channel()
                    .is_some_and(|c| !c.panel && c.package == package)
                && self.scene.may_submit(window.layer, sink.uid, sink.pid)
                && queued(window.layer)
        })
    }

    pub(super) fn permits_input(&self, window: &scene::InputWindow) -> bool {
        !self.revoked
            && self.focus.permits(window)
            && self
                .scene
                .may_submit(window.layer, window.sink.uid, window.sink.pid)
    }

    pub(super) fn apply(
        &mut self,
        binder: &'a HostService,
        pid: u32,
        display: DisplayConfiguration,
        layers: Vec<(scene::LayerId, scene::Update)>,
        focus: Option<Focus>,
        listening: bool,
    ) -> Result<(), i32> {
        if self.revoked {
            return Err(-2);
        }
        let staged_focus = focus
            .map(|request| {
                self.focus
                    .stage(request, &layers, listening)
                    .ok_or_else(|| {
                        eprintln!("surfaceflinger: unmatched focus request");
                        -38
                    })
            })
            .transpose()?;
        // Acquire before the receive slot is freed. A failed parse, reference
        // acquisition or scene change releases only the staged references.
        let mut staged = BTreeMap::new();
        for (id, update) in &layers {
            if update.parent == Some(None) && update.sink.is_none() {
                // Mirror the staged detachment in Scene. Drop retained
                // Binder handles only once the complete transaction commits.
                staged.insert(*id, &[] as &[u32]);
            }
            let Some(sink) = &update.sink else { continue };
            // Last update for a layer wins. Keep the old lease through validation.
            staged.insert(*id, sink.endpoint.handles());
        }
        let mut changes = Vec::new();
        for (id, handles) in staged {
            let current = self
                .endpoints
                .get(&id)
                .into_iter()
                .flatten()
                .flatten()
                .map(HeldHandle::handle);
            if current.eq(handles.iter().copied()) {
                continue;
            }
            let next = if handles.is_empty() {
                None
            } else {
                let mut held = [None, None, None];
                for (slot, &handle) in held.iter_mut().zip(handles) {
                    *slot = Some(binder.retain(handle).map_err(|_| -22)?);
                }
                Some(held)
            };
            changes.push((id, next));
        }
        self.scene
            .apply(pid, layers, display)
            .map_err(|error| match error {
                scene::Error::Owner => {
                    eprintln!("surfaceflinger: transaction denial stage=owner");
                    -1
                }
                scene::Error::Missing => -2,
                scene::Error::Invalid => -22,
                scene::Error::Unsupported => -38,
                scene::Error::Capacity => -12,
            })?;

        if let Some(focus) = staged_focus {
            self.focus = focus;
        }
        self.focus.reconcile(&self.scene.windows);
        for (id, next) in changes {
            if let Some(held) = next {
                self.endpoints.insert(id, held);
            } else {
                self.endpoints.remove(&id);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_clients_cannot_recycle_a_revoked_connection() {
        let mut windows = WindowAuthority::default();
        assert!(!windows.connect(1, 0, 10009));
        assert!(windows.connect(1, 41, 10009));
        assert!(windows.connect(2, 42, 10010));
        assert!(!windows.owns(1, 41, 10010));
        assert!(!windows.owns(1, 42, 10009));
        windows.disconnect(1);
        assert!(!windows.owns(1, 41, 10009));
        assert!(!windows.connect(1, 41, 10009));
        assert!(windows.owns(2, 42, 10010));
        assert!(windows.connect(3, 41, 10009));
        windows.revoke();
        assert!(!windows.owns(2, 42, 10010));
        assert!(!windows.connect(4, 41, 10009));
    }

    #[test]
    fn revocation_is_local_even_with_identical_layer_and_owner_numbers() {
        let mut first = WindowAuthority::default();
        let mut second = WindowAuthority::default();
        let create = |owner: &mut WindowAuthority<'_>| {
            owner
                .scene
                .create(
                    42,
                    scene::Creation {
                        name: "private".into(),
                        flags: scene::CONTAINER,
                        parent: None,
                        metadata: BTreeMap::new(),
                    },
                )
                .unwrap()
        };
        let id = create(&mut first);
        assert_eq!(id, create(&mut second));
        first.revoke();
        first.revoke();
        assert!(first.scene.name(42, id).is_err());
        assert!(second.scene.name(42, id).is_ok());
        assert!(second.scene.name(43, id).is_err());
        second.release(id);
        assert!(second.scene.name(42, id).is_err());
    }
}
