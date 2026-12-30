//! One outstanding Android focus request per private display. The scene owns
//! the retained channel references. A numeric Binder handle alone is not a
//! durable identity once its layer is removed.
use super::scene::{InputSink, InputWindow, LayerId, Update};

#[derive(Debug)]
pub(super) struct Focus {
    pub(super) token: Option<u32>,
    pub(super) name: String,
    pub(super) timestamp: i64,
}

#[derive(PartialEq)]
struct Target {
    layer: LayerId,
    pid: u32,
    uid: u32,
    handles: [u32; 3],
    parent: Option<LayerId>,
    package: String,
}

impl Target {
    fn matches(&self, window: &InputWindow) -> bool {
        let sink = &window.sink;
        window.layer == self.layer
            && sink.pid == self.pid
            && sink.uid == self.uid
            && sink.endpoint.channel().is_some_and(|c| {
                c.panel == self.parent.is_some()
                    && c.dialog.map(|d| d.base) == self.parent
                    && c.handles == self.handles
                    && c.package == self.package
            })
    }

    fn current(&self, windows: &[InputWindow]) -> bool {
        if let Some(parent) = self.parent {
            if self.handles != [0; 3] {
                let mut candidates = windows
                    .iter()
                    .enumerate()
                    .filter(|(_, w)| matches(&w.sink, self.handles[0]));
                let Some((index, modal)) = candidates.next() else {
                    return false;
                };
                return candidates.next().is_none()
                    && self.matches(modal)
                    && windows[index + 1..].iter().any(|base| {
                        base.layer == parent
                            && !base.hidden
                            && base.sink.managed_parent_of(&modal.sink)
                    });
            }
            // Windows without focus can stay above the modal.
            let mut rest = windows.iter().skip_while(|w| w.is_overlay());
            let Some(top) = rest.next() else {
                return false;
            };
            return self.matches(top)
                && !top.hidden
                && top.alpha == 1.
                && rest.any(|w| {
                    w.layer == parent
                        && !w.hidden
                        && w.sink.pid == self.pid
                        && w.sink.uid == self.uid
                        && w.sink.endpoint.channel().is_some_and(|c| {
                            !c.panel && c.handles == [0; 3] && c.package == self.package
                        })
                });
        }
        // Local base windows all use zero handles. A retained, hidden
        // Activity is not a competing local focus target. Remote handles
        // must remain unique even while hidden.
        let mut matching = windows
            .iter()
            .filter(|w| (self.handles[0] != 0 || !w.hidden) && matches(&w.sink, self.handles[0]));
        matching.next().is_some_and(|w| self.matches(w)) && matching.next().is_none()
    }
}

struct Pending {
    target: Option<Target>,
    pub(super) request: Focus,
}

#[derive(Default)]
pub(super) struct WindowFocus {
    pending: Option<Pending>,
    active: Option<Target>,
    /// The base whose dialog had the focus and left. Only another dialog over
    /// the same base may take it from there.
    yielded: Option<LayerId>,
}

fn matches(sink: &InputSink, token: u32) -> bool {
    sink.endpoint
        .channel()
        .is_some_and(|c| (!c.panel || c.managed_popup.is_some()) && c.handles[0] == token)
}

impl WindowFocus {
    // WMS can coalesce a short historical Activity's first window update
    // with its channel disposal. The remaining focus request has no channel
    // to grant. This exact headless form carries lifetime metadata only.
    pub(super) fn mark_coalesced_historical_retirement(
        &self,
        request: &Focus,
        layers: &mut [(LayerId, Update)],
        windows: &[InputWindow],
        headless: bool,
    ) -> bool {
        let Some(token) = request.token else {
            return false;
        };
        if !headless
            || token == 0
            || self.pending.is_some()
            || self.active.is_some()
            || windows.iter().any(|window| matches(&window.sink, token))
            || layers.iter().any(|(_, update)| {
                update
                    .sink
                    .as_ref()
                    .is_some_and(|sink| matches(sink, token))
            })
        {
            return false;
        }
        let mut candidates = layers.iter().enumerate().filter(|(_, (_, update))| {
            update.sink.as_ref().is_some_and(|sink| {
                sink.historical_probe_passive()
                    && sink.name == request.name
                    && !sink.endpoint.handles().contains(&token)
            })
        });
        let Some((index, (layer, _))) = candidates.next() else {
            return false;
        };
        if candidates.next().is_some()
            || windows.iter().any(|window| window.layer == *layer)
            || layers.iter().filter(|(id, _)| id == layer).count() != 1
        {
            return false;
        }
        layers[index].1.coalesced_historical_retirement = true;
        true
    }

    // Construct a candidate without changing the current display. The caller
    // installs it only after Scene::apply validates ownership and ancestry.
    pub(super) fn stage(
        &self,
        request: Focus,
        layers: &[(LayerId, Update)],
        windows: &[InputWindow],
        has_listener: bool,
    ) -> Option<Self> {
        if !has_listener {
            return None;
        }
        // A nullable FocusRequest withdraws the current target. This
        // supersedes even an unacknowledged grant, but only at scene commit.
        let Some(token) = request.token else {
            return Some(Self {
                pending: Some(Pending {
                    target: None,
                    request,
                }),
                active: None,
                yielded: None,
            });
        };
        if token == 0 || self.pending.is_some() {
            return None;
        }
        let mut targets = layers.iter().filter_map(|(layer, update)| {
            let sink = update.sink.as_ref()?;
            matches(sink, token).then_some((*layer, sink))
        });
        let (layer, sink) = targets.next()?;
        let channel = sink.endpoint.channel()?;
        if targets.next().is_some() {
            return None;
        }
        let parent = if channel.managed_popup.is_some() {
            let mut parents = windows
                .iter()
                .filter(|base| !base.hidden && base.sink.managed_parent_of(sink));
            let parent = parents.next()?.layer;
            if parents.next().is_some() {
                return None;
            }
            Some(parent)
        } else {
            None
        };
        Some(Self {
            pending: Some(Pending {
                target: Some(Target {
                    layer,
                    pid: sink.pid,
                    uid: sink.uid,
                    parent,
                    handles: channel.handles,
                    package: channel.package.clone(),
                }),
                request,
            }),
            active: None,
            yielded: None,
        })
    }

    /// The window session and dispatcher share the committed scene. Local
    /// channels have no remote handles and cannot use the listener protocol.
    pub(super) fn local(
        &mut self,
        windows: &[InputWindow],
        layer: LayerId,
        submit: impl FnOnce() -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        use std::io::ErrorKind::PermissionDenied;
        let window = windows
            .iter()
            .find(|w| w.layer == layer)
            .ok_or(PermissionDenied)?;
        let sink = &window.sink;
        let channel = sink.endpoint.channel().ok_or(PermissionDenied)?;
        if self.pending.is_some()
            || window.hidden
            || window.alpha != 1.0
            || channel.handles != [0; 3]
            || channel.panel != channel.dialog.is_some()
        {
            return Err(PermissionDenied.into());
        }
        match (&self.active, channel.dialog) {
            (None, None) => {}
            (None, Some(dialog)) if self.yielded == Some(dialog.base) => {}
            (Some(active), Some(dialog))
                if active.handles == [0; 3] && active.parent == Some(dialog.base) => {}
            (Some(active), Some(dialog))
                if active.layer == dialog.base && active.current(windows) => {}
            _ => return Err(PermissionDenied.into()),
        }
        use crate::core::constants::android::window::FLAG_NOT_FOCUSABLE;
        if channel.flags & FLAG_NOT_FOCUSABLE != 0 {
            return Ok(());
        }
        let target = Target {
            layer,
            pid: sink.pid,
            uid: sink.uid,
            parent: channel.dialog.map(|d| d.base),
            handles: channel.handles,
            package: channel.package.clone(),
        };
        if !target.current(windows) {
            return Err(PermissionDenied.into());
        }
        submit()?;
        self.yielded = None;
        self.active = Some(target);
        Ok(())
    }

    pub(super) fn release(&mut self, layer: LayerId) {
        if self
            .pending
            .as_ref()
            .and_then(|p| p.target.as_ref())
            .is_some_and(|target| target.layer == layer)
        {
            self.pending = None;
        }
        if self
            .active
            .as_ref()
            .is_some_and(|target| target.layer == layer)
        {
            self.withdraw();
        }
    }

    fn withdraw(&mut self) {
        self.yielded = (self.active.take())
            .filter(|target| target.handles == [0; 3])
            .and_then(|target| target.parent);
    }

    pub(super) fn reconcile(&mut self, windows: &[InputWindow]) {
        if self
            .pending
            .as_ref()
            .and_then(|p| p.target.as_ref())
            .is_some_and(|target| !target.current(windows))
        {
            self.pending = None;
        }
        if self
            .active
            .as_ref()
            .is_some_and(|target| !target.current(windows))
        {
            self.withdraw();
        }
    }

    pub(super) fn deliver(
        &mut self,
        acknowledged: impl FnOnce() -> bool,
        submit: impl FnOnce(&Focus) -> std::io::Result<()>,
    ) -> std::io::Result<bool> {
        if self.pending.is_none() {
            return Ok(false);
        }
        let Some(pending) = self.take_acknowledged(acknowledged()) else {
            return Ok(false);
        };
        // A failed lookup or submission cannot grant input or replay a stale request.
        submit(&pending.request)?;
        self.submitted(pending);
        Ok(true)
    }

    fn take_acknowledged(&mut self, acknowledged: bool) -> Option<Pending> {
        if !acknowledged {
            return None;
        }
        self.pending.take()
    }

    // Called synchronously only after successful submission to InputFlinger.
    // Actual dispatch still requires the listener's current scene and Android's
    // target checks. Never revive a grant by recycling a Binder handle.
    fn submitted(&mut self, pending: Pending) {
        self.yielded = None;
        self.active = pending.target;
    }

    pub(super) fn permits(&self, window: &InputWindow) -> bool {
        self.active
            .as_ref()
            .is_some_and(|target| target.matches(window))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subsystems::android::display::scene::Channel;

    fn id(n: u64) -> LayerId {
        LayerId::from_binder((1 << 32) + n).unwrap()
    }

    fn request() -> Focus {
        Focus {
            token: Some(7),
            name: "window".into(),
            timestamp: 123,
        }
    }

    fn window(layer: LayerId, pid: u32, token: u32) -> InputWindow {
        InputWindow {
            layer,
            sink: InputSink {
                uid: 1000,
                name: "window".into(),
                pid,
                config: 0,
                scale: 1.,
                endpoint: super::super::scene::Endpoint::Channel(Channel {
                    flags: 0x1810120,
                    extent: [1200, 2667],
                    panel: false,
                    dialog: None,
                    home_application: false,
                    managed_popup: None,
                    occlusion: 0,
                    package: "android".into(),
                    handles: [token, 8, 9],
                    application: "app".into(),
                    crop: id(3),
                }),
            },
            inverse_scale: 1.,
            can_occlude: true,
            hidden: false,
            alpha: 1.,
            region: [0, 0, 10, 10],
        }
    }

    fn update(n: u64, token: u32) -> (LayerId, Update) {
        (
            id(n),
            Update {
                sink: Some(window(id(n), 42, token).sink),
                ..Update::default()
            },
        )
    }

    fn pending() -> WindowFocus {
        WindowFocus::default()
            .stage(request(), &[update(1, 7)], &[], true)
            .unwrap()
    }

    #[test]
    fn local_focus_requires_a_unique_channel_and_no_pending_remote_grant() {
        let target = |n| {
            let mut w = window(id(n), 42, 0);
            let super::super::scene::Endpoint::Channel(channel) = &mut w.sink.endpoint else {
                panic!()
            };
            channel.handles = [0; 3];
            w
        };
        let mut focus = WindowFocus::default();
        assert!(
            focus
                .local(&[target(1), target(2)], id(1), || panic!())
                .is_err()
        );
        assert!(
            focus
                .local(&[window(id(1), 42, 7)], id(1), || panic!())
                .is_err()
        );
        let mut remote = pending();
        assert!(remote.local(&[target(1)], id(1), || panic!()).is_err());
        assert!(remote.pending.is_some());
        focus.local(&[target(1)], id(1), || Ok(())).unwrap();
        assert!(focus.permits(&target(1)));
        assert!(!focus.permits(&target(2)));
        focus.release(id(1));
        assert!(!focus.permits(&target(1)));
    }

    #[test]
    fn managed_popup_focus_requires_the_authenticated_parent() {
        let base = window(id(1), 42, 1);
        let mut modal = base.clone();
        modal.layer = id(2);
        let super::super::scene::Endpoint::Channel(c) = &mut modal.sink.endpoint else {
            panic!()
        };
        c.panel = true;
        c.handles[0] = 7;
        c.handles[2] = 13;
        c.managed_popup = Some(super::super::scene::ManagedPopup {
            inset: 21,
            region: [-1, -1, 9, 9],
        });
        let updates = [(
            modal.layer,
            Update {
                sink: Some(modal.sink.clone()),
                ..Update::default()
            },
        )];
        let focus = WindowFocus::default();
        assert!(focus.stage(request(), &updates, &[], true).is_none());
        let mut foreign = base.clone();
        foreign.sink.pid += 1;
        assert!(focus.stage(request(), &updates, &[foreign], true).is_none());
        let mut focus = focus
            .stage(request(), &updates, std::slice::from_ref(&base), true)
            .unwrap();
        let super::super::scene::Endpoint::Channel(c) = &mut modal.sink.endpoint else {
            panic!()
        };
        c.dialog = Some(super::super::scene::Dialog {
            overlay: None,
            base: base.layer,
            origin: [0; 2],
            frame_origin: [21; 2],
            dim: 0.,
            managed_pose: Some(super::super::scene::ManagedPose {
                origin: [0.; 2],
                scale: 1.,
                leash: None,
            }),
        });
        focus.reconcile(&[modal.clone(), base.clone()]);
        assert!(focus.deliver(|| true, |_| Ok(())).unwrap());
        assert!(focus.permits(&modal));
        assert!(!focus.permits(&base));
        focus.reconcile(std::slice::from_ref(&modal));
        assert!(!focus.permits(&modal));
    }

    #[test]
    fn modal_focus_requires_the_live_parent_and_successful_delivery() {
        let mut base = window(id(1), 42, 0);
        let super::super::scene::Endpoint::Channel(channel) = &mut base.sink.endpoint else {
            panic!()
        };
        channel.handles = [0; 3];
        let mut child = base.clone();
        child.layer = id(2);
        let super::super::scene::Endpoint::Channel(channel) = &mut child.sink.endpoint else {
            panic!()
        };
        channel.panel = true;
        channel.dialog = Some(super::super::scene::Dialog {
            overlay: None,
            base: id(1),
            origin: [0; 2],
            frame_origin: [0; 2],
            dim: 0.5,
            managed_pose: None,
        });
        let scene = [child, base];
        let mut focus = WindowFocus::default();
        assert!(focus.local(&scene, id(2), || panic!()).is_err());
        focus.local(&scene, id(1), || Ok(())).unwrap();
        let mut foreign = scene.clone();
        foreign[0].sink.pid += 1;
        assert!(focus.local(&foreign, id(2), || panic!()).is_err());
        assert!(
            focus
                .local(&scene, id(2), || Err(std::io::ErrorKind::BrokenPipe.into()))
                .is_err()
        );
        assert!(focus.permits(&scene[1]));
        focus.local(&scene, id(2), || Ok(())).unwrap();
        assert!(!focus.permits(&scene[1]));
        assert!(focus.permits(&scene[0]));
        // A second dialog takes the focus from the first and gives it back.
        let mut second = scene[0].clone();
        second.layer = id(3);
        let stack = [second, scene[0].clone(), scene[1].clone()];
        assert!(focus.local(&stack, id(2), || panic!()).is_err());
        focus.local(&stack, id(3), || Ok(())).unwrap();
        assert!(focus.permits(&stack[0]) && !focus.permits(&stack[1]));
        focus.release(id(3));
        assert!(!focus.permits(&stack[1]));
        let mut elsewhere = stack[1..].to_vec();
        let super::super::scene::Endpoint::Channel(c) = &mut elsewhere[0].sink.endpoint else {
            panic!()
        };
        c.dialog.as_mut().unwrap().base = id(9);
        assert!(focus.local(&elsewhere, id(2), || panic!()).is_err());
        focus.local(&stack[1..], id(2), || Ok(())).unwrap();
        assert!(focus.permits(&scene[0]));
        focus.reconcile(&scene[..1]);
        assert!(!focus.permits(&scene[0]));
    }

    #[test]
    fn clear_supersedes_pending_and_active_grants_without_granting_any_window() {
        let clear = || Focus {
            token: None,
            ..request()
        };
        let target = window(id(1), 42, 7);
        let mut active = pending();
        let grant = active.take_acknowledged(true).unwrap();
        active.submitted(grant);
        assert!(active.stage(clear(), &[], &[], false).is_none());
        let staged = active.stage(clear(), &[], &[], true).unwrap();
        assert!(active.permits(&target));
        for mut next in [staged, pending().stage(clear(), &[], &[], true).unwrap()] {
            assert!(!next.permits(&target));
            next.release(id(1));
            next.reconcile(&[]);
            assert!(next.take_acknowledged(false).is_none());
            let revoke = next.take_acknowledged(true).unwrap();
            assert!(revoke.request.token.is_none());
            next.submitted(revoke);
            assert!(!next.permits(&target));
            assert!(next.stage(request(), &[update(1, 7)], &[], true).is_some());
        }
    }

    #[test]
    fn admission_requires_one_matching_target_and_listener() {
        let idle = WindowFocus::default();
        assert!(idle.stage(request(), &[update(1, 7)], &[], false).is_none());
        assert!(idle.stage(request(), &[update(1, 10)], &[], true).is_none());
        assert!(
            idle.stage(request(), &[update(1, 7), update(2, 7)], &[], true)
                .is_none()
        );
    }

    #[test]
    fn a_popup_cannot_inherit_or_request_keyboard_focus() {
        let mut target = window(id(1), 42, 7);
        let super::super::scene::Endpoint::Channel(channel) = &mut target.sink.endpoint else {
            unreachable!()
        };
        channel.panel = true;
        let mut focus = pending();
        focus.reconcile(std::slice::from_ref(&target));
        assert!(focus.take_acknowledged(true).is_none());
        let update = Update {
            sink: Some(target.sink),
            ..Update::default()
        };
        assert!(
            WindowFocus::default()
                .stage(request(), &[(id(1), update)], &[], true)
                .is_none()
        );
    }

    #[test]
    fn focus_lookup_requires_a_live_request_and_ack() {
        let idle = |state: &mut WindowFocus| {
            assert!(
                !state
                    .deliver(|| panic!("idle scan"), |_| panic!("idle lookup"))
                    .unwrap()
            );
        };
        idle(&mut WindowFocus::default());
        let mut state = pending();
        assert!(
            !state
                .deliver(|| false, |_| panic!("unacknowledged lookup"))
                .unwrap()
        );
        state.release(id(1));
        idle(&mut state);
        let mut failed = pending();
        assert!(
            failed
                .deliver(
                    || true,
                    |_| Err(std::io::ErrorKind::PermissionDenied.into())
                )
                .is_err()
        );
        assert!(!failed.permits(&window(id(1), 42, 7)));
        idle(&mut failed);
        let mut success = pending();
        assert!(
            success
                .deliver(
                    || true,
                    |request| {
                        assert_eq!(request.token, Some(7));
                        Ok(())
                    }
                )
                .unwrap()
        );
        assert!(success.permits(&window(id(1), 42, 7)));
        idle(&mut success);
    }

    #[test]
    fn an_ack_consumes_only_the_current_request_once() {
        let mut focus = pending();
        assert!(focus.stage(request(), &[update(2, 7)], &[], true).is_none());
        focus.release(id(2));
        focus.reconcile(&[window(id(1), 42, 7)]);
        assert!(focus.take_acknowledged(false).is_none());
        assert_eq!(
            focus.take_acknowledged(true).unwrap().request.timestamp,
            123
        );
        assert!(focus.take_acknowledged(true).is_none());
    }

    #[test]
    fn stale_or_ambiguous_targets_cannot_inherit_focus() {
        let mut different_uid = window(id(1), 42, 7);
        different_uid.sink.uid = 10010;
        for windows in [
            vec![different_uid],
            vec![],
            vec![window(id(2), 42, 7)],
            vec![window(id(1), 43, 7)],
            vec![window(id(1), 42, 10)],
            vec![window(id(1), 42, 7), window(id(2), 42, 7)],
        ] {
            let mut focus = pending();
            focus.reconcile(&windows);
            focus.reconcile(&[window(id(1), 42, 7)]);
            assert!(focus.take_acknowledged(true).is_none());
        }
        let mut focus = pending();
        focus.release(id(1));
        assert!(focus.take_acknowledged(true).is_none());
    }

    #[test]
    fn submitted_focus_is_bound_to_the_entire_target_until_release() {
        let mut focus = pending();
        let target = window(id(1), 42, 7);
        let offer = focus.take_acknowledged(true).unwrap();
        assert!(!focus.permits(&target));
        focus.submitted(offer);
        assert!(focus.permits(&target));
        assert!(!focus.permits(&window(id(2), 42, 7)));
        assert!(!focus.permits(&window(id(1), 43, 7)));
        let mut replacement = window(id(1), 42, 7);
        let super::super::scene::Endpoint::Channel(c) = &mut replacement.sink.endpoint else {
            unreachable!()
        };
        c.handles[2] = 99;
        assert!(!focus.permits(&replacement));
        focus.reconcile(&[replacement]);
        focus.reconcile(std::slice::from_ref(&target));
        assert!(!focus.permits(&target));
        let mut other = pending();
        let second = other.take_acknowledged(true).unwrap();
        other.submitted(second);
        other.release(id(1));
        assert!(!other.permits(&target));
    }
}
