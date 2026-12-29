//! Translate host events only within the authorized display and focus.
use super::*;

/// The host wheel or trackpad at a point, in Canvas pixels: eleven signed bits
/// each for the vertical and horizontal distance, above the usual position.
/// An app multiplies a notch by 64 dp (config_verticalScrollFactor).
pub(super) fn wheel(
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
pub(super) fn keyboard(message: i64, pid: u32, held: &mut Keys, time: i64) -> Option<Event> {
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

// The native window supplies normalized Q16 coordinates. The compositor
// owns the authorized display bounds. The Android dispatcher performs the
// transform from logical display pixels into the app's buffer space.
pub(super) fn gesture(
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

impl Queue {
    /// An end that found no receiver still ends what the person held. The
    /// window that got its start is told by the loss of its focus. Kept, the
    /// record would refuse the next press and hold every resize and switch.
    /// A remote dispatcher keeps its own record, which nobody corrected.
    pub(super) fn forget_end(&mut self, message: i64, pid: u32) {
        if !self.keys.is_local() {
            return;
        }
        match (message as u64 >> 32) as u8 {
            1 | 3 => {
                self.gesture = None;
                self.captured = None;
            }
            5 => {
                let _ = keyboard(message, pid, &mut self.keys, 0);
            }
            _ => {}
        }
    }
}
