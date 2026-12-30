//! Order the visible layer, modal panel, callbacks and input on one turn.
use crate::core::constants::android::memory::SHM_ALIGNMENT;
use super::*;

// CPU Canvas RGBA is premultiplied. Over the hosted display's black
// wallpaper the output RGB is exactly the stored RGB. This does not apply
// to translucent windows over another app or to modal surfaces.
pub(super) fn base_format(format: i32, flags: Option<i32>) -> bool {
    const FLAG_SHOW_WALLPAPER: i32 = 0x0010_0000;
    format == 2 || (format == 1 && flags.is_some_and(|v| v & FLAG_SHOW_WALLPAPER != 0))
}

impl SurfaceFlinger<'_> {
    fn release_retired_dialog(&mut self, id: scene::LayerId) -> io::Result<()> {
        if self.windows.scene().owner(id).is_none() {
            if let Some(queue) = self.pending.get_mut(&id) {
                // The removal receipt ended the presenter's use of this
                // popup. Return its last displayed and unoffered buffers.
                queue.withdraw();
                queue.release_hidden(id, |listener, code, parcel| {
                    self.binder.notify_parcel(listener, code, parcel)
                })?;
            }
            self.retire(id, false);
        }
        Ok(())
    }

    pub(in super::super) fn present_visible(&mut self) {
        if let Err(error) = self.present_next() {
            eprintln!("surfaceflinger: closing presentation {error:?}");
            self.preview = None;
        }
        self.settle_app_layers();
    }

    /// Frames of app layers whose window is not on screen are latched without
    /// an image, as r1 latches a hidden layer, so their producer goes on. The
    /// callbacks of shown frames wait for the image to be displayed. A window
    /// that closes counts too: Flutter pauses only after the thread that draws
    /// ends its frame, and that thread may be waiting for a buffer.
    fn settle_app_layers(&mut self) {
        let offscreen: Vec<_> = self
            .app_layers
            .waiting()
            .filter(|&id| {
                let window = self.windows.scene().app_window(id);
                window.is_none()
                    || window != self.offered
                    || self.preview.is_none()
                    || (window.and_then(|w| self.pending.get(&w))).is_some_and(Queue::rests)
            })
            .collect();
        let mut messages = Vec::new();
        if !offscreen.is_empty()
            && let Ok(latch) = now()
        {
            messages = self.app_layers.latch(&offscreen, latch);
        }
        if !self
            .offered
            .and_then(|id| self.pending.get(&id))
            .is_some_and(Queue::awaiting_receipt)
        {
            messages.extend(self.app_layers.finish());
        }
        answer(messages, |listener, code, parcel| {
            self.binder.notify_parcel(listener, code, parcel)
        });
    }

    fn present_next(&mut self) -> io::Result<()> {
        let Some((app, endpoint, events)) = self.preview.as_mut() else {
            return Ok(());
        };
        let display = self
            .display
            .configuration()
            .ok_or(io::ErrorKind::NotConnected)?;
        if let Some(id) = self.draining {
            match drain_offer(
                id,
                &mut self.pending,
                &mut self.panel,
                endpoint,
                |listener, code, parcel| self.binder.notify_parcel(listener, code, parcel),
            )? {
                DrainProgress::Waiting => return Ok(()),
                DrainProgress::Confirmed(removed) => {
                    if let Some(dialog) = removed {
                        self.release_retired_dialog(dialog)?;
                    }
                    self.retry_update = true;
                    return Ok(());
                }
                DrainProgress::Complete => {}
            }
            let queue = self.pending.get_mut(&id).ok_or(io::ErrorKind::NotFound)?;
            let producer = (queue.previous.ok_or(io::ErrorKind::InvalidData)?.0 >> 32) as u32;
            if queue.closing {
                let mut close = [0u8; 13];
                close[0] = 9;
                close[1..5].copy_from_slice(&producer.to_be_bytes());
                events
                    .as_mut()
                    .ok_or(io::ErrorKind::NotConnected)?
                    .write_all(&close)?;
                self.finishing = true;
            }
            self.draining = None;
            self.retry_update = true;
            let scene = self.windows.scene();
            if !scene
                .windows
                .iter()
                .any(|w| w.layer == id && scene.may_submit(id, w.sink.uid, producer))
            {
                self.retire(id, false);
            }
            return Ok(());
        }
        let scene = self.windows.scene();
        let visible = self
            .windows
            .presentation_target(app.package(), |id| self.pending.contains_key(&id));
        if let Some(id) = self.offered {
            if visible.is_none_or(|window| window.layer != id) {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            if events.is_none() {
                return Ok(());
            }
        }
        let Some(window) = visible else { return Ok(()) };
        let id = window.layer;
        let producer = window.sink.pid;
        let queue = self.pending.get_mut(&id).ok_or(io::ErrorKind::NotFound)?;
        if self.managed.is_some()
            && let Some(whole) = scene::app_extent(display, window.sink.scale)
            && let Some(channel) = window.sink.endpoint.channel()
        {
            queue.admit_extent(channel.extent, whole);
        }
        if scene::app_extent(display, window.sink.scale) != Some(queue.full) {
            eprintln!(
                "surfaceflinger: extent {:?} does not match scale {}",
                queue.full, window.sink.scale
            );
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let full = queue.full;
        let factor =
            scene::compat_factor(window.inverse_scale).ok_or(io::ErrorKind::InvalidData)?;
        // The next image may go before the receipt: the screen is slow, and
        // nothing is drawn over the window or about to change its size. The
        // pace only turns slow with an image that has none after it.
        let plain = queue.pace.slow()
            && self.wanted.is_none_or(|extent| extent == queue.displayed)
            && self.panel.absent()
            && !app.is(VisualFixture::Input)
            && !scene.has_other_surface(id)
            && scene.dialog(window).is_none()
            && scene.overlays(window).next().is_none();
        // The scene does not change before the image of this turn is chosen.
        let layered = std::cell::LazyCell::new(|| scene.has_children(id));
        let waiting = queue.waiting.take();
        if let Some(input) = events
            && let Some(message) = match waiting {
                Some(event) => Some(event.message),
                None => queue.receipt(endpoint)?,
            }
        {
            // One message a turn, and only a receipt goes on to offer. Come
            // back for the frames that wait: their producer may be blocked on
            // the buffers and have nothing else to wake this service with.
            self.retry_update |= waiting.is_none();
            let answered = covered(message).map_or(message, i64::from);
            if let Some(at) = (queue.forgotten.iter()).position(|s| answered == i64::from(*s)) {
                queue.forgotten.remove(at);
                return Ok(());
            }
            if let Some(serial) = covered(message) {
                // A close accepted from the preceding base covers its successor.
                if !queue.accepts_covered(serial, self.panel.busy(), self.finishing) {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
            }
            if let Some(serial) = unseen(message)
                && !queue.accepts_unseen(serial, self.announced)
            {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            if covered(message).or(unseen(message)).is_some() {
                queue.closing = true;
                queue.finish_sent |= self.finishing;
                discard_producer(
                    producer,
                    &mut self.pending,
                    &mut self.panel,
                    |listener, code, parcel| self.binder.notify_parcel(listener, code, parcel),
                )?;
                self.retry_update = true;
                return Ok(());
            }
            if message < 0 {
                if queue.closing {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
                if message == CLOSE && queue.accepts_close(self.announced) {
                    queue.closing = true;
                    // Let the outstanding drawable finish before WMS can
                    // revoke its window. A later receipt resumes this turn.
                    self.retry_update = true;
                    return Ok(());
                }
                // The size of the window grants no input: keep it whatever is open.
                // Bit 15 of the host width is reserved for 1x on a 2x
                // desktop session. Never forward that flag as a dimension.
                let half = display.desktop_extent().is_some_and(|d| d[2] == 2)
                    && (message as u64 >> 32) == 0x80000008
                    && message & 0x8000 != 0;
                let geometry = if half { message & !0x8000 } else { message };
                if self.managed.is_some()
                    && let Some((extent, _)) = resize(geometry, producer, full)
                {
                    self.half_density = half;
                    self.wanted = Some(extent);
                    self.retry_update = true;
                    return Ok(());
                }
                let dialog = scene.dialog(window);
                if !self.panel.accepts_input(dialog.map(|(w, _)| w.layer))
                    || dialog.is_some_and(|(w, d)| {
                        d.managed_pose.is_some()
                            && !self
                                .panel
                                .accepts_managed_pose(panel::Overlay::pose(w, d, factor))
                    })
                {
                    eprintln!("surfaceflinger: input refused during modal transition");
                    queue.forget_end(message, producer);
                    return Ok(());
                }
                let target = dialog.map_or(window, |(w, _)| w);
                // r1 gives a gesture to the topmost window under its first
                // touch, wherever it goes next. Keys follow the focus.
                let code = (message as u64 >> 32) as u8;
                let pointer = self.managed.is_some() && code <= 3;
                if pointer && code == 0 && queue.gesture.is_none() {
                    let at = [0, 16].map(|shift| ((message >> shift) & 65535) as i32);
                    let point: [i64; 2] = std::array::from_fn(|i| {
                        let screen = [display.width, display.height][i];
                        (i64::from(at[i]) * i64::from(queue.displayed[i]) / i64::from(full[i])
                            * i64::from(screen))
                            >> 16
                    });
                    queue.captured = scene
                        .overlays(target)
                        .find(|(w, d)| {
                            w.sink
                                .endpoint
                                .channel()
                                .is_some_and(|c| c.flags & FLAG_NOT_TOUCHABLE == 0)
                                && d.overlay.is_some_and(|size| {
                                    (0..2).all(|i| {
                                        let start = i64::from(d.frame_origin[i]);
                                        (start..start + i64::from(size[i])).contains(&point[i])
                                    })
                                })
                        })
                        .map(|(w, _)| w.layer);
                }
                let captured = queue.captured.filter(|_| pointer);
                let over =
                    captured.and_then(|id| scene.overlays(target).find(|(w, _)| w.layer == id));
                let receiver = over.map_or(target, |(w, _)| w);
                let focused = self.windows.permits_input(target);
                let expired = waiting.is_some_and(|event| std::time::Instant::now() >= event.until);
                if !focused || self.offered != Some(id) || queue.previous.is_none() || expired {
                    eprintln!("surfaceflinger: input refused focus={focused} expired={expired}");
                    queue.forget_end(message, producer);
                    return Ok(());
                }
                let local = match &mut self.managed {
                    Some(WindowSlot::Ready(manager)) if waiting.is_none() => {
                        Some(manager.target_connection(receiver)?)
                    }
                    Some(_) => return Err(io::ErrorKind::PermissionDenied.into()),
                    None => None,
                };
                let authorization = if local.is_some() {
                    Admission::Ready
                } else {
                    admission(
                        &self.listeners,
                        display,
                        &scene.windows,
                        waiting.map(|event| event.update),
                    )
                };
                match authorization {
                    Admission::Await(update) => {
                        queue.waiting = Some(waiting.unwrap_or_else(|| {
                            eprintln!("surfaceflinger: awaiting input update={update}");
                            WaitingInput {
                                message,
                                update,
                                until: std::time::Instant::now()
                                    + std::time::Duration::from_millis(250),
                            }
                        }));
                        return Ok(());
                    }
                    Admission::Refused => {
                        eprintln!(
                            "surfaceflinger: input refused focus={focused} acknowledged=false"
                        );
                        queue.forget_end(message, producer);
                        return Ok(());
                    }
                    Admission::Ready => {
                        if let Some(event) = waiting {
                            eprintln!("surfaceflinger: resumed input update={}", event.update);
                        }
                    }
                }
                if let Some((extent, packet)) = resize(message, producer, full) {
                    if dialog.is_none()
                        && queue.gesture.is_none()
                        && queue.requested.is_none()
                        && queue.displayed != extent
                    {
                        input.write_all(&packet)?;
                        queue.requested = Some(extent);
                        eprintln!("surfaceflinger: resize producer={producer} extent={extent:?}");
                    }
                    return Ok(());
                }
                let time = if local.is_some() { now()? } else { 0 };
                let event = match (message as u64 >> 32) as u8 {
                    7 if local.is_some()
                        && queue.requested.is_none()
                        && queue.gesture.is_none()
                        && target
                            .sink
                            .endpoint
                            .channel()
                            .is_some_and(|c| c.flags & FLAG_NOT_TOUCHABLE == 0) =>
                    {
                        wheel(message, display, full, queue.displayed, time)
                    }
                    4..=6 => keyboard(message, producer, &mut queue.keys, time),
                    _ if queue.requested.is_none()
                        && (local.is_none()
                            || receiver
                                .sink
                                .endpoint
                                .channel()
                                .is_some_and(|c| c.flags & FLAG_NOT_TOUCHABLE == 0)) =>
                    {
                        let [w, h] = queue.displayed;
                        let x = (message & 65535) * i64::from(w) / i64::from(full[0]);
                        let y = ((message >> 16) & 65535) * i64::from(h) / i64::from(full[1]);
                        gesture(
                            (message & !0xffffffff) | (y << 16) | x,
                            producer,
                            display,
                            if local.is_none() && dialog.is_some() {
                                target.region
                            } else {
                                window.region
                            },
                            &mut queue.gesture,
                            time,
                        )
                    }
                    _ => None,
                };
                let Some(event) = event else {
                    eprintln!("surfaceflinger: invalid gesture");
                    return Ok(());
                };
                if pointer && matches!(code, 1 | 3) {
                    queue.captured = None;
                }
                if captured.is_some() && over.is_none() {
                    // The window that owned this gesture is gone.
                    return Ok(());
                }
                if let Some(channel) = local {
                    // Modal windows own outside taps as well. Preserve raw display
                    // coordinates and translate by the frame, not the shadow.
                    let offset = over.or(dialog).map_or([0; 2], |(_, d)| d.frame_origin);
                    let mut publish = |event: &Event| {
                        channel.publish_local(event.local(target.inverse_scale, offset)?)
                    };
                    let control = event.control();
                    let (before, after) = match event.action {
                        4 => (control, None),
                        _ => (None, control),
                    };
                    for event in before.iter().chain([&event]).chain(&after) {
                        publish(event)?;
                    }
                } else {
                    input.write_all(&event.packet(producer))?;
                }
                timing("gesture", id, ("action", i64::from(event.action)), None);
                return Ok(());
            }
            if message >= panel::TAG {
                let removed =
                    self.panel
                        .confirm(message, &mut self.pending, |listener, code, parcel| {
                            self.binder.notify_parcel(listener, code, parcel)
                        })?;
                if let Some(dialog) = removed {
                    self.release_retired_dialog(dialog)?;
                }
                if let Some(popup) = self.panel.displayed_modal()
                    && self.windows.scene().windows.iter().any(|w| {
                        w.layer == popup
                            && w.sink
                                .endpoint
                                .channel()
                                .is_some_and(|c| c.managed_popup.is_some())
                    })
                    && let Some(queue) = self.pending.get(&popup)
                {
                    self.windows
                        .latch_managed_popup(popup, queue.full, display)
                        .map_err(|_| io::ErrorKind::PermissionDenied)?;
                }
                self.retry_update = true;
                return Ok(());
            }
            let send = |listener, code, parcel| self.binder.notify_parcel(listener, code, parcel);
            match read(message) {
                Some(serial) => {
                    queue.mark_read(serial, plain && !*layered, send)?;
                    if plain {
                        answer(self.app_layers.read(serial), send);
                    }
                }
                None => {
                    // Before the next image is offered: the producers of the
                    // app layers wait for what this one held.
                    let layers = self.app_layers.displayed(queue.serial);
                    queue.confirm_frame(id, send)?;
                    answer(layers, send);
                }
            }
            if read(message).is_none() && !self.announced {
                let done = std::time::Instant::now();
                if let (Some(recv), Some(sent)) = (self.sf_first_received, self.sf_first_sent) {
                    let wait_app_us = recv.saturating_duration_since(self.sf_created).as_micros();
                    let sf_own_us = sent.saturating_duration_since(recv).as_micros();
                    let wait_presenter_us = done.saturating_duration_since(sent).as_micros();
                    let total_us = done.saturating_duration_since(self.sf_created).as_micros();
                    eprintln!(
                        "surfaceflinger: startup_first_frame total_us={total_us} wait_app_us={wait_app_us} sf_own_us={sf_own_us} wait_presenter_us={wait_presenter_us}"
                    );
                }
                let mut visible = [0u8; 13];
                visible[0] = 7;
                visible[1..5].copy_from_slice(&producer.to_be_bytes());
                input.write_all(&visible)?;
                self.announced = true;
            }
        }
        let mut tree = None;
        let next = plain
            && if *layered {
                queue.takes_layers()
                    && self.app_layers.dirty()
                    && queue.shown.as_ref().is_some_and(|image| {
                        let tree = tree.insert(scene.app_tree(id));
                        self.app_layers.next_is_picture(id, tree, image)
                    })
            } else {
                queue.takes_next(|frame| frame.slot.is_some())
            };
        if queue.in_flight.is_some() && !next || self.panel.busy() {
            return Ok(());
        }
        if queue.closing && !queue.frames.is_empty() {
            queue.release_queued(id, |listener, code, parcel| {
                self.binder.notify_parcel(listener, code, parcel)
            })?;
        }
        if queue.ready_to_finish() {
            let mut close = [0u8; 13];
            close[0] = 9;
            close[1..5].copy_from_slice(&producer.to_be_bytes());
            events
                .as_mut()
                .ok_or(io::ErrorKind::NotConnected)?
                .write_all(&close)?;
            queue.finish_sent = true;
            // A dialog may still have frames to offer. The app cannot pause
            // while it waits for one of those buffers.
            self.retry_update = true;
            return Ok(());
        }
        if queue.rests() {
            return Ok(());
        }
        // The size belongs to the window of the Mac. Every Activity starts
        // with the whole extent and takes that size once nothing is open over
        // it and no gesture is under way.
        if let Some(extent) = self.wanted
            && self.managed.is_some()
            && extent != queue.displayed
            && queue.can_resize()
            && scene.dialog(window).is_none()
            && !self.panel.busy()
            && !self.panel.modal()
            && let Some(input) = events
        {
            input.write_all(&resize_packet(producer, extent))?;
            queue.requested = Some(extent);
            eprintln!("surfaceflinger: resize producer={producer} extent={extent:?}");
        }
        if events.is_some() && queue.previous.is_some() && !next {
            let idle = queue.frames.is_empty();
            let stack = scene.dialogs(window);
            let layers: Vec<_> = stack.iter().map(|(w, _)| w.layer).collect();
            let anchor = self.panel.anchor(&layers);
            let modal = stack.iter().find(|(w, _)| Some(w.layer) == anchor);
            let overlay = if let Some(&(top, dialog)) = modal {
                let channel = top
                    .sink
                    .endpoint
                    .channel()
                    .ok_or(io::ErrorKind::InvalidData)?;
                let bounds = if channel.managed_popup.is_some() {
                    if let Some(popup) = self.pending.get(&top.layer) {
                        if !scene.accepts_managed_popup_extent(top.layer, popup.full) {
                            return Err(io::ErrorKind::PermissionDenied.into());
                        }
                        popup.full
                    } else {
                        [0; 2]
                    }
                } else {
                    channel.extent
                };
                Some(panel::Overlay::dialog(window, top, dialog, factor, bounds))
            } else if self.panel.modal() {
                Some(panel::Overlay {
                    geometry: None,
                    bounds: full,
                    modal: Some((id, 0.)),
                    managed_pose: false,
                })
            } else if app.is(VisualFixture::Input) {
                Some(panel::Overlay {
                    geometry: scene.input_panel(window).map(|(id, [x, y, scale, alpha])| {
                        (id, [x / factor, y / factor, scale / factor, alpha])
                    }),
                    bounds: full,
                    modal: None,
                    managed_pose: false,
                })
            } else {
                None
            };
            if let Some(overlay) = overlay
                && self.panel.update(
                    overlay,
                    producer,
                    &mut self.pending,
                    endpoint,
                    |listener, code, parcel| self.binder.notify_parcel(listener, code, parcel),
                    idle,
                )?
            {
                return Ok(());
            }
            if self.managed.is_some() {
                let top = stack.first().map_or(window, |(w, _)| *w);
                let mut wanted: Vec<_> = scene
                    .overlays(top)
                    .take(panel::SLOTS)
                    .map(|(w, dialog)| panel::Overlay::pose(w, dialog, factor))
                    .collect();
                // Dialogs over the modal go under the overlays of the top one.
                wanted.extend((stack.iter()).filter(|(w, _)| Some(w.layer) != anchor).map(
                    |&(w, dialog)| {
                        let (id, [x, y, scale, alpha]) = panel::Overlay::pose(w, dialog, factor);
                        (id, [x, y, scale + dialog.dim, alpha])
                    },
                ));
                wanted.reverse();
                if self.panel.update_overlays(
                    (&wanted, full),
                    producer,
                    &mut self.pending,
                    endpoint,
                    |listener, code, parcel| self.binder.notify_parcel(listener, code, parcel),
                    idle,
                )? {
                    return Ok(());
                }
            }
        }
        // The app's own layers join the window's image. Each change of theirs
        // offers a new one, with or without a new frame of the window.
        let children = events.is_some() && *layered;
        if events.is_some() && self.picture.left(id, children) {
            shape(endpoint, producer, [0; 2])?;
        }
        let immersive = children
            && matches!(&self.managed, Some(WindowSlot::Ready(manager)) if manager.immersive(id));
        let queue = self.pending.get_mut(&id).ok_or(io::ErrorKind::NotFound)?;
        // The last layer to go also leaves the window to be drawn again.
        let redraw = (children || queue.composed) && self.app_layers.dirty();
        let at = if next { 1 + queue.ahead.len() } else { 0 };
        let Some((frame, file)) = queue.frames.get(at) else {
            if redraw && let Some(image) = queue.shown.clone() {
                let latch = now()?;
                let tree = tree.unwrap_or_else(|| scene.app_tree(id));
                let ids: Vec<_> = tree.iter().map(|drawn| drawn.id).collect();
                let messages = self.app_layers.latch(&ids, latch);
                let whole = self.app_layers.whole(id, &tree, &image, queue.mixes)?;
                let serial = next_serial(self.last_serial, 1)?;
                show_whole(endpoint, &whole, producer, serial, &mut queue.asked)?;
                self.app_layers.offer(serial);
                if immersive
                    && queue.requested.is_none()
                    && self.picture.due()
                    && let Some(wanted) = (self.picture)
                        .next(self.app_layers.picture(id, &tree, image.size)?, image.size)
                {
                    shape(endpoint, producer, wanted)?;
                }
                self.last_serial = serial;
                queue.sent(serial, latch, next);
                queue.redraw = true;
                queue.composed = children;
                timing("sent", id, ("redraw", i64::from(serial)), Some(latch));
                for (listener, code, parcel) in messages {
                    self.binder.notify_parcel(listener, code, parcel)?;
                }
            }
            return Ok(());
        };
        let number = frame.number;
        let size = [frame.width, frame.height];
        if !(1..=i64::from(u32::MAX)).contains(&number)
            || !(1..1 << 13).contains(&frame.width)
            || !(1..=i32::from(u16::MAX)).contains(&frame.height)
            || frame.buffer >> 32 != u64::from(producer)
            || !queue.may_draw(size)
            || !(frame.format == 1 && (children || self.app_layers.declared_opacity(id)))
                && !base_format(
                    frame.format,
                    window
                        .sink
                        .endpoint
                        .channel()
                        .filter(|c| !c.panel && c.dialog.is_none() && c.managed_popup.is_none())
                        .map(|c| c.flags),
                )
            || frame.stride != (frame.width + 3) & !3
            || frame.dataspace != 0
            || frame.crop != [0; 4]
            || frame.destination != [0, 0, frame.width, frame.height]
            || !readonly_shm(
                file,
                ((frame.stride * frame.height * 4) as u64).next_multiple_of(SHM_ALIGNMENT),
            )?
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let serial = next_serial(self.last_serial, frame.number)?;
        let image = Image::new(frame, file);
        let mut messages = Vec::new();
        if events.is_some() {
            if children {
                let tree = tree.unwrap_or_else(|| scene.app_tree(id));
                let ids: Vec<_> = tree.iter().map(|drawn| drawn.id).collect();
                messages = self.app_layers.latch(&ids, now()?);
                let whole = self.app_layers.whole(id, &tree, &image, queue.mixes)?;
                show_whole(endpoint, &whole, producer, serial, &mut queue.asked)?;
                self.app_layers.offer(serial);
            } else {
                show(endpoint, &image, producer, serial)?;
            }
            queue.shown = Some(image);
            queue.composed = children;
            self.last_serial = serial;
            self.windows
                .latch(id, display)
                .map_err(|_| io::ErrorKind::PermissionDenied)?;
            let latch = now()?;
            if self.sf_first_sent.is_none() {
                self.sf_first_sent = Some(std::time::Instant::now());
            }
            timing("sent", id, ("frame", number), Some(latch));
            if let Some(parcel) = stats(id, frame, queue.previous, false, latch, true) {
                self.binder.notify_parcel(frame.listener, 1, parcel)?;
            }
            queue.sent(serial, latch, next);
            for (listener, code, parcel) in messages {
                self.binder.notify_parcel(listener, code, parcel)?;
            }
        } else {
            unix_rights::send_marked_file(endpoint.as_fd(), readable(frame, file)?.as_ref())?;
            endpoint.write_all(&producer.to_le_bytes())?;
        }
        self.offered = Some(id);
        eprintln!(
            "surfaceflinger: visible package={} pid={producer} layer={} frame={}",
            app.package(),
            id.sequence(),
            number
        );
        // Android 15 r1 Layer::releasePendingBuffer names the previous buffer
        // in the composition that latches its successor. Here no reader is
        // left: Metal finished it before its receipt, the panel redraw waits
        // for an idle queue, and the window maps the successor on receipt.
        let latched = number;
        if queue.in_flight.is_some()
            && let Some((buffer, number)) = queue.previous
            && !queue.released
            // The window still draws from a picture in GPU memory until it
            // confirms the next one. That receipt returns it.
            && !queue.previous_shared
        {
            self.binder
                .notify_parcel(queue.listener, 2, release_id(buffer, number))?;
            queue.released = true;
            queue.held = None;
            eprintln!(
                "surfaceflinger: released layer={} frame={number} buffer={buffer} latched={latched}",
                id.sequence()
            );
        }
        Ok(())
    }
}
