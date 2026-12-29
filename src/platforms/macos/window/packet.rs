//! What the Core sends to the window: a marker with the descriptors, and then
//! the process, the number of the frame and what belongs to its kind, all in
//! little-endian. Nothing here is a path or a name of the guest.
//!
//! A packet that breaks any rule ends the session, so there is one refusal.
//! Its descriptors close with it. Whether a packet fits what the window shows
//! at that moment is not decided here.
use crate::platforms::macos::{fd_events, memory::file::readonly_shm, unix_rights};
use std::{
    fs::File,
    io::{self, Read},
    os::{fd::AsFd, unix::net::UnixStream},
    time::{Duration, Instant},
};

/// How long the rest of a packet may take after its marker.
const REST: Duration = Duration::from_millis(250);
/// The pixels of a frame on each axis.
const SIDES: std::ops::RangeInclusive<i32> = 240..=4096;
/// The images that one app may have in GPU memory at once.
const SLOTS: u32 = 4;
const LAYERS: u32 = 8;
/// The largest window with 256 pixels of shadow on each side.
const PANEL_BYTES: u64 = 4 * 4608 * 4608;
const FARTHEST: f32 = 1e6;

const FRAME: i64 = 1 << 61;
const PANEL: i64 = 1 << 62;
const MODAL: i64 = PANEL | FRAME;

#[derive(Debug)]
pub(super) enum Packet {
    /// The whole image of the app.
    Frame {
        number: u32,
        size: [i32; 2],
        source: Source,
    },
    Panel(Panel),
    /// The video on the screen has this shape. Zeros when there is none.
    Video([u16; 2]),
    /// Frames of several layers may come soon.
    Prepare,
}

#[derive(Debug)]
pub(super) enum Source {
    /// Rows of four aligned pixels, only to be read.
    Memory(File),
    Surface {
        picture: Picture,
        bytes_per_row: u32,
        opaque: bool,
    },
    /// From the bottom up over black, for the window to mix.
    Layers(Vec<Layer>),
}

/// An image in GPU memory that the hub announced by its own channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Picture {
    pub(super) token: u64,
    pub(super) slot: u32,
    pub(super) generation: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Layer {
    pub(super) content: Content,
    /// Left, top, right and bottom in the frame, before the clip.
    pub(super) frame: [f32; 4],
    pub(super) clip: [i32; 4],
    pub(super) alpha: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Content {
    /// Premultiplied, with red in the low byte.
    Color(u32),
    Picture {
        picture: Picture,
        /// In pixels of the picture, whose size is only known with it.
        crop: [i32; 4],
        opaque: bool,
    },
}

/// A dialog, a menu or a layer over the frame.
#[derive(Debug)]
pub(super) struct Panel {
    pub(super) number: i64,
    pub(super) pose: Pose,
    /// Nothing when only the pose changes, and then the size is zero.
    pub(super) image: Option<File>,
    pub(super) size: [i32; 2],
    pub(super) modal: Option<Modal>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pose {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) scale: f32,
    /// Zero without an image takes the panel away.
    pub(super) alpha: f32,
}

#[derive(Debug)]
pub(super) struct Modal {
    /// The frame below, which the person already sees.
    pub(super) base_frame: u32,
    pub(super) dim: f32,
    /// Its image, when the dialog opens.
    pub(super) base: Option<File>,
}

fn refused() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn admit(rule: bool) -> io::Result<()> {
    rule.then_some(()).ok_or_else(refused)
}

/// The body of a packet, which may still be on its way.
struct Body<'a> {
    channel: &'a UnixStream,
    until: Instant,
}

impl Body<'_> {
    fn fill(&mut self, mut bytes: &mut [u8]) -> io::Result<()> {
        while !bytes.is_empty() {
            let left = self.until.saturating_duration_since(Instant::now());
            let readable = fd_events::Interest {
                fd: self.channel.as_fd(),
                read: true,
                write: false,
            };
            if !fd_events::poll_one(readable, Some(left))?.read {
                return Err(io::ErrorKind::TimedOut.into());
            }
            // The only reader of this channel, so what is there stays there.
            match self.channel.read(bytes) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(count) => bytes = &mut bytes[count..],
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    /// Fields that nothing checks one by one, so they are waited for together.
    fn words<const N: usize>(&mut self) -> io::Result<[u32; N]> {
        let mut bytes = [[0; 4]; N];
        self.fill(bytes.as_flattened_mut())?;
        Ok(bytes.map(u32::from_le_bytes))
    }

    fn word(&mut self) -> io::Result<u32> {
        let [word] = self.words()?;
        Ok(word)
    }

    fn long(&mut self) -> io::Result<u64> {
        let mut bytes = [0; 8];
        self.fill(&mut bytes)?;
        Ok(u64::from_le_bytes(bytes))
    }
}

/// The next packet, or nothing when the Core closed the channel between two.
/// The first byte may be waited for, the others only for [`REST`].
pub(super) fn read(channel: &UnixStream, producer: u32) -> io::Result<Option<Packet>> {
    let Some((marker, files)) = unix_rights::receive_marker(channel.as_fd())? else {
        return Ok(None);
    };
    let rights = match marker {
        1 => 1,
        3 => 2,
        2 | 4..=6 => 0,
        _ => return Err(refused()),
    };
    admit(files.len() == rights)?;
    let mut files = files.into_iter();
    let (image, base) = (files.next(), files.next());
    let mut body = Body {
        channel,
        until: Instant::now() + REST,
    };
    admit(body.word()? == producer)?;
    let number = body.long()?.cast_signed();
    Ok(Some(match marker {
        4 => {
            admit(number >> 32 == 1)?;
            Packet::Video([(number >> 16) as u16, number as u16])
        }
        5 | 6 => {
            let (number, size) = frame(number)?;
            if marker == 5 {
                Packet::Frame {
                    number,
                    size,
                    source: surface(&mut body, size)?,
                }
            } else {
                layers(&mut body, number, size)?
            }
        }
        // Frames of the app always name their size.
        _ if number < PANEL => {
            let (number, size) = frame(number)?;
            let image = image.ok_or_else(refused)?;
            admit(base.is_none() && readonly_shm(&image, memory(size))?)?;
            Packet::Frame {
                number,
                size,
                source: Source::Memory(image),
            }
        }
        _ => Packet::Panel(panel(&mut body, number, image, base)?),
    }))
}

/// The number of a frame, with its size above it.
fn frame(wire: i64) -> io::Result<(u32, [i32; 2])> {
    let size = [(wire >> 48) as i32 & 0x1fff, (wire >> 32) as i32 & 0xffff];
    let number = wire as u32;
    admit((FRAME..PANEL).contains(&wire) && number != 0)?;
    admit(size.iter().all(|side| SIDES.contains(side)))?;
    Ok((number, size))
}

/// The bytes of an image, up to the end of its last page. Its sides were
/// checked, and none is negative.
fn memory([width, height]: [i32; 2]) -> u64 {
    let pixels =
        u64::from(width.cast_unsigned().next_multiple_of(4)) * u64::from(height.cast_unsigned());
    (pixels * 4).next_multiple_of(16384)
}

impl Picture {
    /// The token comes with its low half first.
    fn new([low, high, slot, generation]: [u32; 4]) -> Self {
        Self {
            token: u64::from(high) << 32 | u64::from(low),
            slot,
            generation,
        }
    }

    fn exists(self) -> bool {
        self.token != 0 && self.slot < SLOTS && self.generation != 0
    }
}

fn surface(body: &mut Body<'_>, size: [i32; 2]) -> io::Result<Source> {
    let [low, high, slot, generation, bytes_per_row, opaque] = body.words()?;
    let picture = Picture::new([low, high, slot, generation]);
    let least = size[0].cast_unsigned() * 4;
    admit(picture.exists() && opaque <= 1 && (least..=least + 256).contains(&bytes_per_row))?;
    Ok(Source::Surface {
        picture,
        bytes_per_row,
        opaque: opaque == 1,
    })
}

fn layers(body: &mut Body<'_>, number: u32, size: [i32; 2]) -> io::Result<Packet> {
    let count = body.word()?;
    admit(count <= LAYERS)?;
    if count == 0 {
        return Ok(Packet::Prepare);
    }
    let layers = (0..count).map(|_| layer(body, size));
    Ok(Packet::Frame {
        number,
        size,
        source: Source::Layers(layers.collect::<io::Result<_>>()?),
    })
}

/// Not empty, and inside zero and `most`.
fn inside([left, top, right, bottom]: [i32; 4], most: [i32; 2]) -> bool {
    0 <= left && left < right && right <= most[0] && 0 <= top && top < bottom && bottom <= most[1]
}

fn layer(body: &mut Body<'_>, size: [i32; 2]) -> io::Result<Layer> {
    const COLOR: u32 = 1;
    const OPAQUE: u32 = 2;
    // One name for each word of the record, in its order.
    #[rustfmt::skip]
    let [
        low, high, slot, generation, flags, color,
        left, top, right, bottom,
        clip_left, clip_top, clip_right, clip_bottom,
        crop_left, crop_top, crop_right, crop_bottom,
        alpha, reserved,
    ] = body.words()?;
    let picture = Picture::new([low, high, slot, generation]);
    let frame = [left, top, right, bottom].map(f32::from_bits);
    let clip = [clip_left, clip_top, clip_right, clip_bottom].map(u32::cast_signed);
    let crop = [crop_left, crop_top, crop_right, crop_bottom].map(u32::cast_signed);
    let alpha = f32::from_bits(alpha);
    admit(frame.iter().all(|side| side.abs() <= FARTHEST))?;
    admit(frame[0] < frame[2] && frame[1] < frame[3] && inside(clip, size))?;
    admit(alpha > 0. && alpha <= 1. && reserved == 0)?;
    let content = if flags == COLOR {
        admit(picture.token == 0 && picture.slot == 0 && picture.generation == 0)?;
        Content::Color(color)
    } else {
        admit(flags & !OPAQUE == 0 && picture.exists() && color == 0)?;
        admit(inside(crop, [*SIDES.end(); 2]))?;
        Content::Picture {
            picture,
            crop,
            opaque: flags == OPAQUE,
        }
    };
    Ok(Layer {
        content,
        frame,
        clip,
        alpha,
    })
}

fn panel(
    body: &mut Body<'_>,
    number: i64,
    image: Option<File>,
    base: Option<File>,
) -> io::Result<Panel> {
    let [width, height, x, y, scale, alpha] = body.words()?;
    let size = [width, height].map(u32::cast_signed);
    let [x, y, scale, alpha] = [x, y, scale, alpha].map(f32::from_bits);
    match &image {
        Some(image) => {
            admit(size.iter().all(|side| (1..=16384).contains(side)))?;
            let bytes = memory(size);
            admit(bytes <= PANEL_BYTES && readonly_shm(image, bytes)?)?;
        }
        None => admit(size == [0; 2])?,
    }
    let modal = if number >= MODAL {
        let [base_frame, dim, reserved] = body.words()?;
        let dim = f32::from_bits(dim);
        admit(base_frame != 0 && reserved == 0 && (0. ..=1.).contains(&dim))?;
        admit((0. ..=1.).contains(&alpha))?;
        // Only a dialog that goes away is invisible, and it dims nothing.
        admit(alpha > 0. || (image.is_none() && dim == 0.))?;
        Some(Modal {
            base_frame,
            dim,
            base,
        })
    } else {
        admit(base.is_none())?;
        None
    };
    admit(number != PANEL && number != MODAL)?;
    if let Some(base) = modal.as_ref().and_then(|modal| modal.base.as_ref()) {
        // Its size is that of the frame on the screen, which is not known here.
        admit(readonly_shm(base, base.metadata()?.len())?)?;
    }
    Ok(Panel {
        number,
        pose: Pose { x, y, scale, alpha },
        image,
        size,
        modal,
    })
}
