//! Resolve the exact picture named by a buffer and keep the surface alive.
use super::*;

impl Presenter {
    fn evict(&self, meta: SlotMeta) {
        let Ok(port) = self.0.lock() else { return };
        if *port == 0 {
            return;
        }
        let mut msg = NoteMsg {
            hdr: MachMsgHeader {
                msgh_bits: MACH_MSG_TYPE_COPY_SEND,
                msgh_size: size_of::<NoteMsg>() as u32,
                msgh_remote_port: *port,
                msgh_id: MSG_EVICT,
                ..MachMsgHeader::default()
            },
            meta,
        };
        // SAFETY: a plain message without rights, to a send right owned here.
        // A window that already left only makes the call fail.
        unsafe {
            mach_msg(
                (&mut msg as *mut NoteMsg).cast(),
                MACH_SEND_MSG | MACH_SEND_TIMEOUT,
                size_of::<NoteMsg>() as u32,
                0,
                0,
                0,
                0,
            );
        }
    }
}

impl Drop for Presenter {
    fn drop(&mut self) {
        let port = self.0.get_mut().map_or(0, |port| *port);
        if port != 0 {
            // SAFETY: the last owner releases the send right it received.
            unsafe { mach_port_deallocate(mach_task_self(), port) };
        }
    }
}

impl std::fmt::Debug for Slot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The token authorizes a frame, so it stays out of the logs.
        write!(
            f,
            "Slot({}#{} {}x{})",
            self.meta.slot, self.meta.generation, self.meta.width, self.meta.height
        )
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.presenter.evict(self.meta);
        // SAFETY: `ptr` is an owned +1 `IOSurfaceRef` from `IOSurfaceLookupFromMachPort`.
        unsafe { CFRelease(self.ptr) };
    }
}

impl Slot {
    pub(crate) fn meta(&self) -> SlotMeta {
        self.meta
    }

    /// The surface itself, for the graphics core.
    #[cfg(feature = "zephyr-core")]
    pub(crate) fn surface(&self) -> &objc2_io_surface::IOSurfaceRef {
        // SAFETY: an `IOSurfaceRef` that this slot owns for as long as it lives.
        unsafe { &*self.ptr.cast() }
    }

    /// The same picture as Android rows, for every reader that needs memory:
    /// composition with other layers, dialogs, popups and modal windows.
    pub(crate) fn pixels(&self, stride: i32) -> io::Result<Arc<File>> {
        use crate::platforms::memory::file::{Pixels, shared_memory};
        let (w, h) = (self.meta.width as usize, self.meta.height as usize);
        let stride = usize::try_from(stride).map_err(|_| io::ErrorKind::InvalidData)?;
        if stride < w {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let bytes = (stride as u64 * h as u64 * 4).next_multiple_of(16384);
        let (writer, reader) = shared_memory(bytes, true)?;
        let mut canvas = Pixels::canvas(&writer, bytes)?;
        let out = canvas.pixels();
        // SAFETY: the surface stays locked for reading during the copy, and
        // the live geometry is checked before the first row is read.
        unsafe {
            if IOSurfaceLock(self.ptr, IOSURFACE_LOCK_READ_ONLY, std::ptr::null_mut()) != 0 {
                return Err(io::Error::other("IOSurfaceLock failed"));
            }
            let row = IOSurfaceGetBytesPerRow(self.ptr);
            let base = IOSurfaceGetBaseAddress(self.ptr);
            let ok = !base.is_null()
                && IOSurfaceGetWidth(self.ptr) == w
                && IOSurfaceGetHeight(self.ptr) == h
                && row >= w * 4;
            if ok {
                let fill = if self.meta.opaque != 0 {
                    0xff00_0000
                } else {
                    0
                };
                for y in 0..h {
                    // GL rows start at the bottom, Android rows at the top.
                    let from = base.add((h - 1 - y) * row).cast::<u32>();
                    for (x, to) in out[y * stride..y * stride + w].iter_mut().enumerate() {
                        let bgra = u32::from_le(from.add(x).read_unaligned());
                        let rgba =
                            (bgra & 0xff00_ff00) | (bgra >> 16 & 0xff) | (bgra & 0xff) << 16 | fill;
                        *to = rgba.to_le();
                    }
                }
            }
            IOSurfaceUnlock(self.ptr, IOSURFACE_LOCK_READ_ONLY, std::ptr::null_mut());
            if !ok {
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
        Ok(Arc::new(reader.ok_or(io::ErrorKind::InvalidData)?))
    }
}

pub(crate) fn valid_meta(meta: &SlotMeta) -> bool {
    meta.token != 0
        && meta.slot < MAX_IOS_SLOTS
        && meta.generation != 0
        && (1..=MAX_AXIS).contains(&meta.width)
        && (1..=MAX_AXIS).contains(&meta.height)
        && meta.opaque <= 1
        && meta.width.checked_mul(4).is_some_and(|min_bpr| {
            meta.bytes_per_row >= min_bpr && meta.bytes_per_row <= min_bpr + 256
        })
}

pub(super) fn forward_slot(presenter_port: u32, ios_port: u32, meta: SlotMeta) -> bool {
    let mut msg = SlotMsgSend {
        hdr: MachMsgHeader {
            msgh_bits: MACH_MSGH_BITS_COMPLEX | MACH_MSG_TYPE_COPY_SEND,
            msgh_size: size_of::<SlotMsgSend>() as u32,
            msgh_remote_port: presenter_port,
            msgh_local_port: 0,
            msgh_voucher_port: 0,
            msgh_id: MSG_IOSURFACE_SLOT,
        },
        body: MachMsgBody {
            msgh_descriptor_count: 1,
        },
        desc: MachMsgPortDescriptor {
            name: ios_port,
            pad1: 0,
            pad2: 0,
            disposition: MACH_MSG_TYPE_MOVE_SEND,
            kind: MACH_MSG_PORT_DESCRIPTOR,
        },
        meta,
    };
    // SAFETY: `msg` matches XNU complex message layout; on failure we retain
    // ownership of `ios_port` and deallocate it so rights never leak.
    let kr = unsafe {
        mach_msg(
            (&mut msg as *mut SlotMsgSend).cast(),
            MACH_SEND_MSG | MACH_SEND_TIMEOUT,
            size_of::<SlotMsgSend>() as u32,
            0,
            0,
            1000,
            0,
        )
    };
    if kr != KERN_SUCCESS {
        unsafe { mach_port_deallocate(mach_task_self(), ios_port) };
        return false;
    }
    true
}

/// What an Android buffer says about its picture.
enum Named {
    /// Ordinary pixels.
    Pixels,
    /// A picture that this session registered, or did not.
    Slot(u64, u32, u32, u32, u32),
}

fn named(file: &File, bytes: u64) -> io::Result<Named> {
    // Darwin has no pread on shared memory. The words are copied once, since
    // the producer can change them at any time.
    let mut words = [0u32; 8];
    crate::platforms::memory::file::Pixels::source(file, bytes)?.read(0, &mut words);
    let mut tag = [0u8; 32];
    for (to, word) in tag.chunks_exact_mut(4).zip(words) {
        to.copy_from_slice(&word.to_ne_bytes());
    }
    Ok(parse_tag(&tag).map_or(Named::Pixels, |(t, s, g, w, h)| Named::Slot(t, s, g, w, h)))
}

/// Parses a 32-byte `IOSurface` frame tag at offset 0 of an `AHardwareBuffer`.
/// Layout: `[magic: u64, token: u64, slot: u32, gen: u32, width: u32, height: u32]`.
pub(crate) fn parse_tag(bytes: &[u8; 32]) -> Option<(u64, u32, u32, u32, u32)> {
    let magic = u64::from_le_bytes(bytes[0..8].try_into().ok()?);
    if magic != IOSURFACE_MAGIC {
        return None;
    }
    let token = u64::from_le_bytes(bytes[8..16].try_into().ok()?);
    let slot = u32::from_le_bytes(bytes[16..20].try_into().ok()?);
    let generation = u32::from_le_bytes(bytes[20..24].try_into().ok()?);
    let width = u32::from_le_bytes(bytes[24..28].try_into().ok()?);
    let height = u32::from_le_bytes(bytes[28..32].try_into().ok()?);
    Some((token, slot, generation, width, height))
}

impl IosurfaceHub {
    /// The registered picture that an Android buffer names, or `None` for
    /// ordinary pixels. A name that this session never registered is refused:
    /// its bytes are not a picture, and nothing may show them as one.
    pub(crate) fn resolve(
        &self,
        file: &File,
        [width, height]: [i32; 2],
        stride: i32,
    ) -> io::Result<Option<Arc<Slot>>> {
        if width < 8 || height < 1 || stride < width {
            return Ok(None);
        }
        let bytes = (stride as u64 * height as u64 * 4).next_multiple_of(16384);
        let Named::Slot(token, slot, generation, w, h) = named(file, bytes)? else {
            return Ok(None);
        };
        if (w, h) != (width as u32, height as u32) {
            eprintln!("iosurface: refused {w}x{h} in a buffer of {width}x{height}");
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.registered((token, slot, generation), [w, h], REGISTRATION)
            .map(Some)
            .ok_or_else(|| {
                eprintln!("iosurface: refused unregistered slot={slot} generation={generation}");
                io::ErrorKind::PermissionDenied.into()
            })
    }

    /// A new picture of the compositor, which the window knows before any frame
    /// names it. It never enters the list that `resolve` searches, so no
    /// Android buffer can name it. It ends with its last owner.
    #[cfg(feature = "zephyr-core")]
    pub(crate) fn publish(&self, [width, height]: [i32; 2]) -> io::Result<Arc<Slot>> {
        let axis = |side: i32| {
            u32::try_from(side)
                .ok()
                .filter(|side| (1..=MAX_AXIS).contains(side))
        };
        let (Some(w), Some(h)) = (axis(width), axis(height)) else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        let mut token = [0u8; 8];
        // SAFETY: getentropy fills at most 256 bytes of this live buffer.
        if unsafe { libc::getentropy(token.as_mut_ptr().cast(), token.len()) } != 0 {
            return Err(io::Error::last_os_error());
        }
        // The row alignment of Apple GPUs.
        let ptr = create(width, height, (width * 4 + 63) & !63);
        if ptr.is_null() {
            return Err(io::ErrorKind::OutOfMemory.into());
        }
        let slot = Slot {
            ptr,
            meta: SlotMeta {
                token: u64::from_ne_bytes(token) | 1,
                slot: 0,
                generation: 1,
                width: w,
                height: h,
                // SAFETY: the surface that was just made.
                bytes_per_row: unsafe { IOSurfaceGetBytesPerRow(ptr) } as u32,
                opaque: 1,
            },
            presenter: Arc::clone(&self.shared.presenter),
        };
        if !valid_meta(&slot.meta) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // SAFETY: the port is a right of its own to a live surface.
        let port = unsafe { IOSurfaceCreateMachPort(ptr) };
        if port == 0 {
            return Err(io::ErrorKind::OutOfMemory.into());
        }
        let Ok(mut state) = self.shared.state.lock() else {
            // SAFETY: nobody else has the right yet.
            unsafe { mach_port_deallocate(mach_task_self(), port) };
            return Err(io::ErrorKind::Other.into());
        };
        introduce(&self.shared, &mut state, port, slot.meta);
        Ok(Arc::new(slot))
    }
}
