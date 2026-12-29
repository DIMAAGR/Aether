//! One immutable, session-local Android virtual keyboard. No host device list.
use super::*;
use crate::android::display::VIRTUAL_KEYBOARD_ID as ID;

pub(super) const DEVICE: u32 = 2;
pub(super) const IDS: u32 = 3;
pub(super) const HAS_KEYS: u32 = 6;

/// Keys in one question. Android names fewer than this.
const KEYS_LIMIT: i32 = 1024;
const SOURCES: i32 = 0x101 | 0x201; // KEYBOARD | DPAD

// Android keycode, label, dialling number, then (modifiers, character, fallback).
pub(super) type Key = (i32, i32, i32, &'static [(i32, i32, i32)]);

pub(super) fn query(
    call: &Call<'_>,
    request: &mut Reader<'_>,
    reply: &mut Writer,
) -> Result<(), Refusal> {
    if !crate::android::binder::FixturePrincipal::matches_visual_context(call.security_context) {
        return Err(Refusal::Exception(
            EX_SECURITY,
            "input outside session".into(),
        ));
    }
    if !call.objects.is_empty() {
        return Err(malformed(io::ErrorKind::InvalidData.into()));
    }
    if call.code == IDS {
        finish(request)?;
        reply.i32(1).i32(ID);
    } else if call.code == HAS_KEYS {
        // A negative id asks for any device, which here is the same one.
        let (id, mask) = (
            request.i32().map_err(malformed)?,
            request.i32().map_err(malformed)?,
        );
        let count = request.i32().map_err(malformed)?;
        if !(0..=KEYS_LIMIT).contains(&count) {
            return Err(malformed(io::ErrorKind::InvalidData.into()));
        }
        // The bounded, inline int array is opaque until the output count
        // and the end of the call have both been validated.
        let asked = request.take(count as usize * 4).map_err(malformed)?;
        // The array of the answer, as long as that of the question.
        if request.i32().map_err(malformed)? != count {
            return Err(malformed(io::ErrorKind::InvalidData.into()));
        }
        finish(request)?;
        // sourcesMatchMask compares without the class of the source.
        let known = id < 0 && SOURCES & mask & !0xff != 0;
        let at = reply.bytes.len();
        reply.i32(0).i32(count);
        let mut any = false;
        for key in asked.chunks_exact(4) {
            let found = known && sent(i32::from_le_bytes(key.try_into().expect("word")));
            reply.i32(found.into());
            any |= found;
        }
        reply.bytes[at..at + 4].copy_from_slice(&i32::from(any).to_le_bytes());
    } else {
        let id = request.i32().map_err(malformed)?;
        finish(request)?;
        reply.i32(i32::from(id == ID));
        if id == ID {
            write_device(reply);
        }
    }
    Ok(())
}

/// Whether the window sends this key: what `keyboard` of the presentation
/// makes of the ones of the Mac, and the Control of a shortcut.
fn sent(key: i32) -> bool {
    matches!(key, 4 | 7..=16 | 19..=22 | 29..=56 | 61 | 62 | 66..=76 | 113)
}

fn write_device(w: &mut Writer) {
    // NativeKeyCharacterMap, then KeyCharacterMap::writeToParcel (r1).
    w.i32(ID).i32(1);
    // writeCString has a terminator and padding but no length prefix.
    w.bytes.extend_from_slice(virtual_keys::PATH.as_bytes());
    w.bytes.resize((w.bytes.len() + 1).next_multiple_of(4), 0);
    w.i32(4).i32(0).i32(virtual_keys::KEYS.len() as i32); // FULL, no overlay
    for &(code, label, number, behaviors) in virtual_keys::KEYS {
        w.i32(code).i32(label).i32(number);
        for &(meta, character, fallback) in behaviors {
            w.i32(1).i32(meta).i32(character).i32(fallback).i32(0);
        }
        w.i32(0);
    }
    w.i32(0).i32(0).i32(0); // no remapping, scan codes or usage codes

    // InputDevice.writeToParcel. First and only generation in this session.
    w.i32(ID).i32(1).i32(0).string("Virtual");
    w.i32(0).i32(0).i32(0).string(virtual_keys::DESCRIPTOR);
    w.i32(0).i32(0x101 | 0x201).i32(2); // internal, KEYBOARD | DPAD, alphabetic
    w.string8(None).string8(None);
    // No vibrator, microphone, button under pad, sensor or battery.
    w.i32(0).i32(0).i32(0).i32(0).i32(0);
    w.i32(-1).i32(-1).i32(-1); // no USI or display association
    w.i32(1).i32(0).i32(0); // enabled, no motion ranges or smooth scroll
}
