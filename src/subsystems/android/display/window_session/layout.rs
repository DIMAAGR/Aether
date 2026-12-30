//! Reconcile the requested surface and produce the synchronous reply when required.
use super::*;
use crate::core::constants::android::window::MAX_BUFFER_EDGE;

impl<'a, A: App> WindowSessions<'a, A> {
    pub(super) fn relayout(
        &mut self,
        session: u64,
        request: &mut Reader<'_>,
        compositor: &mut Compositor<'_, '_>,
        asynchronous: bool,
    ) -> Result<Parcel, Refusal> {
        let client = client(request)?;
        let mut params = layout_params(request)?;
        let requested = [
            request.i32().map_err(malformed)?,
            request.i32().map_err(malformed)?,
        ];
        let visibility = request.i32().map_err(malformed)?;
        let _flags = request.i32().map_err(malformed)?;
        let seq = request.i32().map_err(malformed)?;
        let _last_sync = request.i32().map_err(malformed)?;
        finish(request)?;
        let screen = compositor.display;
        let index = self
            .windows
            .iter()
            .position(|w| w.session == session && w.client == client)
            .ok_or_else(|| refused(EX_ILLEGAL_ARGUMENT, "unknown window"))?;
        let window = &self.windows[index];
        let process = self
            .processes
            .iter()
            .find(|p| (p.uid, p.pid) == (window.uid, window.pid))
            .ok_or_else(|| refused(EX_ILLEGAL_STATE, "process gone"))?;
        // Resolve the token once while both the parent frame and the choice
        // of menu geometry still refer to the same immutable window stack.
        let menu = self.menu_owner(window);
        let parent_frame = window
            .dialog
            .map(|dialog| {
                if window.is_subwindow_overlay() {
                    return self
                        .windows
                        .iter()
                        .find(|parent| parent.app.surface == dialog.base)
                        .and_then(|parent| match parent.layout {
                            Some(layout) => Some(layout.frame),
                            None => process.extent(screen).map(whole),
                        })
                        .ok_or_else(|| refused(EX_ILLEGAL_STATE, "overlay without parent"));
                }
                if let Some(owner) = menu {
                    return (owner.layout.map(|layout| layout.frame))
                        .ok_or_else(|| refused(EX_ILLEGAL_STATE, "menu without its dialog"));
                }
                let base = self.windows.iter().find(|base| {
                    base.app.surface == dialog.base
                        && (base.session, base.uid, base.pid)
                            == (window.session, window.uid, window.pid)
                });
                let frame = match base {
                    // A base starts with the area of its Activity.
                    Some(_) if window.background.is_some() => process.extent(screen).map(whole),
                    Some(base) if window.is_floating_activity() && base.shown => {
                        base.layout.map(|layout| whole(layout.extent))
                    }
                    Some(base)
                        if !window.shown
                            && (base.dialog.is_some()
                                || (!base.shown && base.background.is_none())) =>
                    {
                        process.extent(screen).map(whole)
                    }
                    base => base.and_then(Window::dialog_parent_frame),
                };
                frame.ok_or_else(|| refused(EX_ILLEGAL_STATE, "inactive parent layout"))
            })
            .transpose()?;
        let nested = menu.is_some();
        let window = &mut self.windows[index];
        let overlay = window.is_overlay();
        let subwindow_overlay = window.is_subwindow_overlay();
        let inert_app = window.is_inert_app();
        let stopped = window.background.is_some();
        let covered_dialog = stopped && window.dialog.is_some();
        if stopped && !matches!(visibility, VISIBLE | 4 | 8) {
            return Err(refused(EX_ILLEGAL_STATE, "inactive Activity layout"));
        }
        let attached = subwindow_overlay || window.is_popup();
        // r1 PopupWindow.dismiss gives up focus and touch while the window
        // fades. It stays the modal, inert, until the app removes it.
        let leaving = !overlay
            && !inert_app
            && window.dialog_params.is_some()
            && params.as_ref().is_some_and(dialog::is_leaving);
        if leaving && let Some(attrs) = &mut params {
            attrs.flags &= !dialog::INERT;
        }
        if let Some(attrs) = &params {
            // The token of a dialog of another window is compared below.
            let of_window = (window.dialog_params.as_ref())
                .is_some_and(|initial| initial.kind == dialog::TYPE_APPLICATION_ATTACHED_DIALOG);
            if !attached
                && !of_window
                && attrs.token
                    != window
                        .background
                        .map_or(process.activity_token, Binder::Handle)
            {
                return Err(refused(EX_ILLEGAL_ARGUMENT, "changed activity token"));
            }
            if let Some(initial) = &window.dialog_params {
                let policy_ok = if initial.kind == TYPE_BASE_APPLICATION {
                    dialog::supported_activity(attrs)
                } else {
                    dialog::supported(attrs)
                };
                if !policy_ok
                    || attrs.kind != initial.kind
                    || attrs.token != initial.token
                    || attrs.package_name != initial.package_name
                    || dialog::is_overlay(attrs) != subwindow_overlay
                    || dialog::is_inert_app(attrs) != inert_app
                    || attrs.format != initial.format
                {
                    return Err(refused(
                        EX_UNSUPPORTED_OPERATION,
                        format!(
                            "dialog policy change: ok={policy_ok} kind={}->{} fmt={}->{} overlay={}->{} flags={:#x}->{:#x} alpha={} blur={} feat={}",
                            initial.kind,
                            attrs.kind,
                            initial.format,
                            attrs.format,
                            overlay,
                            dialog::is_overlay(attrs),
                            initial.flags,
                            attrs.flags,
                            attrs.alpha,
                            attrs.blur_behind_radius,
                            attrs.input_features,
                        ),
                    ));
                }
            } else if attrs.kind != TYPE_BASE_APPLICATION {
                return Err(refused(EX_UNSUPPORTED_OPERATION, "window type change"));
            }
        }
        let layout = &process.layout;
        if !layout.matches(screen) {
            return Err(refused(EX_ILLEGAL_STATE, "display changed before relayout"));
        }
        if asynchronous && window.layout.is_none() {
            return Err(refused(EX_ILLEGAL_STATE, "async before first layout"));
        }
        let stale = window.layout.is_some_and(|previous| previous.seq > seq);
        // r1 relayoutWindow: a window that is not VISIBLE loses its surface and
        // its focus, and gets no other surface until it is VISIBLE again.
        let conceal = !stale && !stopped && visibility != VISIBLE;
        if conceal && !matches!(visibility, 4 | 8) {
            return Err(refused(EX_ILLEGAL_ARGUMENT, "window visibility"));
        }
        if conceal && window.shown && window.dialog.is_none() {
            // The presented base is also what the host window shows.
            return Err(refused(
                EX_UNSUPPORTED_OPERATION,
                format!(
                    "hidden base window: visibility={visibility} title={} layout={}",
                    window.title,
                    window.layout.is_some(),
                ),
            ));
        }
        let inverse = 1. / window.factor;
        let full = scene::app_extent(screen, inverse)
            .ok_or_else(|| refused(EX_ILLEGAL_STATE, "compat factor"))?;
        let bounds = process
            .extent(screen)
            .ok_or_else(|| refused(EX_ILLEGAL_STATE, "compat factor"))?;
        // r1 WindowManagerService.relayoutWindow: a paused client can
        // finish drawing on its old surface until it handles invisibility.
        // Do not change the hidden placement or create another producer.
        let export = if conceal {
            false
        } else if stopped {
            if visibility != VISIBLE {
                compositor.windows.retire_producer(window.app.surface);
                false
            } else if covered_dialog {
                compositor
                    .windows
                    .scene()
                    .may_submit(window.app.surface, window.uid, window.pid)
            } else if window.layout.is_none() {
                // Added while covered. It is measured and has no surface.
                false
            } else {
                // A size asked just before the pause can arrive here. It is
                // checked, and applied by the first layout after the return.
                window.frame_extent(params.as_ref(), requested, bounds, full)?;
                // `relayoutWindowInner` refuses another type, checked above, and
                // copies the rest. No flag has effect on the hidden base.
                if params.as_ref().is_some_and(|a| {
                    a.package_name.as_deref().unwrap_or_default() != window.package
                }) {
                    return Err(refused(EX_ILLEGAL_ARGUMENT, "inactive window changed"));
                }
                compositor
                    .windows
                    .scene()
                    .may_submit(window.app.surface, window.uid, window.pid)
            }
        } else {
            true
        };
        let result = if conceal && window.layout.is_some() {
            RELAYOUT_RES_SURFACE_CHANGED
        } else if window.layout.is_some() || !export {
            0
        } else {
            RELAYOUT_RES_FIRST_TIME | RELAYOUT_RES_SURFACE_CHANGED
        };
        if !conceal && !stopped && !stale {
            window.concealed = false;
        }
        let mut renewed = None;
        let frame = match window.layout {
            Some(previous) if stale || stopped || conceal => previous.frame,
            None if conceal => whole(bounds),
            previous => {
                let (extent, frame) = if let Some(dialog) = window.dialog {
                    let attrs = params
                        .as_ref()
                        .or(window.dialog_params.as_deref())
                        .ok_or_else(|| refused(EX_ILLEGAL_STATE, "missing dialog parameters"))?;
                    let geometry = if let (true, Some(parent)) = (subwindow_overlay, parent_frame) {
                        dialog::overlay_geometry(
                            attrs,
                            screen,
                            window.factor,
                            parent,
                            Some(requested),
                        )
                    } else if let (true, Some(parent)) = (nested, parent_frame) {
                        dialog::menu_geometry(attrs, screen, window.factor, parent, Some(requested))
                    } else if attrs.kind == TYPE_BASE_APPLICATION {
                        dialog::activity_geometry(
                            attrs,
                            screen,
                            window.factor,
                            parent_frame,
                            Some(requested),
                        )
                    } else {
                        dialog::geometry(
                            attrs,
                            screen,
                            window.factor,
                            parent_frame,
                            Some(requested),
                        )
                    }
                    .ok_or_else(|| {
                        refused(
                            EX_UNSUPPORTED_OPERATION,
                            format!(
                                "dialog bounds: type={} size={}x{} at {},{} gravity={:#x} flags={:#x} requested={requested:?} parent={parent_frame:?}",
                                attrs.kind,
                                attrs.width,
                                attrs.height,
                                attrs.x,
                                attrs.y,
                                attrs.gravity,
                                attrs.flags,
                            ),
                        )
                    })?;
                    let projected = geometry.projection(dialog.base);
                    let [w, h] = geometry.buffer_size;
                    if !(1..=MAX_BUFFER_EDGE).contains(&w)
                        || !(1..=MAX_BUFFER_EDGE).contains(&h)
                        || i64::from((w + 3) & !3) * i64::from(h) * 4 > scene::MAX_MODAL_BYTES
                    {
                        return Err(refused(
                            EX_UNSUPPORTED_OPERATION,
                            format!("dialog surface of {w}x{h}"),
                        ));
                    }
                    window.dialog = Some(projected);
                    if window.returning && previous.is_none() {
                        window.renew_surface(compositor)?;
                    }
                    if let Some(attrs) = params {
                        window.flags = attrs.flags | if leaving { dialog::INERT } else { 0 };
                        window.dialog_params = Some(Box::new(attrs));
                    }
                    // A shown overlay moves with every layout. A dialog
                    // changes size with its content.
                    let changed = projected != dialog
                        || leaving
                        || previous.is_none_or(|old| old.extent != geometry.buffer_size);
                    if window.shown && (overlay || changed) {
                        window.show(geometry.buffer_size, compositor)?;
                    }
                    (geometry.buffer_size, geometry.client_frame)
                } else if let Some(attrs) = params
                    .as_ref()
                    .filter(|attrs| dialog::is_dialog_activity(attrs) || window.floating)
                {
                    let geometry = dialog::activity_geometry(
                        attrs,
                        screen,
                        window.factor,
                        Some(whole(bounds)),
                        Some(requested),
                    )
                    .ok_or_else(|| {
                        refused(
                            EX_UNSUPPORTED_OPERATION,
                            format!(
                                "unsupported window bounds: size={}x{} at {},{} gravity={:#x} flags={:#x} requested={requested:?} limit={bounds:?} first={}",
                                attrs.width,
                                attrs.height,
                                attrs.x,
                                attrs.y,
                                attrs.gravity,
                                attrs.flags,
                                window.layout.is_none(),
                            ),
                        )
                    })?;
                    let [w, h] = geometry.buffer_size;
                    if !(1..=MAX_BUFFER_EDGE).contains(&w)
                        || !(1..=MAX_BUFFER_EDGE).contains(&h)
                        || i64::from((w + 3) & !3) * i64::from(h) * 4 > scene::MAX_MODAL_BYTES
                    {
                        return Err(refused(
                            EX_UNSUPPORTED_OPERATION,
                            format!("dialog surface of {w}x{h}"),
                        ));
                    }
                    window.floating = true;
                    window.flags = attrs.flags;
                    if window.returning && previous.is_none() {
                        let old = window.app.surface;
                        window.renew_surface(compositor)?;
                        renewed = Some((old, window.app.surface));
                    }
                    if window.shown
                        && previous.is_some_and(|old| old.extent != geometry.buffer_size)
                    {
                        window.show(geometry.buffer_size, compositor)?;
                    }
                    (geometry.buffer_size, geometry.client_frame)
                } else {
                    let extent = window.frame_extent(params.as_ref(), requested, bounds, full)?;
                    if window.returning && previous.is_none() {
                        let old = window.app.surface;
                        window.renew_surface(compositor)?;
                        renewed = Some((old, window.app.surface));
                    }
                    if window.shown && previous.is_some_and(|old| old.extent != extent) {
                        window.show(extent, compositor)?;
                    }
                    let frame = if window.floating {
                        previous.map_or_else(|| whole(extent), |layout| layout.frame)
                    } else {
                        whole(extent)
                    };
                    (extent, frame)
                };
                // A base added while covered has no surface yet. Its first
                // layout is the one after the Activity returns.
                if !stopped || covered_dialog {
                    window.layout = Some(Layout { seq, extent, frame });
                }
                frame
            }
        };
        // A dialog added while its Activity was coming back still
        // names the surface that this layout replaced.
        if let Some((old, new)) = renewed {
            for dialog in self.windows.iter_mut().filter_map(|w| w.dialog.as_mut()) {
                if dialog.base == old {
                    dialog.base = new;
                }
            }
        }
        let mut uncovered = None;
        if conceal {
            let window = &self.windows[index];
            // A dialog-themed Activity leaves its covered parent paused.
            let base = (window.dialog)
                .filter(|_| window.shown && !window.is_overlay() && !window.is_floating_activity())
                .map(|dialog| dialog.base)
                .filter(|&base| self.holder(base) == Some(index));
            let window = &mut self.windows[index];
            if window.shown {
                (compositor.windows)
                    .hide_base(window.app, compositor.display)
                    .map_err(|e| refused(EX_ILLEGAL_STATE, format!("hide window: {e}")))?;
            }
            // The client releases its surface. The next one is another.
            window.returning |= window.layout.is_some();
            if !window.concealed {
                window.concealed = true;
                window.announced = false;
            }
            window.layout = None;
            window.shown = false;
            window.waiting = false;
            if base.is_some() {
                // A client that is gone is found by the watch of its channel.
                let told = window.connection.focus(false);
                if let Err(error) = told {
                    eprintln!("window-session: hidden window not told: {error}");
                }
                uncovered = base;
            }
        }
        let window = &mut self.windows[index];
        if asynchronous {
            if let Some(base) = uncovered {
                self.focus_holder(base, compositor)?;
            }
            return Ok(Parcel::new(Vec::new(), Vec::new()));
        }
        // A synchronous reply still carries frames and insets when hidden.
        // Only an exported control needs the layer identity and owned title.
        let surface = export.then(|| SurfaceControl {
            client: window.composer,
            layer: window.app.surface.binder(),
            layer_id: window.app.surface.sequence(),
            name: window.title.clone(),
            transform_hint: 0,
            width: 0,
            height: 0,
            format: window.format,
        });
        // Keep the window's merged global bounds aligned with the task so
        // apps calling Resources.updateConfiguration(appConfig) do not
        // resize BLASTBufferQueue to the desktop coordinate reservation
        // during relayoutAsync (ViewRootImpl.relayoutWindow).
        let window_global = process_configuration(&layout.global, &layout.activity);
        let (bytes, offsets) = Relayout {
            result,
            frames: ClientWindowFrames {
                frame,
                // r1 WindowLayout: the bounds of the task, by which an app
                // measures its menus. With FLAG_LAYOUT_NO_LIMITS a popup gets
                // MIN_X/Y and MAX_X/Y instead.
                display_frame: if attached && window.flags & dialog::FLAG_LAYOUT_NO_LIMITS != 0 {
                    scaled(
                        Rect {
                            left: -100_000,
                            top: -100_000,
                            right: 100_000,
                            bottom: 100_000,
                        },
                        inverse,
                    )
                } else {
                    whole(bounds)
                },
                attached_frame: if attached { parent_frame } else { None },
                parent_frame: Rect::default(),
                compat_scale: 1.0,
            },
            configurations: [&window_global, &layout.activity, &layout.activity],
            surface: surface.as_ref(),
            insets: InsetsState::for_display(screen.width as i32, screen.height as i32, inverse),
            sync_seq_id: -1,
            window: &layout.window_info(),
        }
        .write();
        if let Some(base) = uncovered {
            self.focus_holder(base, compositor)?;
        }
        Ok(Parcel::new(bytes, offsets))
    }
}
