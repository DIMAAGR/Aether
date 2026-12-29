//! One sanitized datagram per event, and bounded responses from its consumer.
use super::axes::bad;
use super::*;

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

pub(super) fn field<const N: usize>(bytes: &[u8], offset: usize) -> [u8; N] {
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
