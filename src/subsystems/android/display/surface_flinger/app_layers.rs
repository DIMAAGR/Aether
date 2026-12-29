//! Pixels of the layers an app hangs under its own window (SurfaceView). The
//! scene owns their place. This owns their buffers and flattens the window
//! and its layers into the one base image the presenter shows.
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

impl Image {
    pub(super) fn new(frame: &Frame, file: &Arc<File>) -> Self {
        Self {
            file: Arc::clone(file),
            size: [frame.width, frame.height],
            stride: frame.stride,
            format: frame.format,
            buffer: frame.buffer,
            number: frame.number,
            slot: frame.slot.clone(),
            memory: None,
        }
    }

    /// The same image with its pixels in memory, as composition reads them.
    pub(super) fn readable(mut self) -> io::Result<Self> {
        self.file = self.rows()?;
        (self.slot, self.memory) = (None, None);
        Ok(self)
    }

    /// Its pixels in memory, for a reader that does not keep them.
    fn rows(&self) -> io::Result<Arc<File>> {
        match (&self.memory, &self.slot) {
            (Some(memory), _) => Ok(Arc::clone(memory)),
            (None, Some(slot)) => slot.pixels(self.stride),
            (None, None) => Ok(Arc::clone(&self.file)),
        }
    }

    /// The same picture in RGBX 8888. An RGB 565 buffer is widened for every
    /// frame, since its producer draws on it again. The rest pass through.
    fn widened(self) -> io::Result<Self> {
        if self.format != RGB_565 {
            return Ok(self);
        }
        let bytes = self.bytes();
        let source = Pixels::source(&self.file, (bytes / 2).next_multiple_of(16384))?;
        let (writer, reader) = shared_memory(bytes, true)?;
        let mut canvas = Pixels::canvas(&writer, bytes)?;
        // Two pixels in each word, and a stride that is a multiple of four.
        let mut words = vec![0; (self.stride / 2) as usize];
        for (y, row) in canvas
            .pixels()
            .chunks_exact_mut(self.stride as usize)
            .take(self.size[1] as usize)
            .enumerate()
        {
            source.read(y * words.len(), &mut words);
            for (x, pixel) in row.iter_mut().enumerate() {
                let v = words[x / 2] >> (16 * (x % 2)) & 0xffff;
                let [r, g, b] = [v >> 11, v >> 5 & 63, v & 31];
                *pixel =
                    BLACK | (b << 3 | b >> 2) << 16 | (g << 2 | g >> 4) << 8 | (r << 3 | r >> 2);
            }
        }
        Ok(Self {
            file: Arc::new(reader.ok_or(io::ErrorKind::InvalidData)?),
            format: 2,
            ..self
        })
    }

    fn bytes(&self) -> u64 {
        (self.stride as u64 * self.size[1] as u64 * 4).next_multiple_of(16384)
    }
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

impl Item<'_> {
    fn covers(&self, [w, h]: [i32; 2]) -> bool {
        self.clip == [0, 0, w, h] && self.opaque && self.alpha == 1.
    }
}

/// The image that is all there is to see, pixel for pixel.
fn alone<'a>(items: &[Item<'a>], size: [i32; 2]) -> Option<&'a Image> {
    let [w, h] = size;
    match items {
        [
            Item {
                frame,
                clip,
                alpha: 1.,
                source: Source::Image { image, crop, .. },
                ..
            },
        ] if *frame == [0., 0., w as f32, h as f32]
            && *clip == [0, 0, w, h]
            && *crop == [0, 0, w, h]
            && image.size == size
            && image.stride == (w + 3) & !3 =>
        {
            Some(image)
        }
        _ => None,
    }
}

fn blend(dst: &mut [u32], src: &[u32], alpha: u32) {
    for (d, &s) in dst.iter_mut().zip(src) {
        // Premultiplied source over an opaque destination. Two channels fit
        // in one word with room for the rounding of each product.
        let scale = |v: u32| {
            if alpha == 255 {
                return v;
            }
            let rb = (v & 0x00ff_00ff) * alpha + 0x0080_0080;
            let ag = ((v >> 8) & 0x00ff_00ff) * alpha + 0x0080_0080;
            (((rb + ((rb >> 8) & 0x00ff_00ff)) >> 8) & 0x00ff_00ff)
                | ((ag + ((ag >> 8) & 0x00ff_00ff)) & 0xff00_ff00)
        };
        let s = scale(s);
        let rest = 255 - (s >> 24);
        let rb = (*d & 0x00ff_00ff) * rest + 0x0080_0080;
        let g = ((*d >> 8) & 0xff) * rest + 0x80;
        let rb = ((rb + ((rb >> 8) & 0x00ff_00ff)) >> 8) & 0x00ff_00ff;
        let g = (g + (g >> 8)) & 0xff00;
        // A malformed source with colour above alpha saturates per channel.
        let r = ((s & 0xff) + (rb & 0xff)).min(255);
        let green = (((s >> 8) & 0xff) + (g >> 8)).min(255);
        let b = (((s >> 16) & 0xff) + (rb >> 16)).min(255);
        *d = BLACK | b << 16 | green << 8 | r;
    }
}

fn cover(image: &Image) -> io::Result<Cover> {
    let pixels = Pixels::source(&*image.rows()?, image.bytes())?;
    let mut row = vec![0; image.size[0] as usize];
    let mut rows: Vec<std::ops::Range<i32>> = Vec::new();
    for y in 0..image.size[1] {
        pixels.read((y * image.stride) as usize, &mut row);
        if row.iter().fold(0, |all, pixel| all | pixel) == 0 {
            continue;
        }
        match rows.last_mut() {
            Some(last) if last.end == y => last.end = y + 1,
            _ => rows.push(y..y + 1),
        }
    }
    Ok(Cover::Rows(rows))
}

/// One row of a scaled image, filtered as a GPU samples it.
fn sample(
    pixels: &Pixels,
    item: &Item<'_>,
    image: &Image,
    crop: [i32; 4],
    y: i32,
    out: &mut [u32],
    rows: &mut [Vec<u32>; 2],
) {
    let [left, top, right, bottom] = item.frame;
    let step = [
        (crop[2] - crop[0]) as f32 / (right - left),
        (crop[3] - crop[1]) as f32 / (bottom - top),
    ];
    let axis = |at: f32, low: i32, high: i32| {
        let at = at.clamp(low as f32, (high - 1) as f32);
        let first = at.floor() as i32;
        (first, (first + 1).min(high - 1), at - first as f32)
    };
    let (y0, y1, fy) = axis(
        crop[1] as f32 + (y as f32 + 0.5 - top) * step[1] - 0.5,
        crop[1],
        crop[3],
    );
    // Reuse storage only. Another process can change the shared source
    // between reads, even when both samples land on the same edge.
    pixels.read((y0 * image.stride) as usize, &mut rows[0]);
    pixels.read((y1 * image.stride) as usize, &mut rows[1]);
    for (x, out) in (item.clip[0]..).zip(out) {
        let (x0, x1, fx) = axis(
            crop[0] as f32 + (x as f32 + 0.5 - left) * step[0] - 0.5,
            crop[0],
            crop[2],
        );
        let channel = |shift: u32| {
            let at = |row: usize, x: i32| ((rows[row][x as usize] >> shift) & 0xff) as f32;
            let line = |row| at(row, x0) * (1. - fx) + at(row, x1) * fx;
            ((line(0) * (1. - fy) + line(1) * fy + 0.5) as u32) << shift
        };
        *out = channel(0) | channel(8) | channel(16) | channel(24);
    }
}

fn paint(canvas: &mut [u32], [w, _]: [i32; 2], stride: i32, item: &Item<'_>) -> io::Result<()> {
    let [left, top, right, bottom] = item.clip;
    let alpha = (item.alpha * 255. + 0.5) as u32;
    let copy = item.opaque && alpha == 255;
    let span = |y: i32| (y * stride + left) as usize..(y * stride + right) as usize;
    debug_assert!(right <= w);
    let (image, crop, rows) = match &item.source {
        Source::Color(color) => {
            if copy {
                for y in top..bottom {
                    canvas[span(y)].fill(*color);
                }
            } else {
                let line = vec![*color; (right - left) as usize];
                for y in top..bottom {
                    blend(&mut canvas[span(y)], &line, alpha);
                }
            }
            return Ok(());
        }
        Source::Image { image, crop, rows } => (*image, *crop, *rows),
    };
    let pixels = Pixels::source(&*image.rows()?, image.bytes())?;
    let [x, y] = [item.frame[0], item.frame[1]];
    let exact = x.fract() == 0.
        && y.fract() == 0.
        && item.frame[2] - x == (crop[2] - crop[0]) as f32
        && item.frame[3] - y == (crop[3] - crop[1]) as f32;
    // Exact opaque rows go straight to the canvas. Only scaling needs
    // source rows in addition to the line passed to blend.
    let mut line = if exact && copy {
        Vec::new()
    } else {
        vec![0; (right - left) as usize]
    };
    let width = if exact { 0 } else { image.size[0] as usize };
    let mut scratch = [vec![0; width], vec![0; width]];
    let mut row = |canvas: &mut [u32], at: i32| {
        if exact {
            let source = (at - y as i32 + crop[1]) * image.stride + (left - x as i32 + crop[0]);
            if copy {
                pixels.read(source as usize, &mut canvas[span(at)]);
                return;
            }
            pixels.read(source as usize, &mut line);
        } else {
            sample(&pixels, item, image, crop, at, &mut line, &mut scratch);
        }
        if item.opaque {
            line.iter_mut().for_each(|pixel| *pixel |= BLACK);
        }
        blend(&mut canvas[span(at)], &line, alpha);
    };
    match rows.filter(|_| exact) {
        Some(rows) => {
            for range in rows {
                let shift = y as i32 - crop[1];
                for at in (range.start + shift).max(top)..(range.end + shift).min(bottom) {
                    row(canvas, at);
                }
            }
        }
        None => {
            for at in top..bottom {
                row(canvas, at);
            }
        }
    }
    Ok(())
}

fn place(drawn: &Drawn, bounds: [f32; 4], [w, h]: [i32; 2]) -> Option<([f32; 4], [i32; 4])> {
    let ([sx, sy], [x, y]) = (drawn.scale, drawn.offset);
    let frame = [
        bounds[0] * sx + x,
        bounds[1] * sy + y,
        bounds[2] * sx + x,
        bounds[3] * sy + y,
    ];
    let edge = |at: usize, low: f32| frame[at].max(drawn.clip[at]).max(low);
    let end = |at: usize, high: i32| frame[at].min(drawn.clip[at]).min(high as f32);
    let clip = [edge(0, 0.), edge(1, 0.), end(2, w), end(3, h)].map(|v| (v + 0.5).floor() as i32);
    (clip[0] < clip[2] && clip[1] < clip[3]).then_some((frame, clip))
}

impl AppLayers {
    pub(super) fn cached(&self, id: LayerId, buffer: u64) -> Option<(i32, [i32; 2], i32)> {
        let layer = self.layers.get(&id)?;
        let (image, _) = layer.cache.get(&buffer)?;
        Some((layer.producer?.0, image.size, image.format))
    }

    /// Whether the app told if this window is opaque. One that is not, as a
    /// player before its video layer exists, is over the black of the display:
    /// its premultiplied RGB is already the result.
    pub(super) fn declared_opacity(&self, id: LayerId) -> bool {
        self.windows.contains_key(&id)
    }

    pub(super) fn window_opacity(&mut self, id: LayerId, opaque: bool) {
        if self.windows.insert(id, opaque) != Some(opaque) {
            self.base = None;
            self.dirty = true;
        }
    }

    /// Something changed since the last composition.
    pub(super) fn dirty(&self) -> bool {
        self.dirty
    }

    pub(super) fn touch(&mut self) {
        self.dirty |= !self.layers.is_empty();
    }

    pub(super) fn waiting(&self) -> impl Iterator<Item = LayerId> + '_ {
        self.layers
            .iter()
            .filter(|(_, layer)| !layer.queued.is_empty())
            .map(|(&id, _)| id)
    }

    /// Whether every frame in the transaction can be taken, before any is.
    pub(super) fn check(&self, id: LayerId, kind: AppLayer, frame: &Frame) -> io::Result<()> {
        if !kind.buffered {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if !SDR.contains(&frame.dataspace) {
            eprintln!(
                "surfaceflinger: unsupported dataspace {:#x} layer={}",
                frame.dataspace,
                id.sequence()
            );
            return Err(io::ErrorKind::Unsupported.into());
        }
        let Some(layer) = self.layers.get(&id) else {
            return Ok(());
        };
        let held = |image: &Image| image.buffer == frame.buffer;
        if layer.listener.is_some_and(|l| l != frame.listener)
            || layer.queued.iter().any(|(_, image, _)| held(image))
            || layer.shown.as_ref().is_some_and(|(image, _)| held(image))
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        // r1 numbers each producer. A new one starts over, and what an old
        // one still sends is late.
        if let Some((_, producer)) = layer.producer
            && (frame.producer_id, frame.number) <= (producer, layer.last)
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if layer.queued.len() >= MAX_QUEUED {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        Ok(())
    }

    fn layer(&mut self, id: LayerId, kind: AppLayer) -> &mut Layer {
        self.layers.entry(id).or_insert_with(|| Layer {
            kind,
            listener: None,
            producer: None,
            content: Content::default(),
            cache: BTreeMap::new(),
            queued: VecDeque::new(),
            shown: None,
            last: 0,
        })
    }

    pub(super) fn change(&mut self, id: LayerId, kind: AppLayer, change: Content) {
        let content = &mut self.layer(id, kind).content;
        content.opaque = change.opaque.or(content.opaque);
        content.backpressure = change.backpressure.or(content.backpressure);
        content.ignore_destination = change.ignore_destination.or(content.ignore_destination);
        content.color = change.color.or(content.color);
        content.crop = change.crop.or(content.crop);
        content.destination = change.destination.or(content.destination);
        self.dirty = true;
    }

    /// Queues a checked frame. Returns the listener to watch the first time.
    pub(super) fn enqueue(
        &mut self,
        id: LayerId,
        kind: AppLayer,
        frame: Frame,
        reader: Option<&File>,
        credit: Credit,
        resolve: impl FnOnce(&Frame, &File) -> io::Result<Option<Arc<super::SharedSlot>>>,
    ) -> io::Result<Option<u32>> {
        let layer = self.layer(id, kind);
        let (image, credit) = match reader {
            Some(reader) => {
                let image = Image::new(&frame, &Arc::new(reader.try_clone()?));
                if layer.cache.len() >= MAX_CACHED {
                    layer.cache.retain(|_, (old, _)| old.size == image.size);
                }
                if layer.cache.len() >= MAX_CACHED {
                    return Err(io::ErrorKind::OutOfMemory.into());
                }
                layer
                    .cache
                    .insert(frame.buffer, (image.clone(), credit.clone()));
                (image, credit)
            }
            None => {
                let (image, credit) = layer
                    .cache
                    .get(&frame.buffer)
                    .ok_or(io::ErrorKind::PermissionDenied)?;
                let mut image = image.clone();
                image.number = frame.number;
                (image, credit.clone())
            }
        };
        layer.last = frame.number;
        layer.producer = Some((frame.generation, frame.producer_id));
        let first = layer.listener.replace(frame.listener).is_none();
        let listener = frame.listener;
        // The cache keeps the buffer, whose next frame may be anywhere.
        let mut image = image;
        if matches!(frame.format, 1 | 2) {
            image.slot = resolve(&frame, &image.file)?;
        }
        // A picture in GPU memory stays there until something has to be mixed
        // with it.
        layer.queued.push_back((frame, image.widened()?, credit));
        self.dirty = true;
        Ok(first.then_some(listener))
    }

    pub(super) fn evict(&mut self, listener: u32, buffer: u64) -> bool {
        self.layers
            .values_mut()
            .filter(|layer| layer.listener == Some(listener))
            .any(|layer| layer.cache.remove(&buffer).is_some())
    }

    /// The layer's handle is gone, and with it every right over its buffers.
    pub(super) fn remove(&mut self, id: LayerId) -> Option<u32> {
        self.windows.remove(&id);
        let layer = self.layers.remove(&id)?;
        self.dirty = true;
        layer.listener
    }

    /// Takes the next frame of these layers, as r1 latchBuffer does. The
    /// messages go out once the image that uses the frames has been offered.
    pub(super) fn latch(&mut self, ids: &[LayerId], latch: i64) -> Vec<Message> {
        let mut now = Vec::new();
        for &id in ids {
            let Some(layer) = self.layers.get_mut(&id) else {
                continue;
            };
            // Without backpressure a newer frame replaces those that were
            // never shown, and answers their callbacks.
            if layer.content.backpressure != Some(true) {
                while layer.queued.len() > 1 {
                    let Some((mut old, ..)) = layer.queued.pop_front() else {
                        break;
                    };
                    now.push((old.listener, 2, release_id(old.buffer, old.number)));
                    if let Some((next, ..)) = layer.queued.front_mut() {
                        next.callbacks.append(&mut old.callbacks);
                    }
                }
            }
            let Some((frame, image, credit)) = layer.queued.pop_front() else {
                continue;
            };
            let old = layer.shown.replace((image, credit));
            // The window still draws from a picture in GPU memory until it
            // confirms the image that takes its place.
            let in_use = old.as_ref().is_some_and(|(old, _)| old.slot.is_some());
            let previous = old.map(|(old, _)| (old.buffer, old.number));
            if let Some(parcel) = stats(id, &frame, previous, false, latch, true) {
                now.push((frame.listener, 1, parcel));
            }
            if let Some((buffer, number)) = previous {
                let sent = if in_use {
                    &mut self.left.returned
                } else {
                    &mut now
                };
                sent.push((frame.listener, 2, release_id(buffer, number)));
            }
            if let Some(parcel) = stats(id, &frame, previous, false, latch, false) {
                self.left.complete.push((frame.listener, 1, parcel));
            }
            self.dirty = true;
        }
        now
    }

    /// The image just composed went to the window as `serial`.
    pub(super) fn offer(&mut self, serial: u32) {
        self.offered
            .push_back((serial, std::mem::take(&mut self.left)));
    }

    /// The GPU is done with the image `serial`, so with those before it too.
    pub(super) fn read(&mut self, serial: u32) -> Vec<Message> {
        let Some(at) = self.offered.iter().position(|(s, _)| *s == serial) else {
            return Vec::new();
        };
        (self.offered.iter_mut().take(at + 1))
            .flat_map(|(_, answers)| std::mem::take(&mut answers.returned))
            .collect()
    }

    /// The image `serial` is on the screen, in the place of those before it.
    pub(super) fn displayed(&mut self, serial: u32) -> Vec<Message> {
        let Some(at) = self.offered.iter().position(|(s, _)| *s == serial) else {
            return Vec::new();
        };
        (self.offered.drain(..=at))
            .flat_map(|(_, answers)| answers.returned.into_iter().chain(answers.complete))
            .collect()
    }

    /// Everything that waited, once no image is on its way any more.
    pub(super) fn finish(&mut self) -> Vec<Message> {
        self.offered.push_back((0, std::mem::take(&mut self.left)));
        (std::mem::take(&mut self.offered).into_iter())
            .flat_map(|(_, answers)| answers.returned.into_iter().chain(answers.complete))
            .collect()
    }

    /// What the uppermost image of the app shows in the middle of its window,
    /// without the black around it.
    pub(super) fn picture(
        &self,
        window: LayerId,
        tree: &[Drawn],
        [w, h]: [i32; 2],
    ) -> io::Result<Seen> {
        let images = tree.iter().rev().filter(|drawn| drawn.id != window);
        let Some((frame, clip, image, crop)) = images
            .filter_map(|drawn| {
                let layer = self.layers.get(&drawn.id)?;
                layer.item(layer.latched(), drawn, [w, h])
            })
            .find_map(|item| match item.source {
                // Subtitles may have a clear layer of their own above it.
                Source::Image { image, crop, .. } if item.opaque => {
                    Some((item.frame, item.clip, image, crop))
                }
                _ => None,
            })
        else {
            return Ok(Seen::Elsewhere);
        };
        let middle = |[left, top, right, bottom]: [i32; 4]| {
            (left - (w - right)).abs() <= 3 && (top - (h - bottom)).abs() <= 3
        };
        if !middle(clip) || crop[0] >= crop[2] || crop[1] >= crop[3] {
            return Ok(Seen::Elsewhere);
        }
        // Layer::item clips to the image. Check those bounds before computing
        // a narrower read, keeping the coordinates of lit pixels image-relative.
        if crop[0] < 0
            || crop[1] < 0
            || crop[2] > image.size[0]
            || crop[3] > image.size[1]
            || image.stride < image.size[0]
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let pixels = Pixels::source(&*image.rows()?, image.bytes())?;
        let mut row = vec![0; (crop[2] - crop[0]) as usize];
        let mut lit: Option<[i32; 4]> = None;
        for y in crop[1]..crop[3] {
            let start = y as usize * image.stride as usize + crop[0] as usize;
            pixels.read(start, &mut row);
            let shown = |pixel: &u32| pixel & 0x00ff_ffff != 0;
            let Some(first) = row.iter().position(shown) else {
                continue;
            };
            let last = row.iter().rposition(shown).unwrap_or(first);
            let [first, last] = [first, last + 1].map(|x| x as i32 + crop[0]);
            let area = lit.get_or_insert([first, y, last, y]);
            *area = [area[0].min(first), area[1], area[2].max(last), y + 1];
        }
        // Nothing but black says nothing about the shape.
        let Some(lit) = lit else {
            return Ok(Seen::Centered([w, h]));
        };
        let scale =
            |axis: usize| (frame[axis + 2] - frame[axis]) / (crop[axis + 2] - crop[axis]) as f32;
        let edge = |at: usize| {
            let axis = at % 2;
            (frame[axis] + (lit[at] - crop[axis]) as f32 * scale(axis) + 0.5) as i32
        };
        let area = [edge(0), edge(1), edge(2), edge(3)];
        Ok(match area {
            _ if !middle(area) => Seen::Centered([w, h]),
            [left, top, right, bottom] => Seen::Centered([right - left, bottom - top]),
        })
    }

    /// What is seen of the window and its layers, from the bottom up.
    fn items<'a>(
        layers: &'a BTreeMap<LayerId, Layer>,
        base: Option<&'a Base>,
        window: LayerId,
        tree: &[Drawn],
        image: &'a Image,
        of: fn(&'a Layer) -> Option<&'a Image>,
    ) -> Vec<Item<'a>> {
        let size = image.size;
        let base = base.map(|base| &base.cover);
        let mut items = Vec::new();
        for drawn in tree {
            let item = if drawn.id == window {
                let rows = match base {
                    Some(Cover::Rows(rows)) if rows.is_empty() => continue,
                    Some(Cover::Rows(rows)) => Some(rows.as_slice()),
                    _ => None,
                };
                let [w, h] = size;
                Item {
                    frame: [0., 0., w as f32, h as f32],
                    clip: [0, 0, w, h],
                    alpha: 1.,
                    opaque: rows.is_none(),
                    source: Source::Image {
                        image,
                        crop: [0, 0, w, h],
                        rows,
                    },
                }
            } else {
                let Some(layer) = layers.get(&drawn.id) else {
                    continue;
                };
                let Some(item) = layer.item(of(layer), drawn, size) else {
                    continue;
                };
                item
            };
            if item.covers(size) {
                items.clear();
            }
            items.push(item);
        }
        items
    }

    /// The layers of this session may be mixed on the GPU, by the window. To
    /// compare the ways in one build, `AETHER_MIX` names another: `core` for
    /// this process and `memory` for the CPU.
    #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
    pub(super) fn mix_with(
        &mut self,
        hub: Option<Arc<crate::platforms::iosurface_hub::IosurfaceHub>>,
    ) {
        match std::env::var("AETHER_MIX").as_deref() {
            Ok("memory") => {}
            Ok("core") => self.mixing = hub.map(mixer::Mixing::new),
            _ => self.in_window = hub.is_some(),
        }
    }

    /// When [`Self::rest`] has something to do, if no image comes before.
    #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
    pub(super) fn rest_at(&self) -> Option<std::time::Instant> {
        self.mixing.as_ref().and_then(mixer::Mixing::rest_at)
    }

    /// Gives the memory of the GPU back after a while without layers to mix.
    #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
    pub(super) fn rest(&mut self) {
        if let Some(Err(error)) =
            (self.mixing.as_mut()).map(|mixing| mixing.rest(std::time::Instant::now()))
        {
            eprintln!("surfaceflinger: layers are mixed in memory, the GPU failed: {error}");
            self.mixing = None;
        }
    }

    /// Whether the next image will be one picture in GPU memory, which goes out
    /// as it is. Only the window that was last composed is known.
    pub(super) fn next_is_picture(&self, window: LayerId, tree: &[Drawn], image: &Image) -> bool {
        (self.base.as_ref()).is_some_and(|b| (b.buffer, b.number) == (image.buffer, image.number))
            && alone(
                &Self::items(
                    &self.layers,
                    self.base.as_ref(),
                    window,
                    tree,
                    image,
                    Layer::upcoming,
                ),
                image.size,
            )
            .is_some_and(|next| next.slot.is_some())
    }

    /// The window and its layers, for the window to show. It gets the scene
    /// once it is `ready` to mix.
    pub(super) fn whole(
        &mut self,
        window: LayerId,
        tree: &[Drawn],
        image: &Image,
        ready: bool,
    ) -> io::Result<Whole> {
        #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
        if self.in_window {
            self.refresh(window, tree, image)?;
            let items = Self::items(
                &self.layers,
                self.base.as_ref(),
                window,
                tree,
                image,
                Layer::latched,
            );
            if alone(&items, image.size).is_none()
                && let Some(scene) = remote::scene(&items, image.size)
            {
                if !ready {
                    return self.compose(window, tree, image).map(Whole::Mixed);
                }
                if let Some(base) = &mut self.base {
                    base.memory = None;
                }
                return Ok(Whole::Scene(image.size, scene));
            }
        }
        #[cfg(not(all(target_os = "macos", feature = "zephyr-core")))]
        let _ = ready;
        self.compose(window, tree, image).map(Whole::Image)
    }

    /// The window and its layers as one image. A single full-size buffer goes
    /// through untouched, which is the ordinary case for a game or Flutter,
    /// and one in GPU memory is not even read.
    pub(super) fn compose(
        &mut self,
        window: LayerId,
        tree: &[Drawn],
        image: &Image,
    ) -> io::Result<Image> {
        self.refresh(window, tree, image)?;
        let size = image.size;
        let [w, h] = size;
        let stride = (w + 3) & !3;
        let items = Self::items(
            &self.layers,
            self.base.as_ref(),
            window,
            tree,
            image,
            Layer::latched,
        );
        // Premultiplied pixels over the black display are their own colour.
        if let Some(image) = alone(&items, size) {
            return Ok(image.clone());
        }
        #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
        let mut could = None;
        #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
        if let Some(mixing) = &mut self.mixing
            && mixer::on_gpu(&items)
        {
            match mixing.mix(&items, size) {
                Ok(Some(slot)) => {
                    if let Some(base) = &mut self.base {
                        base.memory = None;
                    }
                    return Ok(Image {
                        file: Arc::clone(&image.file),
                        size,
                        stride,
                        format: 2,
                        buffer: 0,
                        number: 0,
                        slot: Some(slot),
                        memory: None,
                    });
                }
                Ok(None) => could = Some(std::time::Instant::now()),
                Err(error) => {
                    // Said once, since this session does not try again.
                    eprintln!(
                        "surfaceflinger: layers are mixed in memory, the GPU failed: {error}"
                    );
                    self.mixing = None;
                }
            }
        }
        // They are mixed in memory, where each picture is read once.
        let seen: Vec<_> = (items.iter())
            .filter_map(|item| match &item.source {
                Source::Image { image, .. } => image.slot.as_ref().map(|_| image.buffer),
                Source::Color(_) => None,
            })
            .collect();
        drop(items);
        // A picture that the GPU may still mix later stays one.
        #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
        let keep = self.mixing.is_some() || self.in_window;
        #[cfg(not(all(target_os = "macos", feature = "zephyr-core")))]
        let keep = false;
        for drawn in tree {
            if let Some((shown, _)) = (self.layers.get_mut(&drawn.id))
                .and_then(|layer| layer.shown.as_mut())
                .filter(|(shown, _)| seen.contains(&shown.buffer))
            {
                let rows = shown.rows()?;
                if keep {
                    shown.memory = Some(rows);
                } else {
                    shown.file = rows;
                    shown.slot = None;
                }
            }
        }
        // The same for the window, whose next images come from its layers.
        let base = self.base.as_mut().ok_or(io::ErrorKind::InvalidData)?;
        let file = match &base.memory {
            Some(file) => Arc::clone(file),
            None => Arc::clone(base.memory.insert(image.rows()?)),
        };
        let image = &Image {
            file,
            slot: None,
            ..image.clone()
        };
        let items = Self::items(
            &self.layers,
            self.base.as_ref(),
            window,
            tree,
            image,
            Layer::latched,
        );
        if self.canvases.iter().any(|canvas| canvas.size != size) {
            self.canvases.clear();
        }
        let mut canvas = if self.canvases.len() < 2 {
            let bytes = (stride as u64 * h as u64 * 4).next_multiple_of(16384);
            let (writer, reader) = shared_memory(bytes, true)?;
            Canvas {
                reader: Arc::new(reader.ok_or(io::ErrorKind::InvalidData)?),
                pixels: Pixels::canvas(&writer, bytes)?,
                size,
            }
        } else {
            self.canvases.remove(0) // the one displayed before the last
        };
        let pixels = canvas.pixels.pixels();
        if !items.first().is_some_and(|item| item.covers(size)) {
            pixels.fill(BLACK);
        }
        for item in &items {
            paint(pixels, size, stride, item)?;
        }
        let file = Arc::clone(&canvas.reader);
        self.canvases.push(canvas);
        drop(items);
        #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
        if let (Some(from), Some(mixing)) = (could, &mut self.mixing) {
            mixing.mixed_in_memory(from.elapsed());
        }
        Ok(Image {
            file,
            size,
            stride,
            format: 2,
            buffer: 0,
            number: 0,
            slot: None,
            memory: None,
        })
    }

    /// Reads a new image of the window, and tells if more frames wait.
    fn refresh(&mut self, window: LayerId, tree: &[Drawn], image: &Image) -> io::Result<()> {
        let opaque = image.format == 2 || self.windows.get(&window) == Some(&true);
        if self
            .base
            .as_ref()
            .is_none_or(|b| (b.buffer, b.number, b.opaque) != (image.buffer, image.number, opaque))
        {
            let (cover, memory) = if opaque {
                (Cover::Opaque, None)
            } else {
                let read = image.clone().readable()?;
                (cover(&read)?, Some(read.file))
            };
            self.base = Some(Base {
                buffer: image.buffer,
                number: image.number,
                opaque,
                cover,
                memory,
            });
        }
        // A frame behind the one just latched waits for the next image, and
        // nothing else may ever ask for it.
        self.dirty = tree.iter().any(|drawn| {
            self.layers
                .get(&drawn.id)
                .is_some_and(|layer| !layer.queued.is_empty())
        });
        Ok(())
    }
}

impl Layer {
    fn latched(&self) -> Option<&Image> {
        self.shown.as_ref().map(|(image, _)| image)
    }

    /// What the next latch leaves on the screen.
    fn upcoming(&self) -> Option<&Image> {
        let next = if self.content.backpressure == Some(true) {
            self.queued.front()
        } else {
            self.queued.back()
        };
        next.map(|(_, image, _)| image).or(self.latched())
    }

    fn item<'a>(
        &self,
        image: Option<&'a Image>,
        drawn: &Drawn,
        canvas: [i32; 2],
    ) -> Option<Item<'a>> {
        if drawn.alpha <= 0. {
            return None;
        }
        if self.kind.filled {
            // r1 EffectLayer fills its parent's bounds with a solid colour.
            let [r, g, b] = self.content.color?.map(|c| (c * 255. + 0.5) as u32);
            let everywhere = [
                f32::NEG_INFINITY,
                f32::NEG_INFINITY,
                f32::INFINITY,
                f32::INFINITY,
            ];
            let (frame, clip) = place(
                &Drawn {
                    scale: [1.; 2],
                    offset: [0.; 2],
                    ..*drawn
                },
                everywhere,
                canvas,
            )?;
            return Some(Item {
                frame,
                clip,
                alpha: drawn.alpha,
                opaque: true,
                source: Source::Color(BLACK | b << 16 | g << 8 | r),
            });
        }
        let image = image?;
        let [w, h] = image.size;
        let whole = [0, 0, w, h];
        let crop = self
            .content
            .crop
            .map(|[l, t, r, b]| [l.max(0), t.max(0), r.min(w), b.min(h)])
            .filter(|[l, t, r, b]| l < r && t < b)
            .unwrap_or(whole);
        // BLASTBufferQueue scales the buffer to the size the view asked for.
        let bounds = self
            .content
            .destination
            .filter(|[l, t, r, b]| self.content.ignore_destination != Some(true) && l < r && t < b)
            .unwrap_or([0, 0, crop[2] - crop[0], crop[3] - crop[1]]);
        let (frame, clip) = place(drawn, bounds.map(|edge| edge as f32), canvas)?;
        Some(Item {
            frame,
            clip,
            alpha: drawn.alpha,
            opaque: image.format == 2 || self.content.opaque.unwrap_or(self.kind.opaque),
            source: Source::Image {
                image,
                crop,
                rows: None,
            },
        })
    }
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
