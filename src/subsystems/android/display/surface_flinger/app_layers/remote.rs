//! A frame that the window mixes itself (AET-213). The window draws on the GPU
//! anyway, and another process that does costs about 50 MB, so the scene goes
//! there and not a finished picture. `frame_reader.h` reads what this writes.
use super::{BLACK, Item, Source};

const LAYERS: usize = 8;
const COLOR: u32 = 1;
const OPAQUE: u32 = 2;

/// The items on the wire, or nothing if the window could not show them as they
/// are. It ends the session over a frame that is out of bounds, so whatever it
/// would refuse is mixed here instead.
pub(super) fn scene(items: &[Item<'_>], [w, h]: [i32; 2]) -> Option<Vec<u8>> {
    if items.is_empty() || items.len() > LAYERS {
        return None;
    }
    // One count followed by fixed-size records as read by frame_reader.h.
    // The eight-layer limit above bounds this reservation to 644 bytes.
    let mut wire = Vec::with_capacity(4 + 80 * items.len());
    wire.extend((items.len() as u32).to_le_bytes());
    for item in items {
        let ([l, t, r, b], [cl, ct, cr, cb]) = (item.frame, item.clip);
        let alpha = item.alpha.min(1.);
        let fits = item.frame.iter().all(|edge| edge.abs() <= 1e6)
            && l < r
            && t < b
            && item.alpha > 0.
            && (0 <= cl && cl < cr && cr <= w)
            && (0 <= ct && ct < cb && cb <= h);
        if !fits {
            return None;
        }
        let (token, slot, generation, flags, color, crop) = match &item.source {
            Source::Color(color) => (0, 0, 0, COLOR, color | BLACK, [0; 4]),
            Source::Image { image, crop, .. } => {
                let meta = image.slot.as_ref()?.meta();
                let [u0, v0, u1, v1] = *crop;
                let inside = (0 <= u0 && u0 < u1 && i64::from(u1) <= i64::from(meta.width))
                    && (0 <= v0 && v0 < v1 && i64::from(v1) <= i64::from(meta.height));
                if !inside {
                    return None;
                }
                let flags = if item.opaque || meta.opaque != 0 {
                    OPAQUE
                } else {
                    0
                };
                (meta.token, meta.slot, meta.generation, flags, 0, *crop)
            }
        };
        wire.extend(token.to_le_bytes());
        for word in [slot, generation, flags, color] {
            wire.extend(word.to_le_bytes());
        }
        wire.extend(item.frame.iter().flat_map(|edge| edge.to_le_bytes()));
        wire.extend((item.clip.iter().chain(&crop)).flat_map(|edge| edge.to_le_bytes()));
        wire.extend(alpha.to_le_bytes());
        wire.extend(0u32.to_le_bytes());
    }
    Some(wire)
}

#[cfg(test)]
mod tests {
    use super::super::Image;
    use super::*;
    use crate::platforms::iosurface_hub::tests::painted;
    use std::{fs::File, sync::Arc};

    const SIZE: [i32; 2] = [60, 80];

    fn picture() -> Image {
        Image {
            file: Arc::new(File::open("/dev/null").unwrap()),
            size: SIZE,
            stride: 60,
            format: 1,
            buffer: 1,
            number: 1,
            slot: Some(painted(SIZE, false, |_, _| [0; 4])),
            memory: None,
        }
    }
    fn item(image: &Image) -> Item<'_> {
        Item {
            frame: [-1.5, 0., 60., 80.],
            clip: [0, 1, 60, 79],
            alpha: 0.5,
            opaque: false,
            source: Source::Image {
                image,
                crop: [2, 3, 58, 77],
                rows: None,
            },
        }
    }
    fn color(alpha: f32) -> Item<'static> {
        Item {
            frame: [0., 0., 9., 9.],
            clip: [0, 0, 9, 9],
            alpha,
            opaque: true,
            source: Source::Color(0x0011_2233),
        }
    }

    /// The offsets that frame_reader.h asserts for its side.
    #[test]
    fn a_scene_is_written_as_the_window_reads_it() {
        let image = picture();
        let meta = image.slot.as_ref().unwrap().meta();
        let wire = scene(&[item(&image), color(2.)], SIZE).unwrap();
        assert_eq!(wire.len(), 4 + 2 * 80);
        assert_eq!(wire[..4], 2u32.to_le_bytes());
        let layer = &wire[4..84];
        assert_eq!(layer[..8], meta.token.to_le_bytes());
        assert_eq!(layer[8..12], meta.slot.to_le_bytes());
        assert_eq!(layer[12..16], meta.generation.to_le_bytes());
        assert_eq!(layer[16..24], [0; 8]);
        assert_eq!(layer[24..28], (-1.5f32).to_le_bytes());
        assert_eq!(layer[36..40], 80f32.to_le_bytes());
        assert_eq!(layer[40..44], 0i32.to_le_bytes());
        assert_eq!(layer[44..48], 1i32.to_le_bytes());
        assert_eq!(layer[56..60], 2i32.to_le_bytes());
        assert_eq!(layer[68..72], 77i32.to_le_bytes());
        assert_eq!(layer[72..], [0.5f32.to_le_bytes(), [0; 4]].concat());
        let color = &wire[84..];
        assert_eq!(color[..16], [0; 16]);
        assert_eq!(color[16..24], [1, 0, 0, 0, 0x33, 0x22, 0x11, 0xff]);
        assert_eq!(color[72..76], 1f32.to_le_bytes(), "never above one");
    }

    #[test]
    fn an_opaque_layer_says_so() {
        let image = picture();
        let opaque = Item {
            opaque: true,
            ..item(&image)
        };
        assert_eq!(scene(&[opaque], SIZE).unwrap()[4 + 16], 2);
    }

    #[test]
    fn what_the_window_would_refuse_is_never_sent() {
        let image = picture();
        let in_memory = Image {
            slot: None,
            ..picture()
        };
        let frame = |frame| Item {
            frame,
            ..item(&image)
        };
        let clip = |clip| Item {
            clip,
            ..item(&image)
        };
        let crop = |crop| Item {
            source: Source::Image {
                image: &image,
                crop,
                rows: None,
            },
            ..item(&image)
        };
        for (name, bad) in [
            ("in memory", item(&in_memory)),
            ("clear", color(0.)),
            ("no number", color(f32::NAN)),
            ("no place", frame([f32::NAN, 0., 60., 80.])),
            ("far away", frame([0., 0., 2e6, 80.])),
            ("mirrored", frame([60., 0., 0., 80.])),
            ("outside", clip([0, 0, 61, 80])),
            ("above", clip([0, -1, 60, 80])),
            ("empty", clip([5, 0, 5, 80])),
            ("crop too wide", crop([0, 0, 61, 80])),
            ("crop too high", crop([0, 0, 60, 81])),
            ("crop before", crop([-1, 0, 60, 80])),
            ("crop empty", crop([0, 9, 60, 9])),
        ] {
            assert!(scene(&[color(1.), bad], SIZE).is_none(), "{name}");
        }
        assert!(scene(&[], SIZE).is_none());
        let many = |count| (0..count).map(|_| color(1.)).collect::<Vec<_>>();
        assert!(scene(&many(8), SIZE).is_some() && scene(&many(9), SIZE).is_none());
    }
}
