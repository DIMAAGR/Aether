//! Window admission, authorized extents and retirement of producer state.
use super::*;

// A resize stays inside the app's whole extent, as the scene admitted it.
pub(super) fn resize(message: i64, producer: u32, full: [i32; 2]) -> Option<([i32; 2], [u8; 13])> {
    let bits = message as u64;
    let w = (bits & 65535) as i32;
    let h = ((bits >> 16) & 65535) as i32;
    if bits >> 32 != 0x80000008
        || producer == 0
        || !(240..=full[0]).contains(&w)
        || !(240..=full[1]).contains(&h)
    {
        return None;
    }
    Some(([w, h], resize_packet(producer, [w, h])))
}

pub(super) fn resize_packet(producer: u32, [w, h]: [i32; 2]) -> [u8; 13] {
    let mut packet = [0; 13];
    packet[0] = 8;
    packet[1..5].copy_from_slice(&producer.to_be_bytes());
    packet[5..9].copy_from_slice(&w.to_be_bytes());
    packet[9..].copy_from_slice(&h.to_be_bytes());
    packet
}

/// After a close request, Metal dropped the offer because its window is
/// covered. The low word names that base offer, or zero for a panel. This is
/// a withdrawal and never evidence that the frame reached the display.
pub(super) fn covered(message: i64) -> Option<u32> {
    (message as u64 >> 32 == 0x8000_000a).then_some(message as u32)
}

/// The window closes with this offer in hand, and never showed anything.
pub(super) fn unseen(message: i64) -> Option<u32> {
    (message >> 32 == i64::from(i32::MIN) | 12).then_some(message as u32)
}

pub(super) fn admission(
    listeners: &BTreeMap<u32, Listener>,
    display: DisplayConfiguration,
    windows: &WindowList,
    expected: Option<i64>,
) -> Admission {
    let mut state = Admission::Refused;
    for listener in listeners.values() {
        let Some((_, _, update)) = listener.sent.as_ref() else {
            continue;
        };
        if expected.is_some_and(|id| id != *update) || !listener.current(Some(display), windows) {
            continue;
        }
        match listener.offered {
            None => return Admission::Ready,
            Some(id) if id == *update => state = Admission::Await(id),
            _ => {}
        }
    }
    state
}

// Keep original frame ids where possible. A newly visible producer
// can restart at one, but the Metal receipt must never alias an old offer.
pub(super) fn next_serial(last: u32, frame: i64) -> io::Result<u32> {
    let number = u32::try_from(frame)
        .ok()
        .filter(|n| *n != 0)
        .ok_or(io::ErrorKind::InvalidData)?;
    Ok(number.max(last.checked_add(1).ok_or(io::ErrorKind::InvalidData)?))
}

impl Queue {
    pub(in super::super) fn withdraw(&mut self) {
        // One that never got on screen has nothing older to keep.
        self.withdrawn_after = Some(self.previous.map_or(0, |(_, number)| number));
    }

    /// Cancels a pending withdrawal when the base is kept visible underneath
    /// a dialog-themed Activity.
    pub(in super::super) fn restore(&mut self) {
        self.withdrawn_after = None;
    }

    pub(in super::super) fn withdrawn(&self) -> bool {
        self.withdrawn_after.is_some()
    }

    /// Whether a cached drawing agrees with the visibility of its window. A
    /// covered window ends its presentation before WMS hides it, and the app
    /// may draw until its pause. Those frames are returned, never shown: a
    /// refused one would keep its buffer and block the app before the pause.
    pub(in super::super) fn draws_while(&self, hidden: bool) -> bool {
        self.covered || hidden == self.withdrawn()
    }

    // r1 Layer::releasePreviousBuffer and setTransactionCompletedListeners:
    // the producer still needs its buffers and completion callbacks when a
    // hidden layer is never latched. An offered frame must finish first.
    pub(in super::super) fn release_hidden(
        &mut self,
        id: scene::LayerId,
        mut send: impl FnMut(u32, u32, Parcel) -> io::Result<()>,
    ) -> io::Result<()> {
        if !self.withdrawn() || self.awaiting_receipt() {
            return Ok(());
        }
        if let Some((buffer, number)) = self.previous
            && !self.released
        {
            // The app draws on this buffer again, and its layers may still
            // ask for the image if the window comes back without a new one.
            if self.composed
                && let Some(image) = self.shown.take()
            {
                self.shown = Some(image.readable()?);
            }
            send(self.listener, 2, release_id(buffer, number))?;
            self.released = true;
            self.held = None;
        }
        while let Some((frame, _)) = self.frames.pop_front() {
            self.charges.remove(&frame.buffer);
            self.withdrawn_after = Some(frame.number);
            send(frame.listener, 2, release(&frame))?;
            for commit in [true, false] {
                if let Some(parcel) = stats(id, &frame, None, false, -1, commit) {
                    send(frame.listener, 1, parcel)?;
                }
            }
            eprintln!(
                "surfaceflinger: released hidden layer={} frame={}",
                id.sequence(),
                frame.number
            );
        }
        Ok(())
    }

    /// Return queued, unoffered frames back to their producer when closing,
    /// without marking the layer withdrawn so `draws_while(false)` stays true.
    pub(super) fn release_queued(
        &mut self,
        id: scene::LayerId,
        mut send: impl FnMut(u32, u32, Parcel) -> io::Result<()>,
    ) -> io::Result<()> {
        while let Some((frame, _)) = self.frames.pop_front() {
            self.charges.remove(&frame.buffer);
            self.released_closing = Some(self.released_closing.unwrap_or(0).max(frame.number));
            send(frame.listener, 2, release(&frame))?;
            for commit in [true, false] {
                if let Some(parcel) = stats(id, &frame, None, false, -1, commit) {
                    send(frame.listener, 1, parcel)?;
                }
            }
            eprintln!(
                "surfaceflinger: released closing layer={} frame={}",
                id.sequence(),
                frame.number
            );
        }
        Ok(())
    }

    pub(in super::super) fn awaiting_receipt(&self) -> bool {
        self.in_flight.is_some()
    }

    /// An Activity that returns draws its first frame with the size it had.
    /// The window authority bounded that size, so the whole extent is known.
    pub(super) fn admit_extent(&mut self, shown: [i32; 2], whole: [i32; 2]) {
        if self.previous.is_none()
            && self.in_flight.is_none()
            && self.full == shown
            && (0..2).all(|i| shown[i] <= whole[i])
        {
            self.full = whole;
        }
    }

    /// The window authority laid this window out with `extent`.
    pub(in super::super) fn authorize(&mut self, extent: [i32; 2]) {
        // No more than the buffers that a client has.
        const MOST: usize = 4;
        if self.authorized.back() != Some(&extent) {
            self.authorized.push_back(extent);
            if self.authorized.len() > MOST {
                self.authorized.pop_front();
            }
        }
    }

    pub(super) fn may_draw(&self, size: [i32; 2]) -> bool {
        size == self.displayed || self.requested == Some(size) || self.authorized.contains(&size)
    }

    /// Whether the app may start drawing with another size.
    pub(super) fn can_resize(&self) -> bool {
        self.presented_base()
            && self.requested.is_none()
            && self.gesture.is_none()
            && self.waiting.is_none()
            && !self.closing
    }

    /// The size on screen, when no other one is on its way.
    pub(in super::super) fn settled_size(&self) -> Option<[i32; 2]> {
        (self.presented_base() && self.requested.is_none()).then_some(self.displayed)
    }

    pub(in super::super) fn can_switch(&self) -> bool {
        self.presented_base()
            && self.filled == 0
            && self.waiting.is_none()
            // A requested size does not hold the switch: a paused Activity
            // may never draw it, and nothing latches its frames any more.
            && self.gesture.is_none()
            && matches!(&self.keys, Keys::Local(keys) if keys.is_empty())
    }

    // The map has already withdrawn the layer and the endpoint is detached.
    // Release our references only. Client mappings have independent lifetimes.
    pub(in super::super) fn retire(self, id: scene::LayerId, died: bool) {
        let generation = self.generation;
        let last = self.previous.map_or(0, |(_, frame)| frame);
        let queued = self.frames.len();
        drop(self);
        eprintln!(
            "surfaceflinger: retired layer={} generation={generation} last={last} queued={queued} died={died}",
            id.sequence()
        );
    }

    /// Whether no image of this window goes to the screen any more.
    pub(super) fn rests(&self) -> bool {
        self.covered || self.closing
    }

    pub(in super::super) fn presented_base(&self) -> bool {
        !self.closing && self.previous.is_some()
    }

    /// Whether a covered offer is exactly the one the presenter still holds.
    pub(super) fn holds_offer(&self, serial: u32, panel: bool) -> bool {
        match self.in_flight {
            Some(_) => serial != 0 && serial == self.serial && self.offers_image(),
            None => serial == 0 && panel,
        }
    }

    /// The app may still draw between the finish and its last pause, so an
    /// offer can come back after the finish was sent. A repeated one holds
    /// nothing and is refused.
    pub(super) fn accepts_covered(&self, serial: u32, panel: bool, finishing: bool) -> bool {
        (self.closing || finishing) && self.holds_offer(serial, panel)
    }

    pub(super) fn offers_image(&self) -> bool {
        self.redraw || !self.frames.is_empty()
    }

    /// Return every buffer of a covered window to its producer. The offered
    /// frame was latched, so its commit callbacks have already been sent.
    pub(super) fn discard(
        &mut self,
        id: scene::LayerId,
        mut send: impl FnMut(u32, u32, Parcel) -> io::Result<()>,
    ) -> io::Result<()> {
        self.covered = true;
        self.alone = false;
        let mut last = self.previous.map_or(0, |(_, number)| number);
        self.forgotten = self.ahead.iter().map(|next| next.serial).collect();
        if std::mem::take(&mut self.redraw) {
            self.in_flight = None;
            self.ahead.clear();
        }
        let first = self.in_flight.take().map(|latch| Ahead {
            latch,
            returned: std::mem::take(&mut self.returned),
            ..Ahead::default()
        });
        for Ahead {
            latch, returned, ..
        } in first.into_iter().chain(std::mem::take(&mut self.ahead))
        {
            let (frame, _) = self.frames.pop_front().ok_or(io::ErrorKind::InvalidData)?;
            last = frame.number;
            if !returned {
                self.charges.remove(&frame.buffer);
                send(frame.listener, 2, release(&frame))?;
            }
            if let Some(parcel) = stats(id, &frame, None, false, latch, false) {
                send(frame.listener, 1, parcel)?;
            }
            eprintln!(
                "surfaceflinger: covered layer={} frame={last}",
                id.sequence()
            );
        }
        self.withdrawn_after = self.withdrawn_after.max(Some(last));
        self.release_hidden(id, send)
    }

    /// The presenter closes a window that has shown something. After a switch
    /// that was the preceding base, and this one may still wait for its first
    /// receipt, for as long as the window is covered.
    pub(super) fn accepts_close(&self, announced: bool) -> bool {
        !self.closing && (announced || self.previous.is_some())
    }

    /// A locked Mac or a window behind others shows nothing, so the first offer
    /// never gets its receipt. Once something was on screen, the window closes
    /// with [`CLOSE`] and this is refused.
    pub(super) fn accepts_unseen(&self, serial: u32, announced: bool) -> bool {
        !self.closing
            && !announced
            && self.previous.is_none()
            && self.in_flight.is_some()
            && self.holds_offer(serial, false)
    }

    pub(super) fn ready_to_finish(&self) -> bool {
        self.closing && !self.finish_sent && self.frames.is_empty() && self.in_flight.is_none()
    }

    pub(in super::super) fn input_deadline(&self) -> Option<std::time::Instant> {
        self.waiting.map(|input| input.until)
    }

    pub(in super::super) fn new(frame: &Frame, local: bool, uid: u32) -> Self {
        Self {
            owner: (uid, (frame.buffer >> 32) as u32),
            waiting: None,
            recent: VecDeque::new(),
            held: None,
            charges: BTreeMap::new(),
            displayed: [frame.width, frame.height],
            full: [frame.width, frame.height],
            requested: None,
            authorized: VecDeque::new(),
            dialog: false,
            listener: frame.listener,
            generation: frame.generation,
            cache: BTreeMap::new(),
            producer: frame.producer_id,
            frames: VecDeque::new(),
            backpressure: false,
            previous: None,
            released: false,
            previous_shared: false,
            in_flight: None,
            read: false,
            returned: false,
            ahead: VecDeque::new(),
            alone: false,
            pace: Pace::default(),
            forgotten: Vec::new(),
            shown: None,
            composed: false,
            redraw: false,
            serial: 0,
            withdrawn_after: None,
            released_closing: None,
            receipt: [0; 8],
            filled: 0,
            asked: false,
            mixes: false,
            gesture: None,
            captured: None,
            keys: if local {
                Keys::Local(BTreeMap::new())
            } else {
                Keys::Remote(0)
            },
            closing: false,
            covered: false,
            finish_sent: false,
        }
    }

    pub(in super::super) fn check(&self, frame: &Frame) -> io::Result<()> {
        if self.owner.1 != (frame.buffer >> 32) as u32
            || self.listener != frame.listener
            || self.generation != frame.generation
            || self.producer != frame.producer_id
            || self.unreturned().any(|f| f.buffer == frame.buffer)
            || self
                .previous
                .is_some_and(|(id, _)| id == frame.buffer && !self.released)
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let last = self
            .frames
            .back()
            .map(|(f, _)| f.number)
            .or(self.previous.map(|(_, n)| n));
        if last
            .max(self.withdrawn_after)
            .max(self.released_closing)
            .is_some_and(|n| frame.number <= n)
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // The one on its way to the screen, and two that wait.
        if self.frames.len() >= 3 + self.frames_ahead() {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        Ok(())
    }

    pub(in super::super) fn owns_cache(&self, uid: u32, listener: u32, buffer: u64) -> bool {
        self.owner == (uid, (buffer >> 32) as u32)
            && self.listener == listener
            && self.cache.contains_key(&buffer)
    }

    pub(in super::super) fn evict(&mut self, uid: u32, listener: u32, buffer: u64) -> bool {
        // Only release the cache reference. The pending queue and Metal
        // own independent references through the final presentation.
        self.owns_cache(uid, listener, buffer) && self.cache.remove(&buffer).is_some()
    }

    pub(in super::super) fn cached(&self, id: u64) -> Option<(i32, [i32; 2], i32)> {
        self.cache
            .get(&id)
            .map(|entry| (self.generation, entry.size, entry.format))
    }
}
