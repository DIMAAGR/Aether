//! Read pixels only when required by the selected composition path.
use crate::core::constants::android::memory::SHM_ALIGNMENT;
use super::*;

impl Image {
    pub(in super::super) fn new(frame: &Frame, file: &Arc<File>) -> Self {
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
    pub(in super::super) fn readable(mut self) -> io::Result<Self> {
        self.file = self.rows()?;
        (self.slot, self.memory) = (None, None);
        Ok(self)
    }

    /// Its pixels in memory, for a reader that does not keep them.
    pub(super) fn rows(&self) -> io::Result<Arc<File>> {
        match (&self.memory, &self.slot) {
            (Some(memory), _) => Ok(Arc::clone(memory)),
            (None, Some(slot)) => slot.pixels(self.stride),
            (None, None) => Ok(Arc::clone(&self.file)),
        }
    }

    /// The same picture in RGBX 8888. An RGB 565 buffer is widened for every
    /// frame, since its producer draws on it again. The rest pass through.
    pub(super) fn widened(self) -> io::Result<Self> {
        if self.format != RGB_565 {
            return Ok(self);
        }
        let bytes = self.bytes();
        let source = Pixels::source(&self.file, (bytes / 2).next_multiple_of(SHM_ALIGNMENT))?;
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

    pub(super) fn bytes(&self) -> u64 {
        (self.stride as u64 * self.size[1] as u64 * 4).next_multiple_of(SHM_ALIGNMENT)
    }
}

impl Item<'_> {
    pub(super) fn covers(&self, [w, h]: [i32; 2]) -> bool {
        self.clip == [0, 0, w, h] && self.opaque && self.alpha == 1.
    }
}

/// The image that is all there is to see, pixel for pixel.
pub(super) fn alone<'a>(items: &[Item<'a>], size: [i32; 2]) -> Option<&'a Image> {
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

pub(super) fn blend(dst: &mut [u32], src: &[u32], alpha: u32) {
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

pub(super) fn cover(image: &Image) -> io::Result<Cover> {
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

pub(super) fn paint(
    canvas: &mut [u32],
    [w, _]: [i32; 2],
    stride: i32,
    item: &Item<'_>,
) -> io::Result<()> {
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

pub(super) fn place(
    drawn: &Drawn,
    bounds: [f32; 4],
    [w, h]: [i32; 2],
) -> Option<([f32; 4], [i32; 4])> {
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
