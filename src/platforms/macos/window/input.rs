//! Keys, touch and wheel, as the messages that the app gets: the kind in the
//! high half and what it carries in the low one.
use super::geometry::Rect;
use std::collections::BTreeMap;

const DOWN: u64 = 0;
const UP: u64 = 1;
const MOVE: u64 = 2;
const CANCEL: u64 = 3;
const KEY_DOWN: u64 = 4;
const KEY_UP: u64 = 5;
const KEY_REPEAT: u64 = 6;
const WHEEL: u64 = 7;

const SHIFT: u64 = 1 << 16;
const CONTROL: u64 = 2 << 16;
const ALT: u64 = 3 << 16;
const ESCAPE: u64 = 27;

/// The most that one message of the wheel carries on each axis.
const FARTHEST: f64 = 1023.0;

/// The accents that Virtual.kcm has as dead keys under Alt: grave, acute,
/// circumflex, tilde and diaeresis, each with the letters that Unicode joins
/// with it. The letters of a row are pairs of the letter and the joined one.
const ACCENTS: [(char, u8, &str); 5] = [
    ('\u{300}', b'`', "AÀEÈIÌNǸOÒUÙWẀYỲaàeèiìnǹoòuùwẁyỳ"),
    (
        '\u{301}',
        b'e',
        "AÁCĆEÉGǴIÍKḰLĹMḾNŃOÓPṔRŔSŚUÚWẂYÝZŹaácćeégǵiíkḱlĺmḿnńoópṕrŕsśuúwẃyýzź",
    ),
    (
        '\u{302}',
        b'i',
        "AÂCĈEÊGĜHĤIÎJĴOÔSŜUÛWŴYŶZẐaâcĉeêgĝhĥiîjĵoôsŝuûwŵyŷzẑ",
    ),
    ('\u{303}', b'n', "AÃEẼIĨNÑOÕUŨVṼYỸaãeẽiĩnñoõuũvṽyỹ"),
    ('\u{308}', b'u', "AÄEËHḦIÏOÖUÜWẄXẌYŸaäeëhḧiïoötẗuüwẅxẍyÿ"),
];

/// The letter and the dead key of an accented character, joined or not.
fn accented(text: &str) -> Option<(char, u64)> {
    let mut scalars = text.chars();
    let (first, mark) = (scalars.next()?, scalars.next());
    if scalars.next().is_some() {
        return None;
    }
    ACCENTS.iter().find_map(|(accent, key, letters)| {
        let letter = match mark {
            Some(mark) => (mark == *accent && first.is_ascii_alphabetic()).then_some(first),
            None => {
                let mut pairs = letters.chars();
                loop {
                    let base = pairs.next()?;
                    if pairs.next()? == first {
                        break Some(base);
                    }
                }
            }
        };
        Some((letter?, u64::from(*key)))
    })
}

/// The Android key presses for one character that the Mac typed. A letter
/// follows its accent.
pub(super) fn strokes(character: &str, shift: bool) -> Option<Vec<u64>> {
    let mut scalars = character.chars();
    if let (Some(only), None) = (scalars.next(), scalars.next()) {
        // Up to 0x7f, and the arrows as AppKit names them.
        let arrow = ('\u{f700}'..='\u{f703}').contains(&only);
        if only.is_ascii() || arrow {
            return Some(vec![u64::from(only) | if shift { SHIFT } else { 0 }]);
        }
        let alone = |key: u8| u64::from(key) | ALT;
        let special = match only {
            'ç' => vec![alone(b'c')],
            'Ç' => vec![alone(b'C')],
            'ß' => vec![alone(b's')],
            '´' => vec![alone(b'e'), 32],
            '¨' => vec![alone(b'u'), 32],
            _ => Vec::new(),
        };
        if !special.is_empty() {
            return Some(special);
        }
    }
    let (letter, accent) = accented(character)?;
    Some(vec![accent | ALT, u64::from(letter)])
}

/// What Command does with a key, when the app has the focus: the editing
/// shortcuts, and the way back, which is Escape here.
pub(super) fn shortcut(key: char) -> Option<[u64; 2]> {
    let chord = match key.to_ascii_lowercase() {
        '[' => ESCAPE,
        key @ ('a' | 'c' | 'v' | 'x') => u64::from(key) | CONTROL,
        _ => return None,
    };
    Some([message(KEY_DOWN, chord), message(KEY_UP, chord)])
}

fn message(kind: u64, carried: u64) -> u64 {
    kind << 32 | carried
}

/// The key without its case or modifiers.
fn letter(stroke: u64) -> u64 {
    match stroke & 0xffff {
        key @ 65..=90 => key + 32,
        key => key,
    }
}

/// What the person holds, so that everything pressed is also released.
#[derive(Default)]
pub(super) struct Input {
    /// By the key code of the Mac, the stroke that is down in the app.
    held: BTreeMap<u16, u64>,
    /// Where the finger is, while there is one.
    touch: Option<u64>,
    /// Pixels that the wheel moved and no message carried yet.
    rest: [f64; 2],
}

impl Input {
    /// `typed` is what the key wrote with the layout of the Mac.
    pub(super) fn key_down(&mut self, code: u16, typed: &[&str], shift: bool) -> Vec<u64> {
        let mut sent = Vec::new();
        if self.held.contains_key(&code) {
            return sent;
        }
        let mut presses = typed
            .iter()
            .filter_map(|character| strokes(character, shift))
            .flatten()
            .peekable();
        while let Some(stroke) = presses.next() {
            // A key can be struck again before the finger that typed it is up.
            let current = letter(stroke);
            self.held.retain(|_, held| {
                let other = letter(*held) != current;
                if !other {
                    sent.push(message(KEY_UP, *held));
                }
                other
            });
            sent.push(message(KEY_DOWN, stroke));
            // Unsupported characters at the end do not release the last stroke.
            if presses.peek().is_none() {
                self.held.insert(code, stroke);
            } else {
                sent.push(message(KEY_UP, stroke));
            }
        }
        sent
    }

    pub(super) fn key_repeat(&self, code: u16) -> Option<u64> {
        Some(message(KEY_REPEAT, *self.held.get(&code)?))
    }

    pub(super) fn key_up(&mut self, code: u16) -> Option<u64> {
        Some(message(KEY_UP, self.held.remove(&code)?))
    }

    /// A finger only comes down inside the image. It may leave it later.
    pub(super) fn touch_down(&mut self, area: Rect, x: f64, y: f64) -> Option<u64> {
        if self.touch.is_some() || !area.contains(x, y) {
            return None;
        }
        self.touched(DOWN, area, x, y)
    }

    pub(super) fn touch_move(&mut self, area: Rect, x: f64, y: f64) -> Option<u64> {
        self.touch?;
        self.touched(MOVE, area, x, y)
    }

    pub(super) fn touch_up(&mut self, area: Rect, x: f64, y: f64) -> Option<u64> {
        self.touch?;
        let sent = self.touched(UP, area, x, y);
        self.touch = None;
        sent
    }

    fn touched(&mut self, action: u64, area: Rect, x: f64, y: f64) -> Option<u64> {
        let position = area.position(x, y);
        self.touch = Some(position);
        Some(message(action, position))
    }

    /// `delta` in points, or in lines for a mouse that counts them. `pixels`
    /// is the width of the image in the app. What is less than a pixel waits
    /// for the next turn of the wheel.
    pub(super) fn wheel(
        &mut self,
        area: Rect,
        at: (f64, f64),
        delta: (f64, f64),
        precise: bool,
        pixels: f64,
    ) -> Option<u64> {
        if self.touch.is_some() || area.size.width <= 0.0 || !area.contains(at.0, at.1) {
            return None;
        }
        let scale = pixels / area.size.width * if precise { 1.0 } else { 16.0 };
        // Android counts a scroll towards the right as positive.
        self.rest[0] -= delta.0 * scale;
        self.rest[1] += delta.1 * scale;
        let whole = self
            .rest
            .map(|rest| rest.trunc().clamp(-FARTHEST, FARTHEST));
        if whole == [0.0, 0.0] {
            return None;
        }
        for (rest, whole) in self.rest.iter_mut().zip(whole) {
            *rest -= whole;
        }
        // A burst that no message can carry is not paid back later.
        if self.rest.iter().any(|rest| rest.abs() > FARTHEST) {
            self.rest = [0.0; 2];
        }
        let [x, y] = whole.map(|value| value as i64 as u64 & 0x7ff);
        Some(message(WHEEL, area.position(at.0, at.1)) | y << 40 | x << 51)
    }

    /// The window lost the focus or changes its size: nothing stays pressed.
    pub(super) fn cancel(&mut self) -> Vec<u64> {
        self.rest = [0.0; 2];
        let mut sent: Vec<_> = std::mem::take(&mut self.held)
            .into_values()
            .map(|stroke| message(KEY_UP, stroke))
            .collect();
        sent.extend(self.touch.take().map(|at| message(CANCEL, at)));
        sent
    }
}
