//! Admission to the frame queue and bounded lookahead under backpressure.
use super::*;

impl Pace {
    /// One and a half periods of the rate that apps draw at.
    const SLOW: i64 = Refresh::DEFAULT.period() * 3 / 2;
    /// A covered window or a busy Mac, which says nothing about the pace.
    pub(super) const STALLED: i64 = 100_000_000;
    /// Of the last 32.
    pub(super) const NEEDED: u32 = 26;
    /// Some two seconds. Only frames sent alone can tell that the screen got
    /// faster, and only they let it.
    pub(super) const AGAIN: u8 = 120;

    pub(super) fn shown_alone(&mut self, took: i64) {
        if (0..Self::STALLED).contains(&took) {
            self.slow = self.slow << 1 | u32::from(took > Self::SLOW);
        }
    }

    pub(super) fn sent_ahead(&mut self) {
        self.ahead += 1;
        if self.ahead == Self::AGAIN {
            *self = Self::default();
        }
    }

    pub(super) fn slow(self) -> bool {
        self.slow.count_ones() >= Self::NEEDED
    }
}

impl Queue {
    pub(in super::super) fn enable_backpressure(
        &mut self,
        frame: &Frame,
        [w, h]: [i32; 2],
    ) -> io::Result<()> {
        if self.full != [w, h] || frame.destination != [0, 0, w, h] {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.backpressure = true;
        Ok(())
    }

    /// Android 15 r1 `Layer::setBuffer`: a buffer that was never latched is
    /// released as soon as a newer one replaces it, and its transaction
    /// callbacks complete with the frame that is latched in its place. The
    /// front frame may already be offered to Metal, so it is never replaced.
    /// Neither are those sent after it.
    fn supersede(&mut self, frame: &mut Frame) -> Vec<Frame> {
        // r1 SurfaceFlinger keeps auto-timestamped transactions in
        // order when BLAST has requested backpressure on this layer.
        if self.backpressure {
            return Vec::new();
        }
        let kept = 1 + self.frames_ahead();
        let merged = self
            .frames
            .iter()
            .skip(kept)
            .map(|(f, _)| f.callbacks.len())
            .sum::<usize>()
            + frame.callbacks.len();
        if self.frames.len() <= kept || merged > SUPERSEDED_CALLBACKS {
            return Vec::new();
        }
        let mut callbacks = Vec::with_capacity(merged);
        let dropped: Vec<Frame> = self
            .frames
            .drain(kept..)
            .map(|(mut old, _)| {
                self.charges.remove(&old.buffer);
                callbacks.append(&mut old.callbacks);
                old
            })
            .collect();
        for callback in frame.callbacks.drain(..) {
            if !callbacks.iter().any(|(id, _)| *id == callback.0) {
                callbacks.push(callback);
            }
        }
        frame.callbacks = callbacks;
        dropped
    }

    pub(in super::super) fn enqueue_charged(
        &mut self,
        mut frame: Frame,
        source: Option<&File>,
        mut credit: Credit,
        resolve: impl FnOnce(&Frame, &File) -> io::Result<Option<Arc<super::super::SharedSlot>>>,
    ) -> io::Result<Vec<Frame>> {
        self.check(&frame)?;
        let size = [frame.width, frame.height];
        // r1 ClientCache keeps an allocation whatever its format is.
        let file = if matches!(frame.format, 1 | 2) {
            if !self.may_draw(size) && !self.dialog {
                eprintln!(
                    "surfaceflinger: frame size {size:?} outside displayed={:?} requested={:?} authorized={:?}",
                    self.displayed, self.requested, self.authorized
                );
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            let file = if let Some(reader) = source {
                if self.cache.contains_key(&frame.buffer)
                    || self
                        .cache
                        .values()
                        .filter(|entry| entry.size == size)
                        .count()
                        >= 3
                {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                // The Binder loan ends with this call. Own one read-only
                // descriptor per allocation, independently of frame count.
                Arc::new(reader.try_clone()?)
            } else {
                let entry = self
                    .cache
                    .get(&frame.buffer)
                    .filter(|entry| entry.size == size && entry.format == frame.format)
                    .ok_or(io::ErrorKind::PermissionDenied)?;
                credit = entry.credit.clone();
                Arc::clone(&entry.file)
            };
            // Resolve once on arrival, before the producer can reuse the buffer.
            // A failed resolution must neither retain new rights nor promote
            // an existing entry at the expense of an admitted size.
            frame.slot = resolve(&frame, &file)?;
            if source.is_some() {
                self.cache.insert(
                    frame.buffer,
                    Cached {
                        format: frame.format,
                        size,
                        file: Arc::clone(&file),
                        credit: credit.clone(),
                    },
                );
            }
            // Android can return to a previous allocation without sending
            // its descriptor again. Keep at most three size sets per layer.
            // In-flight frames hold independent rights until their receipt.
            self.recent.retain(|s| *s != size);
            self.recent.push_back(size);
            if self.recent.len() > 3
                && let Some(old) = self.recent.pop_front()
            {
                self.cache.retain(|_, entry| entry.size != old);
            }
            file
        } else {
            Arc::new(source.ok_or(io::ErrorKind::PermissionDenied)?.try_clone()?)
        };
        let dropped = self.supersede(&mut frame);
        self.charges.insert(frame.buffer, credit);
        self.frames.push_back((frame, file));
        Ok(dropped)
    }

    /// The queued frames whose buffer the producer does not have again.
    pub(super) fn unreturned(&self) -> impl Iterator<Item = &Frame> {
        let returned =
            usize::from(self.returned) + self.ahead.iter().filter(|next| next.returned).count();
        self.frames.iter().skip(returned).map(|(frame, _)| frame)
    }

    /// Images that only changed an app layer took no frame of this queue.
    pub(super) fn frames_ahead(&self) -> usize {
        if self.redraw { 0 } else { self.ahead.len() }
    }

    /// Whether something can go while others wait for the screen. If that
    /// takes two refreshes, one at a time gives 30 per second. Anything but
    /// plain frames of one size needs an idle queue and is not kept from it.
    fn takes_more(&self) -> bool {
        self.in_flight.is_some()
            && self.pace.slow()
            && self.read
            && self.ahead.len() < AHEAD
            && self.ahead.iter().all(|next| next.read)
            && !self.closing
            && !self.covered
            && !self.withdrawn()
            && self.requested.is_none()
            && self.previous.is_some()
    }

    /// Whether the next image of the app's layers can go too. A new frame of
    /// the window itself waits until the screen has all the others.
    pub(super) fn takes_layers(&self) -> bool {
        self.takes_more() && self.redraw && self.composed && self.frames.is_empty()
    }

    /// Whether the next frame of the window can go too.
    pub(super) fn takes_next(&self, shared: impl Fn(&Frame) -> bool) -> bool {
        self.takes_more()
            && !self.redraw
            && !self.composed
            && self
                .frames
                .get(1 + self.ahead.len())
                .is_some_and(|(frame, _)| {
                    shared(frame) && [frame.width, frame.height] == self.displayed
                })
            && self
                .frames
                .front()
                .is_some_and(|(frame, _)| [frame.width, frame.height] == self.displayed)
    }
}
