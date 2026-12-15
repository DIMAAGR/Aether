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
    pub(super) scene: scene::Scene,
    channels: BTreeMap<scene::LayerId, [HeldHandle<'a>; 3]>,
}

impl<'a> WindowAuthority<'a> {
    pub(super) fn release(&mut self, id: scene::LayerId) {
        self.focus.release(id);
        self.scene.release(id);
        self.focus.reconcile(&self.scene.windows);
        self.channels.remove(&id);
    }

    pub(super) fn cancel_focus(&mut self) {
        self.focus = WindowFocus::default();
    }

    pub(super) fn revoke(&mut self) {
        self.cancel_focus();
        self.scene.revoke();
        self.channels.clear();
    }

    pub(super) fn take_acknowledged(&mut self, current: bool) -> Option<Focus> {
        self.focus.take_acknowledged(current)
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
            let Some(sink) = &update.sink else { continue };
            // Last update for a layer wins. Keep the old lease through validation.
            let handles = sink.channel.as_ref().map(|channel| channel.handles);
            staged.insert(*id, handles);
        }
        let mut changes = Vec::new();
        for (id, handles) in staged {
            let current = self
                .channels
                .get(&id)
                .map(|held| held.each_ref().map(HeldHandle::handle));
            if current == handles {
                continue;
            }
            let next = match handles {
                Some([a, b, c]) => Some([
                    binder.retain(a).map_err(|_| -22)?,
                    binder.retain(b).map_err(|_| -22)?,
                    binder.retain(c).map_err(|_| -22)?,
                ]),
                None => None,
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
                self.channels.insert(id, held);
            } else {
                self.channels.remove(&id);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
