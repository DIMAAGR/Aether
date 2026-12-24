//! The shape of the video a player shows, for the window of the Mac.
//!
//! Android has no request for this: a player hides the system bars and
//! centers its picture between black ones, which it often draws itself. The
//! shape is read from there, so no app is named. A page with a video in it, a
//! game and a player whose video already fits change nothing.
use super::*;
use scene::LayerId;

/// How a layer of its own sits in the window of the app.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Seen {
    /// No picture in the middle of the window.
    Elsewhere,
    /// Width and height of what is not black, in the middle.
    Centered([i32; 2]),
}

/// Frames between two looks, and the equal looks that settle a shape. A dark
/// scene or a title card seldom stays that long with a shape of a video.
const PACE: u32 = 6;
const LOOKS: u32 = 5;
/// The shapes videos have, as width over height. Upright ones are the inverse.
const SHAPES: [f32; 12] = [
    1., 1.25, 1.3333, 1.375, 1.5, 1.6, 1.6667, 1.7778, 1.85, 2., 2.2, 2.3704,
];
const WIDER: [f32; 3] = [2.35, 2.39, 2.4];

#[derive(Default)]
pub(super) struct Picture {
    window: Option<LayerId>,
    frames: u32,
    last: Option<(Seen, u32)>,
    asked: bool,
    /// The video itself has black bars. Its frame is the shape, not what is
    /// between them, or the window would go back and forth.
    barred: bool,
}

fn video(shape: [i32; 2]) -> bool {
    let [w, h] = shape.map(|v| v as f32);
    let ratio = (w / h).max(h / w);
    (SHAPES.iter().chain(&WIDER)).any(|known| (ratio / known - 1.).abs() < 0.008)
}

impl Picture {
    /// The window is another one or has no layer of the app any more. True
    /// when the Mac must get its own shape back.
    pub(super) fn left(&mut self, window: LayerId, layered: bool) -> bool {
        if self.window == Some(window) && layered {
            return false;
        }
        let asked = self.asked;
        *self = Self {
            window: Some(window),
            ..Self::default()
        };
        asked
    }

    /// Whether this frame is one to look at.
    pub(super) fn due(&mut self) -> bool {
        self.frames = self.frames.wrapping_add(1);
        self.frames % PACE == 0
    }

    /// The shape to give the window, or zeros to give back its own.
    pub(super) fn next(&mut self, seen: Seen, [w, h]: [i32; 2]) -> Option<[i32; 2]> {
        let looks = match self.last {
            Some((last, looks)) if last == seen => looks + 1,
            _ => 1,
        };
        self.last = Some((seen, looks));
        if looks != LOOKS {
            return None;
        }
        let Seen::Centered([pw, ph]) = seen else {
            return std::mem::take(&mut self.asked).then_some([0; 2]);
        };
        // Under one hundredth is what rounding the window leaves.
        let bars = [w - pw > w / 50, h - ph > h / 50];
        let shape = match bars {
            [false, false] => return None,
            [false, true] if !self.barred => [w, ph],
            [true, false] => [pw, h],
            [true, true] if self.asked && !self.barred => {
                self.barred = true;
                [pw, h]
            }
            _ => return None,
        };
        if !video(shape) {
            return None;
        }
        self.asked = true;
        Some(shape)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(picture: &mut Picture, seen: Seen, window: [i32; 2]) -> Option<[i32; 2]> {
        for _ in 1..LOOKS {
            assert_eq!(picture.next(seen, window), None);
        }
        picture.next(seen, window)
    }

    #[test]
    fn a_window_takes_the_shape_of_a_video_once_and_gives_it_back() {
        let id = |n: u64| LayerId::from_binder((1 << 32) + n).unwrap();
        let mut picture = Picture::default();
        assert!(!picture.left(id(1), true));
        let phone = [1080, 2400];
        let wide = Seen::Centered([1080, 608]);
        assert_eq!(look(&mut picture, wide, phone), Some([1080, 608]));
        // It fits now. The same look says nothing more.
        assert_eq!(picture.next(wide, phone), None);
        let fits = Seen::Centered([1080, 608]);
        assert_eq!(look(&mut picture, fits, [1080, 610]), None);
        // Another video in the same player.
        let square = Seen::Centered([813, 610]);
        assert_eq!(look(&mut picture, square, [1080, 610]), Some([813, 610]));
        assert!(!picture.left(id(1), true));
        assert!(picture.left(id(2), true));
        assert!(!picture.left(id(2), false));
    }

    #[test]
    fn black_bars_inside_the_video_do_not_move_the_window_for_ever() {
        let mut picture = Picture::default();
        let film = Seen::Centered([1080, 452]);
        assert_eq!(look(&mut picture, film, [1080, 2400]), Some([1080, 452]));
        // The 16:9 frame now fits the height, with its own bars.
        let framed = Seen::Centered([800, 335]);
        assert_eq!(look(&mut picture, framed, [1080, 450]), Some([800, 450]));
        assert_eq!(look(&mut picture, film, [1080, 610]), None);
    }

    #[test]
    fn a_page_a_game_and_a_title_card_leave_the_window_alone() {
        let phone = [1080, 2400];
        for seen in [
            Seen::Elsewhere,
            Seen::Centered(phone),
            Seen::Centered([1080, 2300]),
            Seen::Centered([600, 338]),
            Seen::Centered([1080, 200]),
        ] {
            assert_eq!(look(&mut Picture::default(), seen, phone), None, "{seen:?}");
        }
        // The page is back after a video that filled the window.
        let mut picture = Picture::default();
        look(&mut picture, Seen::Centered([1080, 608]), phone).unwrap();
        assert_eq!(look(&mut picture, Seen::Elsewhere, phone), Some([0; 2]));
        assert_eq!(look(&mut picture, Seen::Elsewhere, phone), None);
    }
}
