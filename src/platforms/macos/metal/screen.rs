//! What a window needs of the core: pictures that another process writes, and
//! frames that go to the screen.
use super::{FORMAT, Gpu, Load, Object, Rect, Target, Texture, Ticket};
use block2::RcBlock;
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_metal::*;
use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer};
use std::{ffi::c_void, fs::File, io, os::fd::AsRawFd, ptr::NonNull};

const PAGE: usize = 16384;

impl Gpu {
    /// The picture in a shared memory, red first, without a copy. Each row
    /// goes to the next multiple of four pixels. Its writer must be done with
    /// it, as for any picture on the way to the screen.
    ///
    /// # Errors
    /// As [`Self::texture`], and what the system says of the memory.
    pub fn view(&self, memory: &File, [width, height]: [usize; 2]) -> io::Result<Texture> {
        let invalid = || io::Error::from(io::ErrorKind::InvalidInput);
        // Refuse impossible pictures before inspecting or mapping the file.
        self.validate_size([width, height])?;
        let row = width
            .checked_next_multiple_of(4)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or_else(invalid)?;
        let bytes = (row.checked_mul(height))
            .and_then(|bytes| bytes.checked_next_multiple_of(PAGE))
            .filter(|bytes| *bytes > 0)
            .ok_or_else(invalid)?;
        if memory.metadata()?.len() < bytes as u64 {
            return Err(invalid());
        }
        let options = MTLResourceOptions::StorageModeShared;
        // SAFETY: a new mapping, only to read, of a memory that has its bytes.
        let start = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                bytes,
                libc::PROT_READ,
                libc::MAP_SHARED,
                memory.as_raw_fd(),
                0,
            )
        };
        if start == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        let start = NonNull::new(start).ok_or_else(invalid)?;
        let gone = RcBlock::new(|start: NonNull<c_void>, bytes: usize| {
            // SAFETY: Metal gives back the mapping once, when nothing uses it.
            unsafe { libc::munmap(start.as_ptr(), bytes) };
        });
        // SAFETY: whole pages, that stay mapped until `gone` is called. It has
        // no state, so any thread may call it.
        let buffer = unsafe {
            (self.device).newBufferWithBytesNoCopy_length_options_deallocator(
                start,
                bytes,
                options,
                Some(&gone),
            )
        };
        let Some(buffer) = buffer else {
            // SAFETY: nobody else got the mapping.
            unsafe { libc::munmap(start.as_ptr(), bytes) };
            return Err(io::ErrorKind::OutOfMemory.into());
        };
        self.make([width, height], false, true, |descriptor| {
            descriptor.setPixelFormat(MTLPixelFormat::RGBA8Unorm);
            descriptor.setUsage(MTLTextureUsage::ShaderRead);
            buffer.newTextureWithDescriptor_offset_bytesPerRow(descriptor, 0, row)
        })
    }

    /// A layer that this core can draw on. It shows red, green and blue as
    /// they are.
    #[must_use]
    pub fn screen(&self) -> Retained<CAMetalLayer> {
        let layer = CAMetalLayer::new();
        layer.setDevice(Some(&self.device));
        layer.setPixelFormat(FORMAT);
        layer.setFramebufferOnly(true);
        layer.setOpaque(true);
        self.queue.addResidencySet(&layer.residencySet());
        layer
    }

    /// Draws the next image of a layer of [`Self::screen`]. `ended` tells
    /// whether the GPU did it, and `shown` when the display took it, or zero
    /// if it never does. Both come from other threads, in any order.
    ///
    /// # Errors
    /// As [`Self::draw`], and `WouldBlock` too if the layer has no image left.
    /// Then nobody is told anything.
    pub fn present(
        &mut self,
        layer: &CAMetalLayer,
        load: Load,
        rects: &[Rect<'_>],
        ended: impl Fn(bool) + Send + 'static,
        shown: impl Fn(f64) + Send + 'static,
    ) -> io::Result<Ticket> {
        let image: Object<dyn CAMetalDrawable> =
            layer.nextDrawable().ok_or(io::ErrorKind::WouldBlock)?;
        let texture = image.texture();
        let drawable: &ProtocolObject<dyn MTLDrawable> = ProtocolObject::from_ref(&*image);
        let target = Target {
            texture: &texture,
            size: [texture.width(), texture.height()],
            bottom_up: false,
            own: None,
        };
        let options = MTL4CommitOptions::new();
        let ended = RcBlock::new(
            move |told: NonNull<ProtocolObject<dyn MTL4CommitFeedback>>| {
                // SAFETY: Metal keeps the feedback during the call.
                ended(unsafe { told.as_ref() }.error().is_none());
            },
        );
        let shown = RcBlock::new(move |image: NonNull<ProtocolObject<dyn MTLDrawable>>| {
            // SAFETY: Metal keeps the drawable during the call.
            shown(unsafe { image.as_ref() }.presentedTime());
        });
        let ticket = self.submit(target, load, rects, |queue, commands| {
            queue.waitForDrawable(drawable);
            // SAFETY: both blocks are kept by Metal, and what they hold may go
            // to another thread. The slot keeps the only command buffer.
            unsafe {
                options.addFeedbackHandler(RcBlock::as_ptr(&ended));
                drawable.addPresentedHandler(RcBlock::as_ptr(&shown));
                queue.commit_count_options(commands, 1, &options);
            }
        })?;
        self.queue.signalDrawable(drawable);
        drawable.present();
        Ok(ticket)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        Source,
        tests::{LONG, gpu, pixels, whole},
    };
    use super::*;
    use crate::platforms::macos::memory::file::{Pixels, shared_memory};

    #[test]
    fn a_picture_of_another_process_is_drawn_without_a_copy() {
        let mut gpu = gpu();
        // Neither row is a multiple of four pixels by itself.
        for size @ [width, height] in [[5_usize, 3], [1080, 7], [243, 241]] {
            let row = width.next_multiple_of(4);
            let bytes = (row * height * 4).next_multiple_of(PAGE);
            let (writer, reader) = shared_memory(bytes as u64, true).unwrap();
            let reader = reader.unwrap();
            let color = |x: usize, y: usize, k: usize| [(x * 7 + k) as u8, (y * 11) as u8, 200, 0];
            let write = |k| {
                let mut canvas = Pixels::canvas(&writer, bytes as u64).unwrap();
                let all = canvas.pixels();
                all.fill(0xeeee_eeee);
                for y in 0..height {
                    for x in 0..width {
                        all[y * row + x] = u32::from_le_bytes(color(x, y, k));
                    }
                }
            };
            write(0);
            let picture = gpu.view(&reader, size).unwrap();
            drop(reader);
            let target = gpu.texture(size).unwrap();
            for k in [0, 90] {
                // The same memory, written again after the texture was made.
                write(k);
                let all = whole(size);
                let shown = Rect {
                    frame: all,
                    clip: all,
                    alpha: 1.,
                    source: Source::Texture {
                        texture: &picture,
                        crop: all,
                        opaque: true,
                    },
                };
                let ticket = gpu.draw(&target, Load::Discard, &[shown]).unwrap();
                gpu.wait(ticket, LONG).unwrap();
                for (i, got) in pixels(&target).into_iter().enumerate() {
                    let [r, g, b, _] = color(i % width, i / width, k);
                    assert_eq!(got, [b, g, r, 255], "{size:?} {i}");
                }
            }
            // Its writer is another process.
            let refused = gpu.draw(&picture, Load::Discard, &[]).unwrap_err();
            assert_eq!(refused.kind(), io::ErrorKind::InvalidInput);
        }
        let (_, reader) = shared_memory(PAGE as u64, true).unwrap();
        let reader = reader.unwrap();
        for size in [
            [0, 5],
            [5, 0],
            [64, 65],
            [usize::MAX, 1],
            [1 << 40, 1 << 40],
        ] {
            assert!(gpu.view(&reader, size).is_err(), "{size:?}");
        }
    }
}
