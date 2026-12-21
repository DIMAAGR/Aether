//! Design tokens measured on the approved screens, with the light set taken
//! from the project site.
use gpui::{Hsla, rgb};
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering},
};

pub const SANS: &str = "Geist";
pub const MONO: &str = "JetBrains Mono";

pub struct Theme {
    pub bg: Hsla,
    pub sidebar: Hsla,
    pub header: Hsla,
    pub field: Hsla,
    pub raised: Hsla,
    pub line: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub sub: Hsla,
    pub green: Hsla,
    pub cyan: Hsla,
    pub amber: Hsla,
    pub red: Hsla,
    pub violet: Hsla,
    /// One fixed color per regime, in the order of `Regime::ALL`. Checked for
    /// color blindness on both backgrounds, and always next to its name.
    pub regimes: [Hsla; 3],
    /// Text over the primary button.
    pub on_cyan: Hsla,
    pub note: Hsla,
    pub note_line: Hsla,
}

static LIGHT: AtomicBool = AtomicBool::new(false);
pub fn set_light(light: bool) {
    LIGHT.store(light, Ordering::Relaxed);
}

/// Palette in use. Both are built once and never change.
pub fn t() -> &'static Theme {
    static DARK: OnceLock<Theme> = OnceLock::new();
    static DAY: OnceLock<Theme> = OnceLock::new();
    let c = |v: u32| -> Hsla { rgb(v).into() };
    if LIGHT.load(Ordering::Relaxed) {
        DAY.get_or_init(|| Theme {
            bg: c(0xf7f9fc),
            sidebar: c(0xeff3f9),
            header: c(0xf7f9fc),
            field: c(0xeaf0f8),
            raised: c(0xdde7f3),
            line: c(0xd5deea),
            text: c(0x152238),
            muted: c(0x43546a),
            sub: c(0x54647a),
            green: c(0x087749),
            cyan: c(0x00748a),
            amber: c(0x996000),
            red: c(0xbf314a),
            violet: c(0x4d45cb),
            regimes: [c(0x4d45cb), c(0xb8437f), c(0x0a8ea6)],
            on_cyan: c(0xffffff),
            note: c(0xfdf4e3),
            note_line: c(0xe2c48d),
        })
    } else {
        DARK.get_or_init(|| Theme {
            bg: c(0x090f1d),
            sidebar: c(0x0b1222),
            header: c(0x080f1c),
            field: c(0x0f1829),
            raised: c(0x141f35),
            line: c(0x1a2640),
            text: c(0xe6edf7),
            muted: c(0x8a97ae),
            sub: c(0x7a88a3),
            green: c(0x34d399),
            cyan: c(0x22b8d8),
            amber: c(0xf5b54a),
            red: c(0xf4607a),
            violet: c(0x818cf8),
            regimes: [c(0x7c86f0), c(0xe0719c), c(0x1aa3c0)],
            on_cyan: c(0x061018),
            note: c(0x211f22),
            note_line: c(0x604c2d),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Rgba;
    fn light(c: Hsla) -> f32 {
        let c = Rgba::from(c);
        let f = |v: f32| {
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
    }
    fn contrast(a: Hsla, b: Hsla) -> f32 {
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    #[test]
    fn every_text_color_is_legible_on_every_surface() {
        for day in [false, true] {
            set_light(day);
            let t = t();
            for (name, text) in [("text", t.text), ("muted", t.muted), ("sub", t.sub)] {
                for back in [t.bg, t.sidebar, t.header, t.field, t.raised] {
                    let c = contrast(text, back);
                    assert!(c >= 4.5, "{name} light={day} {c}");
                }
            }
            for state in [t.green, t.cyan, t.amber, t.red, t.violet] {
                assert!(contrast(state, t.bg) >= 4.5, "light={day}");
            }
            for mark in t.regimes {
                assert!(contrast(mark, t.bg) >= 3., "light={day}");
            }
        }
        set_light(false);
    }
}
