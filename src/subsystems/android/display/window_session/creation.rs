//! Acquire the surface, channel and watch before admitting a window.
use super::*;

impl<'a, A: App> WindowSessions<'a, A> {
    pub(super) fn add(
        &mut self,
        session: u64,
        (uid, pid): (u32, u32),
        request: &mut Reader<'_>,
        compositor: &mut Compositor<'_, '_>,
    ) -> Result<Parcel, Refusal> {
        let client = client(request)?;
        let mut params = layout_params(request)?
            .ok_or_else(|| refused(EX_ILLEGAL_ARGUMENT, "no layout parameters"))?;
        let [_visibility, display, user, bars, scales] = [(); 5].map(|()| request.i32());
        finish(request)?;
        let (display, user, scales) = (
            display.map_err(malformed)?,
            user.map_err(malformed)?,
            scales.map_err(malformed)?,
        );
        let process = self
            .process(uid, pid)
            .ok_or_else(|| refused(EX_ILLEGAL_STATE, "process not started by the composition"))?;
        if display != 0 || user as u32 != uid / PER_USER_RANGE || scales != 1 {
            return Err(refused(EX_ILLEGAL_ARGUMENT, "display, user or out array"));
        }
        let overlay = dialog::is_overlay(&params);
        let attached = dialog::is_panel(&params);
        let place = (self.vacant.iter()).position(|place| {
            !attached
                && params.kind == TYPE_BASE_APPLICATION
                && params.token == Binder::Handle(place.token)
                && (place.session, place.owner) == (session, (uid, pid))
        });
        // r1 refuses a sub-window as the parent of another.
        let of_window = params.kind == dialog::TYPE_APPLICATION_ATTACHED_DIALOG;
        let owned = of_window
            && self.windows.iter().any(|w| {
                params.token == Binder::Handle(w.client)
                    && (w.session, w.uid, w.pid) == (session, uid, pid)
                    && w.shown
                    && w.background.is_none()
                    && (w.dialog_params.as_ref())
                        .is_none_or(|attrs| attrs.kind == dialog::TYPE_APPLICATION)
            });
        if (!attached
            && place.is_none()
            && !owned
            && (of_window || params.token != process.activity_token))
            || self.windows.iter().any(|w| w.background == Some(client))
            || self
                .processes
                .iter()
                .any(|p| p.activity_token == Binder::Handle(client))
        {
            return Err(refused(EX_ILLEGAL_ARGUMENT, "bad app token"));
        }
        // An Activity can show a dialog from onCreate or onResume, before its
        // own window is added, laid out or on screen. A menu item can show
        // one before its own popup is dismissed.
        let early = (!attached
            && params.kind != TYPE_BASE_APPLICATION
            && params
                .package_name
                .as_deref()
                .is_some_and(|name| !name.is_empty())
            && dialog::supported(&params))
        .then(|| {
            let base = self.windows.iter().find(|w| {
                (w.session, w.uid, w.pid) == (session, uid, pid)
                    && w.background.is_none()
                    && w.dialog.is_none()
            });
            if base.is_some_and(|w| {
                params.package_name.as_deref() != Some(&w.package)
                    || self.ready(w.app.surface, compositor)
            }) {
                return None;
            }
            let full = match base.filter(|w| w.shown) {
                Some(base) => base.dialog_parent_frame()?,
                None => whole(process.extent(compositor.display)?),
            };
            let geometry = dialog::geometry(
                &params,
                compositor.display,
                process.factor,
                Some(full),
                None,
            )?;
            Some((geometry, base.map(|w| w.app.surface)))
        })
        .flatten();
        let dialog = self
            .windows
            .iter()
            .find(|w| {
                !overlay
                    && (w.session, w.uid, w.pid) == (session, uid, pid)
                    && w.shown
                    && w.background.is_none()
                    && w.dialog.is_none()
                    && params.package_name.as_deref() == Some(&w.package)
                    && !w.package.is_empty()
                    && self.ready(w.app.surface, compositor)
            })
            .and_then(|base| {
                let parent = base.dialog_parent_frame()?;
                if !dialog::supported(&params) {
                    return None;
                }
                if attached && params.token != Binder::Handle(base.client) {
                    // A menu of a dialog, placed from the frame of its owner.
                    let owner = self.windows.iter().find(|w| {
                        params.token == Binder::Handle(w.client)
                            && w.shown
                            && !w.is_overlay()
                            && w.dialog.is_some_and(|d| d.base == base.app.surface)
                    })?;
                    let frame = owner.layout?.frame;
                    let geometry = dialog::menu_geometry(
                        &params,
                        compositor.display,
                        process.factor,
                        frame,
                        None,
                    )?;
                    return Some((geometry.projection(base.app.surface), frame));
                }
                let geometry = dialog::geometry(
                    &params,
                    compositor.display,
                    process.factor,
                    Some(parent),
                    None,
                )?;
                Some((geometry.projection(base.app.surface), parent))
            })
            .or_else(|| {
                let parent = self.windows.iter().find(|w| {
                    // r1 `addWindow` asks for a parent, not for one that has
                    // already drawn: the Activity may be new after a resize.
                    overlay
                        && params.token == Binder::Handle(w.client)
                        && (w.session, w.uid, w.pid) == (session, uid, pid)
                        && w.background.is_none()
                        && !w.is_overlay()
                        && params.package_name.as_deref() == Some(&w.package)
                        && !w.package.is_empty()
                })?;
                let frame = match parent.layout {
                    Some(layout) => layout.frame,
                    None => whole(process.extent(compositor.display)?),
                };
                if !dialog::supported(&params) {
                    return None;
                }
                let geometry = dialog::overlay_geometry(
                    &params,
                    compositor.display,
                    process.factor,
                    frame,
                    None,
                )?;
                Some((geometry.projection(parent.app.surface), frame))
            });
        if params.kind != TYPE_BASE_APPLICATION && dialog.is_none() && early.is_none() {
            // Only numeric policy inputs. Never echo a window title, app
            // package, Binder handle or another session's window state.
            return Err(refused(
                EX_UNSUPPORTED_OPERATION,
                format!(
                    "window type={} size={}x{} at {},{} parents={:?} gravity={:#x} flags={:#x} format={} dim={} surface_insets={:?} preliminary={:?}",
                    params.kind,
                    params.width,
                    params.height,
                    params.x,
                    params.y,
                    self.windows
                        .iter()
                        .filter(|w| (w.session, w.uid, w.pid) == (session, uid, pid))
                        .map(|w| (
                            params.token == Binder::Handle(w.client),
                            w.shown,
                            w.layout.is_some_and(|l| l.frame.right > 0),
                            w.background.is_some(),
                            w.is_overlay(),
                        ))
                        .collect::<Vec<_>>(),
                    params.gravity,
                    params.flags,
                    params.format,
                    params.dim_amount,
                    params.surface_insets,
                    dialog::geometry(&params, compositor.display, process.factor, None, None),
                ),
            ));
        }
        let floating_base = (params.kind == TYPE_BASE_APPLICATION
            && place.is_none()
            && (process.see_through || dialog::is_dialog_activity(&params))
            && dialog::supported_activity(&params))
        .then(|| {
            let base = self.windows.iter().rev().find(|w| {
                (w.session, w.uid, w.pid) == (session, uid, pid)
                    && w.dialog.is_none()
                    && w.background.is_some()
                    && w.shown
                    && !w.connection.broken()
                    && params.package_name.as_deref() == Some(&w.package)
                    && !w.package.is_empty()
            })?;
            let parent = base.layout.map(|layout| whole(layout.extent))?;
            let geometry = dialog::activity_geometry(
                &params,
                compositor.display,
                process.factor,
                Some(parent),
                None,
            )?;
            Some((base.app, geometry.projection(base.app.surface)))
        })
        .flatten();
        if process.see_through && floating_base.is_none() && params.kind == TYPE_BASE_APPLICATION {
            // The one below is on screen, and two bases never are.
            return Err(refused(
                EX_UNSUPPORTED_OPERATION,
                format!(
                    "see-through window flags={:#x} alpha={} features={:#x} size={}x{}",
                    params.flags, params.alpha, params.input_features, params.width, params.height
                ),
            ));
        }
        let attached_frame = if attached {
            dialog.map(|(_, parent)| parent)
        } else {
            None
        };
        let floating_parent_app = floating_base.map(|(app, _)| app);
        let dialog = dialog
            .map(|(dialog, _)| dialog)
            .or_else(|| floating_base.map(|(_, dialog)| dialog));
        let modal = dialog.is_some() || early.is_some();
        if self.windows.iter().any(|window| {
            window.client == client
                || (window.pid == pid
                    && !overlay
                    && !modal
                    && place.is_none()
                    && window.background.is_none()
                    && window.dialog.is_none())
        }) {
            return Err(refused(EX_ILLEGAL_STATE, "duplicate add"));
        }
        if self.windows.len() == MAX_WINDOWS {
            return Err(refused(EX_ILLEGAL_STATE, "too many windows"));
        }
        let title = params.title.as_deref().unwrap_or_default();
        let factor = process.factor;
        let inverse = 1. / factor;
        let screen = compositor.display;
        if !process.layout.matches(screen) {
            return Err(refused(EX_ILLEGAL_STATE, "display changed before add"));
        }
        let window_kind = if floating_parent_app.is_some() {
            dialog::TYPE_APPLICATION
        } else {
            params.kind
        };
        let app = compositor
            .windows
            .open_app_window(title, window_kind, uid, pid, factor, screen)
            .map_err(|error| refused(EX_ILLEGAL_STATE, format!("window: {error:?}")))?;
        let opened = (|| {
            let [server, client_end] =
                PacketStream::pair().map_err(|_| refused(EX_ILLEGAL_STATE, "input channel"))?;
            let socket = client_end
                .export_channel()
                .map_err(|_| refused(EX_ILLEGAL_STATE, "input channel"))?;
            let token = compositor.node()?;
            let composer = compositor.node()?;
            if !compositor.windows.connect(composer, pid, uid) {
                return Err(refused(EX_ILLEGAL_STATE, "composer client"));
            }
            if let Err(error) = self.app.watch(client) {
                eprintln!("window-session: window watch failed: {error}");
                compositor.windows.disconnect(composer);
                return Err(refused(EX_ILLEGAL_STATE, "window not watched"));
            }
            Ok((Connection::new(server), socket, token, composer))
        })();
        let (connection, socket, token, composer) = match opened {
            Ok(opened) => opened,
            Err(refusal) => {
                compositor.windows.close_app_window(app);
                return Err(refusal);
            }
        };
        // Until the base exists, the dialog names its own surface as base.
        let dialog = dialog.or_else(|| {
            let (geometry, base) = early?;
            Some(geometry.projection(base.unwrap_or(app.surface)))
        });
        if let Some(parent_app) = floating_parent_app {
            let restored = compositor
                .windows
                .show_base(parent_app, screen)
                .and_then(|()| {
                    let windows = &compositor.windows;
                    if (windows.scene().windows.iter())
                        .any(|w| w.layer == parent_app.surface && windows.permits_input(w))
                    {
                        // It never left the screen.
                        return Ok(());
                    }
                    // Keep scene focus on the paused base until the floating
                    // Activity draws its first frame, without notifying the app.
                    compositor.windows.focus_app_window(parent_app, || Ok(()))
                });
            restored.map_err(|error| {
                compositor.windows.close_app_window(app);
                compositor.windows.disconnect(composer);
                let _ = self.app.forget(client, false);
                refused(EX_ILLEGAL_STATE, format!("restore base: {error}"))
            })?;
        }
        // Dialog geometry retains the original params. Other windows can
        // take both strings now that opening and restoration have succeeded.
        let (title, package) = if dialog.is_some() {
            (
                params.title.clone().unwrap_or_default(),
                params.package_name.clone().unwrap_or_default(),
            )
        } else {
            (
                params.title.take().unwrap_or_default(),
                params.package_name.take().unwrap_or_default(),
            )
        };
        let window = Window {
            session,
            client,
            uid,
            pid,
            package,
            flags: params.flags,
            format: if params.flags & FLAG_HARDWARE_ACCELERATED != 0 {
                TRANSLUCENT
            } else {
                params.format
            },
            factor,
            title,
            app,
            dialog,
            dialog_params: dialog.map(|_| Box::new(params)),
            connection,
            token,
            composer,
            layout: None,
            shown: false,
            background: None,
            waiting: false,
            announced: false,
            returning: false,
            concealed: false,
            floating: false,
            leaves: false,
            bars: bars.map_err(malformed)?,
            back: None,
        };
        let channel = InputChannel {
            name: format!("{} (client)", window.name()),
            token,
        };
        let insets = InsetsState::for_display(screen.width as i32, screen.height as i32, inverse);
        let (bytes, offsets) = add_to_display_reply(
            // Stopping the Activity hides this window, not a message of its own.
            ADD_FLAG_APP_VISIBLE
                | if self.in_touch_mode {
                    ADD_FLAG_IN_TOUCH_MODE
                } else {
                    0
                },
            &channel,
            &insets,
            attached_frame,
            1.0,
        );
        if let Some(at) = place {
            let place = self.vacant.remove(at);
            let at = (self.windows.iter())
                .position(|w| w.client == place.above)
                .unwrap_or(self.windows.len());
            let background = Some(place.token);
            self.windows.insert(
                at,
                Window {
                    background,
                    ..window
                },
            );
        } else if window.dialog.is_some() {
            self.windows.push(window);
        } else {
            // Adopt a dialog that arrived first, and stay below it.
            let orphan = self.windows.iter().position(|w| {
                (w.session, w.uid, w.pid) == (session, uid, pid)
                    && w.background.is_none()
                    && w.dialog.is_some_and(|d| d.base == w.app.surface)
                    && w.package == window.package
            });
            let at = orphan.unwrap_or(self.windows.len());
            if let Some(dialog) = orphan.and_then(|i| self.windows[i].dialog.as_mut()) {
                dialog.base = window.app.surface;
            }
            self.windows.insert(at, window);
            if let Some(process) = self
                .processes
                .iter_mut()
                .find(|p| (p.uid, p.pid) == (uid, pid))
            {
                process.opened = true;
            }
        }
        let mut parcel = Parcel::new(bytes, offsets);
        parcel.file = Some(Arc::new(socket));
        parcel.input_channel = true;
        Ok(parcel)
    }
}
