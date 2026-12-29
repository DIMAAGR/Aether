//! Per-layer ownership for the signed SDK fixtures. No fence FD is admitted
//! here: the producer has already completed CPU writes. The Metal endpoint
//! reports the frame number only after the drawable is actually presented.
use super::super::vsync::Refresh;
use super::app_layers::{Image, Whole};
use super::*;
mod input;
mod panel;
use crate::platforms::{memory::file::readonly_shm, unix_rights};
use input::{Event, Keys};
pub(super) use panel::Panel;
use scene_wire::drawing::Frame;
use std::{
    collections::VecDeque,
    fs::File,
    io::{Read, Write},
    sync::Arc,
};

// A resize stays inside the app's whole extent, as the scene admitted it.
fn resize(message: i64, producer: u32, full: [i32; 2]) -> Option<([i32; 2], [u8; 13])> {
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

fn resize_packet(producer: u32, [w, h]: [i32; 2]) -> [u8; 13] {
    let mut packet = [0; 13];
    packet[0] = 8;
    packet[1..5].copy_from_slice(&producer.to_be_bytes());
    packet[5..9].copy_from_slice(&w.to_be_bytes());
    packet[9..].copy_from_slice(&h.to_be_bytes());
    packet
}

const CLOSE: i64 = i64::MIN | (9 << 32);

/// After a close request, Metal dropped the offer because its window is
/// covered. The low word names that base offer, or zero for a panel. This is
/// a withdrawal and never evidence that the frame reached the display.
fn covered(message: i64) -> Option<u32> {
    (message as u64 >> 32 == 0x8000_000a).then_some(message as u32)
}

/// The window closes with this offer in hand, and never showed anything.
fn unseen(message: i64) -> Option<u32> {
    (message >> 32 == i64::from(i32::MIN) | 12).then_some(message as u32)
}

/// The window can mix layers now, as it was asked to prepare for.
const MIXES: i64 = i64::MIN | (11 << 32);

const FLAG_NOT_TOUCHABLE: i32 = 0x10;
pub(super) type Credit = Option<Arc<File>>;
// The drawing parser admits 32 callbacks per transaction. Past that a newer
// frame waits behind the queued one instead of inheriting its callbacks.
const SUPERSEDED_CALLBACKS: usize = 32;
struct Cached {
    format: i32,
    size: [i32; 2],
    file: Arc<File>,
    credit: Credit,
}
// Update IDs are monotonic and unique inside this SurfaceFlinger. A
// replacement listener or scene must never inherit a waiting input.
#[derive(Clone, Copy)]
struct WaitingInput {
    message: i64,
    update: i64,
    until: std::time::Instant,
}

#[derive(Debug, PartialEq)]
enum Admission {
    Ready,
    Await(i64),
    Refused,
}

fn admission(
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

/// A frame sent while the one before it still waits for the screen.
#[derive(Clone, Copy, Default)]
struct Ahead {
    serial: u32,
    latch: i64,
    /// The GPU is done with it.
    read: bool,
    /// Its buffer went back: the GPU is done with the one after it.
    returned: bool,
}

/// While the Mac takes two or three refreshes to show a window, two frames
/// wait for the screen, and a third one waits for its turn to be drawn.
const AHEAD: usize = 2;

/// How long the screen took to show the latest frames that were sent alone.
/// The Mac takes one refresh, or two and more, and changes by itself. With
/// one, frames sent ahead gain no pace, reach the screen later, and some are
/// skipped. A slow spell mostly ends within twenty frames, but frames sent
/// ahead keep it going. So they are only for one that does not end.
#[derive(Clone, Copy, Default)]
struct Pace {
    /// One bit for each frame, set for a slow one.
    slow: u32,
    /// Frames sent ahead since these were measured.
    ahead: u8,
}

impl Pace {
    /// One and a half periods of the rate that apps draw at.
    const SLOW: i64 = Refresh::DEFAULT.period() * 3 / 2;
    /// A covered window or a busy Mac, which says nothing about the pace.
    const STALLED: i64 = 100_000_000;
    /// Of the last 32.
    const NEEDED: u32 = 26;
    /// Some two seconds. Only frames sent alone can tell that the screen got
    /// faster, and only they let it.
    const AGAIN: u8 = 120;

    fn shown_alone(&mut self, took: i64) {
        if (0..Self::STALLED).contains(&took) {
            self.slow = self.slow << 1 | u32::from(took > Self::SLOW);
        }
    }

    fn sent_ahead(&mut self) {
        self.ahead += 1;
        if self.ahead == Self::AGAIN {
            *self = Self::default();
        }
    }

    fn slow(self) -> bool {
        self.slow.count_ones() >= Self::NEEDED
    }
}

/// What the presenter says once the GPU is done with a frame. It proves no
/// presentation, only that nothing reads the picture before this one.
const READ: i64 = 1 << 61;

fn read(message: i64) -> Option<u32> {
    (message & !i64::from(u32::MAX) == READ).then_some(message as u32)
}

pub(super) struct Queue {
    owner: (u32, u32),
    waiting: Option<WaitingInput>,
    held: Credit,
    charges: BTreeMap<u64, Credit>,
    recent: VecDeque<[i32; 2]>,
    displayed: [i32; 2],
    // The app's whole extent: its first frame, checked against the scene's
    // compatibility scale before anything is presented.
    full: [i32; 2],
    requested: Option<[i32; 2]>,
    /// The sizes that the window authority gave to this window, newest last.
    /// A client draws them unasked: it may apply to the window it has now a
    /// size asked of the one that just left.
    authorized: VecDeque<[i32; 2]>,
    /// A dialog changes size with its content, at the word of its window.
    /// The panel bounds each of its frames before the presenter maps it.
    pub(super) dialog: bool,
    pub(super) listener: u32,
    pub(super) generation: i32,
    cache: BTreeMap<u64, Cached>,
    producer: i32,
    frames: VecDeque<(Frame, Arc<File>)>,
    backpressure: bool,
    previous: Option<(u64, i64)>,
    // The previous buffer went back to its producer when its successor was
    // latched. It stays the displayed frame for statistics and ordering.
    released: bool,
    /// Its picture is in GPU memory, which no reader has a copy of.
    previous_shared: bool,
    in_flight: Option<i64>,
    /// The GPU finished the frame in flight, which waits for the screen.
    read: bool,
    /// The buffer of the frame in flight went back, as in [`Ahead`].
    returned: bool,
    ahead: VecDeque<Ahead>,
    /// The frame in flight was sent while no other waited.
    alone: bool,
    pace: Pace,
    /// Frames ahead of a covered window. The presenter had not read the offers
    /// when it gave the first one back, so it can still answer these.
    forgotten: Vec<u32>,
    // The window's image in the last composition. An app layer over or under
    // it can change alone, and then the offer brings no frame of this queue.
    shown: Option<Image>,
    /// The image on the screen has more in it than the window's own frame.
    composed: bool,
    redraw: bool,
    serial: u32,
    withdrawn_after: Option<i64>,
    released_closing: Option<i64>,
    receipt: [u8; 8],
    filled: usize,
    /// Whether the window was asked to prepare for layers, and if it is ready.
    asked: bool,
    mixes: bool,
    gesture: Option<i64>,
    /// The window without focus that owns the current gesture.
    captured: Option<scene::LayerId>,
    keys: Keys,
    closing: bool,
    covered: bool,
    finish_sent: bool,
}

// Keep original frame ids where possible. A newly visible producer
// can restart at one, but the Metal receipt must never alias an old offer.
fn next_serial(last: u32, frame: i64) -> io::Result<u32> {
    let number = u32::try_from(frame)
        .ok()
        .filter(|n| *n != 0)
        .ok_or(io::ErrorKind::InvalidData)?;
    Ok(number.max(last.checked_add(1).ok_or(io::ErrorKind::InvalidData)?))
}

impl Queue {
    pub(super) fn withdraw(&mut self) {
        // One that never got on screen has nothing older to keep.
        self.withdrawn_after = Some(self.previous.map_or(0, |(_, number)| number));
    }

    /// Cancels a pending withdrawal when the base is kept visible underneath
    /// a dialog-themed Activity.
    pub(super) fn restore(&mut self) {
        self.withdrawn_after = None;
    }

    pub(super) fn withdrawn(&self) -> bool {
        self.withdrawn_after.is_some()
    }

    /// Whether a cached drawing agrees with the visibility of its window. A
    /// covered window ends its presentation before WMS hides it, and the app
    /// may draw until its pause. Those frames are returned, never shown: a
    /// refused one would keep its buffer and block the app before the pause.
    pub(super) fn draws_while(&self, hidden: bool) -> bool {
        self.covered || hidden == self.withdrawn()
    }

    // r1 Layer::releasePreviousBuffer and setTransactionCompletedListeners:
    // the producer still needs its buffers and completion callbacks when a
    // hidden layer is never latched. An offered frame must finish first.
    pub(super) fn release_hidden(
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
    fn release_queued(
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

    pub(super) fn awaiting_receipt(&self) -> bool {
        self.in_flight.is_some()
    }

    /// An Activity that returns draws its first frame with the size it had.
    /// The window authority bounded that size, so the whole extent is known.
    fn admit_extent(&mut self, shown: [i32; 2], whole: [i32; 2]) {
        if self.previous.is_none()
            && self.in_flight.is_none()
            && self.full == shown
            && (0..2).all(|i| shown[i] <= whole[i])
        {
            self.full = whole;
        }
    }

    /// The window authority laid this window out with `extent`.
    pub(super) fn authorize(&mut self, extent: [i32; 2]) {
        // No more than the buffers that a client has.
        const MOST: usize = 4;
        if self.authorized.back() != Some(&extent) {
            self.authorized.push_back(extent);
            if self.authorized.len() > MOST {
                self.authorized.pop_front();
            }
        }
    }

    fn may_draw(&self, size: [i32; 2]) -> bool {
        size == self.displayed || self.requested == Some(size) || self.authorized.contains(&size)
    }

    /// Whether the app may start drawing with another size.
    fn can_resize(&self) -> bool {
        self.presented_base()
            && self.requested.is_none()
            && self.gesture.is_none()
            && self.waiting.is_none()
            && !self.closing
    }

    /// The size on screen, when no other one is on its way.
    pub(super) fn settled_size(&self) -> Option<[i32; 2]> {
        (self.presented_base() && self.requested.is_none()).then_some(self.displayed)
    }

    pub(super) fn can_switch(&self) -> bool {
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
    pub(super) fn retire(self, id: scene::LayerId, died: bool) {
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
    fn rests(&self) -> bool {
        self.covered || self.closing
    }

    pub(super) fn presented_base(&self) -> bool {
        !self.closing && self.previous.is_some()
    }

    /// Whether a covered offer is exactly the one the presenter still holds.
    fn holds_offer(&self, serial: u32, panel: bool) -> bool {
        match self.in_flight {
            Some(_) => serial != 0 && serial == self.serial && self.offers_image(),
            None => serial == 0 && panel,
        }
    }

    /// The app may still draw between the finish and its last pause, so an
    /// offer can come back after the finish was sent. A repeated one holds
    /// nothing and is refused.
    fn accepts_covered(&self, serial: u32, panel: bool, finishing: bool) -> bool {
        (self.closing || finishing) && self.holds_offer(serial, panel)
    }

    fn offers_image(&self) -> bool {
        self.redraw || !self.frames.is_empty()
    }

    /// Return every buffer of a covered window to its producer. The offered
    /// frame was latched, so its commit callbacks have already been sent.
    fn discard(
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
    fn accepts_close(&self, announced: bool) -> bool {
        !self.closing && (announced || self.previous.is_some())
    }

    /// A locked Mac or a window behind others shows nothing, so the first offer
    /// never gets its receipt. Once something was on screen, the window closes
    /// with [`CLOSE`] and this is refused.
    fn accepts_unseen(&self, serial: u32, announced: bool) -> bool {
        !self.closing
            && !announced
            && self.previous.is_none()
            && self.in_flight.is_some()
            && self.holds_offer(serial, false)
    }

    fn ready_to_finish(&self) -> bool {
        self.closing && !self.finish_sent && self.frames.is_empty() && self.in_flight.is_none()
    }

    pub(super) fn input_deadline(&self) -> Option<std::time::Instant> {
        self.waiting.map(|input| input.until)
    }

    pub(super) fn new(frame: &Frame, local: bool, uid: u32) -> Self {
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

    pub(super) fn enable_backpressure(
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

    pub(super) fn check(&self, frame: &Frame) -> io::Result<()> {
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

    pub(super) fn owns_cache(&self, uid: u32, listener: u32, buffer: u64) -> bool {
        self.owner == (uid, (buffer >> 32) as u32)
            && self.listener == listener
            && self.cache.contains_key(&buffer)
    }

    pub(super) fn evict(&mut self, uid: u32, listener: u32, buffer: u64) -> bool {
        // Only release the cache reference. The pending queue and Metal
        // own independent references through the final presentation.
        self.owns_cache(uid, listener, buffer) && self.cache.remove(&buffer).is_some()
    }

    pub(super) fn cached(&self, id: u64) -> Option<(i32, [i32; 2], i32)> {
        self.cache
            .get(&id)
            .map(|entry| (self.generation, entry.size, entry.format))
    }

    #[cfg(test)]
    fn enqueue(&mut self, frame: Frame, source: Option<&File>) -> io::Result<Vec<Frame>> {
        self.enqueue_charged(frame, source, None, |_, _| Ok(None))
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

    pub(super) fn enqueue_charged(
        &mut self,
        mut frame: Frame,
        source: Option<&File>,
        mut credit: Credit,
        resolve: impl FnOnce(&Frame, &File) -> io::Result<Option<Arc<super::SharedSlot>>>,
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
    fn unreturned(&self) -> impl Iterator<Item = &Frame> {
        let returned =
            usize::from(self.returned) + self.ahead.iter().filter(|next| next.returned).count();
        self.frames.iter().skip(returned).map(|(frame, _)| frame)
    }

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
    fn mark_read(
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

    /// Images that only changed an app layer took no frame of this queue.
    fn frames_ahead(&self) -> usize {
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
    fn takes_layers(&self) -> bool {
        self.takes_more() && self.redraw && self.composed && self.frames.is_empty()
    }

    /// Whether the next frame of the window can go too.
    fn takes_next(&self, shared: impl Fn(&Frame) -> bool) -> bool {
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

    fn confirm_frame(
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
    fn sent(&mut self, serial: u32, latch: i64, next: bool) {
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
    fn drain_receipt(&mut self, endpoint: &mut UnixStream) -> io::Result<Option<i64>> {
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

    fn receipt(&mut self, socket: &mut UnixStream) -> io::Result<Option<i64>> {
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
pub(super) fn release(frame: &Frame) -> Parcel {
    release_id(frame.buffer, frame.number)
}

pub(super) fn release_id(buffer: u64, number: i64) -> Parcel {
    let mut w = Writer::default();
    w.interface("android.gui.ITransactionComposerListener");
    w.i32(1).i64(buffer as i64).i64(number);
    w.i32(4).i32(0).i32(0);
    w.i32(super::super::vsync::max_acquired_buffers(Refresh::DEFAULT));
    Parcel::new(w.bytes, Vec::new())
}

fn now() -> io::Result<i64> {
    let (seconds, nanos) = clock_time(Clock::Monotonic)?;
    Ok(seconds * 1_000_000_000 + nanos)
}

enum DrainProgress {
    Waiting,
    Confirmed(Option<scene::LayerId>),
    Complete,
}

/// Finish the old presentation on its own serials. The base remains held
/// while the presenter still needs it to draw the modal removal.
fn drain_offer(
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
fn discard_producer(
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

/// AET-152 interaction timeline on the guest CLOCK_MONOTONIC, the clock of
/// FrameworkProbe and the presenter's calibration line. Audit builds only.
#[cfg(feature = "counter-audit")]
pub(super) fn timing(stage: &str, layer: scene::LayerId, key: (&str, i64), at: Option<i64>) {
    if let Some(ns) = at.or_else(|| now().ok()) {
        eprintln!(
            "surfaceflinger: timing {stage} layer={} {}={} ns={ns}",
            layer.sequence(),
            key.0,
            key.1
        );
    }
}

#[cfg(not(feature = "counter-audit"))]
#[inline(always)]
pub(super) fn timing(_: &str, _: scene::LayerId, _: (&str, i64), _: Option<i64>) {}

// Android 15 r1 ITransactionCompletedListener.cpp. NO_FENCE is represented
// by an absent fence after synchronous completion. The *previous* buffer is
// named here only when it was not already released at the successor's latch.
pub(super) fn stats(
    layer: scene::LayerId,
    frame: &Frame,
    previous: Option<(u64, i64)>,
    release: bool,
    latch: i64,
    commit: bool,
) -> Option<Parcel> {
    let mut ids = frame
        .callbacks
        .iter()
        .filter(|(_, kind)| *kind == i32::from(commit))
        .peekable();
    ids.peek()?;
    let mut w = Writer::default();
    let mut offsets = Vec::new();
    w.interface("android.gui.ITransactionComposerListener");
    w.i32(1).i32(1).i32(1);
    w.counted(ids, |w, &(id, kind)| {
        w.i32(1).i64(id).i32(kind);
    });
    w.i64(latch).i32(0).i32(1).i32(1);
    push_binder(&mut w, &mut offsets, layer.binder());
    let (buffer, number) = previous.unwrap_or_default();
    // The previous number is also sent independently of the release pair.
    let (released_buffer, released_number) = if release && !commit {
        (buffer as i64, number)
    } else {
        (0, 0)
    };
    let period = Refresh::DEFAULT.period();
    w.i32(0)
        .i64(-1)
        .i32(0)
        .i32(0)
        .i32(super::super::vsync::max_acquired_buffers(Refresh::DEFAULT))
        .i32(1)
        .i64(frame.number)
        .i64(number)
        .i32(0)
        .i64(0)
        .i64(period)
        .i64(period)
        .i64(latch)
        .i64(0)
        .i32(0)
        .i32(1)
        .i64(released_buffer)
        .i64(released_number);
    Some(Parcel::new(w.bytes, offsets))
}

/// One base image for the interactive presenter, with its explicit extent
/// even for legacy sizes. The receipt names the session serial in the low
/// word. Android callbacks keep the frame number.
fn offer(
    endpoint: &mut UnixStream,
    file: &File,
    producer: u32,
    [w, h]: [i32; 2],
    serial: u32,
) -> io::Result<()> {
    unix_rights::send_marked_file(endpoint.as_fd(), file)?;
    endpoint.write_all(&producer.to_le_bytes())?;
    let wire = (1i64 << 61) | (i64::from(w) << 48) | (i64::from(h) << 32) | i64::from(serial);
    endpoint.write_all(&wire.to_le_bytes())
}

/// The pixels of a frame, wherever they are. A buffer that only names its
/// picture is never handed on as one.
pub(super) fn readable(frame: &Frame, file: &Arc<File>) -> io::Result<Arc<File>> {
    match &frame.slot {
        Some(slot) => slot.pixels(frame.stride),
        None => Ok(Arc::clone(file)),
    }
}

/// Tells the producers of app layers. One that is gone keeps nobody else from
/// going on.
fn answer(
    messages: Vec<super::app_layers::Message>,
    mut send: impl FnMut(u32, u32, Parcel) -> io::Result<()>,
) {
    for (listener, code, parcel) in messages {
        if let Err(error) = send(listener, code, parcel) {
            eprintln!("surfaceflinger: app layer callback failed {error}");
        }
    }
}

fn show_whole(
    endpoint: &mut UnixStream,
    whole: &Whole,
    producer: u32,
    serial: u32,
    asked: &mut bool,
) -> io::Result<()> {
    #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
    let send = |endpoint: &mut UnixStream, [w, h]: [i32; 2], scene: &[u8]| {
        let wire = (1i64 << 61) | (i64::from(w) << 48) | (i64::from(h) << 32) | i64::from(serial);
        let mut packet = vec![6];
        packet.extend(producer.to_le_bytes());
        packet.extend(wire.to_le_bytes());
        packet.extend(scene);
        endpoint.write_all(&packet)
    };
    match whole {
        Whole::Image(image) => show(endpoint, image, producer, serial),
        // The window prepares while this process mixes, so no frame waits for
        // it. One that cannot never answers, and nothing changes.
        #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
        Whole::Mixed(image) => {
            if !*asked {
                send(endpoint, image.size, &[0; 4])?;
                *asked = true;
            }
            show(endpoint, image, producer, serial)
        }
        #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
        Whole::Scene(size, scene) => send(endpoint, *size, scene),
    }
}

/// Offers a base image from where it is.
fn show(endpoint: &mut UnixStream, image: &Image, producer: u32, serial: u32) -> io::Result<()> {
    #[cfg(all(target_os = "macos", feature = "keystore"))]
    if let Some(slot) = &image.slot {
        return offer_iosurface(endpoint, producer, image.size, serial, slot.meta());
    }
    offer(endpoint, &image.file, producer, image.size, serial)
}

#[cfg(all(target_os = "macos", feature = "keystore"))]
fn offer_iosurface(
    endpoint: &mut UnixStream,
    producer: u32,
    [w, h]: [i32; 2],
    serial: u32,
    meta: crate::platforms::iosurface_hub::SlotMeta,
) -> io::Result<()> {
    let mut pkt = [0u8; 37];
    pkt[0] = 5;
    pkt[1..5].copy_from_slice(&producer.to_le_bytes());
    let wire = (1i64 << 61) | (i64::from(w) << 48) | (i64::from(h) << 32) | i64::from(serial);
    pkt[5..13].copy_from_slice(&wire.to_le_bytes());
    pkt[13..21].copy_from_slice(&meta.token.to_le_bytes());
    pkt[21..25].copy_from_slice(&meta.slot.to_le_bytes());
    pkt[25..29].copy_from_slice(&meta.generation.to_le_bytes());
    pkt[29..33].copy_from_slice(&meta.bytes_per_row.to_le_bytes());
    pkt[33..37].copy_from_slice(&meta.opaque.to_le_bytes());
    endpoint.write_all(&pkt)
}

/// The shape of the video on screen for the window of the Mac, or zeros to
/// give back its own. It carries no image and has no receipt.
fn shape(endpoint: &mut UnixStream, producer: u32, [w, h]: [i32; 2]) -> io::Result<()> {
    eprintln!("surfaceflinger: picture producer={producer} shape={w}x{h}");
    endpoint.write_all(&[4])?;
    endpoint.write_all(&producer.to_le_bytes())?;
    let wire = 1i64 << 32 | i64::from(w) << 16 | i64::from(h);
    endpoint.write_all(&wire.to_le_bytes())
}

// CPU Canvas RGBA is premultiplied. Over the hosted display's black
// wallpaper the output RGB is exactly the stored RGB. This does not apply
// to translucent windows over another app or to modal surfaces.
fn base_format(format: i32, flags: Option<i32>) -> bool {
    const FLAG_SHOW_WALLPAPER: i32 = 0x0010_0000;
    format == 2 || (format == 1 && flags.is_some_and(|v| v & FLAG_SHOW_WALLPAPER != 0))
}

#[test]
fn rgba_base_requires_the_wallpaper_contract() {
    assert!(base_format(2, None));
    assert!(!base_format(1, None));
    assert!(!base_format(1, Some(0)));
    assert!(!base_format(3, Some(0x0010_0000)));
    assert!(base_format(1, Some(0x0010_0100)));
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

    pub(super) fn present_visible(&mut self) {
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
        // Nothing is drawn over the window or about to change its size.
        let plain = self.wanted.is_none_or(|extent| extent == queue.displayed)
            && self.panel.absent()
            && !app.is(VisualFixture::Input)
            && !scene.has_other_surface(id)
            && scene.dialog(window).is_none()
            && scene.overlays(window).next().is_none();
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
                    let early = plain && queue.pace.slow();
                    queue.mark_read(serial, early && !scene.has_children(id), send)?;
                    if early {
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
        let next = plain
            && if scene.has_children(id) {
                queue.takes_layers()
                    && self.app_layers.dirty()
                    && queue.shown.as_ref().is_some_and(|image| {
                        self.app_layers
                            .next_is_picture(id, &scene.app_tree(id), image)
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
                let top = scene.dialog(window).map_or(window, |(w, _)| w);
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
        let children = events.is_some() && scene.has_children(id);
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
                let tree = scene.app_tree(id);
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
                ((frame.stride * frame.height * 4) as u64).next_multiple_of(16384),
            )?
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let serial = next_serial(self.last_serial, frame.number)?;
        let image = Image::new(frame, file);
        let mut messages = Vec::new();
        if events.is_some() {
            if children {
                let tree = scene.app_tree(id);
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

/// The host wheel or trackpad at a point, in Canvas pixels: eleven signed bits
/// each for the vertical and horizontal distance, above the usual position.
/// An app multiplies a notch by 64 dp (config_verticalScrollFactor).
fn wheel(
    message: i64,
    display: DisplayConfiguration,
    full: [i32; 2],
    displayed: [i32; 2],
    time: i64,
) -> Option<Event> {
    let bits = message as u64;
    if bits >> 62 != 2 {
        return None;
    }
    let distance = |shift: u32| (((bits >> shift) as i64) << 53 >> 53) as f32;
    let notch = 64. * display.density_dpi as f32 / 160.;
    let scroll = [distance(40) / notch, distance(51) / notch];
    if scroll == [0.; 2] {
        return None;
    }
    let [x, y] = [0, 1].map(|i| {
        let screen = [display.width, display.height][i];
        let at = ((bits >> (16 * i)) & 65535) as i64;
        ((at * i64::from(displayed[i]) / i64::from(full[i]) * i64::from(screen)) >> 16) as u32
    });
    Some(Event {
        action: 8,
        x,
        y,
        down_time: time,
        time,
        repeat: 0,
        scroll: Some(scroll),
    })
}

// A small hardware keyboard contract. Preserve OS shortcuts on the Mac.
// Translate scalar values and AppKit function keys only after focus validation.
fn keyboard(message: i64, pid: u32, held: &mut Keys, time: i64) -> Option<Event> {
    let bits = message as u64;
    let action = (bits >> 32) as u8;
    if pid == 0 || bits >> 40 != 1 << 23 || !matches!(action, 4..=6) || bits & 0xfffc0000 != 0 {
        return None;
    }
    let scalar = (bits & 0xffff) as u32;
    // Punctuation on the verified Android Virtual.kcm. Resolve the actual
    // AppKit character so shifted symbols follow the active host layout.
    let mut shift = ((bits >> 16) & 3) as u8;
    // Alt on Virtual.kcm: the dead keys of e, i, n, u and `, and c or s with
    // their own letter. The window sends the accent, then the plain letter.
    let alt = shift == 3
        && held.is_local()
        && matches!(scalar, 67 | 96 | 99 | 101 | 105 | 110 | 115 | 117);
    if shift > 1 && !alt && !(shift == 2 && matches!(scalar, 97 | 99 | 118 | 120)) {
        return None;
    }
    let shifted = b")!@#$%^&*(";
    let symbols = [
        (b',', b'<', 55),
        (b'.', b'>', 56),
        (b'`', b'~', 68),
        (b'-', b'_', 69),
        (b'=', b'+', 70),
        (b'[', b'{', 71),
        (b']', b'}', 72),
        (92, b'|', 73),
        (b';', b':', 74),
        (39, b'"', 75),
        (b'/', b'?', 76),
    ];
    let code = match scalar {
        65..=90 => {
            shift = 1;
            scalar - 65 + 29
        }
        97..=122 => scalar - 97 + 29,
        48..=57 => scalar - 48 + 7,
        32 => 62,
        127 => 67,
        13 => 66,
        9 => 61,
        // Escape goes back, as in the reference emulator.
        27 => 4,
        0xf700 => 19,
        0xf701 => 20,
        0xf702 => 21,
        0xf703 => 22,
        33..=126 => {
            let ch = scalar as u8;
            if let Some(index) = shifted.iter().position(|&x| x == ch) {
                shift = 1;
                7 + index as u32
            } else {
                let &(_, upper, code) = symbols.iter().find(|&&(a, b, _)| a == ch || b == ch)?;
                if ch == upper {
                    shift = 1;
                }
                code
            }
        }
        _ => return None,
    };
    if alt {
        shift = if scalar == 67 { 4 } else { 3 };
    }
    let (down_time, repeat) = if action == 6 {
        held.repeat(code)?
    } else {
        (held.transition(code, action == 4, time)?, 0)
    };
    Some(Event {
        action: if action == 6 { 4 } else { action },
        x: code,
        y: u32::from(shift),
        down_time,
        time,
        repeat,
        scroll: None,
    })
}

#[test]
fn punctuation_uses_the_virtual_key_map() {
    for (scalar, code, shift) in [
        (33, 8, 1),
        (59, 74, 0),
        (39, 75, 0),
        (34, 75, 1),
        (58, 74, 1),
        (63, 76, 1),
        (64, 9, 1),
        (27, 4, 0),
    ] {
        let packet = keyboard(i64::MIN | (4 << 32) | scalar, 1, &mut Keys::Remote(0), 0)
            .unwrap()
            .packet(1);
        assert_eq!((packet[8], packet[12]), (code, shift));
    }
}

#[test]
fn keyboard_requires_ordered_key_pairs_and_preserves_shift() {
    let mut held = Keys::Remote(0);
    let down = i64::MIN | (4 << 32) | (1 << 16) | 0xf702;
    let up = down | (1 << 32);
    assert!(keyboard(up, 1, &mut held, 0).is_none());
    assert_eq!(
        keyboard(down, 1, &mut held, 0).unwrap().packet(1)[5..],
        [0, 0, 0, 21, 0, 0, 0, 1]
    );
    assert!(keyboard(down, 1, &mut held, 0).is_none());
    assert!(keyboard(up, 1, &mut held, 0).is_some());
    assert!(matches!(held, Keys::Remote(0)));
    assert!(keyboard(down | (1 << 22), 1, &mut held, 0).is_none());
}

// The native window supplies normalized Q16 coordinates. The compositor
// owns the authorized display bounds. The Android dispatcher performs the
// transform from logical display pixels into the app's buffer space.
fn gesture(
    message: i64,
    pid: u32,
    display: DisplayConfiguration,
    region: [i32; 4],
    active: &mut Option<i64>,
    time: i64,
) -> Option<Event> {
    let bits = message as u64;
    if bits >> 40 != 1 << 23 || pid == 0 {
        return None;
    }
    let action = (bits >> 32) as u8;
    let x = (((bits & 65535) * u64::from(display.width)) >> 16) as i32;
    let y = ((((bits >> 16) & 65535) * u64::from(display.height)) >> 16) as i32;
    if action > 3
        || (action == 0) == active.is_some()
        || !(region[0]..region[2]).contains(&x)
        || !(region[1]..region[3]).contains(&y)
    {
        return None;
    }
    let down_time = active.unwrap_or(time);
    *active = matches!(action, 0 | 2).then_some(down_time);
    Some(Event {
        action,
        x: x as u32,
        y: y as u32,
        down_time,
        time,
        repeat: 0,
        scroll: None,
    })
}

#[test]
fn coordinates_and_order_are_scoped_to_the_authorized_region() {
    let display = DisplayConfiguration::new(1080, 2400, 420).unwrap();
    let full = [0, 0, 1080, 2400];
    let mut active = None;
    let center = i64::MIN | 0x80008000;
    assert!(gesture(center, 7, display, [0, 0, 1, 1], &mut active, 0).is_none());
    let down = gesture(center, 7, display, full, &mut active, 0)
        .unwrap()
        .packet(7);
    assert_eq!(down[5..9], 540_i32.to_be_bytes());
    assert_eq!(down[9..], 1200_i32.to_be_bytes());
    assert!(gesture(center, 7, display, full, &mut active, 0).is_none());
    assert!(gesture(center | (3 << 32), 7, display, full, &mut active, 0).is_some());
    assert!(active.is_none());
    assert!(gesture(center | (1 << 32), 7, display, full, &mut active, 0).is_none());
}

#[test]
fn normalized_touches_use_display_coordinates_before_region_checks() {
    for (w, h) in [(1360, 768), (721, 1281), (16384, 16384)] {
        let display = DisplayConfiguration::new(w, h, 240).unwrap();
        let mut active = None;
        let (x, y) = ((w / 2) as i32, (h / 2) as i32);
        let center = i64::MIN | 0x80008000;
        assert!(gesture(center, 17, display, [0, 0, x, y], &mut active, 0).is_none());
        assert!(active.is_none());
        let region = [x, y, w as i32, h as i32];
        let down = gesture(center, 17, display, region, &mut active, 0)
            .unwrap()
            .packet(17);
        assert_eq!(down[5..9], x.to_be_bytes());
        assert_eq!(down[9..], y.to_be_bytes());
        let up = gesture(
            i64::MIN | (1 << 32) | 0xffff_ffff,
            17,
            display,
            region,
            &mut active,
            0,
        )
        .unwrap()
        .packet(17);
        assert_eq!(up[5..9], (w - 1).to_be_bytes());
        assert_eq!(up[9..], (h - 1).to_be_bytes());
        assert!(active.is_none());
    }
}

#[test]
fn resize_in_the_scene_publication_turn_waits_for_its_own_ack() {
    let display = DisplayConfiguration::new(1080, 2400, 420).unwrap();
    let old = WindowList::default();
    let current = WindowList::default();
    let mut listeners = BTreeMap::from([(
        1,
        Listener {
            id: 1,
            pid: 7,
            sent: Some((Some(display), old, 3)),
            offered: None,
        },
    )]);
    let check = |listeners: &BTreeMap<u32, Listener>, expected| {
        admission(listeners, display, &current, expected)
    };
    // Acknowledgement 3 never covers the new Arc, even for equal regions.
    assert_eq!(check(&listeners, None), Admission::Refused);
    let listener = listeners.get_mut(&1).unwrap();
    listener.sent = Some((Some(display), current.clone(), 4));
    listener.offered = Some(4);
    assert_eq!(check(&listeners, None), Admission::Await(4));
    assert_eq!(check(&listeners, Some(3)), Admission::Refused);
    listeners.get_mut(&1).unwrap().offered = None;
    assert_eq!(check(&listeners, Some(4)), Admission::Ready);
    assert_eq!(check(&listeners, Some(3)), Admission::Refused);
}

#[test]
fn input_waits_only_for_the_exact_scene_and_listener_update() {
    let display = DisplayConfiguration::new(1080, 2400, 420).unwrap();
    let windows = WindowList::default();
    let mut listeners = BTreeMap::new();
    listeners.insert(
        7,
        Listener {
            id: 1,
            pid: 7,
            offered: Some(8),
            sent: Some((Some(display), windows.clone(), 8)),
        },
    );
    assert_eq!(
        admission(&listeners, display, &windows, None),
        Admission::Await(8)
    );
    assert_eq!(
        admission(&listeners, display, &windows, Some(8)),
        Admission::Await(8)
    );
    listeners.get_mut(&7).unwrap().offered = None;
    assert_eq!(
        admission(&listeners, display, &windows, Some(8)),
        Admission::Ready
    );
    assert_eq!(
        admission(&listeners, display, &WindowList::default(), Some(8)),
        Admission::Refused
    );
    assert_eq!(
        admission(&listeners, display, &windows, Some(7)),
        Admission::Refused
    );
    listeners.clear();
    assert_eq!(
        admission(&listeners, display, &windows, Some(8)),
        Admission::Refused
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) const UID: u32 = 10009;

    pub(super) fn frame(buffer: u64, number: i64) -> Frame {
        Frame {
            listener: 12,
            callbacks: vec![(number, 0)],
            width: 1200,
            height: 2667,
            stride: 1200,
            format: 2,
            dataspace: 0,
            buffer,
            generation: 7,
            producer_id: 1,
            number,
            crop: [0; 4],
            destination: [0, 0, 1200, 2667],
            slot: None,
        }
    }

    #[test]
    fn local_dialog_reuses_only_its_original_rgba_allocation() {
        let file = File::open("/dev/null").unwrap();
        let rgba = Frame {
            format: 1,
            ..frame(5, 1)
        };
        let mut local = Queue::new(&rgba, true, UID);
        let mut remote = Queue::new(&rgba, false, UID);
        remote
            .enqueue(
                Frame {
                    format: 1,
                    ..frame(5, 1)
                },
                Some(&file),
            )
            .unwrap();
        // The system server's windows reuse theirs by the same rules.
        assert_eq!(remote.cached(5), Some((7, remote.displayed, 1)));
        local.enqueue(rgba, Some(&file)).unwrap();
        let (_, first) = local.frames.pop_front().unwrap();
        assert_eq!(local.cached(5), Some((7, local.displayed, 1)));
        assert!(local.enqueue(frame(5, 2), None).is_err());
        assert!(
            local
                .enqueue(
                    Frame {
                        format: 1,
                        generation: 8,
                        ..frame(5, 2)
                    },
                    None
                )
                .is_err()
        );
        local
            .enqueue(
                Frame {
                    format: 1,
                    ..frame(5, 2)
                },
                None,
            )
            .unwrap();
        assert!(!local.evict(UID, 13, 5));
        assert!(local.evict(UID, 12, 5));
        assert_eq!(local.cached(5), None);
        assert!(Arc::ptr_eq(&first, &local.frames[0].1));
    }

    #[test]
    fn rgba_cache_preserves_remote_input_and_buffer_ownership() {
        let file = File::open("/dev/null").unwrap();
        let rgba = |id, number| Frame {
            format: 1,
            ..frame(id, number)
        };
        let mut managed = Queue::new(&rgba(5, 1), false, UID);
        assert!(matches!(managed.keys, Keys::Remote(_)));
        managed.enqueue(rgba(5, 1), Some(&file)).unwrap();
        let (_, original) = managed.frames.pop_front().unwrap();
        managed.previous = Some((5, 1));
        assert_eq!(managed.cached(5), Some((7, managed.displayed, 1)));
        assert!(managed.enqueue(rgba(5, 2), None).is_err());
        managed.released = true;
        assert!(
            managed
                .enqueue(
                    Frame {
                        generation: 8,
                        ..rgba(5, 2)
                    },
                    None
                )
                .is_err()
        );
        assert!(
            managed
                .enqueue(
                    Frame {
                        listener: 13,
                        ..rgba(5, 2)
                    },
                    None
                )
                .is_err()
        );
        assert!(managed.enqueue(rgba((1 << 32) | 5, 2), None).is_err());
        assert!(managed.enqueue(rgba(6, 2), None).is_err());
        managed.enqueue(rgba(5, 2), None).unwrap();
        assert!(Arc::ptr_eq(&original, &managed.frames[0].1));
        assert!(managed.enqueue(rgba(5, 3), None).is_err());
    }

    #[test]
    fn only_a_held_presented_base_can_supply_the_modal_opening() {
        let id = (84_u64 << 32) | 1;
        let mut q = Queue::new(&frame(id, 1), true, UID);
        let file = File::open("/dev/null").unwrap();
        q.enqueue(frame(id, 1), Some(&file)).unwrap();
        assert!(q.modal_base(84, true).is_err());
        q.frames.pop_front();
        q.previous = Some((id, 1));
        q.serial = 15;
        assert!(q.modal_base(83, true).is_err());
        let (frame, base) = q.modal_base(84, true).unwrap();
        assert_eq!(frame, 15);
        assert!(Arc::ptr_eq(&base.unwrap(), &q.cache[&id].file));
        q.in_flight = Some(7);
        assert!(q.modal_base(84, true).is_err());
        q.in_flight = None;
        q.released = true;
        assert!(q.modal_base(84, false).is_err());
        q.released = false;
        assert!(q.evict(UID, 12, id));
        assert!(q.modal_base(84, true).is_err());
        assert!(q.modal_base(84, false).unwrap().1.is_none());
    }

    #[test]
    fn resize_is_scoped_and_eviction_preserves_in_flight_ownership() {
        let packet = |w: i64, h: i64| i64::MIN | (8 << 32) | (h << 16) | w;
        let full = [1200, 2667];
        assert!(resize(packet(1200, 1200), 0, full).is_none());
        assert!(resize(packet(1201, 1200), 1, full).is_none());
        assert!(resize(packet(1200, 239), 1, full).is_none());
        assert!(resize(packet(1200, 750) | (1 << 44), 1, full).is_none());
        // Without compatibility scaling the whole extent is the display's.
        assert!(resize(packet(1200, 750), 1, [1080, 2400]).is_none());
        assert!(resize(packet(1080, 2400), 1, [1080, 2400]).is_some());
        let (size, _) = resize(packet(1200, 750), 1, full).unwrap();
        let mut q = Queue::new(&frame(1, 1), false, UID);
        let file = File::open("/dev/null").unwrap();
        let landscape = || Frame {
            height: 750,
            destination: [0, 0, 1200, 750],
            ..frame(2, 2)
        };
        q.enqueue(frame(1, 1), Some(&file)).unwrap();
        assert!(q.enqueue(landscape(), Some(&file)).is_err());
        q.authorize([1200, 760]);
        assert!(q.enqueue(landscape(), Some(&file)).is_err());
        q.dialog = true;
        q.enqueue(landscape(), Some(&file)).unwrap();
        assert!(q.cached(2).is_some());
        let mut q = Queue::new(&frame(1, 1), false, UID);
        q.enqueue(frame(1, 1), Some(&file)).unwrap();
        q.requested = Some(size);
        q.enqueue(landscape(), Some(&file)).unwrap();
        assert_eq!(q.full, full, "the first frame is the whole extent");
        assert_eq!(q.cached(1), Some((7, full, 2)));
        assert_eq!(q.cached(2), Some((7, size, 2)));
        assert!(!q.evict(UID, 13, 1));
        assert!(q.evict(UID, 12, 1));
        assert_eq!(q.cached(1), None);
        assert!(!q.evict(UID, 12, 1));
        assert!(q.frames[0].1.metadata().is_ok());
        q.frames.clear();
        assert!(q.enqueue(frame(2, 3), None).is_err());
    }

    #[test]
    fn allocation_owns_one_descriptor_until_last_frame_retires() {
        let mut q = Queue::new(&frame(7, 1), false, UID);
        let reader = File::open("/dev/null").unwrap();
        q.enqueue(frame(7, 1), Some(&reader)).unwrap();
        drop(reader);
        let file = Arc::downgrade(&q.cache[&7].file);
        assert!(Arc::ptr_eq(&q.frames[0].1, &q.cache[&7].file));
        q.frames.clear();
        q.previous = Some((8, 2));
        q.enqueue(frame(7, 3), None).unwrap();
        assert!(Arc::ptr_eq(&q.frames[0].1, &q.cache[&7].file));
        assert!(q.evict(UID, q.listener, 7));
        assert!(q.frames[0].1.metadata().is_ok());
        q.frames.clear();
        assert!(file.upgrade().is_none());
    }

    #[test]
    fn cache_is_local_and_cannot_reuse_a_presented_or_pending_buffer() {
        let file = File::open("/dev/null").unwrap();
        let mut q = Queue::new(&frame(7, 1), false, UID);
        q.enqueue(frame(7, 1), Some(&file)).unwrap();
        assert!(q.enqueue(frame(7, 2), None).is_err());
        q.frames.clear();
        q.previous = Some((7, 1));
        assert!(q.enqueue(frame(7, 2), None).is_err());
        q.previous = Some((8, 2));
        for f in [
            frame(7, 2),
            frame(9, 3),
            Frame {
                generation: 8,
                ..frame(7, 3)
            },
            Frame {
                listener: 44,
                ..frame(7, 3)
            },
            Frame {
                producer_id: 11,
                ..frame(7, 3)
            },
        ] {
            assert!(q.enqueue(f, None).is_err());
        }
        q.enqueue(frame(7, 3), None).unwrap();
        assert!(
            Queue::new(&frame(7, 1), false, UID)
                .enqueue(frame(7, 3), None)
                .is_err()
        );
    }

    #[test]
    fn blast_preserves_order_and_credit_until_the_receipt() {
        let file = File::open("/dev/null").unwrap();
        let first = frame(1, 1);
        let mut q = Queue::new(&first, true, UID);
        assert!(
            q.enable_backpressure(&first, [first.width + 1, first.height])
                .is_err()
        );
        assert!(!q.backpressure);
        q.enable_backpressure(&first, [first.width, first.height])
            .unwrap();
        for n in 1..=3 {
            assert!(
                q.enqueue(frame(n, n as i64), Some(&file))
                    .unwrap()
                    .is_empty()
            );
        }
        assert_eq!(
            q.check(&frame(4, 4)).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        assert_eq!(q.charges.len(), 3);
        for (i, (f, _)) in q.frames.iter().enumerate() {
            assert_eq!(f.number, i as i64 + 1);
            assert_eq!(f.callbacks, [(f.number, 0)]);
        }
    }

    #[test]
    fn only_unoffered_frames_are_superseded_and_their_callbacks_survive() {
        let file = File::open("/dev/null").unwrap();
        let mut q = Queue::new(&frame(1, 1), false, UID);
        assert!(q.enqueue(frame(1, 1), Some(&file)).unwrap().is_empty());
        assert!(q.enqueue(frame(2, 2), Some(&file)).unwrap().is_empty());
        // The front frame stays even when it has not been offered yet.
        let dropped = q.enqueue(frame(3, 3), Some(&file)).unwrap();
        assert_eq!(dropped.len(), 1);
        assert_eq!((dropped[0].buffer, dropped[0].number), (2, 2));
        assert!(dropped[0].callbacks.is_empty());
        assert!(!q.charges.contains_key(&2));
        let numbers: Vec<_> = q.frames.iter().map(|(f, _)| f.number).collect();
        assert_eq!(numbers, [1, 3]);
        assert_eq!(q.frames[1].0.callbacks, [(2, 0), (3, 0)]);
        // The released allocation may return at once; a duplicate id does not.
        q.in_flight = Some(10);
        let dropped = q
            .enqueue(
                Frame {
                    callbacks: vec![(3, 1), (4, 0)],
                    ..frame(2, 4)
                },
                None,
            )
            .unwrap();
        assert_eq!(dropped.iter().map(|f| f.number).collect::<Vec<_>>(), [3]);
        assert_eq!(q.frames[1].0.callbacks, [(2, 0), (3, 0), (4, 0)]);
        assert_eq!(q.frames[0].0.number, 1);
        assert!(q.enqueue(frame(1, 5), None).is_err());
        assert!(q.enqueue(frame(2, 5), None).is_err());
    }

    #[test]
    fn a_full_callback_set_waits_instead_of_superseding() {
        let file = File::open("/dev/null").unwrap();
        let mut q = Queue::new(&frame(1, 1), false, UID);
        q.enqueue(frame(1, 1), Some(&file)).unwrap();
        let many = |buffer, number: i64| Frame {
            callbacks: (0..20).map(|i| (number * 100 + i, 0)).collect(),
            ..frame(buffer, number)
        };
        q.enqueue(many(2, 2), Some(&file)).unwrap();
        assert!(q.enqueue(many(3, 3), Some(&file)).unwrap().is_empty());
        assert_eq!(q.frames.len(), 3);
        assert_eq!(
            q.enqueue(frame(4, 4), Some(&file)).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
    }

    #[test]
    fn a_previous_released_at_latch_can_return_but_a_held_one_cannot() {
        let mut q = Queue::new(&frame(7, 1), false, UID);
        q.enqueue(frame(7, 1), Some(&File::open("/dev/null").unwrap()))
            .unwrap();
        q.frames.clear();
        q.previous = Some((7, 1));
        assert!(q.enqueue(frame(7, 2), None).is_err());
        q.released = true;
        q.enqueue(frame(7, 2), None).unwrap();
        assert!(q.enqueue(frame(7, 3), None).is_err());
        // Ordering still follows the displayed frame.
        q.frames.clear();
        assert!(q.enqueue(frame(7, 1), None).is_err());
    }

    #[test]
    fn presentation_names_the_previous_release_only_when_still_held() {
        let layer = scene::LayerId::from_binder((1 << 32) + 5).unwrap();
        let tail = |release, commit| {
            let parcel = stats(layer, &frame(9, 3), Some((7, 2)), release, 40, commit).unwrap();
            parcel.bytes[parcel.bytes.len() - 16..].to_vec()
        };
        let named = [7i64.to_le_bytes(), 2i64.to_le_bytes()].concat();
        assert_eq!(tail(true, false), named);
        assert_eq!(tail(false, false), [0; 16]);
        let committed = Frame {
            callbacks: vec![(3, 1)],
            ..frame(9, 3)
        };
        let parcel = stats(layer, &committed, Some((7, 2)), true, 40, true).unwrap();
        assert_eq!(parcel.bytes[parcel.bytes.len() - 16..], [0; 16]);
    }

    #[test]
    fn release_parcel_matches_the_android_15_listener() {
        let parcel = release(&frame(0x0000_0042_0000_0007, 9));
        let mut expected = Writer::default();
        expected.interface("android.gui.ITransactionComposerListener");
        expected
            .i32(1)
            .i64(0x0000_0042_0000_0007)
            .i64(9)
            .i32(4)
            .i32(0)
            .i32(0);
        expected.i32(super::super::super::vsync::max_acquired_buffers(
            Refresh::DEFAULT,
        ));
        assert_eq!(parcel.bytes, expected.bytes);
        assert!(parcel.offsets.is_empty());
    }

    #[test]
    fn finish_waits_for_admitted_frames_and_is_delivered_once() {
        let mut q = Queue::new(&frame(2, 4), false, UID);
        assert!(!q.ready_to_finish());
        q.enqueue(frame(2, 4), Some(&File::open("/dev/null").unwrap()))
            .unwrap();
        q.closing = true;
        assert!(!q.ready_to_finish());
        q.in_flight = Some(12);
        q.frames.pop_front();
        assert!(!q.ready_to_finish());
        q.in_flight = None;
        assert!(q.ready_to_finish());
        q.finish_sent = true;
        assert!(!q.ready_to_finish());
    }

    #[test]
    fn a_closing_queue_releases_pending_frames_and_becomes_ready_to_finish() {
        let layer = scene::LayerId::from_binder((1 << 32) + 1).unwrap();
        let file = File::open("/dev/null").unwrap();
        let mut q = Queue::new(&frame(1, 1), true, UID);
        q.previous = Some((1, 1));
        q.released = true;
        q.enqueue(frame(2, 2), Some(&file)).unwrap();
        q.enqueue(frame(3, 3), Some(&file)).unwrap();
        q.closing = true;
        assert!(!q.ready_to_finish());
        let mut sent = Vec::new();
        q.release_queued(layer, |listener, code, p| {
            sent.push((listener, code, p.bytes.clone()));
            Ok(())
        })
        .unwrap();
        let released: Vec<_> = sent
            .iter()
            .filter(|(_, code, _)| *code == 2)
            .map(|(_, _, bytes)| bytes.clone())
            .collect();
        assert_eq!(
            released,
            [2, 3].map(|n| release(&frame(n, n as i64)).bytes.clone())
        );
        assert!(q.ready_to_finish());
        assert_eq!(q.previous, Some((1, 1)));
        assert!(q.draws_while(false) && !q.draws_while(true));
        // Frame numbers remain strictly monotonic after releasing queued buffers.
        assert!(q.check(&frame(4, 3)).is_err());
        assert!(q.check(&frame(4, 4)).is_ok());
    }

    #[test]
    fn a_covered_close_returns_each_buffer_once_without_a_presentation() {
        let layer = scene::LayerId::from_binder((1 << 32) + 1).unwrap();
        let file = File::open("/dev/null").unwrap();
        assert_eq!(covered(i64::MIN | (10 << 32) | 42), Some(42));
        for other in [CLOSE, i64::MIN | (11 << 32) | 42, (10 << 32) | 42, 42] {
            assert_eq!(covered(other), None);
        }
        let mut q = Queue::new(&frame(1, 1), true, UID);
        q.previous = Some((1, 1));
        q.released = true;
        for n in 2..=3 {
            q.enqueue(frame(n, n as i64), Some(&file)).unwrap();
        }
        assert!(!q.holds_offer(0, false) && q.holds_offer(0, true));
        q.in_flight = Some(12);
        q.serial = 42;
        assert!(q.holds_offer(42, false));
        for (serial, panel) in [(41, false), (0, false), (0, true)] {
            assert!(!q.holds_offer(serial, panel));
        }
        q.closing = true;
        assert!(!q.ready_to_finish());
        let mut sent = Vec::new();
        q.discard(layer, |listener, code, p| {
            sent.push((listener, code, p.bytes.clone()));
            Ok(())
        })
        .unwrap();
        let released: Vec<_> = sent
            .iter()
            .filter(|(_, code, _)| *code == 2)
            .map(|(_, _, bytes)| bytes.clone())
            .collect();
        assert_eq!(
            released,
            [2, 3].map(|n| release(&frame(n, n as i64)).bytes.clone())
        );
        // The display still names the last frame Metal confirmed.
        assert_eq!(q.previous, Some((1, 1)));
        assert!(q.ready_to_finish() && !q.holds_offer(42, false));
        q.discard(layer, |_, _, _| panic!("duplicate")).unwrap();
        // A late frame is accepted in order and returned without an offer,
        // before and after WMS hides the window.
        assert!(q.draws_while(false) && q.draws_while(true));
        assert!(q.check(&frame(4, 3)).is_err());
        q.enqueue(frame(4, 4), Some(&file)).unwrap();
        let mut returned = 0;
        q.release_hidden(layer, |_, code, _| {
            returned += u32::from(code == 2);
            Ok(())
        })
        .unwrap();
        assert_eq!(returned, 1);
    }

    #[test]
    fn only_a_covered_queue_draws_against_the_visibility_of_its_window() {
        let mut q = Queue::new(&frame(1, 1), true, UID);
        assert!(q.draws_while(false) && !q.draws_while(true));
        q.withdraw();
        assert!(!q.draws_while(false) && q.draws_while(true));
    }

    #[test]
    fn a_new_base_closes_before_its_first_receipt_only_after_another_was_shown() {
        let layer = scene::LayerId::from_binder((1 << 32) + 1).unwrap();
        let file = File::open("/dev/null").unwrap();
        let mut q = Queue::new(&frame(1, 1), true, UID);
        for n in 1..=2 {
            q.enqueue(frame(n, n as i64), Some(&file)).unwrap();
        }
        q.in_flight = Some(12);
        q.serial = 42;
        assert!(!q.accepts_close(false), "nothing was ever on screen");
        assert!(q.accepts_close(true));
        q.closing = true;
        assert!(!q.accepts_close(true), "a second close");
        assert!(q.holds_offer(42, false) && !q.ready_to_finish());
        let mut returned = 0;
        q.discard(layer, |_, code, _| {
            returned += u32::from(code == 2);
            Ok(())
        })
        .unwrap();
        assert_eq!((returned, q.previous), (2, None));
        assert!(q.ready_to_finish());
    }

    #[test]
    fn a_window_that_showed_nothing_closes_with_the_offer_that_it_holds() {
        let layer = scene::LayerId::from_binder((1 << 32) + 1).unwrap();
        assert_eq!(unseen(i64::MIN | (12 << 32) | 42), Some(42));
        for other in [i64::MIN | (10 << 32) | 42, (12 << 32) | 42, CLOSE, 42] {
            assert_eq!(unseen(other), None);
        }
        assert_eq!(covered(i64::MIN | (12 << 32) | 42), None);
        let file = File::open("/dev/null").unwrap();
        let queue = || {
            let mut q = Queue::new(&frame(1, 1), true, UID);
            q.enqueue(frame(1, 1), Some(&file)).unwrap();
            q
        };
        let mut q = queue();
        assert!(!q.accepts_unseen(0, false), "nothing was offered");
        q.in_flight = Some(12);
        q.serial = 42;
        assert!(!q.accepts_unseen(41, false) && !q.accepts_unseen(0, false));
        assert!(!q.accepts_unseen(42, true), "something was on screen");
        assert!(q.accepts_unseen(42, false));
        q.closing = true;
        assert!(!q.accepts_unseen(42, false), "a second close");
        let mut returned = 0;
        q.discard(layer, |_, code, _| {
            returned += u32::from(code == 2);
            Ok(())
        })
        .unwrap();
        assert!(returned == 1 && q.ready_to_finish());
        let mut q = queue();
        q.in_flight = Some(12);
        q.serial = 42;
        q.previous = Some((1, 1));
        assert!(!q.accepts_unseen(42, false), "this base was on screen");
        let (mut socket, mut presenter) = UnixStream::pair().unwrap();
        presenter
            .write_all(&(i64::MIN | (12 << 32) | 42).to_le_bytes())
            .unwrap();
        assert!(q.drain_receipt(&mut socket).is_err());
    }

    #[test]
    fn a_frame_drawn_after_the_finish_is_returned_without_another_finish() {
        let layer = scene::LayerId::from_binder((1 << 32) + 1).unwrap();
        let mut q = Queue::new(&frame(1, 1), true, UID);
        q.previous = Some((1, 1));
        q.released = true;
        assert!(!q.accepts_covered(42, false, false));
        q.closing = true;
        assert!(q.ready_to_finish());
        q.finish_sent = true;
        q.enqueue(frame(2, 2), Some(&File::open("/dev/null").unwrap()))
            .unwrap();
        q.in_flight = Some(12);
        q.serial = 42;
        assert!(q.accepts_covered(42, false, false) && !q.accepts_covered(41, false, false));
        let mut returned = 0;
        q.discard(layer, |_, code, _| {
            returned += u32::from(code == 2);
            Ok(())
        })
        .unwrap();
        assert_eq!(returned, 1);
        assert!(!q.accepts_covered(42, false, false), "returned twice");
        assert!(!q.ready_to_finish(), "a second finish");
    }

    #[test]
    fn a_covered_offer_ends_a_closing_transition_only() {
        let layer = scene::LayerId::from_binder((1 << 32) + 1).unwrap();
        let file = File::open("/dev/null").unwrap();
        for (close, serial, accepted) in [(false, 42, false), (true, 41, false), (true, 42, true)] {
            let (mut socket, mut presenter) = UnixStream::pair().unwrap();
            socket.set_nonblocking(true).unwrap();
            let mut q = Queue::new(&frame(1, 1), true, UID);
            q.previous = Some((1, 1));
            q.enqueue(frame(2, 2), Some(&file)).unwrap();
            q.in_flight = Some(12);
            q.serial = 42;
            q.withdraw();
            let mut queues = BTreeMap::from([(layer, q)]);
            let mut panel = Panel::default();
            if close {
                presenter.write_all(&CLOSE.to_le_bytes()).unwrap();
                assert!(matches!(
                    drain_offer(
                        layer,
                        &mut queues,
                        &mut panel,
                        &mut socket,
                        |_, _, _| Ok(())
                    ),
                    Ok(DrainProgress::Waiting)
                ));
            }
            presenter
                .write_all(&(i64::MIN | (10 << 32) | serial).to_le_bytes())
                .unwrap();
            let result = drain_offer(
                layer,
                &mut queues,
                &mut panel,
                &mut socket,
                |_, _, _| Ok(()),
            );
            assert_eq!(matches!(result, Ok(DrainProgress::Complete)), accepted);
            assert_eq!(result.is_err(), !accepted);
            assert_eq!(queues[&layer].awaiting_receipt(), !accepted);
        }
    }

    #[test]
    fn the_new_surface_cannot_acknowledge_the_old_offer() {
        let (mut socket, mut sender) = UnixStream::pair().unwrap();
        let mut q = Queue::new(&frame(2, 1), true, UID);
        q.enqueue(frame(2, 1), Some(&File::open("/dev/null").unwrap()))
            .unwrap();
        q.in_flight = Some(7);
        q.serial = next_serial(15, 1).unwrap();
        assert_eq!(q.serial, 16);
        for stale in [1i64, 15] {
            sender.write_all(&stale.to_le_bytes()).unwrap();
            assert!(q.receipt(&mut socket).is_err());
        }
        sender.write_all(&16i64.to_le_bytes()).unwrap();
        assert_eq!(q.receipt(&mut socket).unwrap(), Some(16));
        assert_eq!(q.frames.front().unwrap().0.number, 1);
        assert_eq!(next_serial(16, 16).unwrap(), 17);
        assert_eq!(next_serial(17, 42).unwrap(), 42);
        assert!(next_serial(u32::MAX, 1).is_err());
        q.previous = Some((2, 1));
        assert!(q.can_switch() && q.awaiting_receipt());
        sender.write_all(&i64::MIN.to_le_bytes()).unwrap();
        assert_eq!(q.drain_receipt(&mut socket).unwrap(), None);
        sender.write_all(&15i64.to_le_bytes()).unwrap();
        assert!(q.drain_receipt(&mut socket).is_err());
        sender.write_all(&16i64.to_le_bytes()).unwrap();
        assert_eq!(q.drain_receipt(&mut socket).unwrap(), Some(16));
        q.in_flight = None;
        assert!(q.can_switch());
        q.gesture = Some(1);
        assert!(!q.can_switch());
        q.gesture = None;
        // The app may pause before it draws the size it was asked for.
        q.requested = Some([1080, 1640]);
        assert!(q.can_switch() && !q.can_resize());
        q.requested = None;
        assert!(q.can_resize());
        q.filled = 1;
        assert!(!q.can_switch());
    }

    #[test]
    fn the_window_says_when_it_can_mix_and_that_is_no_receipt() {
        let mut q = animated();
        let before = (q.in_flight, q.serial);
        assert!(!q.mixes);
        assert_eq!(message(&mut q, MIXES).unwrap(), None);
        assert!(q.mixes && before == (q.in_flight, q.serial));
        // A receipt behind it is not lost.
        let (mut sender, mut socket) = UnixStream::pair().unwrap();
        for value in [MIXES, READ] {
            sender.write_all(&value.to_le_bytes()).unwrap();
        }
        assert!(q.receipt(&mut socket).is_err(), "it names no frame");
        assert_eq!(message(&mut q, CLOSE).unwrap(), Some(CLOSE));
    }

    fn message(q: &mut Queue, value: i64) -> io::Result<Option<i64>> {
        let (mut sender, mut socket) = UnixStream::pair().unwrap();
        socket.set_nonblocking(true).unwrap();
        sender.write_all(&value.to_le_bytes()).unwrap();
        q.receipt(&mut socket)
    }

    fn ahead(serial: u32) -> Ahead {
        Ahead {
            serial,
            latch: i64::from(serial) * 10,
            ..Ahead::default()
        }
    }

    /// Frame 1 is on the screen, 2 was sent, 3 and 4 wait.
    fn animated() -> Queue {
        let file = File::open("/dev/null").unwrap();
        let mut q = Queue::new(&frame(1, 1), true, UID);
        q.previous = Some((1, 1));
        q.previous_shared = true;
        for n in 2..5 {
            q.ahead.resize(n as usize - 2, ahead(0)); // nothing is replaced yet
            q.enqueue(frame(n, n as i64), Some(&file)).unwrap();
        }
        q.ahead.clear();
        q.in_flight = Some(50);
        q.serial = 5;
        q.pace.slow = u32::MAX;
        q
    }

    #[test]
    fn frames_go_ahead_only_while_the_screen_stays_slow() {
        let (one, two) = (16_500_000, 33_000_000);
        let mut pace = Pace::default();
        assert!(!pace.slow(), "nothing measured");
        // A third of the frames is slow on a fast screen, and so are spells.
        for i in 0..200 {
            pace.shown_alone(if i % 3 == 0 || i % 50 < 20 { two } else { one });
            assert!(!pace.slow(), "{i}");
        }
        let mut pace = Pace::default();
        for _ in 1..Pace::NEEDED {
            pace.shown_alone(two);
            assert!(!pace.slow());
        }
        pace.shown_alone(two);
        assert!(pace.slow());
        for stalled in [Pace::STALLED, i64::MAX, -1] {
            let before = pace.slow;
            pace.shown_alone(stalled);
            assert_eq!(pace.slow, before, "{stalled}");
        }
        pace.slow = u32::MAX;
        for _ in 0..6 {
            pace.shown_alone(one);
            assert!(pace.slow(), "a few fast ones are chance");
        }
        pace.shown_alone(one);
        assert!(!pace.slow());
        pace.slow = u32::MAX;
        for _ in 1..Pace::AGAIN {
            pace.sent_ahead();
            assert!(pace.slow());
        }
        pace.sent_ahead();
        assert_eq!((pace.slow, pace.ahead), (0, 0), "measured again");
    }

    #[test]
    fn only_a_frame_sent_alone_measures_the_screen() {
        let layer = scene::LayerId::from_binder((1 << 32) + 1).unwrap();
        let confirm = |alone: bool, ago: i64| {
            let mut q = animated();
            q.pace.slow = 0;
            q.alone = alone;
            q.in_flight = Some(now().unwrap() - ago);
            q.read = true;
            q.ahead.push_back(ahead(6));
            q.confirm_frame(layer, |_, _, _| Ok(())).unwrap();
            assert!(!q.alone, "the one after it was sent ahead");
            q.pace.slow
        };
        assert_eq!(confirm(true, 33_000_000), 1);
        assert_eq!(confirm(true, 1_000_000), 0);
        assert_eq!(confirm(false, 33_000_000), 0);
    }

    /// The numbers of the frames whose buffer went back.
    #[test]
    fn images_that_only_change_a_layer_go_ahead_of_each_other() {
        let file = File::open("/dev/null").unwrap();
        let layer = scene::LayerId::from_binder((1 << 32) + 1).unwrap();
        let running = || {
            let mut q = Queue::new(&frame(1, 1), true, UID);
            q.previous = Some((1, 1));
            q.previous_shared = true;
            q.displayed = [frame(1, 1).width, frame(1, 1).height];
            q.pace.slow = u32::MAX;
            q.sent(7, 70, false);
            (q.redraw, q.composed) = (true, true);
            q
        };
        let mut q = running();
        assert!(!q.takes_layers(), "the GPU still draws the first");
        assert_eq!(read_by_gpu(&mut q, 7), 0, "no buffer of the window");
        assert!(q.takes_layers());
        q.sent(8, 80, true);
        assert!(!q.takes_layers());
        assert_eq!(read_by_gpu(&mut q, 8), 0);
        q.sent(9, 90, true);
        assert_eq!(read_by_gpu(&mut q, 9), 0);
        assert!(!q.takes_layers(), "two wait already");
        // They leave the frames of the window alone, and each is confirmed.
        q.enqueue(frame(2, 2), Some(&file)).unwrap();
        for next in [Some(8), Some(9), None] {
            q.confirm_frame(layer, |_, _, _| panic!("of the window"))
                .unwrap();
            assert_eq!(q.in_flight.map(|_| q.serial), next);
            assert_eq!(q.redraw, next.is_some());
            assert_eq!(q.frames.len(), 1);
        }
        let cases: [fn(&mut Queue); 7] = [
            |q| q.redraw = false,
            |q| q.composed = false,
            |q| q.closing = true,
            |q| q.covered = true,
            |q| q.requested = Some([1, 1]),
            |q| q.pace = Pace::default(),
            |q| {
                let file = File::open("/dev/null").unwrap();
                q.enqueue(frame(2, 2), Some(&file)).unwrap();
            },
        ];
        for (i, change) in cases.into_iter().enumerate() {
            let mut q = running();
            read_by_gpu(&mut q, 7);
            change(&mut q);
            assert!(!q.takes_layers(), "{i}");
        }
        // A covered window forgets them all, and still knows late answers.
        let mut q = running();
        read_by_gpu(&mut q, 7);
        q.sent(8, 80, true);
        q.discard(layer, |_, _, _| Ok(())).unwrap();
        assert!(!q.awaiting_receipt() && q.ahead.is_empty() && !q.redraw);
        assert_eq!(q.forgotten, [8]);
    }

    fn read_by_gpu(q: &mut Queue, serial: u32) -> usize {
        let mut returned = 0;
        q.mark_read(serial, true, |_, code, _| {
            assert_eq!(code, 2);
            returned += 1;
            Ok(())
        })
        .unwrap();
        returned
    }

    #[test]
    fn a_next_frame_goes_only_while_nothing_needs_an_idle_queue() {
        let mut q = animated();
        assert!(!q.takes_next(|_| true), "the GPU still reads the first");
        assert_eq!(message(&mut q, READ | 5).unwrap(), Some(READ | 5));
        q.mark_read(5, false, |_, _, _| panic!("nothing can follow"))
            .unwrap();
        assert!(q.read && !q.released);
        assert_eq!(read_by_gpu(&mut q, 5), 1, "the picture before is free");
        assert!(q.awaiting_receipt(), "this is no presentation");
        assert_eq!(q.previous, Some((1, 1)));
        assert!(q.takes_next(|_| true) && !q.takes_next(|_| false));
        q.ahead.push_back(ahead(6));
        assert!(!q.takes_next(|_| true), "the GPU still reads the second");
        q.mark_read(6, false, |_, _, _| panic!("nothing can follow"))
            .unwrap();
        assert!(q.ahead[0].read && !q.returned);
        assert_eq!(read_by_gpu(&mut q, 6), 1);
        assert!(q.takes_next(|_| true));
        let refused: [fn(&mut Queue); 10] = [
            |q| q.pace = Pace::default(),
            |q| q.in_flight = None,
            |q| q.redraw = true,
            |q| q.composed = true,
            |q| q.closing = true,
            |q| q.covered = true,
            |q| q.withdraw(),
            |q| q.requested = Some([1, 1]),
            |q| q.previous = None,
            |q| q.displayed = [1, 1],
        ];
        for (i, refuse) in refused.into_iter().enumerate() {
            let mut q = animated();
            q.read = true;
            assert!(q.takes_next(|_| true));
            refuse(&mut q);
            assert!(!q.takes_next(|_| true), "case {i}");
        }
        let mut q = animated();
        q.read = true;
        q.frames[1].0.height -= 1;
        assert!(!q.takes_next(|_| true), "another size waits");
        let mut q = animated();
        q.read = true;
        for serial in [6, 7] {
            q.ahead.push_back(ahead(serial));
            read_by_gpu(&mut q, serial);
        }
        q.cache.clear();
        let file = File::open("/dev/null").unwrap();
        q.enqueue(frame(5, 5), Some(&file)).unwrap();
        assert!(!q.takes_next(|_| true), "never more than three");
    }

    #[test]
    fn frames_are_confirmed_in_order_and_each_buffer_returns_once() {
        let layer = scene::LayerId::from_binder((1 << 32) + 1).unwrap();
        let file = File::open("/dev/null").unwrap();
        let mut q = animated();
        assert_eq!(read_by_gpu(&mut q, 5), 1);
        q.ahead.push_back(ahead(6));
        // A newer frame replaces neither of the two sent.
        q.cache.clear(); // the app has three buffers, this test more
        let dropped = q.enqueue(frame(5, 5), Some(&file)).unwrap();
        assert_eq!(dropped.iter().map(|f| f.number).collect::<Vec<_>>(), [4]);
        for wrong in [6, READ | 7, READ, READ | (1 << 40) | 5] {
            assert!(message(&mut q, wrong).is_err(), "{wrong:#x}");
        }
        assert!(q.enqueue(frame(2, 6), Some(&file)).is_err(), "still read");
        assert!(message(&mut q, READ | 6).is_ok());
        assert_eq!(read_by_gpu(&mut q, 6), 1);
        assert_eq!(read_by_gpu(&mut q, 6), 0, "only once");
        assert_eq!(q.previous, Some((1, 1)), "the first is not on screen yet");
        // Its buffer comes again with another picture before that.
        q.cache.clear();
        q.enqueue(frame(2, 6), Some(&file)).unwrap();
        assert!(q.enqueue(frame(3, 7), Some(&file)).is_err(), "still read");
        let numbers: Vec<_> = q.frames.iter().map(|(f, _)| f.number).collect();
        assert_eq!(numbers, [2, 3, 6]);
        assert!(message(&mut q, 5).is_ok());
        let mut again = 0;
        let mut count = |_: u32, code: u32, _: Parcel| {
            again += usize::from(code == 2);
            Ok(())
        };
        q.confirm_frame(layer, &mut count).unwrap();
        assert_eq!((q.previous, q.released), (Some((2, 2)), true));
        assert_eq!((q.in_flight, q.serial, q.read), (Some(60), 6, true));
        assert!(!q.returned && q.ahead.is_empty() && q.charges.contains_key(&2));
        assert!(message(&mut q, 5).is_err(), "confirmed once");
        q.confirm_frame(layer, &mut count).unwrap();
        assert_eq!((q.previous, q.in_flight), (Some((3, 3)), None));
        assert!(!q.released);
        assert_eq!(again, 0);
    }

    #[test]
    fn a_covered_window_returns_each_buffer_and_tolerates_late_answers() {
        let layer = scene::LayerId::from_binder((1 << 32) + 1).unwrap();
        let mut q = animated();
        q.ahead.push_back(ahead(6));
        assert_eq!(read_by_gpu(&mut q, 6), 1);
        q.ahead.push_back(ahead(7));
        q.closing = true;
        assert!(q.holds_offer(5, false) && !q.holds_offer(6, false));
        // Their commit was announced when they were sent.
        for (frame, _) in &mut q.frames {
            frame.callbacks = vec![(9, 1)];
        }
        let mut sent = Vec::new();
        q.discard(layer, |_, code, _| {
            sent.push(code);
            Ok(())
        })
        .unwrap();
        // Frames 3 and 4, and the one on the screen. Frame 2 went before.
        assert_eq!(sent, [2, 2, 2]);
        assert!(q.frames.is_empty() && !q.awaiting_receipt() && q.ahead.is_empty());
        assert_eq!(q.forgotten, [6, 7]);
        assert!(message(&mut q, READ | 6).is_ok() && message(&mut q, 7).is_ok());
        assert!(message(&mut q, READ | 5).is_err() && message(&mut q, 5).is_err());
    }

    /// A size asked of the window that left, applied to the one that came.
    #[test]
    fn a_window_draws_the_size_its_authority_gave_it_unasked() {
        let file = File::open("/dev/null").unwrap();
        let mut q = Queue::new(&frame(1, 1), true, UID);
        q.enqueue(frame(1, 1), Some(&file)).unwrap();
        let small = || Frame {
            height: 750,
            destination: [0, 0, 1200, 750],
            ..frame(2, 2)
        };
        assert!(q.enqueue(small(), Some(&file)).is_err());
        q.authorize([1200, 750]);
        q.enqueue(small(), Some(&file)).unwrap();
        // The next layout does not take back a frame already queued.
        q.authorize([1200, 800]);
        assert!(q.may_draw([1200, 750]) && !q.may_draw([1200, 760]));
        for height in [810, 820, 830] {
            q.authorize([1200, height]);
        }
        assert!(!q.may_draw([1200, 750]));
    }

    #[test]
    fn only_the_first_frame_of_a_returning_base_may_be_smaller() {
        let whole = [1200, 2800];
        let mut q = Queue::new(&frame(1, 1), true, UID);
        let first = q.full;
        q.admit_extent([first[0] - 1, first[1]], whole);
        assert_eq!(q.full, first, "not the size the authority recorded");
        q.admit_extent(first, [first[0] - 1, first[1]]);
        assert_eq!(q.full, first, "larger than the whole extent");
        q.previous = Some((1, 1));
        q.admit_extent(first, whole);
        assert_eq!(q.full, first, "already presented");
        q.previous = None;
        q.admit_extent(first, whole);
        assert_eq!((q.full, q.displayed), (whole, first));
    }

    #[test]
    fn hidden_frames_release_once_without_a_display_receipt_or_replay() {
        let layer = scene::LayerId::from_binder((1 << 32) + 1).unwrap();
        let file = File::open("/dev/null").unwrap();
        let mut q = Queue::new(&frame(1, 1), true, UID);
        q.previous = Some((1, 1));
        q.enqueue(frame(2, 2), Some(&file)).unwrap();
        q.enqueue(frame(3, 3), Some(&file)).unwrap();
        q.in_flight = Some(1);
        q.withdraw();
        q.release_hidden(layer, |_, _, _| panic!("must wait"))
            .unwrap();
        q.in_flight = None;
        q.frames.pop_front();
        q.previous = Some((2, 2));
        let mut sent = Vec::new();
        q.release_hidden(layer, |listener, code, p| {
            sent.push((listener, code, p));
            Ok(())
        })
        .unwrap();
        assert_eq!(sent.len(), 3);
        assert_eq!(sent[0].2.bytes, release(&frame(2, 2)).bytes);
        assert_eq!(sent[1].2.bytes, release(&frame(3, 3)).bytes);
        assert_eq!(sent[2].1, 1);
        assert_eq!(
            sent[2].2.bytes,
            stats(layer, &frame(3, 3), None, false, -1, false)
                .unwrap()
                .bytes
        );
        assert!(q.frames.is_empty() && q.released);
        assert!(q.check(&frame(3, 3)).is_err());
        assert!(q.check(&frame(3, 4)).is_ok());
        q.release_hidden(layer, |_, _, _| panic!("duplicate"))
            .unwrap();
    }

    /// The app draws on the buffer once it is back, and a window that returns
    /// without a new frame is mixed again from this image.
    #[cfg(all(target_os = "macos", feature = "keystore"))]
    #[test]
    fn a_hidden_window_keeps_its_picture_and_not_the_buffer_it_gives_back() {
        use crate::platforms::iosurface_hub::tests::{H, W, slot};
        let layer = scene::LayerId::from_binder((1 << 32) + 1).unwrap();
        let mut shown = frame(1, 1);
        (shown.width, shown.height, shown.stride) = (W, H, W);
        shown.slot = Some(slot(1).unwrap());
        let mut q = Queue::new(&shown, true, UID);
        q.previous = Some((1, 1));
        q.composed = true;
        q.shown = Some(Image::new(
            &shown,
            &std::sync::Arc::new(File::open("/dev/null").unwrap()),
        ));
        q.withdraw();
        let mut sent = 0;
        q.release_hidden(layer, |_, _, _| {
            sent += 1;
            Ok(())
        })
        .unwrap();
        assert_eq!(sent, 1);
        let kept = q.shown.unwrap();
        assert!(kept.slot.is_none());
        let bytes = (W * H * 4) as u64;
        assert!(kept.file.metadata().unwrap().len() >= bytes);
    }

    #[test]
    fn only_a_complete_matching_receipt_can_advance_the_display() {
        let (mut socket, mut sender) = UnixStream::pair().unwrap();
        socket.set_nonblocking(true).unwrap();
        let mut q = Queue::new(&frame(2, 4), false, UID);
        q.enqueue(frame(2, 4), Some(&File::open("/dev/null").unwrap()))
            .unwrap();
        sender.write_all(&4_i64.to_le_bytes()).unwrap();
        assert!(q.receipt(&mut socket).is_err());
        q.in_flight = Some(12);
        q.serial = 4;
        sender.write_all(&3_i64.to_le_bytes()).unwrap();
        assert!(q.receipt(&mut socket).is_err());
        sender.write_all(&[4]).unwrap();
        assert_eq!(q.receipt(&mut socket).unwrap(), None);
        sender.write_all(&[0; 7]).unwrap();
        assert_eq!(q.receipt(&mut socket).unwrap(), Some(4));
        drop(sender);
        crate::shared::testing::eventually(|| match q.receipt(&mut socket) {
            Ok(None) => false,
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => true,
            other => panic!("{other:?}"),
        });
    }
}

#[test]
fn accents_repeats_and_the_wheel_use_android_events() {
    use crate::android::display::input_message::Outgoing;
    let mut held = Keys::Local(BTreeMap::new());
    let message = |action: i64, bits: i64| i64::MIN | (action << 32) | bits;
    let key = |event: Event| match event.local(1., [0; 2]).unwrap() {
        Outgoing::Key(key) => key,
        other => panic!("{other:?}"),
    };
    // Alt and e is the dead acute accent. Alt, Shift and c is \u{c7}.
    for (bits, code, meta) in [(101 | (3 << 16), 33, 2), (67 | (3 << 16), 31, 3)] {
        let down = key(keyboard(message(4, bits), 1, &mut held, 5).unwrap());
        assert_eq!((down.key_code, down.meta_state), (code, meta));
        assert!(keyboard(message(5, bits), 1, &mut held, 6).is_some());
        assert!(keyboard(message(4, bits), 1, &mut Keys::Remote(0), 5).is_none());
    }
    assert!(keyboard(message(4, 98 | (3 << 16)), 1, &mut held, 5).is_none());
    // A repeat needs a held key and keeps its down time.
    assert!(keyboard(message(6, 127), 1, &mut held, 7).is_none());
    keyboard(message(4, 127), 1, &mut held, 7).unwrap();
    for (count, flags) in [(1, 0x80), (2, 0)] {
        let again = key(keyboard(message(6, 127), 1, &mut held, 9).unwrap());
        assert_eq!((again.action, again.repeat_count), (0, count));
        assert_eq!((again.flags, again.down_time), (flags, 7));
    }
    let display = DisplayConfiguration::new(1080, 2400, 420).unwrap();
    let full = [1080, 2400];
    // 168 pixels are 64 dp at 420 dpi: one notch down.
    let down = message(7, 0x80008000) | ((-168i64 & 0x7ff) << 40);
    let event = wheel(down, display, full, full, 3).unwrap();
    let Outgoing::Motion(motion) = event.local(1., [0; 2]).unwrap() else {
        panic!()
    };
    assert_eq!((motion.action, motion.origin.source), (8, 0x2002));
    // Without a cursor position r1 dispatches a mouse event to no child view.
    assert_eq!(motion.cursor, (540., 1200.));
    let coords = &motion.pointers[0].coords;
    assert_eq!((coords.get(0), coords.get(1)), (Some(540.), Some(1200.)));
    assert_eq!((coords.get(9), coords.get(10)), (Some(-1.), Some(0.)));
    assert!(wheel(message(7, 0x80008000), display, full, full, 3).is_none());
    assert!(wheel(down | (1 << 62), display, full, full, 3).is_none());
}
