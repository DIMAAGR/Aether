//! Pixels of the layers an app hangs under its own window (SurfaceView). The
//! scene owns their place. This owns their buffers and flattens the window
//! and its layers into the one base image the presenter shows.
mod cache;
mod picture;
mod pixels;
#[cfg(test)]
use pixels::blend;
use pixels::{alone, cover, paint, place};

use super::picture::Seen;
use super::presentation::{Credit, release_id, stats};
use super::*;
use crate::android::graphics_allocator::RGB_565;
use crate::platforms::memory::file::{Pixels, shared_memory};
use scene::{AppLayer, Drawn, LayerId};
use scene_wire::app_layers::Content;
use scene_wire::drawing::Frame;
use std::{collections::VecDeque, fs::File, sync::Arc};

#[cfg(all(target_os = "macos", feature = "zephyr-core"))]
mod mixer;
#[cfg(all(target_os = "macos", feature = "zephyr-core"))]
mod remote;

/// BufferQueue keeps at most three buffers of one size in flight here.
const MAX_QUEUED: usize = 3;
/// Allocations kept per layer, enough for two sizes during a resize.
const MAX_CACHED: usize = 8;
/// UNKNOWN, V0_SRGB and the legacy SRGB: the pixels are shown as they are.
const SDR: [i32; 3] = [0, 0x0881_0000, 0x201];
const BLACK: u32 = 0xff00_0000;

pub(super) type Message = (u32, u32, Parcel);

/// One latched image. The file keeps the pixels past their producer.
#[derive(Clone)]
pub(super) struct Image {
    pub(super) file: Arc<File>,
    pub(super) size: [i32; 2],
    pub(super) stride: i32,
    pub(super) format: i32,
    pub(super) buffer: u64,
    pub(super) number: i64,
    /// The picture, when the file only names it.
    pub(super) slot: Option<Arc<super::SharedSlot>>,
    /// A copy of that picture, once something had to read it.
    pub(super) memory: Option<Arc<File>>,
}

/// What the window gets to show.
pub(super) enum Whole {
    Image(Image),
    /// Mixed here, and the window could have if it were ready.
    #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
    Mixed(Image),
    /// The scene, for the window to mix.
    #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
    Scene([i32; 2], Vec<u8>),
}

struct Layer {
    kind: AppLayer,
    listener: Option<u32>,
    producer: Option<(i32, i32)>,
    content: Content,
    cache: BTreeMap<u64, (Image, Credit)>,
    queued: VecDeque<(Frame, Image, Credit)>,
    shown: Option<(Image, Credit)>,
    last: i64,
}

/// The visible part of a window's image, found once per frame.
enum Cover {
    Opaque,
    /// Rows with any pixel that is not fully transparent.
    Rows(Vec<std::ops::Range<i32>>),
}

struct Base {
    buffer: u64,
    number: i64,
    opaque: bool,
    cover: Cover,
    /// Its pixels in memory, once something had to read them there.
    memory: Option<Arc<File>>,
}

struct Canvas {
    reader: Arc<File>,
    pixels: Pixels,
    size: [i32; 2],
}

#[derive(Default)]
pub(super) struct AppLayers {
    layers: BTreeMap<LayerId, Layer>,
    /// `setOpaque` of the windows themselves.
    windows: BTreeMap<LayerId, bool>,
    base: Option<Base>,
    // One canvas is on screen while the next is drawn.
    canvases: Vec<Canvas>,
    /// The GPU side, if the pictures of this session are shared.
    #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
    mixing: Option<mixer::Mixing>,
    /// The window mixes what is in GPU memory, and this process has none.
    #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
    in_window: bool,
    /// What the latest latch left for the image it goes into.
    left: Answers,
    /// The same for each image on its way to the screen, oldest first.
    offered: VecDeque<(u32, Answers)>,
    dirty: bool,
}

/// What the producers of the layers hear once an image got far enough.
#[derive(Default)]
struct Answers {
    /// Buffers of pictures in GPU memory, which the image before drew from.
    /// They return when the GPU is done with this one.
    returned: Vec<Message>,
    /// `ON_COMPLETE` of its frames, once it is on the screen. BLASTBufferQueue
    /// wants a buffer back before it hears that the next frame is complete.
    /// Otherwise it releases that one itself.
    complete: Vec<Message>,
}

enum Source<'a> {
    Color(u32),
    Image {
        image: &'a Image,
        crop: [i32; 4],
        rows: Option<&'a [std::ops::Range<i32>]>,
    },
}

struct Item<'a> {
    /// Placement before clipping, in canvas pixels.
    frame: [f32; 4],
    clip: [i32; 4],
    alpha: f32,
    opaque: bool,
    source: Source<'a>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: u32 = 0xff00_00ff;
    const GREEN: u32 = 0xff00_ff00;
    const KIND: AppLayer = AppLayer {
        buffered: true,
        filled: false,
        opaque: false,
    };
    const COLOR: AppLayer = AppLayer {
        buffered: false,
        filled: true,
        opaque: false,
    };

    fn id(node: i32) -> LayerId {
        LayerId::from_binder(0x1_0000_0000 | node as u64).unwrap()
    }

    fn image(
        size: [i32; 2],
        format: i32,
        number: i64,
        pixel: impl Fn(i32, i32) -> u32,
    ) -> (Image, File) {
        let stride = (size[0] + 3) & !3;
        let bytes = (stride as u64 * size[1] as u64 * 4).next_multiple_of(16384);
        let (writer, reader) = shared_memory(bytes, true).unwrap();
        let mut pixels = Pixels::canvas(&writer, bytes).unwrap();
        for y in 0..size[1] {
            for x in 0..size[0] {
                pixels.pixels()[(y * stride + x) as usize] = pixel(x, y);
            }
        }
        let reader = reader.unwrap();
        let image = Image {
            file: Arc::new(reader.try_clone().unwrap()),
            size,
            stride,
            format,
            buffer: number as u64,
            number,
            slot: None,
            memory: None,
        };
        (image, reader)
    }

    fn frame(image: &Image) -> Frame {
        Frame {
            listener: 5,
            callbacks: vec![(image.number, 0)],
            width: image.size[0],
            height: image.size[1],
            stride: image.stride,
            format: image.format,
            dataspace: 0,
            buffer: image.buffer,
            generation: 1,
            producer_id: 1,
            number: image.number,
            crop: [0, 0, -1, -1],
            destination: [0, 0, -1, -1],
            slot: None,
        }
    }

    fn drawn(node: i32) -> Drawn {
        Drawn {
            id: id(node),
            scale: [1.; 2],
            offset: [0.; 2],
            clip: [0., 0., f32::INFINITY, f32::INFINITY],
            alpha: 1.,
        }
    }

    fn show(layers: &mut AppLayers, node: i32, image: &Image, reader: &File) {
        let frame = frame(image);
        layers.check(id(node), KIND, &frame).unwrap();
        layers
            .enqueue(id(node), KIND, frame, Some(reader), None, |_, _| Ok(None))
            .unwrap();
        layers.latch(&[id(node)], 1);
    }

    fn read(file: &File, [w, h]: [i32; 2]) -> Vec<u32> {
        let stride = (w + 3) & !3;
        let bytes = (stride as u64 * h as u64 * 4).next_multiple_of(16384);
        let pixels = Pixels::source(file, bytes).unwrap();
        let mut out = vec![0; (w * h) as usize];
        for (y, row) in out.chunks_mut(w as usize).enumerate() {
            pixels.read(y * stride as usize, row);
        }
        // The presenter reads only the colours of the base image.
        out.iter_mut().for_each(|pixel| *pixel |= BLACK);
        out
    }

    #[test]
    fn a_full_buffer_behind_a_clear_window_is_shown_without_a_copy() {
        let mut layers = AppLayers::default();
        let (window, _) = image([8, 6], 1, 1, |_, _| 0);
        let (game, reader) = image([8, 6], 2, 7, |x, y| (x + y * 8) as u32);
        show(&mut layers, 5, &game, &reader);
        assert!(layers.dirty());
        let tree = [drawn(5), drawn(2)];
        let shown = layers.compose(id(2), &tree, &window).unwrap();
        assert!(Arc::ptr_eq(
            &shown.file,
            &layers.layers[&id(5)].shown.as_ref().unwrap().0.file
        ));
        assert!(!layers.dirty() && layers.canvases.is_empty());
        // The same layer half transparent is no longer the picture itself.
        let faint = Drawn {
            alpha: 0.5,
            ..drawn(5)
        };
        let shown = layers.compose(id(2), &[faint, drawn(2)], &window).unwrap();
        assert_eq!(read(&shown.file, [8, 6])[1], BLACK | 1);
    }

    #[cfg(all(target_os = "macos", feature = "keystore"))]
    #[test]
    fn a_picture_in_gpu_memory_is_shown_from_there_and_read_only_to_be_mixed() {
        use crate::platforms::iosurface_hub::tests::{H, W, slot};
        let mut layers = AppLayers::default();
        let (window, _) = image([W, H], 1, 1, |_, _| 0);
        let tree = [drawn(5), drawn(2)];
        let mut sent = Vec::new();
        for number in 1..=2 {
            // The buffer itself only names the picture.
            let (named, reader) = image([W, H], 2, number, |_, _| 0);
            let picture = slot(number as u32).unwrap();
            let frame = frame(&named);
            layers.check(id(5), KIND, &frame).unwrap();
            (layers.enqueue(id(5), KIND, frame, Some(&reader), None, |_, _| {
                Ok(Some(Arc::clone(&picture)))
            }))
            .unwrap();
            sent = layers.latch(&[id(5)], 1);
            let shown = layers.compose(id(2), &tree, &window).unwrap();
            assert!(Arc::ptr_eq(shown.slot.as_ref().unwrap(), &picture));
        }
        let released = |sent: &[Message]| sent.iter().filter(|(_, code, _)| *code == 2).count();
        // The window still draws from the first one until it confirms this.
        assert_eq!(released(&sent), 0);
        // Then the first buffer returns before the second frame completes.
        let codes: Vec<_> = layers.finish().iter().map(|(_, code, _)| *code).collect();
        assert_eq!(codes, [2, 1, 1]);
        assert!(layers.finish().is_empty());

        // More than one on its way. Each image keeps what waits for it.
        let queue = |layers: &mut AppLayers, number: i64, shared: bool| {
            let (named, reader) = image([W, H], 2, number, |_, _| 0);
            let picture = shared.then(|| slot(number as u32).unwrap());
            (layers.enqueue(id(5), KIND, frame(&named), Some(&reader), None, |_, _| {
                Ok(picture)
            }))
            .unwrap();
        };
        let step = |layers: &mut AppLayers, serial: u32| {
            assert_eq!(released(&layers.latch(&[id(5)], 1)), 0);
            layers.compose(id(2), &tree, &window).unwrap();
            layers.offer(serial);
        };
        for number in 3..=5 {
            queue(&mut layers, number, true);
            assert!(layers.next_is_picture(id(2), &tree, &window));
            step(&mut layers, number as u32 * 10);
        }
        assert!(layers.read(7).is_empty() && layers.displayed(7).is_empty());
        // The GPU is done with 4, so nothing draws from 2 or 3 again.
        assert_eq!(released(&layers.read(40)), 2);
        assert!(layers.read(40).is_empty(), "each buffer returns once");
        let codes = |sent: Vec<Message>| sent.iter().map(|(_, code, _)| *code).collect::<Vec<_>>();
        assert_eq!(codes(layers.displayed(30)), [1]);
        assert_eq!(codes(layers.displayed(50)), [1, 2, 1], "4 was skipped");
        assert!(layers.finish().is_empty());

        // What has to be mixed, or is not in GPU memory, waits for its turn.
        queue(&mut layers, 6, true);
        let (other, _) = image([W, H], 1, 2, |_, _| 0);
        assert!(layers.next_is_picture(id(2), &tree, &window));
        assert!(!layers.next_is_picture(id(2), &tree, &other));
        let half = Drawn {
            alpha: 0.5,
            ..drawn(5)
        };
        assert!(!layers.next_is_picture(id(2), &[half, drawn(2)], &window));
        queue(&mut layers, 7, false);
        assert!(!layers.next_is_picture(id(2), &tree, &window));
        queue(&mut layers, 8, true);
        layers.latch(&[id(5)], 1);
        layers.finish();

        let faint = Drawn {
            alpha: 0.5,
            ..drawn(5)
        };
        let shown = layers.compose(id(2), &[faint, drawn(2)], &window).unwrap();
        assert!(shown.slot.is_none());
        // The top row is the last one of GL: R, G and B are 3, 2 and 3.
        assert_eq!(read(&shown.file, [W, H])[0], BLACK | 2 << 16 | 1 << 8 | 2);
        // What was read stays read, and its buffer waits for nothing more.
        assert!(
            layers.layers[&id(5)]
                .shown
                .as_ref()
                .unwrap()
                .0
                .slot
                .is_none()
        );
    }

    #[test]
    fn a_window_covers_its_layer_except_where_it_is_clear() {
        let mut layers = AppLayers::default();
        let size = [8, 6];
        let half = 0x8000_0080; // premultiplied red at half
        let (window, _) = image(size, 1, 1, |x, y| match (x, y) {
            (_, 0) => GREEN,
            (0, 3) => half,
            _ => 0,
        });
        let (view, reader) = image([4, 4], 2, 7, |_, _| 0x00ff_0000);
        show(&mut layers, 5, &view, &reader);
        let below = Drawn {
            offset: [0., 1.],
            ..drawn(5)
        };
        let shown = layers.compose(id(2), &[below, drawn(2)], &window).unwrap();
        let pixels = read(&shown.file, size);
        assert_eq!(pixels[0], GREEN);
        assert_eq!(pixels[8], 0xffff_0000);
        assert_eq!(pixels[8 + 4], BLACK); // outside the view
        assert_eq!(pixels[3 * 8], 0xff7f_0080);
        assert_eq!(pixels[5 * 8], BLACK);
        // An opaque window hides everything below it.
        layers.window_opacity(id(2), true);
        assert!(layers.dirty());
        let shown = layers.compose(id(2), &[below, drawn(2)], &window).unwrap();
        assert!(Arc::ptr_eq(&shown.file, &window.file));
    }

    #[test]
    fn a_smaller_buffer_fills_its_destination_and_a_fill_stops_at_its_clip() {
        let mut layers = AppLayers::default();
        let size = [8, 4];
        let (window, _) = image(size, 1, 1, |_, _| 0);
        let (view, reader) = image([4, 2], 2, 7, |x, _| if x < 2 { RED } else { GREEN });
        show(&mut layers, 5, &view, &reader);
        let stretch = Content {
            destination: Some([0, 0, 8, 4]),
            ..Content::default()
        };
        layers.change(id(5), KIND, stretch);
        let fill = Content {
            color: Some([0., 0., 1.]),
            ..Content::default()
        };
        layers.change(id(6), COLOR, fill);
        let corner = Drawn {
            clip: [6., 2., 100., 100.],
            ..drawn(6)
        };
        let tree = [drawn(5), corner, drawn(2)];
        let shown = layers.compose(id(2), &tree, &window).unwrap();
        let pixels = read(&shown.file, size);
        assert_eq!((pixels[0], pixels[7]), (RED, GREEN));
        assert_eq!(pixels[3 * 8 + 5], GREEN);
        assert_eq!(pixels[3 * 8 + 6], 0xffff_0000);
        assert_eq!(pixels[8 + 6], GREEN);
    }

    #[test]
    fn a_malformed_colour_never_spills_into_another_channel() {
        let mut target = [0xffff_ffff, 0xffff_ffff];
        blend(&mut target, &[0x0000_00ff, 0x00ff_ff00], 255);
        assert_eq!(target, [0xffff_ffff; 2]);
        let mut target = [GREEN];
        blend(&mut target, &[RED], 0);
        assert_eq!(target, [GREEN]);
    }

    #[test]
    fn backpressure_keeps_every_frame_and_its_absence_keeps_the_newest() {
        for (keep, expected) in [(true, [1, 2, 3]), (false, [3, 3, 3])] {
            let mut layers = AppLayers::default();
            layers.change(
                id(5),
                KIND,
                Content {
                    backpressure: Some(keep),
                    ..Content::default()
                },
            );
            for number in 1..=3 {
                let (image, reader) = image([4, 4], 2, number, |_, _| 0);
                let frame = frame(&image);
                layers.check(id(5), KIND, &frame).unwrap();
                layers
                    .enqueue(id(5), KIND, frame, Some(&reader), None, |_, _| Ok(None))
                    .unwrap();
            }
            assert_eq!(layers.waiting().collect::<Vec<_>>(), [id(5)]);
            let (extra, _) = image([4, 4], 2, 4, |_, _| 0);
            let refused = layers.check(id(5), KIND, &frame(&extra)).unwrap_err();
            assert_eq!(refused.kind(), io::ErrorKind::WouldBlock);
            let mut released = 0;
            for number in expected {
                let sent = layers.latch(&[id(5)], 1);
                released += sent.iter().filter(|(_, code, _)| *code == 2).count();
                let shown = &layers.layers[&id(5)].shown.as_ref().unwrap().0;
                assert_eq!(shown.number, number);
                // The image of this frame asks for the next one, and only then.
                let (window, _) = image([4, 4], 1, 9, |_, _| 0);
                layers
                    .compose(id(2), &[drawn(5), drawn(2)], &window)
                    .unwrap();
                assert_eq!(layers.dirty(), keep && number < 3);
            }
            assert_eq!(released, 2);
            assert!(layers.waiting().next().is_none());
        }
    }

    #[test]
    fn a_565_frame_is_widened() {
        let size = [5, 2];
        // Two 16-bit pixels in each word: red, green, blue, white, black.
        let row = [0x07e0_f800, 0xffff_001f, 0, 0];
        let (writer, reader) = shared_memory(16384, true).unwrap();
        let mut pixels = Pixels::canvas(&writer, 16384).unwrap();
        pixels.pixels()[..4].copy_from_slice(&row);
        pixels.pixels()[4..8].copy_from_slice(&row);
        let image = Image {
            file: Arc::new(reader.unwrap()),
            size,
            stride: 8,
            format: RGB_565,
            buffer: 1,
            number: 1,
            slot: None,
            memory: None,
        };
        let wide = image.widened().unwrap();
        assert_eq!((wide.format, wide.stride, wide.size), (2, 8, size));
        let expected = [RED, GREEN, 0xffff_0000, 0xffff_ffff, BLACK];
        assert_eq!(read(&wide.file, [8, 2])[..5], expected);
        assert_eq!(read(&wide.file, [8, 2])[8..13], expected);
    }

    #[test]
    fn a_layer_takes_frames_only_from_its_listener_in_order_and_from_a_free_buffer() {
        let mut layers = AppLayers::default();
        let (first, reader) = image([4, 4], 2, 5, |_, _| 0);
        assert!(layers.check(id(6), COLOR, &frame(&first)).is_err());
        show(&mut layers, 5, &first, &reader);
        let (next, _) = image([4, 4], 2, 6, |_, _| 0);
        layers.check(id(5), KIND, &frame(&next)).unwrap();
        let mut wrong = frame(&next);
        wrong.listener = 8;
        assert!(layers.check(id(5), KIND, &wrong).is_err());
        let mut wrong = frame(&next);
        wrong.buffer = first.buffer; // still on screen
        assert!(layers.check(id(5), KIND, &wrong).is_err());
        let mut wrong = frame(&next);
        wrong.number = 5;
        assert!(layers.check(id(5), KIND, &wrong).is_err());
        let mut wrong = frame(&next);
        wrong.dataspace = 0x9c6_0000; // BT2020 PQ
        assert!(layers.check(id(5), KIND, &wrong).is_err());
        // Only the listener of the layer empties its cache.
        assert!(!layers.evict(8, 5) && layers.cached(id(5), 5).is_some());
        assert!(layers.evict(5, 5) && layers.cached(id(5), 5).is_none());
        let unknown = layers.enqueue(id(5), KIND, frame(&next), None, None, |_, _| Ok(None));
        assert!(unknown.is_err());
        assert_eq!(layers.remove(id(5)), Some(5));
        assert_eq!(layers.finish().len(), 1);
    }
}
