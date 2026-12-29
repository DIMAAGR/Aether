//! Maintain stack visibility and focus as windows disappear and return.
use super::*;

impl<'a, A: App> WindowSessions<'a, A> {
    /// Keep the place of a covered base, and with it the watch of its token.
    pub(super) fn vacate(&mut self, window: &mut Window, at: usize) {
        let owner = (window.uid, window.pid);
        let above = self.windows[at..]
            .iter()
            .find(|w| (w.uid, w.pid) == owner && w.dialog.is_none());
        if window.dialog.is_none()
            && self.vacant.len() < MAX_WINDOWS
            && let Some(above) = above.map(|w| w.client)
            && let Some(token) = window.background.take()
        {
            self.vacant.push(Vacant {
                token,
                session: window.session,
                owner,
                above,
            });
        }
    }

    /// Release the places that no longer have a window above them.
    pub(super) fn sweep_vacant(&mut self) {
        let windows = &self.windows;
        let (kept, gone) = std::mem::take(&mut self.vacant)
            .into_iter()
            .partition(|place| windows.iter().any(|w| w.client == place.above));
        self.vacant = kept;
        for place in gone {
            if let Err(error) = self.app.forget(place.token, false) {
                eprintln!("window-session: release inactive token failed: {error}");
            }
        }
    }

    /// The window over `base` that has the focus: the last dialog shown, or
    /// the base itself.
    pub(super) fn holder(&self, base: scene::LayerId) -> Option<usize> {
        let dialog = |w: &Window| {
            w.shown
                && w.background.is_none()
                && !w.is_overlay()
                && w.dialog.is_some_and(|dialog| dialog.base == base)
        };
        (self.windows.iter())
            .rposition(dialog)
            .or_else(|| self.windows.iter().position(|w| w.app.surface == base))
    }

    /// The window under a dialog that went away takes the focus.
    pub(super) fn focus_holder(
        &mut self,
        base: scene::LayerId,
        compositor: &mut Compositor<'_, '_>,
    ) -> Result<(), Refusal> {
        if compositor.presented_base == Some(base)
            && compositor.windows.scene().latched == Some(base)
            && let Some(next) = self.holder(base)
            && let parent = &mut self.windows[next]
            && (compositor.windows.scene()).may_submit(parent.app.surface, parent.uid, parent.pid)
        {
            compositor
                .windows
                .focus_app_window(parent.app, || parent.connection.focus(true))
                .map_err(|e| refused(EX_ILLEGAL_STATE, format!("parent focus: {e}")))?;
        }
        Ok(())
    }

    /// The dialog a menu was opened from, when it was not the base window.
    pub(super) fn menu_owner(&self, window: &Window) -> Option<&Window> {
        let attrs = window.dialog_params.as_ref()?;
        if !window.is_popup() {
            return None;
        }
        self.windows
            .iter()
            .find(|w| w.dialog.is_some() && attrs.token == Binder::Handle(w.client))
    }

    /// Whether `base` is a covered Activity currently kept visible underneath
    /// a dialog-themed Activity.
    fn has_floating_child(&self, base: &Window) -> bool {
        base.dialog.is_none()
            && base.background.is_some()
            && self.windows.iter().any(|child| {
                child.is_floating_activity()
                    && child.dialog.is_some_and(|d| d.base == base.app.surface)
            })
    }

    pub(super) fn active_parent_frame(&self, base: &Window) -> Option<Rect> {
        base.dialog_parent_frame().or_else(|| {
            let layout = base.layout?;
            (base.shown && self.has_floating_child(base) && layout.frame == whole(layout.extent))
                .then_some(layout.frame)
        })
    }

    /// A sub-window drawn before the window it is attached to.
    pub(super) fn awaits_parent(&self, window: &Window) -> bool {
        window.is_subwindow_overlay()
            && !window.shown
            && window.dialog.is_some_and(|dialog| {
                (self.windows.iter()).any(|w| w.app.surface == dialog.base && !w.shown)
            })
    }

    /// `base` is on screen and it, or a dialog over it, takes the input.
    pub(super) fn ready(&self, base: scene::LayerId, compositor: &Compositor<'_, '_>) -> bool {
        let scene = compositor.windows.scene();
        compositor.presented_base == Some(base)
            && scene.latched == Some(base)
            && self.holder(base).is_some_and(|at| {
                let layer = self.windows[at].app.surface;
                (scene.windows.iter())
                    .any(|item| item.layer == layer && compositor.windows.permits_input(item))
            })
            && (self.windows.iter())
                .any(|w| w.app.surface == base && self.active_parent_frame(w).is_some())
    }

    fn on_screen(&self, base: scene::LayerId, compositor: &Compositor<'_, '_>) -> bool {
        let scene = compositor.windows.scene();
        compositor.presented_base == Some(base)
            && scene.latched == Some(base)
            && scene
                .windows
                .iter()
                .any(|item| item.layer == base && compositor.windows.permits_input(item))
            && self
                .windows
                .iter()
                .any(|w| w.app.surface == base && w.dialog_parent_frame().is_some())
    }

    fn floats_on_screen(&self, window: &Window, compositor: &Compositor<'_, '_>) -> bool {
        window.is_floating_activity()
            && window.shown
            && window.background.is_none()
            && window.dialog.is_some_and(|dialog| {
                compositor.presented_base == Some(dialog.base)
                    && compositor.windows.scene().latched == Some(dialog.base)
            })
    }

    /// Show the dialog that was drawn first, once its base is presented.
    pub(in super::super) fn reveal_waiting(&mut self, compositor: &mut Compositor<'_, '_>) -> bool {
        let Some(index) = self.windows.iter().position(|w| {
            w.waiting
                && if w.is_subwindow_overlay() {
                    !self.awaits_parent(w)
                } else {
                    w.dialog
                        .is_some_and(|dialog| self.ready(dialog.base, compositor))
                }
        }) else {
            return false;
        };
        self.windows[index].waiting = false;
        if let Err(error) = self.reveal(index, compositor) {
            eprintln!("window-session: early dialog not shown: {}", error.reason);
        }
        true
    }

    /// The Activity token and process of a base that just got on screen, or
    /// that its app hid, and can be covered from now on. Each one is returned once.
    pub(in super::super) fn announce(
        &mut self,
        compositor: &Compositor<'_, '_>,
    ) -> Option<(u32, u32)> {
        let index = self.windows.iter().position(|w| {
            !w.announced
                && (w.yields()
                    || self.on_screen(w.app.surface, compositor)
                    || self.floats_on_screen(w, compositor))
        })?;
        let window = &mut self.windows[index];
        window.announced = true;
        let (uid, pid) = (window.uid, window.pid);
        match self.process(uid, pid)?.activity_token {
            Binder::Handle(token) => Some((token, pid)),
            _ => None,
        }
    }

    pub(in super::super) fn covered_dialog(&self, layer: scene::LayerId) -> bool {
        (self.windows.iter()).any(|w| {
            w.app.surface == layer && (w.leaves || w.dialog.is_some() && w.background.is_some())
        })
    }

    pub(in super::super) fn unannounced(&self) -> bool {
        self.windows.iter().any(|w| {
            let activity = w.dialog.is_none() || w.is_floating_activity();
            !w.announced && (w.yields() || w.shown && activity && w.background.is_none())
        })
    }

    pub(in super::super) fn waits(&self) -> bool {
        self.windows.iter().any(|w| w.waiting)
    }

    pub(super) fn reveal(
        &mut self,
        index: usize,
        compositor: &mut Compositor<'_, '_>,
    ) -> Result<Option<u32>, Refusal> {
        let window = &self.windows[index];
        let layout = window
            .layout
            .ok_or_else(|| refused(EX_ILLEGAL_STATE, "drawn before its surface"))?;
        if window.shown {
            return Ok(None);
        }
        if window.is_overlay() {
            // Its parent keeps the focus and the keyboard.
            window.show(layout.extent, compositor)?;
            self.windows[index].shown = true;
            return Ok(None);
        }
        let holder = if let Some(dialog) = window.dialog {
            let owner = (window.session, window.uid, window.pid);
            let allow_no_limits = window
                .dialog_params
                .as_ref()
                .is_some_and(|a| a.flags & 0x200 != 0);
            let inside = self.windows.iter().any(|w| {
                w.app.surface == dialog.base
                    && (w.session, w.uid, w.pid) == owner
                    && self.active_parent_frame(w).is_some_and(|parent| {
                        allow_no_limits
                            || (layout.frame.left >= parent.left
                                && layout.frame.top >= parent.top
                                && layout.frame.right <= parent.right
                                && layout.frame.bottom <= parent.bottom)
                    })
            });
            if !inside || !self.ready(dialog.base, compositor) {
                return Err(refused(EX_ILLEGAL_STATE, "inactive parent"));
            }
            self.holder(dialog.base)
        } else {
            None
        };
        let (window, parent) = match holder {
            Some(at) if at < index => {
                let (below, above) = self.windows.split_at_mut(index);
                (&mut above[0], Some(&mut below[at]))
            }
            Some(at) if at > index => {
                let (below, above) = self.windows.split_at_mut(at);
                (&mut below[index], Some(&mut above[0]))
            }
            Some(_) => return Err(refused(EX_ILLEGAL_STATE, "inactive parent")),
            None => (&mut self.windows[index], None),
        };
        window.show(layout.extent, compositor)?;
        if let Err(error) = compositor.windows.focus_app_window(window.app, || {
            if let Some(parent) = parent {
                parent.connection.focus(false)?;
                let gained = if window.returning {
                    window.connection.focus(true)
                } else {
                    window.connection.initial_focus()
                };
                if let Err(error) = gained {
                    parent.connection.focus(true)?;
                    return Err(error);
                }
                Ok(())
            } else if window.returning {
                window.connection.focus(true)
            } else {
                window.connection.initial_focus()
            }
        }) {
            let failed = self.windows.remove(index);
            self.close(failed, compositor.windows, false);
            return Err(refused(EX_ILLEGAL_STATE, format!("focus: {error}")));
        }
        window.shown = true;
        window.returning = false;
        let (floating, pid) = (window.is_floating_activity(), window.pid);
        let base = window.dialog.is_none();
        // One that only its window makes float was pushed over a hidden base.
        let see_through =
            floating && (self.processes.iter()).any(|p| p.pid == pid && p.see_through);
        Ok((base || see_through).then_some(pid))
    }

    pub(super) fn close(&self, window: Window, windows: &mut WindowAuthority<'_>, died: bool) {
        // The base owns the watch of its covered Activity, not its dialogs.
        if let Some(handle) = window.background
            && window.dialog.is_none()
            && let Err(error) = self.app.forget(handle, false)
        {
            eprintln!("window-session: release inactive token failed: {error}");
        }
        windows.close_app_window(window.app);
        windows.disconnect(window.composer);
        // Dropping the connection closes the server end of the channel.
        drop(window.connection);
        if let Err(error) = self.app.forget(window.client, died) {
            eprintln!("window-session: release client failed: {error}");
        }
    }

    /// The session node was released: its windows go, as r1 `Session.binderDied`.
    pub(in super::super) fn released(&mut self, session: u64, windows: &mut WindowAuthority<'_>) {
        let (gone, kept) = std::mem::take(&mut self.windows)
            .into_iter()
            .partition(|window| window.session == session);
        self.windows = kept;
        for window in gone {
            self.close(window, windows, false);
        }
        self.sweep_vacant();
    }

    pub(in super::super) fn revoke_all(&mut self, windows: &mut WindowAuthority<'_>) {
        while let Some(window) = self.windows.pop() {
            self.close(window, windows, false);
        }
        self.sweep_vacant();
        while let Some(p) = self.processes.last() {
            self.revoke_process(p.uid, p.pid, 0);
        }
    }

    /// A client or the remote activity token died. Close the window even
    /// if the other binder and the session callback are still alive.
    pub(in super::super) fn died(&mut self, cookie: u64, windows: &mut WindowAuthority<'_>) {
        let Ok(handle) = u32::try_from(cookie) else {
            return;
        };
        let owner = self
            .processes
            .iter()
            .find(|p| p.activity_token == Binder::Handle(handle))
            .map(|p| (p.uid, p.pid))
            .or_else(|| {
                self.windows
                    .iter()
                    .find(|w| w.client == handle || w.background == Some(handle))
                    .map(|w| (w.uid, w.pid))
            });
        let Some((uid, pid)) = owner else {
            return;
        };
        self.revoke_process(uid, pid, cookie);
        while let Some(index) = self
            .windows
            .iter()
            .rposition(|w| (w.uid, w.pid) == (uid, pid))
        {
            let mut window = self.windows.remove(index);
            if window.background == Some(handle) {
                window.background = None;
                if window.dialog.is_none()
                    && let Err(error) = self.app.forget(handle, true)
                {
                    eprintln!("window-session: inactive token death: {error}");
                }
            }
            let died = window.client == handle;
            self.close(window, windows, died);
        }
        self.sweep_vacant();
    }
}
