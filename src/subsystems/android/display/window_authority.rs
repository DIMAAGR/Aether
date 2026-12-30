//! Per-display authority for the accepted input scene, focus and channel lifetime.
//! WMS still decides Activity placement. Only the compositor owns submitted frames.
use crate::core::constants::android::probe as probe_ids;
use super::{
    DisplayConfiguration, scene,
    window_focus::{Focus, WindowFocus},
};
use crate::subsystems::android::binder::host_service::{HeldHandle, HostService};
use std::collections::BTreeMap;

/// Owner of the layers the in-process window authority creates for app
/// windows (AET-169 G9.9.3b.2). No Binder client can hold it: `connect`
/// refuses pid 0.
pub(super) const AUTHORITY: u32 = 0;
// r1 `WindowSurfaceController` metadata: OWNER_UID, WINDOW_TYPE, OWNER_PID.
const OWNER_UID: u32 = 1;
const WINDOW_TYPE: u32 = 2;
const OWNER_PID: u32 = 6;

/// An app window in the scene: the window's container, which carries the
/// compatibility matrix, and the buffer layer the app draws into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct AppWindow {
    pub(super) container: scene::LayerId,
    pub(super) surface: scene::LayerId,
}

#[derive(Default)]
pub(super) struct WindowAuthority<'a> {
    // Fixed by the compositor at admission. Losing a visual preview does not
    // turn that session into the historical headless reference profile.
    headless: bool,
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
    pub(super) fn new(headless: bool) -> Self {
        Self {
            headless,
            ..Self::default()
        }
    }

    pub(super) fn headless(&self) -> bool {
        self.headless
    }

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

    pub(super) fn configure_blast(&mut self, id: scene::LayerId, uid: u32, size: [i32; 2]) -> bool {
        !self.revoked && self.scene.configure_blast(id, uid, size)
    }

    pub(super) fn latch_managed_popup(
        &mut self,
        id: scene::LayerId,
        extent: [i32; 2],
        display: DisplayConfiguration,
    ) -> Result<(), scene::Error> {
        if self.revoked {
            return Err(scene::Error::Owner);
        }
        self.scene.latch_managed_popup(id, extent, display)?;
        self.focus.reconcile(&self.scene.windows);
        Ok(())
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
        if uid >= 10000 {
            return self.scene.create_child(uid, pid, creation);
        }
        self.scene.create(pid, creation)
    }

    /// The last remote reference to a layer went away. A layer the app's
    /// session or a Binder client created goes with it. A layer of the
    /// window authority outlives the app's references, as a WMS
    /// SurfaceControl does in r1: its producer only retires.
    pub(super) fn released_reference(&mut self, id: scene::LayerId) {
        if self.scene.owner(id) == Some(AUTHORITY) {
            self.retire_producer(id);
        } else {
            self.release(id);
        }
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
                && sink.uid == probe_ids::APP_UID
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

    /// Whether the transaction gave any layer another place.
    pub(super) fn apply(
        &mut self,
        binder: &'a HostService,
        pid: u32,
        display: DisplayConfiguration,
        mut layers: Vec<(scene::LayerId, scene::Update)>,
        focus: Option<Focus>,
        listening: bool,
    ) -> Result<bool, i32> {
        if self.revoked {
            return Err(-2);
        }
        let focus = focus.filter(|request| {
            !(listening
                && self.focus.mark_coalesced_historical_retirement(
                    request,
                    &mut layers,
                    &self.scene.windows,
                    self.headless,
                ))
        });
        let staged_focus = focus
            .map(|request| {
                self.focus
                    .stage(request, &layers, &self.scene.windows, listening)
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
        let moved = self
            .scene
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
        Ok(moved)
    }
}

// The QuickCore window session (G9.9.3b.4) drives these.
impl WindowAuthority<'_> {
    /// Opens an app window as r1 `WindowSurfaceController` does: a hidden
    /// buffer layer whose metadata binds the app's uid and pid, under a
    /// container on the display with the app's compatibility factor. Nothing
    /// is visible or receives input until [`Self::show_app_window`].
    pub(super) fn open_app_window(
        &mut self,
        title: &str,
        kind: i32,
        uid: u32,
        pid: u32,
        factor: f32,
        display: DisplayConfiguration,
    ) -> Result<AppWindow, scene::Error> {
        if self.revoked || pid == 0 {
            return Err(scene::Error::Owner);
        }
        if scene::compat_factor(1. / factor) != Some(factor) {
            return Err(scene::Error::Unsupported);
        }
        let container = self.scene.create(
            AUTHORITY,
            scene::Creation {
                name: title.to_owned(),
                flags: scene::CONTAINER | scene::HIDDEN,
                parent: None,
                metadata: BTreeMap::new(),
            },
        )?;
        let placed = self.scene.apply(
            AUTHORITY,
            vec![(
                container,
                scene::Update {
                    layer_stack: Some(0),
                    matrix: (factor != 1.).then_some([factor, 0., 0., factor]),
                    // r1 WindowState assigns a child layer above its base.
                    // Creation order alone would hide an early dialog.
                    z: (kind != super::window_session::TYPE_BASE_APPLICATION).then_some((1, None)),
                    ..Default::default()
                },
            )],
            display,
        );
        let surface = placed.and_then(|_| {
            self.scene.create(
                AUTHORITY,
                scene::Creation {
                    name: title.to_owned(),
                    flags: scene::BUFFER_STATE | scene::HIDDEN,
                    parent: Some(container),
                    metadata: BTreeMap::from([
                        (OWNER_UID, uid.to_le_bytes().to_vec()),
                        (WINDOW_TYPE, kind.to_le_bytes().to_vec()),
                        (OWNER_PID, pid.to_le_bytes().to_vec()),
                    ]),
                },
            )
        });
        match surface {
            Ok(surface) => Ok(AppWindow { container, surface }),
            Err(error) => {
                self.scene.release(container);
                Err(error)
            }
        }
    }

    /// Shows the window and gives it its input channel. The sink names the
    /// app the window was opened for; the scene checks it against the
    /// surface's metadata.
    pub(super) fn show_app_window(
        &mut self,
        window: AppWindow,
        sink: scene::InputSink,
        display: DisplayConfiguration,
    ) -> Result<(), scene::Error> {
        if self.revoked {
            return Err(scene::Error::Owner);
        }
        if sink
            .endpoint
            .channel()
            .is_none_or(|channel| channel.crop != window.container)
        {
            return Err(scene::Error::Invalid);
        }
        let visible = |sink| scene::Update {
            hidden: Some(false),
            sink,
            ..Default::default()
        };
        self.scene.apply(
            AUTHORITY,
            vec![
                (window.container, visible(None)),
                (window.surface, visible(Some(sink))),
            ],
            display,
        )?;
        self.focus.reconcile(&self.scene.windows);
        Ok(())
    }

    pub(super) fn show_base(
        &mut self,
        window: AppWindow,
        display: DisplayConfiguration,
    ) -> std::io::Result<()> {
        if self.revoked {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        let visible = scene::Update {
            hidden: Some(false),
            ..Default::default()
        };
        self.scene
            .apply(AUTHORITY, vec![(window.container, visible)], display)
            .map_err(|_| std::io::ErrorKind::InvalidData)?;
        self.focus.reconcile(&self.scene.windows);
        Ok(())
    }

    pub(super) fn hide_base(
        &mut self,
        from: AppWindow,
        display: DisplayConfiguration,
    ) -> std::io::Result<()> {
        if self.revoked {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        let hidden = scene::Update {
            hidden: Some(true),
            ..Default::default()
        };
        self.scene
            .apply(AUTHORITY, vec![(from.container, hidden)], display)
            .map_err(|_| std::io::ErrorKind::InvalidData)?;
        self.focus.reconcile(&self.scene.windows);
        Ok(())
    }

    pub(super) fn focus_app_window(
        &mut self,
        window: AppWindow,
        submit: impl FnOnce() -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        if self.revoked || self.scene.owner(window.surface) != Some(AUTHORITY) {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        self.focus
            .local(&self.scene.windows, window.surface, submit)
    }

    /// Removes the window (`IWindowSession.remove` or the app's death).
    pub(super) fn close_app_window(&mut self, window: AppWindow) {
        for id in [window.surface, window.container] {
            if self.scene.owner(id) == Some(AUTHORITY) {
                self.release(id);
            }
        }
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

    fn display() -> DisplayConfiguration {
        DisplayConfiguration::new(1080, 2400, 420).unwrap()
    }

    fn channel(window: AppWindow, uid: u32, pid: u32) -> scene::InputSink {
        scene::InputSink {
            uid,
            pid,
            name: "counter".into(),
            config: 0,
            scale: 1.,
            endpoint: scene::Endpoint::Channel(scene::Channel {
                flags: 0x81810120u32 as i32,
                extent: [1080, 2400],
                panel: false,
                dialog: None,
                home_application: false,
                managed_popup: None,
                occlusion: 0,
                package: "dev.aether.probes.counter".into(),
                handles: [1, 2, 3],
                application: "counter".into(),
                crop: window.container,
            }),
        }
    }

    #[test]
    fn blast_setup_grants_no_submission_rights() {
        let mut windows = WindowAuthority::default();
        let app = windows
            .open_app_window("base", 1, 10009, 84, 1., display())
            .unwrap();
        let id = app.surface;
        assert!(!windows.configure_blast(app.container, 10009, [480, 320]));
        assert!(!windows.configure_blast(id, 10010, [480, 320]));
        assert_eq!(windows.scene().blast_destination(id), None);
        // A window that draws nothing yet does not count for the others.
        let other = app.container;
        assert!(!windows.scene().has_other_surface(other));
        assert!(windows.configure_blast(id, 10009, [480, 320]));
        assert!(windows.scene().has_other_surface(other));
        assert!(!windows.scene().has_other_surface(id));
        assert!(!windows.configure_blast(id, 10009, [481, 320]));
        assert_eq!(windows.scene().blast_destination(id), Some([480, 320]));
        assert!(!windows.scene().may_submit(id, 10009, 85));
        windows.retire_producer(id);
        assert!(!windows.configure_blast(id, 10009, [480, 320]));
        assert!(!windows.scene().has_other_surface(other));
    }

    #[test]
    fn only_a_local_dialog_above_its_live_latched_base_may_compose() {
        let mut windows = WindowAuthority::default();
        let base = windows
            .open_app_window("base", 1, 10009, 84, 1., display())
            .unwrap();
        let top = windows
            .open_app_window("top", 2, 10009, 84, 1., display())
            .unwrap();
        let local = |window, parent| {
            let mut sink = channel(window, 10009, 84);
            let scene::Endpoint::Channel(c) = &mut sink.endpoint else {
                unreachable!()
            };
            c.handles = [0; 3];
            if let Some(layer) = parent {
                c.panel = true;
                c.dialog = Some(scene::Dialog {
                    overlay: None,
                    base: layer,
                    origin: [5, 7],
                    frame_origin: [0; 2],
                    dim: 0.4,
                    managed_pose: None,
                });
            }
            sink
        };
        windows
            .show_app_window(base, local(base, None), display())
            .unwrap();
        windows
            .show_app_window(top, local(top, Some(base.surface)), display())
            .unwrap();
        let find = |windows: &WindowAuthority<'_>| {
            let scene = windows.scene();
            let main = scene
                .windows
                .iter()
                .find(|w| w.layer == base.surface)
                .unwrap();
            scene.dialog(main).map(|(window, _)| window.layer)
        };
        assert_eq!(find(&windows), None);
        windows.latch(base.surface, display()).unwrap();
        assert_eq!(find(&windows), Some(top.surface));
        windows
            .show_app_window(top, local(top, Some(top.surface)), display())
            .unwrap();
        assert_eq!(find(&windows), None);
        windows
            .show_app_window(top, local(top, Some(base.surface)), display())
            .unwrap();
        windows.scene.retire_producer(top.surface);
        assert_eq!(find(&windows), None);
        windows.close_app_window(top);
        assert_eq!(find(&windows), None);
    }

    #[test]
    fn the_authority_opens_shows_and_closes_an_app_window() {
        let mut windows = WindowAuthority::default();
        let window = windows
            .open_app_window("counter", 1, 10009, 84, 1., display())
            .unwrap();
        assert!(windows.scene.windows.is_empty(), "hidden and without input");
        assert!(windows.scene.producer(window.surface, 10009, 84));
        assert!(!windows.scene.producer(window.surface, 10009, 85));
        assert!(!windows.scene.producer(window.container, 10009, 84));
        // A Binder client, even one connected with the same pid, owns none of it.
        assert!(windows.connect(1, 84, 10009));
        assert_eq!(
            windows
                .scene
                .apply(84, vec![(window.surface, Default::default())], display()),
            Err(scene::Error::Owner)
        );
        assert!(!windows.connect(2, AUTHORITY, 10009));
        // The sink must be the app the window was opened for, cropped to it.
        assert!(
            windows
                .show_app_window(window, channel(window, 10009, 85), display())
                .is_err()
        );
        let mut elsewhere = channel(window, 10009, 84);
        if let scene::Endpoint::Channel(channel) = &mut elsewhere.endpoint {
            channel.crop = window.surface;
        }
        assert_eq!(
            windows.show_app_window(window, elsewhere, display()),
            Err(scene::Error::Invalid)
        );
        assert!(windows.scene.windows.is_empty());
        windows
            .show_app_window(window, channel(window, 10009, 84), display())
            .unwrap();
        assert_eq!(windows.scene.windows.len(), 1);
        assert_eq!(windows.scene.windows[0].layer, window.surface);
        assert!(!windows.scene.windows[0].hidden);
        windows.latch(window.surface, display()).unwrap();
        assert_eq!(windows.scene.windows[0].region, [0, 0, 1080, 2400]);
        // The app dropping its references retires drawing, not the window.
        windows.released_reference(window.surface);
        assert!(!windows.scene.may_submit(window.surface, 10009, 84));
        assert_eq!(windows.scene.owner(window.surface), Some(AUTHORITY));
        windows.close_app_window(window);
        assert!(windows.scene.windows.is_empty());
        assert_eq!(windows.scene.owner(window.surface), None);
        assert_eq!(windows.scene.owner(window.container), None);
    }

    #[test]
    fn a_downscaled_window_carries_the_r1_factor() {
        let mut windows = WindowAuthority::default();
        let window = windows
            .open_app_window("counter", 1, 10009, 84, 0.9, display())
            .unwrap();
        let mut sink = channel(window, 10009, 84);
        sink.scale = 1. / 0.9;
        if let scene::Endpoint::Channel(channel) = &mut sink.endpoint {
            channel.extent = [1200, 2667];
        }
        windows.show_app_window(window, sink, display()).unwrap();
        windows.latch(window.surface, display()).unwrap();
        assert_eq!(windows.scene.windows[0].inverse_scale, 1. / 0.9);
        assert_eq!(windows.scene.windows[0].region, [0, 0, 1080, 2400]);
        assert!(
            windows
                .open_app_window("odd", 1, 10009, 84, 0.88, display())
                .is_err(),
            "only r1 factors"
        );
        windows.revoke();
        assert!(
            windows
                .open_app_window("late", 1, 10009, 84, 1., display())
                .is_err()
        );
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
