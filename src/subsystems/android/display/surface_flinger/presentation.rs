//! Per-layer ownership for the signed SDK fixtures. No fence FD is admitted
//! here: the producer has already completed CPU writes. The Metal endpoint
//! reports the frame number only after the drawable is actually presented.
use super::super::vsync::Refresh;
use super::app_layers::{Image, Whole};
use super::*;

mod control;
mod coordinator;
mod events;
mod input;
mod metrics;
mod pacing;
mod panel;
mod receipts;

use control::{admission, covered, next_serial, resize, resize_packet, unseen};
#[cfg(test)]
use coordinator::base_format;
use events::{gesture, keyboard, wheel};
use metrics::{answer, now, shape, show, show_whole};
pub(super) use metrics::{readable, stats, timing};
use receipts::{discard_producer, drain_offer, read};
pub(super) use receipts::{release, release_id};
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

const CLOSE: i64 = i64::MIN | (9 << 32);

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

/// What the presenter says once the GPU is done with a frame. It proves no
/// presentation, only that nothing reads the picture before this one.
const READ: i64 = 1 << 61;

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

enum DrainProgress {
    Waiting,
    Confirmed(Option<scene::LayerId>),
    Complete,
}

impl Queue {
    #[cfg(test)]
    fn enqueue(&mut self, frame: Frame, source: Option<&File>) -> io::Result<Vec<Frame>> {
        self.enqueue_charged(frame, source, None, |_, _| Ok(None))
    }
}

#[test]
fn rgba_base_requires_the_wallpaper_contract() {
    assert!(base_format(2, None));
    assert!(!base_format(1, None));
    assert!(!base_format(1, Some(0)));
    assert!(!base_format(3, Some(0x0010_0000)));
    assert!(base_format(1, Some(0x0010_0100)));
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
    // FLAG_LONG_PRESS on the first, and FLAG_KEEP_TOUCH_MODE on both.
    for (count, flags) in [(1, 0x84), (2, 4)] {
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
