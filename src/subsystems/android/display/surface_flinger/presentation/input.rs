//! Input admitted against the current display scene. Only the remote
//! dispatcher uses the adapter's 13-byte transport.
use super::*;
use crate::android::display::input_message::{Coords, Key, Motion, Origin, Outgoing, Pointer};

// Remote dispatch owns its own timestamps. Keep the original allocation-free
// key order check there. Only a local window needs a time per depressed key.
pub(super) enum Keys {
    Remote(u128),
    Local(BTreeMap<u32, (i64, i32)>),
}
impl Keys {
    pub(super) fn transition(&mut self, code: u32, down: bool, time: i64) -> Option<i64> {
        use std::collections::btree_map::Entry;
        match self {
            Self::Remote(held) => {
                let mask = 1_u128.checked_shl(code)?;
                if (*held & mask == 0) != down {
                    return None;
                }
                *held ^= mask;
                Some(time)
            }
            Self::Local(held) => match (down, held.entry(code)) {
                (true, Entry::Vacant(slot)) => Some(slot.insert((time, 0)).0),
                (false, Entry::Occupied(slot)) => Some(slot.remove().0),
                _ => None,
            },
        }
    }

    /// The down time and new repeat count of a key that is still held.
    pub(super) fn repeat(&mut self, code: u32) -> Option<(i64, i32)> {
        let Self::Local(held) = self else {
            return None;
        };
        let (time, count) = held.get_mut(&code)?;
        *count = count.checked_add(1)?;
        Some((*time, *count))
    }

    pub(super) fn is_local(&self) -> bool {
        matches!(self, Self::Local(_))
    }
}

pub(super) struct Event {
    pub(super) action: u8,
    pub(super) x: u32,
    pub(super) y: u32,
    pub(super) down_time: i64,
    pub(super) time: i64,
    /// Zero for the first press of a key.
    pub(super) repeat: i32,
    /// Wheel notches, vertical then horizontal. Never sent remotely.
    pub(super) scroll: Option<[f32; 2]>,
}

/// `KeyEvent.FLAG_KEEP_TOUCH_MODE` for a key that writes, as an on-screen
/// keyboard sends it. A letter that leaves the touch mode lets a button take
/// the focus from the field on Enter, and the release of the key clicks it.
/// Arrows, Tab, Page Up, Page Down, Home and End still leave it to move the
/// focus.
fn touch_mode_flag(key_code: i32) -> i32 {
    if matches!(key_code, 19..=23 | 61 | 92 | 93 | 122 | 123) {
        0
    } else {
        4
    }
}
/// `KeyEvent.KEYCODE_CTRL_LEFT`.
const CONTROL: u32 = 113;

impl Event {
    /// The Control key of a shortcut, pressed before and released after its
    /// letter. An app may follow the keys rather than the state of a letter.
    pub(super) fn control(&self) -> Option<Self> {
        (matches!(self.action, 4 | 5) && self.y == 2).then_some(Self {
            x: CONTROL,
            y: if self.action == 4 { 2 } else { 0 },
            ..*self
        })
    }

    pub(super) fn packet(&self, pid: u32) -> [u8; 13] {
        let mut packet = [0; 13];
        packet[0] = self.action;
        packet[1..5].copy_from_slice(&pid.to_be_bytes());
        packet[5..9].copy_from_slice(&self.x.to_be_bytes());
        packet[9..].copy_from_slice(&self.y.to_be_bytes());
        packet
    }

    pub(super) fn local(&self, inverse: f32, [left, top]: [i32; 2]) -> io::Result<Outgoing> {
        // InputEvent::nextId (OTHER), as for the framework's injected
        // MotionEvent.obtain and KeyEvent. The dispatcher assigns device -1.
        let mut bytes = [0; 4];
        crate::platforms::process::entropy(&mut bytes)?;
        let origin = Origin {
            event_id: i32::from_ne_bytes(bytes) | i32::MIN | (1 << 30),
            event_time: self.time,
            device_id: crate::android::display::VIRTUAL_KEYBOARD_ID,
            source: if self.scroll.is_some() {
                0x2002
            } else if self.action >= 4 {
                0x101
            } else {
                0x1002
            },
            display_id: 0,
        };
        if self.scroll.is_none() && self.action >= 4 {
            let meta_state = match self.y {
                0 => 0,
                1 => 1,
                2 => 0x3000, // Control, by its left key
                3 => 2,
                4 => 3,
                _ => return Err(io::ErrorKind::InvalidData.into()),
            };
            return Ok(Outgoing::Key(Key {
                origin,
                action: i32::from(self.action - 4),
                // InputDispatcher marks the first repeat as a long press.
                flags: if self.repeat == 1 { 0x80 } else { 0 } | touch_mode_flag(self.x as i32),
                key_code: self.x as i32,
                scan_code: 0,
                meta_state,
                repeat_count: self.repeat,
                down_time: self.down_time,
            }));
        }
        let mut coords = Coords::default();
        // X, Y, pressure and size from MotionEvent.obtain(..., x, y, 0).
        for (axis, value) in [(0, self.x as f32), (1, self.y as f32), (2, 1.), (3, 1.)] {
            coords.set(axis, value)?;
        }
        if let Some([vertical, horizontal]) = self.scroll {
            for (axis, value) in [(2, 0.), (3, 0.), (9, vertical), (10, horizontal)] {
                coords.set(axis, value)?;
            }
        }
        Ok(Outgoing::Motion(Motion {
            origin,
            action: i32::from(self.action),
            action_button: 0,
            flags: 0,
            meta_state: 0,
            button_state: 0,
            classification: 0,
            edge_flags: 0,
            down_time: self.down_time,
            transform: [
                inverse,
                0.,
                0.,
                inverse,
                -(left as f32) * inverse,
                -(top as f32) * inverse,
            ],
            precision: (1., 1.),
            // ViewGroup finds the view under a mouse event by its cursor.
            cursor: if self.scroll.is_some() {
                (self.x as f32, self.y as f32)
            } else {
                (f32::NAN, f32::NAN)
            },
            raw_transform: [1., 0., 0., 1., 0., 0.],
            pointers: vec![Pointer {
                id: 0,
                tool_type: if self.scroll.is_some() { 3 } else { 0 },
                coords,
            }],
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raw_pixels_and_down_time_survive_the_window_transform() -> io::Result<()> {
        let display = DisplayConfiguration::new(1360, 768, 240)?;
        let mut active = None;
        let msg = i64::MIN | 0x80008000;
        for (action, time) in [(0, 12), (2, 13), (1, 17)] {
            let event = gesture(
                msg | (action << 32),
                7,
                display,
                [0, 0, 1360, 768],
                &mut active,
                time,
            )
            .unwrap();
            let Outgoing::Motion(motion) = event.local(1. / 0.9, [0; 2])? else {
                panic!()
            };
            assert_eq!((motion.down_time, motion.origin.event_time), (12, time));
            assert_eq!(motion.action, action as i32);
            assert_eq!(motion.origin.source, 0x1002);
            assert_eq!(motion.origin.device_id, -1);
            assert_eq!(motion.transform, [1. / 0.9, 0., 0., 1. / 0.9, 0., 0.]);
            assert_eq!(motion.raw_transform, [1., 0., 0., 1., 0., 0.]);
            let coords = &motion.pointers[0].coords;
            assert_eq!((coords.get(0), coords.get(1)), (Some(680.), Some(384.)));
        }
        assert!(active.is_none());
        Ok(())
    }

    #[test]
    fn dialog_translation_keeps_raw_display_pixels_and_cancels_on_focus_loss() -> io::Result<()> {
        use crate::android::display::{input_dispatcher::Connection, input_message::MAX_MESSAGE};
        use crate::platforms::packet_stream::PacketStream;
        let [channel, client] = PacketStream::pair()?;
        let mut connection = Connection::new(channel);
        let event = Event {
            action: 0,
            x: 20,
            y: 60,
            down_time: 17,
            time: 17,
            repeat: 0,
            scroll: None,
        };
        let down = event.local(1.25, [40, 50])?;
        let Outgoing::Motion(motion) = &down else {
            unreachable!()
        };
        assert_eq!(motion.transform, [1.25, 0., 0., 1.25, -50., -62.5]);
        assert_eq!(motion.raw_transform, [1., 0., 0., 1., 0., 0.]);
        let expected = down.encode(1)?;
        connection.publish_local(down)?;
        connection.focus(false)?;
        let mut bytes = [0; MAX_MESSAGE];
        let count = client.receive(&mut bytes, false)?.unwrap().count;
        assert_eq!(&bytes[..count], expected);
        let count = client.receive(&mut bytes, false)?.unwrap().count;
        assert_eq!(count, expected.len());
        assert_eq!(i32::from_le_bytes(bytes[4..8].try_into().unwrap()), 2);
        assert_eq!(i32::from_le_bytes(bytes[68..72].try_into().unwrap()), 3);
        assert_eq!(client.receive(&mut bytes, false)?.unwrap().count, 16);
        assert_eq!(connection.waiting(), 3);
        Ok(())
    }

    #[test]
    fn overlapping_keys_retain_their_own_times_and_modifiers() -> io::Result<()> {
        let mut held = Keys::Local(BTreeMap::new());
        for (action, scalar, modifier, time, down) in [
            (4, 97, 2, 7, 7),
            (4, 66, 0, 8, 8),
            (5, 97, 2, 9, 7),
            (5, 66, 0, 10, 8),
        ] {
            let event = keyboard(
                i64::MIN | (action << 32) | (modifier << 16) | scalar,
                7,
                &mut held,
                time,
            )
            .unwrap();
            let control = event.control().map(|event| event.local(1., [0; 2]));
            let Outgoing::Key(key) = event.local(1., [0; 2])? else {
                panic!()
            };
            assert_eq!(control.is_some(), modifier == 2);
            if let Some(control) = control {
                let Outgoing::Key(control) = control? else {
                    panic!()
                };
                assert_eq!((control.key_code, control.down_time), (113, down));
                assert_eq!(control.action, (action - 4) as i32);
                assert_eq!(control.meta_state, if action == 4 { 0x3000 } else { 0 });
            }
            assert_eq!(key.down_time, down);
            assert_eq!(key.meta_state, if modifier == 2 { 0x3000 } else { 1 });
            assert_eq!(key.origin.source, 0x101);
            assert_eq!(key.key_code, if scalar == 97 { 29 } else { 30 });
            assert_eq!(key.action, (action - 4) as i32);
            assert_eq!(key.flags, 4, "a letter keeps the touch mode");
        }
        // Enter and Space write; the arrows and Tab move the focus.
        assert_eq!([66, 62, 19, 23, 61].map(touch_mode_flag), [4, 4, 0, 0, 0]);
        assert!(matches!(held,Keys::Local(keys) if keys.is_empty()));
        Ok(())
    }
}
