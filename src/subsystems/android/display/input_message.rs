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

fn bad() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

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
    fn bit(axis: u32) -> u64 {
        0x8000_0000_0000_0000 >> axis
    }

    /// Sets one axis; refused past r1's 64 axes or 30 values.
    pub(crate) fn set(&mut self, axis: u32, value: f32) -> io::Result<()> {
        if axis >= AXIS_LIMIT {
            return Err(bad());
        }
        let bit = Self::bit(axis);
        let index = (self.bits & !(u64::MAX >> axis)).count_ones() as usize;
        if self.bits & bit != 0 {
            self.values[index] = value;
            return Ok(());
        }
        if self.values.len() == MAX_AXES {
            return Err(bad());
        }
        self.bits |= bit;
        self.values.insert(index, value);
        Ok(())
    }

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
    Focus {
        event_id: i32,
        has_focus: bool,
    },
    #[cfg_attr(
        all(not(test), feature = "keystore"),
        expect(dead_code, reason = "G12.5 touch mode producer")
    )]
    TouchMode {
        event_id: i32,
        in_touch_mode: bool,
    },
}

struct Body(Vec<u8>);

impl Body {
    fn new(kind: u32, seq: u32, size: usize) -> Self {
        let mut bytes = vec![0; HEADER_SIZE + size];
        bytes[..4].copy_from_slice(&kind.to_le_bytes());
        bytes[4..8].copy_from_slice(&seq.to_le_bytes());
        Self(bytes)
    }

    fn put(&mut self, offset: usize, bytes: &[u8]) {
        let at = HEADER_SIZE + offset;
        self.0[at..at + bytes.len()].copy_from_slice(bytes);
    }

    fn i32(&mut self, offset: usize, value: i32) {
        self.put(offset, &value.to_le_bytes());
    }

    fn i64(&mut self, offset: usize, value: i64) {
        self.put(offset, &value.to_le_bytes());
    }

    fn f32(&mut self, offset: usize, value: f32) {
        self.put(offset, &value.to_le_bytes());
    }

    fn origin(&mut self, origin: &Origin) {
        self.i32(0, origin.event_id);
        self.i64(8, origin.event_time);
        self.i32(16, origin.device_id);
        self.i32(20, origin.source);
        self.i32(24, origin.display_id);
    }
}

impl Outgoing {
    /// The datagram for `seq`; a motion needs 1 to 16 pointers.
    pub(crate) fn encode(&self, seq: u32) -> io::Result<Vec<u8>> {
        let body = match self {
            Self::Key(key) => {
                let mut body = Body::new(KEY, seq, KEY_SIZE);
                body.origin(&key.origin);
                body.i32(60, key.action);
                body.i32(64, key.flags);
                body.i32(68, key.key_code);
                body.i32(72, key.scan_code);
                body.i32(76, key.meta_state);
                body.i32(80, key.repeat_count);
                body.i64(88, key.down_time);
                body
            }
            Self::Motion(motion) => {
                let count = motion.pointers.len();
                if count == 0 || count > MAX_POINTERS {
                    return Err(bad());
                }
                let mut body = Body::new(MOTION, seq, MOTION_SIZE + POINTER_SIZE * count);
                body.origin(&motion.origin);
                body.i32(4, count as i32);
                body.i32(60, motion.action);
                body.i32(64, motion.action_button);
                body.i32(68, motion.flags);
                body.i32(72, motion.meta_state);
                body.i32(76, motion.button_state);
                body.put(80, &[motion.classification]);
                body.i32(84, motion.edge_flags);
                body.i64(88, motion.down_time);
                for (index, term) in motion.transform.iter().enumerate() {
                    body.f32(96 + 4 * index, *term);
                }
                body.f32(120, motion.precision.0);
                body.f32(124, motion.precision.1);
                body.f32(128, motion.cursor.0);
                body.f32(132, motion.cursor.1);
                for (index, term) in motion.raw_transform.iter().enumerate() {
                    body.f32(136 + 4 * index, *term);
                }
                for (index, pointer) in motion.pointers.iter().enumerate() {
                    let at = MOTION_SIZE + POINTER_SIZE * index;
                    body.i32(at, pointer.id);
                    body.i32(at + 4, pointer.tool_type);
                    body.put(at + 8, &pointer.coords.bits.to_le_bytes());
                    for (value, axis) in pointer.coords.values.iter().zip(0..) {
                        body.f32(at + 16 + 4 * axis, *value);
                    }
                    body.put(at + 136, &[u8::from(pointer.coords.resampled)]);
                }
                body
            }
            Self::Focus {
                event_id,
                has_focus,
            } => {
                let mut body = Body::new(FOCUS, seq, FOCUS_SIZE);
                body.i32(0, *event_id);
                body.put(4, &[u8::from(*has_focus)]);
                body
            }
            Self::TouchMode {
                event_id,
                in_touch_mode,
            } => {
                let mut body = Body::new(TOUCH_MODE, seq, TOUCH_MODE_SIZE);
                body.i32(0, *event_id);
                body.put(4, &[u8::from(*in_touch_mode)]);
                body
            }
        };
        Ok(body.0)
    }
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

fn field<const N: usize>(bytes: &[u8], offset: usize) -> [u8; N] {
    let mut out = [0; N];
    out.copy_from_slice(&bytes[offset..offset + N]);
    out
}

impl Response {
    /// Reads one datagram as r1 `InputPublisher::receiveConsumerResponse`
    /// does: the size must be the type's, and a frame must be presented
    /// after its GPU work. Events, capture and drag are not an app's to
    /// send; an unknown type is refused.
    pub(crate) fn decode(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() < HEADER_SIZE {
            return Err(bad());
        }
        let kind = u32::from_le_bytes(field(bytes, 0));
        let seq = u32::from_le_bytes(field(bytes, 4));
        let body = &bytes[HEADER_SIZE..];
        match kind {
            FINISHED if body.len() == FINISHED_SIZE => Ok(Self::Finished {
                seq,
                handled: body[0] != 0,
                consume_time: i64::from_le_bytes(field(body, 8)),
            }),
            TIMELINE if body.len() == TIMELINE_SIZE => {
                let gpu_completed_time = i64::from_le_bytes(field(body, 8));
                let present_time = i64::from_le_bytes(field(body, 16));
                if present_time <= gpu_completed_time {
                    return Err(bad());
                }
                Ok(Self::Timeline {
                    event_id: i32::from_le_bytes(field(body, 0)),
                    gpu_completed_time,
                    present_time,
                })
            }
            _ => Err(bad()),
        }
    }
}

#[cfg(test)]
mod tests;
