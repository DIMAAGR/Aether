//! Separate GPU reads from presentation and drain the old owner by serial.
use crate::core::constants::android::interfaces::COMPOSER_LISTENER;
use super::*;

pub(super) fn read(message: i64) -> Option<u32> {
    (message & !i64::from(u32::MAX) == READ).then_some(message as u32)
}

impl Queue {
    /// The buffer of the picture before the one that the GPU just finished.
    /// Commands complete in order, so nothing reads it any more.
    fn release_read(
        &mut self,
        mut send: impl FnMut(u32, u32, Parcel) -> io::Result<()>,
    ) -> io::Result<()> {
        if self.previous_shared
            && let Some((buffer, number)) = self.previous
            && !self.released
        {
            send(self.listener, 2, release_id(buffer, number))?;
            self.released = true;
            self.held = None;
        }
        Ok(())
    }

    /// `plain` says that the next frame may go before the receipt. If not, a
    /// buffer that goes back early only brings a frame that waits longer.
    pub(super) fn mark_read(
        &mut self,
        serial: u32,
        plain: bool,
        mut send: impl FnMut(u32, u32, Parcel) -> io::Result<()>,
    ) -> io::Result<()> {
        if self.in_flight.is_none() {
            return Ok(());
        }
        if serial == self.serial {
            self.read = true;
            return if plain && !self.redraw {
                self.release_read(send)
            } else {
                Ok(())
            };
        }
        let Some(at) = self.ahead.iter().position(|next| next.serial == serial) else {
            return Ok(());
        };
        self.ahead[at].read = true;
        if !plain || self.redraw {
            return Ok(());
        }
        // Not on the screen yet, but nothing draws from the one before again:
        // if the screen skips it, this one is shown in its place.
        let returned = match at {
            0 => &mut self.returned,
            _ => &mut self.ahead[at - 1].returned,
        };
        if !std::mem::replace(returned, true) {
            let (frame, _) = self.frames.get(at).ok_or(io::ErrorKind::InvalidData)?;
            self.charges.remove(&frame.buffer);
            send(frame.listener, 2, release(frame))?;
        }
        Ok(())
    }

    pub(super) fn confirm_frame(
        &mut self,
        id: scene::LayerId,
        mut send: impl FnMut(u32, u32, Parcel) -> io::Result<()>,
    ) -> io::Result<()> {
        let latch = self.in_flight.take().ok_or(io::ErrorKind::InvalidData)?;
        if self.redraw {
            timing("receipt", id, ("redraw", i64::from(self.serial)), None);
            if std::mem::take(&mut self.alone) {
                self.pace.shown_alone(now()? - latch);
            }
            // The others also changed only an app layer.
            self.redraw = !self.ahead.is_empty();
            self.advance();
            return Ok(());
        }
        let (frame, _) = self.frames.pop_front().ok_or(io::ErrorKind::InvalidData)?;
        let producer = frame.buffer >> 32;
        timing("receipt", id, ("frame", frame.number), None);
        if std::mem::take(&mut self.alone) {
            self.pace.shown_alone(now()? - latch);
        }
        // Metal finished this frame before its receipt.
        self.release_read(&mut send)?;
        if let Some(parcel) = stats(id, &frame, self.previous, !self.released, latch, false) {
            send(frame.listener, 1, parcel)?;
        }
        eprintln!(
            "surfaceflinger: presented layer={} frame={} buffer={} previous={:?}",
            id.sequence(),
            frame.number,
            frame.buffer,
            self.previous
        );
        self.displayed = [frame.width, frame.height];
        if self.requested == Some(self.displayed) {
            self.requested = None;
            eprintln!(
                "surfaceflinger: resized producer={producer} extent={:?} frame={}",
                self.displayed, frame.number
            );
        }
        self.released = std::mem::take(&mut self.returned);
        self.held = if self.released {
            None
        } else {
            self.charges.remove(&frame.buffer).flatten()
        };
        self.previous = Some((frame.buffer, frame.number));
        self.previous_shared = frame.slot.is_some();
        self.advance();
        Ok(())
    }

    /// The first of those sent ahead is the one that waits for the screen now.
    fn advance(&mut self) {
        if let Some(next) = self.ahead.pop_front() {
            self.in_flight = Some(next.latch);
            self.serial = next.serial;
            self.read = next.read;
            self.returned = next.returned;
        }
    }

    /// The image just sent waits for the screen, behind the others if `next`.
    pub(super) fn sent(&mut self, serial: u32, latch: i64, next: bool) {
        if next {
            self.ahead.push_back(Ahead {
                serial,
                latch,
                ..Ahead::default()
            });
            self.pace.sent_ahead();
        } else {
            self.serial = serial;
            self.in_flight = Some(latch);
            self.alone = true;
            self.read = false;
        }
    }

    // The old base no longer has focus. Consume only its outstanding
    // presentation, never forwarding interleaved events to either Activity.
    pub(super) fn drain_receipt(&mut self, endpoint: &mut UnixStream) -> io::Result<Option<i64>> {
        // The queue only empties now, so a finished read changes nothing.
        let message = loop {
            match self.receipt(endpoint)? {
                Some(message) if read(message).is_some() => {}
                Some(message) => break message,
                None => return Ok(None),
            }
        };
        if message < 0 {
            if message == CLOSE {
                self.closing = true;
            }
            // A base that another one replaces was on screen.
            if unseen(message).is_some() {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            return Ok(covered(message).map(|_| message));
        }
        Ok(Some(message))
    }

    pub(super) fn receipt(&mut self, socket: &mut UnixStream) -> io::Result<Option<i64>> {
        loop {
            let message = self.message(socket)?;
            if message != Some(MIXES) {
                return Ok(message);
            }
            // Also if the base that asked for it is gone.
            self.mixes = true;
        }
    }

    fn message(&mut self, socket: &mut UnixStream) -> io::Result<Option<i64>> {
        while self.filled < 8 {
            match socket.read(&mut self.receipt[self.filled..]) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => self.filled += n,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(None),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        self.filled = 0;
        let value = i64::from_le_bytes(self.receipt);
        if !(0..panel::TAG).contains(&value) {
            return Ok(Some(value));
        }
        if let Some(serial) = read(value) {
            let known = serial != 0
                && (self.in_flight.is_some() && serial == self.serial
                    || self.ahead.iter().any(|next| next.serial == serial)
                    || self.forgotten.contains(&serial));
            return known
                .then_some(Some(value))
                .ok_or_else(|| io::ErrorKind::InvalidData.into());
        }
        if self.forgotten.iter().any(|s| value == i64::from(*s)) {
            return Ok(Some(value));
        }
        if self.in_flight.is_none()
            || !self.offers_image()
            || self.serial == 0
            || value != i64::from(self.serial)
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Some(value))
    }
}

// Android 15 r1 ITransactionCompletedListener ON_RELEASE_BUFFER: the
// ReleaseCallbackId parcelable, Fence::NO_FENCE flattened (CPU writes have
// completed and Metal never read the buffer) and the acquired buffer count.
pub(in super::super) fn release(frame: &Frame) -> Parcel {
    release_id(frame.buffer, frame.number)
}

pub(in super::super) fn release_id(buffer: u64, number: i64) -> Parcel {
    let mut w = Writer::default();
    w.interface(COMPOSER_LISTENER);
    w.i32(1).i64(buffer as i64).i64(number);
    w.i32(4).i32(0).i32(0);
    w.i32(super::super::super::vsync::max_acquired_buffers(Refresh::DEFAULT));
    Parcel::new(w.bytes, Vec::new())
}

/// Finish the old presentation on its own serials. The base remains held
/// while the presenter still needs it to draw the modal removal.
pub(super) fn drain_offer(
    id: scene::LayerId,
    queues: &mut BTreeMap<scene::LayerId, Queue>,
    panel: &mut Panel,
    endpoint: &mut UnixStream,
    mut send: impl FnMut(u32, u32, Parcel) -> io::Result<()>,
) -> io::Result<DrainProgress> {
    let queue = queues.get_mut(&id).ok_or(io::ErrorKind::NotFound)?;
    if queue.awaiting_receipt() || panel.busy() {
        let Some(receipt) = queue.drain_receipt(endpoint)? else {
            return Ok(DrainProgress::Waiting);
        };
        if let Some(serial) = covered(receipt) {
            if !queue.closing || !queue.holds_offer(serial, panel.busy()) {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            discard_producer(queue.owner.1, queues, panel, send)?;
            return Ok(DrainProgress::Complete);
        }
        let removed = if receipt >= panel::TAG {
            panel.confirm(receipt, queues, &mut send)?
        } else {
            queue.confirm_frame(id, &mut send)?;
            None
        };
        return Ok(DrainProgress::Confirmed(removed));
    }
    if panel.uses_base(id) {
        let producer = queue.owner.1;
        let full = queue.full;
        if !panel.update(
            panel::Overlay {
                geometry: None,
                bounds: full,
                modal: Some((id, 0.)),
                managed_pose: false,
            },
            producer,
            queues,
            endpoint,
            &mut send,
            true,
        )? {
            return Err(io::ErrorKind::InvalidData.into());
        }
        return Ok(DrainProgress::Waiting);
    }
    let (producer, bounds) = (queue.owner.1, queue.full);
    if panel.update_overlays((&[], bounds), producer, queues, endpoint, &mut send, true)? {
        return Ok(DrainProgress::Waiting);
    }
    let queue = queues.get_mut(&id).ok_or(io::ErrorKind::NotFound)?;
    queue.release_hidden(id, &mut send)?;
    Ok(DrainProgress::Complete)
}

/// The window closes without being seen again. Its base, dialogs and any
/// queued successors belong to one producer and leave together.
pub(super) fn discard_producer(
    producer: u32,
    queues: &mut BTreeMap<scene::LayerId, Queue>,
    panel: &mut Panel,
    mut send: impl FnMut(u32, u32, Parcel) -> io::Result<()>,
) -> io::Result<()> {
    panel.abandon();
    for (&id, queue) in queues.iter_mut().filter(|(_, q)| q.owner.1 == producer) {
        queue.discard(id, &mut send)?;
    }
    Ok(())
}
