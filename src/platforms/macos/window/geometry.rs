//! From the size of a Mac window to the pixels of the app, and back. Lengths
//! are in points, with the origin of AppKit at the bottom left.

/// The driver admits this many pixels on each axis.
const MOST: i64 = 4096;
const LEAST: i64 = 240;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Size {
    pub(super) width: f64,
    pub(super) height: f64,
}

impl Size {
    fn is_real(self) -> bool {
        [self.width, self.height]
            .iter()
            .all(|side| *side > 0.0 && side.is_finite())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rect {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) size: Size,
}

impl Rect {
    fn middle(self) -> (f64, f64) {
        (
            self.x + self.size.width / 2.0,
            self.y + self.size.height / 2.0,
        )
    }

    /// The left and bottom edges are inside, the other two are not.
    pub(super) fn contains(self, x: f64, y: f64) -> bool {
        (self.x..self.x + self.size.width).contains(&x) && (self.y..self.top()).contains(&y)
    }

    fn top(self) -> f64 {
        self.y + self.size.height
    }

    /// The largest place for `content` inside this one, with its shape.
    pub(super) fn fit(self, content: Size) -> Option<Self> {
        if !self.size.is_real() || !content.is_real() {
            return None;
        }
        let ratio = (self.size.width / content.width).min(self.size.height / content.height);
        let size = Size {
            width: content.width * ratio,
            height: content.height * ratio,
        };
        let (x, y) = self.middle();
        Some(Self {
            x: x - size.width / 2.0,
            y: y - size.height / 2.0,
            size,
        })
    }

    /// A point as the app gets it: 16 bits for each axis, y downwards and in
    /// the high half. A point outside goes to the nearest edge.
    pub(super) fn position(self, x: f64, y: f64) -> u64 {
        // A cast of a number that is not one gives zero.
        let part =
            |distance: f64, side: f64| (distance * 65536.0 / side).clamp(0.0, 65535.0) as u64;
        part(self.top() - y, self.size.height) << 16 | part(x - self.x, self.size.width)
    }
}

/// `WIDTHxHEIGHTxSCALE`, the most pixels of a session and its scale.
pub(super) fn parse_desktop(value: &str) -> Option<([i64; 2], i64)> {
    let mut fields = value.split('x').map(|field| field.parse::<i64>().ok());
    let (w, h, scale) = (fields.next()??, fields.next()??, fields.next()??);
    let fits = |side: i64| (LEAST..=MOST).contains(&side) && side % scale == 0;
    (fields.next().is_none() && (1..=2).contains(&scale) && fits(w) && fits(h))
        .then_some(([w, h], scale))
}

/// `WIDTHxHEIGHT` in points.
pub(super) fn parse_opening(value: &str) -> Option<[i64; 2]> {
    let (width, height) = value.split_once('x')?;
    let size = [width.parse().ok()?, height.parse().ok()?];
    size.iter()
        .all(|side| (LEAST..=MOST).contains(side))
        .then_some(size)
}

/// The pixels for each point, with the density of the app changed to match,
/// so that the largest side stays within what the driver admits.
pub(super) fn sampling(screen: Size, content: Size, initial: f64) -> f64 {
    let largest = [screen.width, screen.height, content.width, content.height]
        .into_iter()
        .fold(0.0, f64::max);
    if largest * initial > MOST as f64 {
        1.0
    } else {
        initial
    }
}

/// The pixels of the app for a window of this size.
pub(super) fn desktop_canvas(bounds: Size, limit: [i64; 2], scale: f64) -> Option<[i64; 2]> {
    let pixels =
        |points: f64, limit: i64| ((points * scale).min(limit as f64).round() as i64).max(LEAST);
    bounds.is_real().then(|| {
        [
            pixels(bounds.width, limit[0]),
            pixels(bounds.height, limit[1]),
        ]
    })
}

/// Where the pixels go, one to one: in the middle, or from the top left when
/// they do not fit.
pub(super) fn desktop_rect(bounds: Rect, pixels: Size, scale: f64) -> Rect {
    let size = Size {
        width: pixels.width / scale,
        height: pixels.height / scale,
    };
    let (x, y) = bounds.middle();
    Rect {
        x: bounds.x.max(x - size.width / 2.0),
        y: (bounds.top() - size.height).min(y - size.height / 2.0),
        size,
    }
}

/// The shape of a video with the area of a window, inside the screen. The bar
/// of the window takes 32 points of it.
pub(super) fn video_shape(video: Size, area: Size, least: Size, room: Size) -> Size {
    let ratio = video.width / video.height;
    let width = (area.width * area.height * ratio)
        .sqrt()
        .max(least.width)
        .max(least.height * ratio)
        .min(room.width)
        .min((room.height - 32.0) * ratio);
    Size {
        width: width.round(),
        height: (width / ratio).round(),
    }
}
