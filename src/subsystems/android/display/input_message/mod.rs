//! r1 `InputMessage` (frameworks/native `InputTransport.h`), the datagram a
//! dispatcher and an app exchange over the window's input channel
//! (AET-169 G9.9.3b).
//!
//! - The dispatcher writes [`Outgoing`]: keys, motions, focus and touch mode.
//! - The app answers with [`Response`]: `finished` for each event and the
//!   graphics timeline of a frame.
//!
//! Each datagram carries the header and only the used part of the body, as
//! r1 `InputMessage::size` counts it; a motion carries `pointerCount`
//! pointers. Padding is zero, as r1 `InputPublisher` sanitizes it. The
//! layout is fixed by r1 `libs/input/tests/StructLayout_test.cpp`; the tests
//! repeat its offsets and sizes.
//!
//! The HMAC stays zero: r1 apps only check it through
//! `InputManager.verifyInputEvent`, which this recorte does not offer.
#![cfg_attr(
    not(any(test, feature = "keystore")),
    expect(
        dead_code,
        reason = "composed by the QuickCore regime (AET-169 G12); remove when it lands"
    )
)]
use std::io;

mod axes;
mod encoding;
#[cfg(test)]
use encoding::field;

pub(crate) const MAX_POINTERS: usize = 16;
/// r1 `PointerCoords::MAX_AXES`: how many axes one pointer carries at once.
pub(crate) const MAX_AXES: usize = 30;
const AXIS_LIMIT: u32 = 64;

const KEY: u32 = 0;
const MOTION: u32 = 1;
const FINISHED: u32 = 2;
const FOCUS: u32 = 3;
const TIMELINE: u32 = 6;
const TOUCH_MODE: u32 = 7;

const HEADER_SIZE: usize = 8;
const KEY_SIZE: usize = 96;
const MOTION_SIZE: usize = 160;
const POINTER_SIZE: usize = 144;
const FINISHED_SIZE: usize = 16;
const FOCUS_SIZE: usize = 8;
const TOUCH_MODE_SIZE: usize = 8;
const TIMELINE_SIZE: usize = 24;

/// The largest datagram: a motion with every pointer.
pub(crate) const MAX_MESSAGE: usize = HEADER_SIZE + MOTION_SIZE + POINTER_SIZE * MAX_POINTERS;
// Consumer responses use the same header but never carry motion pointers.
pub(super) const MAX_RESPONSE: usize = HEADER_SIZE
    + if FINISHED_SIZE > TIMELINE_SIZE {
        FINISHED_SIZE
    } else {
        TIMELINE_SIZE
    };

// Receivers that handle both directions allocate one full datagram. Keep
// that bound valid if a future wire revision grows a fixed-size message.
const _: () = {
    assert!(MAX_RESPONSE <= MAX_MESSAGE);
    assert!(HEADER_SIZE + KEY_SIZE <= MAX_MESSAGE);
    assert!(HEADER_SIZE + FOCUS_SIZE <= MAX_MESSAGE);
    assert!(HEADER_SIZE + TOUCH_MODE_SIZE <= MAX_MESSAGE);
};

/// What a key and a motion share, in the order r1 lays it out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Origin {
    pub(crate) event_id: i32,
    pub(crate) event_time: i64,
    pub(crate) device_id: i32,
    pub(crate) source: i32,
    pub(crate) display_id: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Key {
    pub(crate) origin: Origin,
    pub(crate) action: i32,
    pub(crate) flags: i32,
    pub(crate) key_code: i32,
    pub(crate) scan_code: i32,
    pub(crate) meta_state: i32,
    pub(crate) repeat_count: i32,
    pub(crate) down_time: i64,
}

/// r1 `PointerCoords`: the values of the set axes, by ascending axis, as
/// r1 `BitSet64` indexes them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Coords {
    bits: u64,
    values: Vec<f32>,
    pub(crate) resampled: bool,
}

impl Coords {
    #[cfg(test)]
    pub(crate) fn get(&self, axis: u32) -> Option<f32> {
        if axis >= AXIS_LIMIT || self.bits & Self::bit(axis) == 0 {
            return None;
        }
        let index = (self.bits & !(u64::MAX >> axis)).count_ones() as usize;
        Some(self.values[index])
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pointer {
    pub(crate) id: i32,
    pub(crate) tool_type: i32,
    pub(crate) coords: Coords,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Motion {
    pub(crate) origin: Origin,
    pub(crate) action: i32,
    pub(crate) action_button: i32,
    pub(crate) flags: i32,
    pub(crate) meta_state: i32,
    pub(crate) button_state: i32,
    pub(crate) classification: u8,
    pub(crate) edge_flags: i32,
    pub(crate) down_time: i64,
    /// dsdx, dtdx, dtdy, dsdy, tx, ty: window coordinates.
    pub(crate) transform: [f32; 6],
    pub(crate) precision: (f32, f32),
    pub(crate) cursor: (f32, f32),
    /// The same six terms for raw (display) coordinates.
    pub(crate) raw_transform: [f32; 6],
    pub(crate) pointers: Vec<Pointer>,
}

/// What a dispatcher sends to an app.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Outgoing {
    Key(Key),
    Motion(Motion),
    Focus { event_id: i32, has_focus: bool },
    TouchMode { event_id: i32, in_touch_mode: bool },
}

/// What an app answers on its input channel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Response {
    Finished {
        seq: u32,
        handled: bool,
        consume_time: i64,
    },
    Timeline {
        event_id: i32,
        gpu_completed_time: i64,
        present_time: i64,
    },
}

#[cfg(test)]
mod tests;
