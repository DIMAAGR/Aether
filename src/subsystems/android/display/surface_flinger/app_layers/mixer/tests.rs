use super::super::{AppLayers, Drawn, LayerId};
use super::*;
use crate::platforms::iosurface_hub::tests::painted;
use crate::platforms::memory::file::{Pixels, shared_memory};
use crate::subsystems::android::display::scene::AppLayer;
use crate::subsystems::android::display::scene_wire::app_layers::Content;
use crate::subsystems::android::display::scene_wire::drawing::Frame;

const SIZE: [i32; 2] = [60, 80];

fn id(node: i32) -> LayerId {
    LayerId::from_binder(0x1_0000_0000 | node as u64).unwrap()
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
fn image(slot: Option<Arc<Slot>>, size: [i32; 2], format: i32, number: i64) -> super::super::Image {
    let stride = (size[0] + 3) & !3;
    let bytes = (stride as u64 * size[1] as u64 * 4).next_multiple_of(16384);
    let (_, reader) = shared_memory(bytes, true).unwrap();
    super::super::Image {
        file: Arc::new(reader.unwrap()),
        size,
        stride,
        format,
        buffer: number as u64,
        number,
        slot,
        memory: None,
    }
}
fn show(layers: &mut AppLayers, node: i32, image: &super::super::Image, opaque: bool) {
    let kind = AppLayer {
        buffered: true,
        filled: false,
        opaque,
    };
    let frame = Frame {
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
    };
    let reader = image.file.try_clone().unwrap();
    layers.check(id(node), kind, &frame).unwrap();
    (layers.enqueue(id(node), kind, frame, Some(&reader), None, |_, _| {
        Ok(image.slot.clone())
    }))
    .unwrap();
    layers.latch(&[id(node)], 1);
}
fn read(image: &super::super::Image) -> Vec<[u8; 4]> {
    let file = image.rows().unwrap();
    let pixels = Pixels::source(&*file, image.bytes()).unwrap();
    let mut row = vec![0; image.size[0] as usize];
    let mut out = Vec::new();
    for y in 0..image.size[1] {
        pixels.read((y * image.stride) as usize, &mut row);
        out.extend(row.iter().map(|pixel| pixel.to_le_bytes()));
    }
    out
}
/// Premultiplied colours that differ in every pixel.
fn noise(seed: i32, alpha: Option<u8>) -> impl Fn(i32, i32) -> [u8; 4] {
    move |x, y| {
        let n = (x * 7919 + y * 104_729 + seed * 31_337) as u32;
        let a = alpha.unwrap_or((n >> 3) as u8);
        let part = |shift: u32| {
            ((n.wrapping_mul(2_654_435_761) >> shift & 0xff) * u32::from(a) / 255) as u8
        };
        [part(0), part(8), part(16), a]
    }
}
fn hub() -> Option<Arc<IosurfaceHub>> {
    Some(Arc::new(IosurfaceHub::new().unwrap()))
}

#[test]
fn the_gpu_mixes_the_same_picture_as_the_memory_path() {
    let window = |clear: bool| {
        let paint = noise(3, None);
        // Only some rows of the window have anything.
        let paint = move |x, y| {
            if clear || !(20..40).contains(&y) {
                [0; 4]
            } else {
                paint(x, y)
            }
        };
        image(Some(painted(SIZE, false, paint)), SIZE, 1, 1)
    };
    let half = Drawn {
        alpha: 0.5,
        ..drawn(5)
    };
    let small = Drawn {
        scale: [1.5, 0.75],
        offset: [7., 9.],
        clip: [10., 0., 50., 33.],
        ..drawn(5)
    };
    let outside = Drawn {
        offset: [-13., 41.],
        ..drawn(5)
    };
    let cases = [
        ("under the window", vec![drawn(5), drawn(2)], false, true),
        (
            "hiding a part of a colour",
            vec![drawn(6), outside, drawn(2)],
            false,
            true,
        ),
        ("half clear", vec![half, drawn(2)], false, true),
        ("half clear, alone", vec![half, drawn(2)], true, false),
        ("scaled and cut", vec![small, drawn(2)], false, false),
        ("partly outside", vec![outside, drawn(2)], false, true),
        ("over the window", vec![drawn(2), small], false, false),
        (
            "with a colour",
            vec![drawn(6), half, drawn(2)],
            false,
            false,
        ),
    ];
    for (name, tree, clear, opaque) in cases {
        let window = window(clear);
        let layer = image(Some(painted(SIZE, false, noise(1, None))), SIZE, 1, 1);
        let [gpu, memory] = [hub(), None].map(|hub| {
            let mut layers = AppLayers::default();
            layers.mixing = hub.map(Mixing::opened);
            show(&mut layers, 5, &layer, opaque);
            let color = AppLayer {
                buffered: false,
                filled: true,
                opaque: false,
            };
            let content = Content {
                color: Some([0.2, 0.4, 0.8]),
                ..Content::default()
            };
            layers.change(id(6), color, content);
            layers.compose(id(2), &tree, &window).unwrap()
        });
        assert!(gpu.slot.is_some() && memory.slot.is_none(), "{name}");
        let (gpu, memory) = (read(&gpu), read(&memory));
        for (i, (a, b)) in gpu.iter().zip(&memory).enumerate() {
            // The window ignores the alpha of what the memory path copies.
            let near = a[..3].iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= 2) && a[3] == 255;
            assert!(near, "{name}, {},{}: {a:?} {b:?}", i % 60, i / 60);
        }
    }
}

#[test]
fn the_canvas_on_the_screen_is_never_the_one_drawn_on() {
    let mut layers = AppLayers::default();
    layers.mixing = hub().map(Mixing::opened);
    let window = image(Some(painted(SIZE, false, |_, _| [0; 4])), SIZE, 1, 1);
    let tree = [
        Drawn {
            alpha: 0.5,
            ..drawn(5)
        },
        drawn(2),
    ];
    let mut shown: Vec<Arc<Slot>> = Vec::new();
    for number in 1..=5 {
        let shade = move |_, _| [number as u8 * 20, 0, 0, 255];
        let layer = image(Some(painted(SIZE, true, shade)), SIZE, 1, number);
        show(&mut layers, 5, &layer, true);
        let before = shown
            .last()
            .map(|slot| read(&image(Some(slot.clone()), SIZE, 2, 1)));
        let next = layers.compose(id(2), &tree, &window).unwrap();
        if let (Some(before), Some(last)) = (before, shown.last()) {
            assert!(!Arc::ptr_eq(last, next.slot.as_ref().unwrap()));
            assert_eq!(read(&image(Some(last.clone()), SIZE, 2, 1)), before);
        }
        assert_eq!(read(&next)[0][2].abs_diff(number as u8 * 10), 0);
        shown.extend(next.slot);
    }
    assert!(Arc::ptr_eq(&shown[0], &shown[2]) && Arc::ptr_eq(&shown[1], &shown[3]));
    // The producer is gone, and so is what was kept of its older pictures.
    assert!(
        layers
            .mixing
            .as_ref()
            .unwrap()
            .mixer
            .as_ref()
            .unwrap()
            .known
            .len()
            <= 3
    );
}

#[test]
fn a_picture_in_memory_or_a_failure_of_the_gpu_leaves_the_memory_path() {
    let mut layers = AppLayers::default();
    layers.mixing = hub().map(Mixing::opened);
    let tree = [
        Drawn {
            alpha: 0.5,
            ..drawn(5)
        },
        drawn(2),
    ];
    let window = image(Some(painted(SIZE, false, |_, _| [0; 4])), SIZE, 1, 1);
    show(&mut layers, 5, &image(None, SIZE, 1, 1), true);
    let next = layers.compose(id(2), &tree, &window).unwrap();
    assert!(next.slot.is_none() && layers.mixing.as_ref().unwrap().mixer.is_none());

    // A canvas this wide cannot be made, so the session goes on in memory.
    let wide = [4100, 2];
    let window = image(Some(painted(wide, false, |_, _| [0; 4])), wide, 1, 2);
    let paint = |_, _| [0, 0, 200, 255];
    show(
        &mut layers,
        5,
        &image(Some(painted(wide, true, paint)), wide, 1, 2),
        true,
    );
    let next = layers.compose(id(2), &tree, &window).unwrap();
    assert!(next.slot.is_none() && layers.mixing.is_none());
    assert_eq!(read(&next)[0], [100, 0, 0, 255]);
}

/// A layer that does not move, under a window that comes back every frame.
#[test]
fn the_picture_stays_the_same_while_the_gpu_opens_rests_and_returns() {
    let mut layers = AppLayers::default();
    layers.mixing = hub().map(Mixing::new);
    let half = Drawn {
        alpha: 0.5,
        ..drawn(5)
    };
    let tree = [half, drawn(2)];
    let still = image(Some(painted(SIZE, true, noise(1, Some(255)))), SIZE, 1, 1);
    show(&mut layers, 5, &still, true);
    let window = image(Some(painted(SIZE, false, |_, _| [0; 4])), SIZE, 1, 1);
    let first = layers.compose(id(2), &tree, &window).unwrap();
    assert!(first.slot.is_none(), "one frame does not open the GPU");
    let expected = read(&first);
    let same = |next: &super::super::Image| {
        (read(next).iter().zip(&expected)).all(|(a, b)| (0..3).all(|c| a[c].abs_diff(b[c]) <= 2))
    };
    fn mixing(layers: &mut AppLayers) -> &mut Mixing {
        layers.mixing.as_mut().unwrap()
    }
    // Frames go on in memory until it is open, and none is lost.
    let until_gpu = |layers: &mut AppLayers| {
        mixing(layers).mixed_in_memory(Duration::from_secs(1));
        let end = Instant::now() + Duration::from_secs(20);
        let mut in_memory = 0;
        loop {
            let next = layers.compose(id(2), &tree, &window).unwrap();
            assert!(same(&next));
            if let Some(slot) = next.slot {
                return (in_memory, slot);
            }
            in_memory += 1;
            assert!(Instant::now() < end, "it never opened");
        }
    };
    let (in_memory, canvas) = until_gpu(&mut layers);
    assert!(in_memory > 0 && mixing(&mut layers).mixer.is_some());
    let canvas = {
        let shown = canvas;
        Arc::downgrade(&shown)
    };

    // Without a frame for a while its memory goes, and the pipelines stay.
    let rest = layers.rest_at().unwrap();
    mixing(&mut layers)
        .rest(rest - Duration::from_millis(1))
        .unwrap();
    assert!(mixing(&mut layers).mixer.is_some());
    mixing(&mut layers).rest(rest).unwrap();
    assert!(mixing(&mut layers).mixer.is_none() && canvas.upgrade().is_none());
    assert!(mixing(&mut layers).prepared.is_some() && layers.rest_at().is_none());
    assert_eq!(until_gpu(&mut layers).0, 0, "nothing has to open again");

    // One that goes at once keeps what the window may still be told to show.
    let next = layers.compose(id(2), &tree, &window).unwrap().slot.unwrap();
    let canvas = Arc::downgrade(&next);
    drop(next);
    mixing(&mut layers).suspend();
    assert!(mixing(&mut layers).mixer.is_none() && canvas.upgrade().is_some());
}

/// The window mixes what is in GPU memory. The rest stays with the CPU, and a
/// picture that was read once goes back to the window.
#[test]
fn the_window_gets_the_scene_unless_a_part_of_it_is_in_memory() {
    use super::super::Whole;
    let mut layers = AppLayers::default();
    layers.in_window = true;
    let half = Drawn {
        alpha: 0.5,
        ..drawn(5)
    };
    let tree = [half, drawn(6), drawn(2)];
    let window = image(
        Some(painted(SIZE, false, |_, y| [0, 0, 0, u8::from(y == 3)])),
        SIZE,
        1,
        1,
    );
    let still = image(Some(painted(SIZE, true, noise(1, Some(255)))), SIZE, 1, 1);
    show(&mut layers, 5, &still, true);
    let scene = |whole: &Whole| match whole {
        Whole::Scene(size, scene) => {
            assert_eq!(*size, SIZE);
            Some(scene[0])
        }
        Whole::Image(_) | Whole::Mixed(_) => None,
    };
    let sent = layers.whole(id(2), &tree, &window, false).unwrap();
    assert!(
        matches!(&sent, Whole::Mixed(image) if image.slot.is_none()),
        "not ready"
    );
    let sent = layers.whole(id(2), &tree, &window, true).unwrap();
    assert_eq!(scene(&sent), Some(2));
    assert!(layers.base.as_ref().unwrap().memory.is_none());
    assert!(layers.mixing.is_none() && layers.rest_at().is_none());

    show(&mut layers, 6, &image(None, SIZE, 1, 2), true);
    let sent = layers.whole(id(2), &tree, &window, true).unwrap();
    assert!(matches!(sent, Whole::Image(_)), "a layer in memory");
    layers.remove(id(6));
    let sent = layers.whole(id(2), &tree, &window, true).unwrap();
    assert_eq!(scene(&sent), Some(2), "the still layer is a picture again");

    // All there is to see goes out as it is, without mixing.
    let clear = image(Some(painted(SIZE, false, |_, _| [0; 4])), SIZE, 1, 2);
    let sent = layers
        .whole(id(2), &[drawn(5), drawn(2)], &clear, true)
        .unwrap();
    assert!(matches!(sent, Whole::Image(image) if image.slot.is_some()));
}

/// The window and one half clear layer, as a dialog over a Flutter app.
#[ignore = "a measurement"]
#[test]
fn mix_bench() {
    const LARGE: [i32; 2] = [1080, 2400];
    let tree = [
        drawn(5),
        Drawn {
            alpha: 0.5,
            ..drawn(6)
        },
        drawn(2),
    ];
    let paint = noise(3, None);
    let paint = move |x, y| {
        if (600..1800).contains(&y) {
            paint(x, y)
        } else {
            [0; 4]
        }
    };
    let window = painted(LARGE, false, paint);
    let pictures = [1, 2, 3].map(|seed| painted(LARGE, true, noise(seed, Some(255))));
    for round in 0..6 {
        let gpu = round % 2 == 1;
        let mut layers = AppLayers::default();
        layers.mixing = gpu.then(hub).flatten().map(Mixing::opened);
        let color = AppLayer {
            buffered: false,
            filled: true,
            opaque: false,
        };
        let content = Content {
            color: Some([0.2, 0.4, 0.8]),
            ..Content::default()
        };
        layers.change(id(6), color, content);
        // The window draws nothing new, as behind a dialog that is still.
        let window = image(Some(Arc::clone(&window)), LARGE, 1, 1);
        let mut times = Vec::new();
        for number in 1..=64_i64 {
            let picture = Arc::clone(&pictures[number as usize % 3]);
            let mut picture = image(Some(picture), LARGE, 1, number);
            picture.buffer = number as u64 % 3 + 1;
            show(&mut layers, 5, &picture, true);
            let start = std::time::Instant::now();
            let next = layers.compose(id(2), &tree, &window).unwrap();
            times.push(start.elapsed().as_micros());
            assert_eq!(next.slot.is_some(), gpu);
            layers.finish();
        }
        let first = times.remove(0);
        times.sort_unstable();
        let [middle, late] = [times.len() / 2, times.len() * 95 / 100].map(|at| times[at]);
        println!("mix gpu={gpu} first_us={first} p50_us={middle} p95_us={late}");
    }
}
