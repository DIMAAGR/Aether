//! Transfer a window stack between Activity tokens in the same process.
use super::{
    App, Binder, Compositor, Connection, Switch, Window, WindowAuthority, WindowSessions, io, scene,
};

impl<A: App> WindowSessions<'_, A> {
    /// Base windows are appended in launch order and removed without swapping.
    /// Never rebind a channel or a layer to another token.
    pub(in crate::subsystems::android::display) fn switch_activity(
        &mut self,
        previous: u32,
        next: u32,
        change: Switch,
        compositor: &mut Compositor<'_, '_>,
    ) -> io::Result<()> {
        use io::ErrorKind::{PermissionDenied, ResourceBusy};
        let returning = matches!(change, Switch::Back { .. });
        if next == 0 || next == previous || (!returning && self.owns_handle(next)) {
            return Err(PermissionDenied.into());
        }
        // Admission makes PID and token unique. No transfer edits the
        // process vector, so this index stays valid for this call only.
        let process_at = self
            .processes
            .iter()
            .position(|p| p.activity_token == Binder::Handle(previous))
            .ok_or(PermissionDenied)?;
        if change == (Switch::Back { stayed: true }) {
            return self.leave_floating(process_at, previous, next, compositor);
        }
        let process = &mut self.processes[process_at];
        let owner = (process.pid, process.uid);
        if !returning
            && let Some(at) = self.windows.iter().rposition(|w| {
                (w.pid, w.uid) == owner && w.background.is_none() && w.is_floating_activity()
            })
        {
            return self.cover_floating(process_at, at, previous, next, compositor);
        }
        let see_through = change == Switch::Over { see_through: true };
        let mut bases = self
            .windows
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, w)| (w.pid, w.uid) == owner && w.dialog.is_none());
        let (source, base) = bases.next().ok_or(ResourceBusy)?;
        // One that finishes in `onCreate` never adds a window. Nothing of it is
        // on screen, so only the owner changes.
        if !process.opened && base.background.is_some() {
            if returning {
                if base.background != Some(next) || base.connection.broken() {
                    return Err(PermissionDenied.into());
                }
                self.app.forget(previous, false)?;
                process.activity_token = Binder::Handle(next);
                process.see_through = see_through;
                process.opened = true;
                self.uncover(source, next);
            } else {
                self.app.watch(next)?;
                if let Err(error) = self.app.forget(previous, false) {
                    self.app.forget(next, false)?;
                    return Err(error);
                }
                process.activity_token = Binder::Handle(next);
                process.see_through = see_through;
            }
            return Ok(());
        }
        let session = base.session;
        let target = if returning {
            let (parent, window) = bases.next().ok_or(ResourceBusy)?;
            if window.background != Some(next)
                || window.session != session
                || window.connection.broken()
            {
                return Err(PermissionDenied.into());
            }
            Some(parent)
        } else {
            None
        };
        // A returning parent has already passed the background and session
        // checks. Its authorization error takes priority over a busy stack.
        if bases.any(|(_, w)| w.background.is_none() || w.session != session)
            || base.background.is_some()
        {
            self.windows[source].announced = false;
            return Err(ResourceBusy.into());
        }
        let (layer, app) = (base.app.surface, base.app);
        // r1 keeps the dialogs of a covered Activity and hides them with it.
        // The presenter withdraws the modal first, so the caller asks again.
        let belongs = |w: &Window, base| {
            !w.is_overlay() && w.dialog.is_some_and(|dialog| dialog.base == base)
        };
        let covers =
            |w: &Window| (w.pid, w.uid) == owner && w.background.is_none() && belongs(w, layer);
        if base.undrawn() {
            // Nothing of it is on screen or has the focus.
            if !returning {
                self.app.watch(next)?;
            }
            for window in self.windows.iter_mut().filter(|w| covers(w)) {
                window.background = Some(previous);
                window.waiting = false;
            }
            self.windows[source].background = Some(previous);
            process.activity_token = Binder::Handle(next);
            process.see_through = see_through;
            process.opened = returning;
            if let Some(parent) = target {
                self.uncover(parent, next);
            }
            return Ok(());
        }
        let mut covered = false;
        for window in self.windows.iter_mut().filter(|w| covers(w)) {
            if window.shown {
                (compositor.windows).hide_base(window.app, compositor.display)?;
                window.connection.focus(false)?;
            }
            window.background = Some(previous);
            covered = true;
        }
        if covered {
            // The base holds the focus of the scene until it is covered. Its
            // Activity is paused, so the app is not told.
            (compositor.windows).focus_app_window(app, || Ok(()))?;
        }
        if compositor.presented_base != Some(layer)
            || compositor.windows.scene().latched != Some(layer)
            || !compositor
                .windows
                .scene()
                .windows
                .iter()
                .any(|w| w.layer == layer && compositor.windows.permits_input(w))
        {
            // The owner may be waiting to cover it. Report it once more.
            self.windows[source].announced = false;
            return Err(ResourceBusy.into());
        }
        if !returning {
            self.app.watch(next)?;
        }
        let switch = if see_through {
            Ok(())
        } else {
            compositor.windows.hide_base(app, compositor.display)
        };
        if let Err(e) = switch {
            if !returning {
                self.app.forget(next, false)?;
            }
            return Err(e);
        }
        // After scene commit the watches must follow the committed owners,
        // including on a channel failure. No grant survives a failed focus send.
        self.windows[source].background = Some(previous);
        process.activity_token = Binder::Handle(next);
        process.see_through = see_through;
        process.opened = returning;
        if let Some(parent) = target {
            self.uncover(parent, next);
        }
        self.windows[source].connection.focus(false)
    }

    /// Another Activity covers a floating one. The two below it leave the
    /// screen, and it waits like any base: when it comes back it has the
    /// window for itself, without the one below.
    fn cover_floating(
        &mut self,
        process_at: usize,
        at: usize,
        previous: u32,
        next: u32,
        compositor: &mut Compositor<'_, '_>,
    ) -> io::Result<()> {
        let window = &mut self.windows[at];
        let owner = (window.pid, window.uid);
        let under = window.dialog.map(|dialog| dialog.base);
        let layer = window.app.surface;
        if window.shown && compositor.presented_base != under {
            // The base is what the host changes, and it has to be alone there.
            // Like a dialog, this one goes first and the owner asks again.
            window.announced = false;
            window.leaves = true;
            let hidden = |scene: &scene::Scene, layer| {
                !scene.windows.iter().any(|w| w.layer == layer && !w.hidden)
            };
            if !hidden(compositor.windows.scene(), layer) {
                for window in &self.windows {
                    if (window.pid, window.uid) == owner
                        && window.background.is_none()
                        && window.shown
                        && !hidden(compositor.windows.scene(), window.app.surface)
                    {
                        (compositor.windows).hide_base(window.app, compositor.display)?;
                    }
                }
                self.windows[at].connection.focus(false)?;
            }
            return Err(io::ErrorKind::ResourceBusy.into());
        }
        self.app.watch(next)?;
        let mut hidden = Ok(());
        for window in &mut self.windows {
            let below = Some(window.app.surface) == under;
            let on_top = window.background.is_none() && !window.is_overlay();
            if (window.pid, window.uid) != owner || !(below || on_top) {
                continue;
            }
            if window.shown && hidden.is_ok() {
                hidden = (compositor.windows).hide_base(window.app, compositor.display);
            }
        }
        if let Err(error) = hidden {
            self.app.forget(next, false)?;
            return Err(error);
        }
        let floating = self.windows[at].client;
        for window in &mut self.windows {
            if (window.pid, window.uid) != owner
                || window.background.is_some()
                || window.is_overlay()
            {
                continue;
            }
            window.background = Some(previous);
            window.waiting = false;
            if window.client == floating {
                window.leaves = true;
                window.dialog = None;
                window.dialog_params = None;
            }
        }
        let process = &mut self.processes[process_at];
        process.activity_token = Binder::Handle(next);
        process.opened = false;
        // The covered floating Activity has no base of its own.
        process.see_through = false;
        let window = &mut self.windows[at];
        if window.shown {
            window.connection.focus(false)
        } else {
            Ok(())
        }
    }

    /// The floating Activity on top leaves, or never had a window, and the one
    /// that stayed on screen below it takes the input again.
    fn leave_floating(
        &mut self,
        process_at: usize,
        previous: u32,
        next: u32,
        compositor: &mut Compositor<'_, '_>,
    ) -> io::Result<()> {
        let process = &mut self.processes[process_at];
        let owner = (process.pid, process.uid);
        let ours = |w: &Window| (w.pid, w.uid) == owner;
        let parent = (self.windows.iter())
            .rposition(|w| ours(w) && w.dialog.is_none())
            .filter(|&at| {
                let window = &self.windows[at];
                window.shown && window.background == Some(next) && !window.connection.broken()
            })
            .ok_or(io::ErrorKind::PermissionDenied)?;
        for window in self.windows.iter_mut().filter(|w| ours(w)) {
            if window.background.is_none() {
                // Its Activity still removes it. Until then it draws unseen.
                if window.shown {
                    (compositor.windows).hide_base(window.app, compositor.display)?;
                    window.connection.focus(false)?;
                }
                window.background = Some(previous);
                window.waiting = false;
            }
        }
        self.app.forget(previous, false)?;
        let base = self.windows[parent].app.surface;
        for window in self.windows.iter_mut().filter(|w| {
            ours(w)
                && w.background == Some(next)
                && (w.app.surface == base || w.dialog.is_some_and(|d| d.base == base))
        }) {
            window.background = None;
            window.announced = false;
            if window.shown {
                (compositor.windows).show_base(window.app, compositor.display)?;
            }
        }
        process.activity_token = Binder::Handle(next);
        process.opened = true;
        process.see_through = false;
        let holder = self.holder(base).unwrap_or(parent);
        let window = &mut self.windows[holder];
        let scene = compositor.windows.scene();
        if (scene.windows.iter())
            .any(|w| w.layer == window.app.surface && compositor.windows.permits_input(w))
        {
            // The one above never took the focus of the scene.
            return window.connection.focus(true);
        }
        (compositor.windows).focus_app_window(window.app, || window.connection.focus(true))
    }

    /// The covered base and its dialogs belong to the Activity on top again.
    fn uncover(&mut self, parent: usize, activity: u32) {
        let base = self.windows[parent].app.surface;
        for (at, window) in self.windows.iter_mut().enumerate() {
            let belongs = !window.is_overlay()
                && window.background == Some(activity)
                && window.dialog.is_some_and(|dialog| dialog.base == base);
            if at != parent && !belongs {
                continue;
            }
            window.background = None;
            // ViewRootImpl.setWindowStopped destroys its surface. Keep
            // polling the same channel, and renew the producer on relayout.
            window.layout = None;
            window.returning = true;
            window.leaves = false;
            window.concealed = false;
            window.shown = false;
            window.waiting = false;
            window.announced = false;
        }
    }
}

impl<'a, A: App> WindowSessions<'a, A> {
    pub(in super::super) fn in_touch_mode(&self) -> bool {
        self.in_touch_mode
    }

    pub(in super::super) fn set_touch_mode(
        &mut self,
        authority: &WindowAuthority<'_>,
        uid: u32,
        pid: u32,
        enabled: bool,
    ) -> io::Result<()> {
        if enabled == self.in_touch_mode {
            return Ok(());
        }
        // The direct profile has no privileged caller or secondary display.
        // r1 WMS leaves the mode unchanged if the dispatcher denies focus.
        let Some(target) = authority
            .scene()
            .windows
            .iter()
            .find(|w| (w.sink.uid, w.sink.pid) == (uid, pid) && authority.permits_input(w))
        else {
            return Ok(());
        };
        self.target_connection(target)?.touch_mode(enabled)?;
        self.in_touch_mode = enabled;
        // `InputDispatcher.dispatchTouchModeChangeLocked` tells every window
        // of the display, so one under a dialog does not keep the old mode.
        // A covered Activity has no surface there, and hears nothing.
        let layer = target.layer;
        for window in &mut self.windows {
            if window.shown
                && window.background.is_none()
                && window.app.surface != layer
                && !window.connection.broken()
                && let Err(error) = window.connection.touch_mode(enabled)
            {
                eprintln!("window-session: touch mode not told: {error}");
            }
        }
        Ok(())
    }

    /// A window losing focus can still owe a finished or timeline message.
    /// Poll both channels without granting either one input authority.
    pub(in super::super) fn shown_connections(&mut self) -> impl Iterator<Item = &mut Connection> {
        self.windows
            .iter_mut()
            .filter(|w| w.shown || w.returning)
            .map(|w| &mut w.connection)
    }

    pub(in super::super) fn target_connection(
        &mut self,
        target: &scene::InputWindow,
    ) -> io::Result<&mut Connection> {
        let sink = &target.sink;
        let channel = sink
            .endpoint
            .channel()
            .ok_or(io::ErrorKind::PermissionDenied)?;
        let window = self
            .windows
            .iter_mut()
            .find(|w| w.shown && w.background.is_none() && w.app.surface == target.layer)
            .ok_or(io::ErrorKind::PermissionDenied)?;
        if window.dialog != channel.dialog
            || window.app.container != channel.crop
            || window
                .layout
                .is_none_or(|layout| layout.extent != channel.extent)
            || window.pid != sink.pid
            || window.uid != sink.uid
            || window.package != channel.package
            || channel.handles != [0; 3]
            || channel.panel != window.dialog.is_some()
            || window.connection.broken()
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(&mut window.connection)
    }
}
