use super::*;

pub(super) const LONG: Duration = Duration::from_secs(5);
const RED: [f32; 4] = [1., 0., 0., 1.];
const GREEN: [f32; 4] = [0., 1., 0., 1.];

pub(super) fn gpu() -> Gpu {
    Gpu::open(64 << 20).unwrap()
}
pub(super) fn whole([w, h]: [usize; 2]) -> [f32; 4] {
    [0., 0., w as f32, h as f32]
}
/// Blue, green, red and alpha of each pixel, from the top.
pub(super) fn pixels(texture: &Texture) -> Vec<[u8; 4]> {
    let [w, h] = texture.size();
    let mut out = vec![[0; 4]; w * h];
    let all = MTLRegion {
        origin: MTLOrigin { x: 0, y: 0, z: 0 },
        size: MTLSize {
            width: w,
            height: h,
            depth: 1,
        },
    };
    // SAFETY: the vector holds every row of the region.
    unsafe {
        (texture.0.texture).getBytes_bytesPerRow_fromRegion_mipmapLevel(
            NonNull::new(out.as_mut_ptr()).unwrap().cast(),
            w * 4,
            all,
            0,
        );
    }
    out
}
fn fill(texture: &Texture, color: impl Fn(usize, usize) -> [u8; 4]) {
    let [w, h] = texture.size();
    let mut from: Vec<_> = (0..w * h).map(|i| color(i % w, i / w)).collect();
    let all = MTLRegion {
        origin: MTLOrigin { x: 0, y: 0, z: 0 },
        size: MTLSize {
            width: w,
            height: h,
            depth: 1,
        },
    };
    // SAFETY: the vector holds every row of the region.
    unsafe {
        (texture.0.texture).replaceRegion_mipmapLevel_withBytes_bytesPerRow(
            all,
            0,
            NonNull::new(from.as_mut_ptr()).unwrap().cast(),
            w * 4,
        );
    }
}
fn color(color: [f32; 4], frame: [f32; 4]) -> Rect<'static> {
    Rect {
        frame,
        clip: [f32::MIN, f32::MIN, f32::MAX, f32::MAX],
        alpha: 1.,
        source: Source::Color(color),
    }
}
fn picture(texture: &Texture, frame: [f32; 4]) -> Rect<'_> {
    Rect {
        source: Source::Texture {
            texture,
            crop: whole(texture.size()),
            opaque: false,
        },
        ..color(RED, frame)
    }
}
fn show(gpu: &mut Gpu, target: &Texture, load: Load, rects: &[Rect<'_>]) -> Vec<[u8; 4]> {
    let ticket = gpu.draw(target, load, rects).unwrap();
    gpu.wait(ticket, LONG).unwrap();
    pixels(target)
}

#[test]
fn rectangles_cover_exactly_their_pixels_inside_their_clip() {
    let mut gpu = gpu();
    let target = gpu.texture([16, 8]).unwrap();
    let blue = Load::Clear([0., 0., 1., 1.]);
    assert!((show(&mut gpu, &target, blue, &[]).iter()).all(|p| *p == [255, 0, 0, 255]));
    let mut clipped = color(GREEN, [-5., 2., 40., 6.]);
    clipped.clip = [3., 0., 9., 5.];
    let shown = show(
        &mut gpu,
        &target,
        blue,
        &[color(RED, [2., 1., 6., 4.]), clipped],
    );
    for (i, pixel) in shown.iter().enumerate() {
        let (x, y) = (i % 16, i / 16);
        let expected = if (3..9).contains(&x) && (2..5).contains(&y) {
            [0, 255, 0, 255]
        } else if (2..6).contains(&x) && (1..4).contains(&y) {
            [0, 0, 255, 255]
        } else {
            [255, 0, 0, 255]
        };
        assert_eq!(*pixel, expected, "{x},{y}");
    }
    // The next frame goes over what is there.
    let kept = show(
        &mut gpu,
        &target,
        Load::Keep,
        &[color(RED, [0., 0., 1., 1.])],
    );
    assert_eq!(kept[0], [0, 0, 255, 255]);
    assert_eq!(kept[1..], shown[1..]);
}

#[test]
fn layers_blend_as_premultiplied_colours() {
    let mut gpu = gpu();
    let target = gpu.texture([4, 1]).unwrap();
    let mut half = color([0.5, 0., 0., 0.5], [0., 0., 2., 1.]);
    let white = Load::Clear([1.; 4]);
    let shown = show(&mut gpu, &target, white, &[half]);
    let near = |a: [u8; 4], b: [u8; 4]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1);
    assert!(near(shown[0], [128, 128, 255, 255]) && shown[2] == [255; 4]);
    half.alpha = 0.5;
    let shown = show(&mut gpu, &target, white, &[half]);
    assert!(near(shown[0], [191, 191, 255, 255]), "{:?}", shown[0]);
    // A clear picture shows what is under it. Without its alpha it does not.
    let clear = gpu.texture([4, 1]).unwrap();
    fill(&clear, |_, _| [0, 200, 0, 0]);
    let over = picture(&clear, [0., 0., 4., 1.]);
    let under = color([0., 0., 0., 1.], [0., 0., 4., 1.]);
    let shown = show(&mut gpu, &target, white, &[under, over]);
    assert_eq!(shown[0], [0, 200, 0, 255]);
    let mut opaque = over;
    if let Source::Texture { opaque, .. } = &mut opaque.source {
        *opaque = true;
    }
    let shown = show(&mut gpu, &target, white, &[opaque]);
    assert_eq!(shown[0], [0, 200, 0, 255]);
}

#[test]
fn a_picture_is_copied_texel_by_texel_and_never_reads_past_its_crop() {
    let mut gpu = gpu();
    let source = gpu.texture([8, 6]).unwrap();
    let texel = |x: usize, y: usize| [(x * 30) as u8, (y * 40) as u8, 7, 255];
    fill(&source, texel);
    let target = gpu.texture([8, 6]).unwrap();
    let mut rect = picture(&source, whole([8, 6]));
    let shown = show(&mut gpu, &target, Load::Discard, &[rect]);
    assert!((shown.iter().enumerate()).all(|(i, p)| *p == texel(i % 8, i / 8)));
    let set = |rect: &mut Rect<'_>, area: [f32; 4]| {
        if let Source::Texture { crop, .. } = &mut rect.source {
            *crop = area;
        }
    };
    // Two texels over the whole target, whose neighbours have other colours.
    fill(&source, |x, y| {
        if (2..4).contains(&x) && y == 1 {
            [9, 9, 9, 255]
        } else {
            [255; 4]
        }
    });
    set(&mut rect, [2., 1., 4., 2.]);
    let shown = show(&mut gpu, &target, Load::Discard, &[rect]);
    assert!(shown.iter().all(|p| *p == [9, 9, 9, 255]));
    // Only a part is seen, and it stays where it was.
    fill(&source, texel);
    set(&mut rect, whole([8, 6]));
    rect.clip = [3., 2., 5., 4.];
    let shown = show(&mut gpu, &target, Load::Clear([0.; 4]), &[rect]);
    assert_eq!(shown[2 * 8 + 3], texel(3, 2));
    assert_eq!((shown[2 * 8 + 5], shown[0]), ([0; 4], [0; 4]));
}

#[test]
fn a_frame_sees_what_the_one_before_drew() {
    let mut gpu = gpu();
    // A long frame on `a` and at once a short one that shows only its last
    // rows, which the GPU draws at the end.
    let size = [2048, 2048];
    let a = gpu.texture(size).unwrap();
    let b = gpu.texture([64, 64]).unwrap();
    let pattern = gpu.texture([64, 64]).unwrap();
    for i in 1..30_u8 {
        fill(&pattern, |_, _| [0, 0, i, 255]);
        let layers = [picture(&pattern, whole(size)); 64];
        gpu.draw(&a, Load::Discard, &layers).unwrap();
        let mut end = picture(&a, whole([64, 64]));
        if let Source::Texture { crop, .. } = &mut end.source {
            *crop = [1984., 1984., 2048., 2048.];
        }
        let shown = show(&mut gpu, &b, Load::Discard, &[end]);
        assert!(shown.iter().all(|p| *p == [0, 0, i, 255]), "{i}");
    }
}

#[test]
fn a_texture_in_use_outlives_its_owner_and_the_budget_counts_it() {
    let mut gpu = gpu();
    let size = [1024, 1024];
    let target = gpu.texture(size).unwrap();
    let before = gpu.used();
    let source = gpu.texture(size).unwrap();
    fill(&source, |_, _| [1, 2, 3, 255]);
    let ticket = (gpu.draw(&target, Load::Discard, &[picture(&source, whole(size))])).unwrap();
    drop(source);
    assert!(gpu.used() > before);
    gpu.wait(ticket, LONG).unwrap();
    assert!(gpu.finished(ticket));
    assert_eq!(gpu.used(), before);
    assert_eq!(pixels(&target)[7], [1, 2, 3, 255]);
    drop(target);
    assert_eq!(gpu.used(), 0);
}

#[test]
fn what_cannot_be_drawn_is_refused_before_the_gpu_hears_of_it() {
    let mut gpu = gpu();
    let kind = |result: io::Result<Ticket>| result.unwrap_err().kind();
    use io::ErrorKind::{InvalidInput, StorageFull, TimedOut, WouldBlock};
    let side = gpu.capabilities().max_side;
    for size in [[0, 1], [1, 0], [side + 1, 1], [1, usize::MAX]] {
        assert_eq!(gpu.texture(size).err().unwrap().kind(), InvalidInput);
    }
    assert_eq!(gpu.texture([side, side]).err().unwrap().kind(), StorageFull);
    let target = gpu.texture([8, 8]).unwrap();
    let source = gpu.texture([8, 8]).unwrap();
    let foreign = Gpu::open(1 << 20).unwrap().texture([8, 8]).unwrap();
    let area = whole([8, 8]);
    let mut outside = picture(&source, area);
    if let Source::Texture { crop, .. } = &mut outside.source {
        crop[2] = 9.;
    }
    let mut loud = color(RED, area);
    loud.alpha = 1.5;
    for (i, rect) in [
        picture(&foreign, area),
        picture(&target, area),
        outside,
        loud,
        color(RED, [0., f32::NAN, 1., 1.]),
        color([f32::INFINITY; 4], area),
    ]
    .into_iter()
    .enumerate()
    {
        let all = [color(RED, area), rect];
        assert_eq!(
            kind(gpu.draw(&target, Load::Keep, &all)),
            InvalidInput,
            "{i}"
        );
    }
    assert_eq!(kind(gpu.draw(&foreign, Load::Keep, &[])), InvalidInput);
    let many = [color(RED, area); RECORDS + 1];
    assert_eq!(kind(gpu.draw(&target, Load::Keep, &many)), InvalidInput);
    assert_eq!(gpu.wait(Ticket(1), LONG).unwrap_err().kind(), InvalidInput);

    // Heavy frames, until the GPU has as many as it may have.
    let big = gpu.texture([2048, 2048]).unwrap();
    let heavy = [color([0.; 4], whole([2048, 2048])); RECORDS];
    let mut last = None;
    let full = (0..100).any(|_| match gpu.draw(&big, Load::Keep, &heavy) {
        Ok(ticket) => {
            last = Some(ticket);
            false
        }
        Err(error) => error.kind() == WouldBlock,
    });
    assert!(full);
    let last = last.unwrap();
    assert_eq!(gpu.wait(last, Duration::ZERO).unwrap_err().kind(), TimedOut);
    gpu.wait(last, LONG).unwrap();
    gpu.draw(&target, Load::Keep, &[]).unwrap();
}

#[cfg(feature = "keystore")]
#[test]
fn a_surface_is_shown_and_drawn_on_without_a_copy_either_way_up() {
    use crate::platforms::iosurface_hub::tests::{H, W, surface};
    let mut gpu = gpu();
    let raws = [(); 2].map(|()| NonNull::new(surface()).unwrap());
    // SAFETY: owned surfaces, which the test keeps until the end.
    let [raw, other]: [&IOSurfaceRef; 2] = raws.map(|raw| unsafe { raw.cast().as_ref() });
    let size = [W as usize, H as usize];
    // Every row holds its own number.
    let rows = |all: &[[u8; 4]]| all.chunks(size[0]).map(|row| row[0][2]).collect::<Vec<_>>();
    let was = rows(&pixels(&gpu.import(raw, false).unwrap()));
    let turned: Vec<_> = was.iter().rev().copied().collect();
    assert_ne!(was, turned);
    let target = gpu.texture(size).unwrap();
    let canvas = gpu.import(other, true).unwrap();
    for bottom_up in [false, true] {
        let shared = gpu.import(raw, bottom_up).unwrap();
        assert_eq!(shared.size(), size);
        let mut opaque = picture(&shared, whole(size));
        if let Source::Texture { opaque, .. } = &mut opaque.source {
            *opaque = true;
        }
        let expected = [&was, &turned][usize::from(bottom_up)];
        let shown = show(&mut gpu, &target, Load::Discard, &[opaque]);
        assert_eq!(rows(&shown), *expected);
        // Drawn on a surface that is itself upside down.
        let shown = show(&mut gpu, &canvas, Load::Discard, &[opaque]);
        assert!(rows(&shown).iter().eq(expected.iter().rev()));
        // A crop is counted from the top of the picture, whatever its memory.
        if let Source::Texture { crop, .. } = &mut opaque.source {
            *crop = [0., 1., W as f32, 2.];
        }
        let shown = show(&mut gpu, &target, Load::Discard, &[opaque]);
        assert!(rows(&shown).iter().all(|row| *row == expected[1]));
    }
    // The top of the picture is the end of its memory.
    let top = color(GREEN, [0., 0., W as f32, 1.]);
    let shown = show(&mut gpu, &canvas, Load::Clear([1., 0., 0., 1.]), &[top]);
    assert_eq!(shown[0], [0, 0, 255, 255]);
    assert_eq!(shown[shown.len() - 1], [0, 255, 0, 255]);
    // SAFETY: the base of the surface, which is mapped while it exists.
    let first = unsafe { other.base_address().cast::<[u8; 4]>().read() };
    assert_eq!(first, [0, 0, 255, 255]);
}

/// Run by `tests/differential/host/layers_bench.sh`.
#[ignore = "a measurement"]
#[test]
fn layers_bench() {
    use std::time::Instant;
    let frames: usize = std::env::var("FRAMES").unwrap().parse().unwrap();
    let mut gpu = Gpu::open(256 << 20).unwrap();
    let size = [1080, 2400];
    let texels = |alpha: fn(usize) -> usize| {
        move |x: usize, y: usize| [x & 127, y & 127, 64, 255].map(|c| (c * alpha(y) / 255) as u8)
    };
    let page = gpu.texture(size).unwrap();
    fill(&page, texels(|_| 255));
    let shade = gpu.texture(size).unwrap();
    fill(&shade, texels(|y| if y < 1200 { 0 } else { 128 }));
    let tile = gpu.texture([512, 512]).unwrap();
    fill(&tile, texels(|_| 255));
    let target = gpu.texture(size).unwrap();
    for name in ["app", "layers64"] {
        let (mut cpu, mut all) = (Vec::with_capacity(frames), Vec::with_capacity(frames));
        for frame in 0..frames + 30 {
            let start = Instant::now();
            let half = |texture, frame| Rect {
                alpha: 0.5,
                ..picture(texture, frame)
            };
            let ticket = if name == "app" {
                let layers = [
                    picture(&page, whole(size)),
                    picture(&shade, whole(size)),
                    half(&tile, [0., 2300., 1080., 2400.]),
                ];
                gpu.draw(&target, Load::Clear([0.; 4]), &layers)
            } else {
                let layers: [_; 64] = std::array::from_fn(|i| {
                    let (x, y) = ((i % 8 * 90) as f32, (i / 8 * 260) as f32);
                    half(&tile, [x, y, x + 400., y + 500.])
                });
                gpu.draw(&target, Load::Clear([0.; 4]), &layers)
            };
            let sent = start.elapsed();
            gpu.wait(ticket.unwrap(), LONG).unwrap();
            if frame >= 30 {
                cpu.push(sent.as_secs_f64() * 1e6);
                all.push(start.elapsed().as_secs_f64() * 1e6);
            }
        }
        cpu.sort_by(f64::total_cmp);
        all.sort_by(f64::total_cmp);
        let (middle, high) = (frames / 2, frames * 95 / 100);
        println!(
            "\n{{\"who\":\"core\",\"scene\":\"{name}\",\"n\":{frames},\"cpu_p50\":{:.1},\"cpu_p95\":{:.1},\"all_p50\":{:.1},\"all_p95\":{:.1}}}",
            cpu[middle], cpu[high], all[middle], all[high]
        );
        let path = format!("{}.{name}", std::env::var("PICTURE").unwrap());
        std::fs::write(path, pixels(&target).as_flattened()).unwrap();
    }
}

#[test]
fn each_rectangle_shows_its_own_texture() {
    let mut gpu = gpu();
    let make = |shade: u8| {
        let texture = gpu.texture([2, 2]).unwrap();
        fill(&texture, |_, _| [shade, 0, 0, 255]);
        texture
    };
    let (a, b) = (make(10), make(20));
    let target = gpu.texture([4, 1]).unwrap();
    let rects = [
        picture(&a, [0., 0., 1., 1.]),
        picture(&a, [-9., 0., -5., 1.]),
        color(GREEN, [1., 0., 2., 1.]),
        picture(&b, [2., 0., 3., 1.]),
        picture(&a, [3., 0., 4., 1.]),
    ];
    let shown = show(&mut gpu, &target, Load::Clear([0.; 4]), &rects);
    assert_eq!(
        shown,
        [
            [10, 0, 0, 255],
            [0, 255, 0, 255],
            [20, 0, 0, 255],
            [10, 0, 0, 255]
        ]
    );
}
