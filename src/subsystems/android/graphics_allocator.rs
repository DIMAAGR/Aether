//! Android 15 IAllocator v2, single-buffer shared CPU producer profile.
//! The supervisor grants one private Binder channel after a graphical producer is admitted.

use crate::core::constants::android::binder::{INTERFACE, INTERFACE_HASH, INTERFACE_VERSION, PING};
use crate::core::constants::android::identity::{SYSTEM_APP_CONTEXT, SYSTEM_UID};
use crate::core::constants::android::memory::SHM_ALIGNMENT;
use crate::core::constants::android::parcel::{
    EX_BAD_PARCELABLE as BAD_PARCEL, EX_SECURITY as SECURITY,
    EX_UNSUPPORTED_OPERATION as UNSUPPORTED,
};
use crate::core::constants::android::probe as probe_ids;
use crate::core::constants::android::window::MAX_BUFFER_EDGE;
use crate::core::constants::units::MIB;

use super::binder::{
    Domain, FixturePrincipal, Parcel, SharedRegion, TYPE_FD,
    host_service::{Call, HostService, NODE, Service, Stability},
    wire::{Reader, Writer},
};
use crate::platforms::{memory::file, process::entropy};
use std::{io, os::unix::net::UnixStream, sync::Arc};

pub(super) fn authorized_producer(uid: u32, context: &[u8]) -> bool {
    (uid == SYSTEM_UID && context == SYSTEM_APP_CONTEXT)
        || (uid == probe_ids::APP_UID && context == probe_ids::APP_CONTEXT)
        || (uid == probe_ids::HOME_UID && context == probe_ids::HOME_CONTEXT)
}

pub(crate) const DESCRIPTOR: &str = "android.hardware.graphics.allocator.IAllocator";
const NAME: &str = "android.hardware.graphics.allocator.IAllocator/default";
const HASH: &str = "9499fec09c544e9de5be3c87125721600f8ade66";
use crate::core::constants::android::parcel::EX_SERVICE_SPECIFIC as SERVICE_SPECIFIC;
const NO_RESOURCES: i32 = 1;
/// r1 has no such limit. Windows take up to 124 MiB, and an app that keeps
/// its images in hardware bitmaps has one buffer for each. Pages are only
/// taken from the Mac once something draws on them.

const BUDGET: u64 = 512 * MIB;
const MAX_OUTSTANDING: usize = 512;
/// One buffer, which has to fit a single texture upload of the GL driver.
pub(crate) const MAX_SIZE: u64 = 64 * MIB;

/// Both Binder and ashmem must admit the exact size granted by IAllocator.
/// Descriptor rights, backing lengths and credits are checked separately.
pub(crate) fn valid_buffer_size(size: u64) -> bool {
    (1..=MAX_SIZE).contains(&size)
}
const UNSUPPORTED_DESCRIPTOR: i32 = 2;
/// Often read and written by the CPU, sampled and drawn by the GPU, composed.
/// The GL driver copies in both directions.
pub(super) const USAGES: i64 = 0xb33;
/// HAL_PIXEL_FORMAT_RGB_565, besides RGBA and RGBX 8888.
pub(super) const RGB_565: i32 = 4;

pub(super) fn pixel_bytes(format: i32) -> Option<u64> {
    match format {
        1 | 2 => Some(4),
        RGB_565 => Some(2),
        _ => None,
    }
}

#[doc(hidden)]
pub fn serve(channel: UnixStream) -> io::Result<()> {
    serve_with_registration(channel, || Ok(()))
}

#[doc(hidden)]
pub fn serve_with_registration(
    channel: UnixStream,
    registered: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let domain = Domain::remote(channel, FixturePrincipal::GraphicsAllocator)?;
    let binder = HostService::register_with_security_context(domain, NAME, Stability::Vintf)?;
    registered()?;
    eprintln!("allocator: registered IAllocator/default");
    // HOME remains cumulative. Visual applications retain credit until the
    // last producer mapping and compositor reference are both gone.
    binder.run(&mut Allocator {
        remaining: BUDGET,
        outstanding: Vec::new(),
    })
}

struct Allocator {
    remaining: u64,
    outstanding: Vec<(UnixStream, u64)>,
}

#[derive(Clone, Copy, Debug)]
struct Layout {
    width: i32,
    height: i32,
    stride: i32,
    format: i32,
    usage: i32,
    size: u64,
}

fn descriptor(r: &mut Reader<'_>) -> io::Result<Option<Layout>> {
    r.parcelable(|r| {
        if r.i32()? != 128 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        r.take(128)?;
        let width = r.i32()?;
        let height = r.i32()?;
        let layers = r.i32()?;
        let format = r.i32()?;
        let usage = r.i64()?;
        let reserved = r.i64()?;
        let options = r.i32()?;
        if (1..=MAX_BUFFER_EDGE).contains(&width)
            && (1..=MAX_BUFFER_EDGE).contains(&height)
            && layers == 1
            && let Some(bytes) = pixel_bytes(format)
            && usage != 0
            && usage & !USAGES == 0
            && reserved == 0
            && options == 0
            && r.is_empty()
        {
            // Rows of a multiple of four pixels, as in the measured M3 profile.
            let stride = (width + 3) & !3;
            let size = stride as u64 * height as u64 * bytes;
            return Ok(valid_buffer_size(size).then_some(Layout {
                width,
                height,
                stride,
                format,
                usage: usage as i32,
                size,
            }));
        }
        eprintln!("allocator: unsupported {width}x{height} layers={layers} format={format} usage={usage:#x} reserved={reserved} options={options}");
        Ok(None)
    })
}

impl Allocator {
    fn allocate(&mut self, layout: Layout, visual: bool) -> io::Result<Parcel> {
        use std::io::Read;
        // Check only at acquisition. No polling loop, guest release opcode or
        // thread. Only EOF on our private socket can restore a charge.
        if visual {
            self.outstanding.retain_mut(|(socket, size)| {
                if matches!(socket.read(&mut [0]), Ok(0)) {
                    self.remaining += *size;
                    eprintln!("allocator: retired pages={size}");
                    false
                } else {
                    true
                }
            });
            if self.outstanding.len() >= MAX_OUTSTANDING {
                return Err(io::ErrorKind::OutOfMemory.into());
            }
        }
        let pages = layout.size.next_multiple_of(SHM_ALIGNMENT);
        let remaining = self
            .remaining
            .checked_sub(pages)
            .ok_or(io::ErrorKind::OutOfMemory)?;
        let mut id = [0; 8];
        entropy(&mut id)?;
        let id = i64::from_le_bytes(id);
        if id == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let (memory, reader) = file::shared_memory(pages, true)?;
        let mut reply = Writer::default();
        let mut offsets = Vec::new();
        reply.i32(0).parcelable(|result| {
            result.i32(layout.stride).i32(1).parcelable(|handle| {
                // NativeHandle.fds[0]: non-null ParcelFileDescriptor, no comm fd.
                handle.i32(1).i32(1).i32(0);
                offsets.push(handle.bytes.len() as u64);
                handle.i32(TYPE_FD as i32).i32(0).i64(0).i64(1);
                handle
                    .i32(7)
                    .i32(layout.width)
                    .i32(layout.height)
                    .i32(layout.stride)
                    .i32(layout.format)
                    .i32(layout.usage)
                    .i64(id);
            });
        });
        let mut parcel = Parcel::new(reply.bytes, offsets);
        parcel.file = Some(Arc::new(memory));
        parcel.graphics_reader = reader;
        parcel.region = Some(SharedRegion::Graphics(layout.size));
        if visual {
            let (watch, owner) = UnixStream::pair()?;
            watch.set_nonblocking(true)?;
            parcel.graphics_credit = Some(Arc::new(std::fs::File::from(
                std::os::fd::OwnedFd::from(owner),
            )));
            self.outstanding.push((watch, pages));
        }
        self.remaining = remaining;
        eprintln!("allocator: allocated {layout:?}");
        Ok(parcel)
    }

    fn dispatch(&mut self, call: &Call<'_>) -> Result<Parcel, (i32, i32)> {
        if call.node != NODE
            || call.pid == 0
            || !authorized_producer(call.uid, call.security_context)
        {
            return Err((SECURITY, 0));
        }
        let mut reply = Writer::default();
        if !call.objects.is_empty() {
            return Err((BAD_PARCEL, 0));
        }
        if call.code == PING && call.parcel.is_empty() {
            return Ok(Parcel::new(Vec::new(), Vec::new()));
        }
        if call.code == INTERFACE && call.parcel.is_empty() {
            reply.string(DESCRIPTOR);
            return Ok(Parcel::new(reply.bytes, Vec::new()));
        }
        let mut input = Reader::new(call.parcel);
        input.interface(DESCRIPTOR).map_err(|_| (SECURITY, 0))?;
        // allocate owns the entire reply, including status and object offsets.
        if call.code == 2 {
            let layout = descriptor(&mut input).map_err(|_| (BAD_PARCEL, 0))?;
            let count = input.i32().map_err(|_| (BAD_PARCEL, 0))?;
            if !input.is_empty() {
                return Err((BAD_PARCEL, 0));
            }
            let Some(layout) = layout.filter(|_| count == 1) else {
                return Err((SERVICE_SPECIFIC, UNSUPPORTED_DESCRIPTOR));
            };
            return self
                .allocate(layout, call.uid == probe_ids::APP_UID)
                .map_err(|_| (SERVICE_SPECIFIC, NO_RESOURCES));
        }
        reply.i32(0);
        match call.code {
            INTERFACE_VERSION => {
                reply.i32(2);
            }
            INTERFACE_HASH => {
                reply.string(HASH);
            }
            4 => {
                reply.string("aether");
            }
            3 => {
                reply.i32(i32::from(
                    descriptor(&mut input)
                        .map_err(|_| (BAD_PARCEL, 0))?
                        .is_some(),
                ));
            }
            _ => return Err((UNSUPPORTED, 0)),
        }
        if !input.is_empty() {
            return Err((BAD_PARCEL, 0));
        }
        Ok(Parcel::new(reply.bytes, Vec::new()))
    }
}

impl Service for Allocator {
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        self.dispatch(call).unwrap_or_else(|(exception, code)| {
            eprintln!(
                "allocator: rejected method {} exception {exception} code {code}",
                call.code
            );
            let mut reply = Writer::default();
            reply.i32(exception).string("").i32(0);
            if exception == SERVICE_SPECIFIC {
                reply.i32(code);
            }
            Parcel::new(reply.bytes, Vec::new())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(width: i32, usage: i64, count: i32) -> Vec<u8> {
        described(width, 1, usage, count)
    }

    fn described(width: i32, format: i32, usage: i64, count: i32) -> Vec<u8> {
        let mut w = Writer::default();
        w.interface(DESCRIPTOR)
            .parcelable(|info| {
                info.i32(128);
                info.bytes.extend_from_slice(&[0; 128]);
                info.i32(width)
                    .i32(13)
                    .i32(1)
                    .i32(format)
                    .i64(usage)
                    .i64(0)
                    .i32(0);
            })
            .i32(count);
        w.bytes
    }

    fn call(bytes: &[u8]) -> Call<'_> {
        Call {
            node: NODE,
            pid: 44,
            uid: 1000,
            code: 2,
            parcel: bytes,
            objects: &[],
            security_context: b"u:r:system_app:s0\0",
        }
    }

    #[test]
    fn desktop_buffer_crosses_the_old_transport_limit() {
        for (w, h) in [(2044u64, 2028), (2256, 2078), (3840, 2160), (4096, 4096)] {
            assert!(valid_buffer_size(w * h * 4));
        }
        assert!(!valid_buffer_size(0));
        assert!(!valid_buffer_size(MAX_SIZE + 1));
    }

    #[test]
    fn producer_context_cannot_be_transferred_between_packages() {
        let home = b"u:r:untrusted_app:s0:c10,c256,c512,c768\0";
        let system = b"u:r:system_app:s0\0";
        assert!(authorized_producer(10010, home));
        assert!(authorized_producer(1000, system));
        assert!(authorized_producer(
            10009,
            b"u:r:untrusted_app:s0:c9,c256,c512,c768\0"
        ));
        assert!(!authorized_producer(10009, home));
        assert!(!authorized_producer(10010, system));
        assert!(!authorized_producer(1000, home));
        assert!(!authorized_producer(
            10010,
            b"u:r:untrusted_app:s0:c9,c256,c512,c768\0"
        ));
    }

    #[test]
    fn allocator_accepts_one_view_and_charges_actual_pages() {
        let mut allocator = Allocator {
            remaining: 16384,
            outstanding: Vec::new(),
        };
        let bytes = request(67, 0x933, 1);
        let reply = allocator.dispatch(&call(&bytes)).unwrap();
        assert_eq!(reply.file_offset().unwrap(), Some(40));
        assert!(matches!(reply.region, Some(SharedRegion::Graphics(3536))));
        let file = reply.file.as_deref().unwrap();
        assert!(file::writable_shm(file, 16384).unwrap());
        assert!(!file::readonly_shm(file, 16384).unwrap());
        assert_eq!(allocator.remaining, 0);
        assert_eq!(
            allocator.dispatch(&call(&bytes)).err(),
            Some((SERVICE_SPECIFIC, NO_RESOURCES))
        );
    }

    #[test]
    fn a_buffer_may_be_a_texture_a_render_target_or_565() {
        let mut allocator = Allocator {
            remaining: 1 << 20,
            outstanding: Vec::new(),
        };
        for (format, usage, size) in [
            (1, 0x100, 3536),
            (1, 0x133, 3536),
            (2, 0xb33, 3536),
            (RGB_565, 0x933, 1768),
        ] {
            let bytes = described(67, format, usage, 1);
            let reply = allocator.dispatch(&call(&bytes)).unwrap();
            assert!(
                matches!(reply.region, Some(SharedRegion::Graphics(found)) if found == size),
                "{format} {usage:#x}"
            );
        }
        for (format, usage) in [(3, 0x933), (22, 0x100), (1, 0), (1, 0x10000)] {
            let bytes = described(67, format, usage, 1);
            assert_eq!(
                allocator.dispatch(&call(&bytes)).err(),
                Some((SERVICE_SPECIFIC, UNSUPPORTED_DESCRIPTOR))
            );
        }
    }

    #[test]
    fn visual_credit_waits_for_the_last_reference_and_home_stays_cumulative() {
        let mut allocator = Allocator {
            remaining: 16384,
            outstanding: Vec::new(),
        };
        let bytes = request(67, 0x933, 1);
        let mut request = call(&bytes);
        request.uid = 10009;
        request.security_context = b"u:r:untrusted_app:s0:c9,c256,c512,c768\0";
        let issued = allocator.dispatch(&request).unwrap();
        let view = issued
            .graphics_credit
            .as_ref()
            .unwrap()
            .try_clone()
            .unwrap();
        drop(issued);
        assert_eq!(
            allocator.dispatch(&request).err(),
            Some((SERVICE_SPECIFIC, NO_RESOURCES))
        );
        drop(view);
        drop(allocator.dispatch(&request).unwrap());
        assert_eq!(allocator.outstanding.len(), 1);
        let mut home = Allocator {
            remaining: 16384,
            outstanding: Vec::new(),
        };
        drop(home.dispatch(&call(&bytes)).unwrap());
        assert!(home.outstanding.is_empty());
        assert_eq!(
            home.dispatch(&call(&bytes)).err(),
            Some((SERVICE_SPECIFIC, NO_RESOURCES))
        );
    }

    #[test]
    fn rejected_calls_do_not_allocate_or_consume_quota() {
        let mut allocator = Allocator {
            remaining: 16384,
            outstanding: Vec::new(),
        };
        let bytes = request(67, 0x933, 1);
        for cut in 0..bytes.len() {
            assert!(allocator.dispatch(&call(&bytes[..cut])).is_err());
        }
        for invalid in [
            request(0, 0x933, 1),
            request(67, 0x4933, 1),
            request(67, 0x933, 2),
        ] {
            assert_eq!(
                allocator.dispatch(&call(&invalid)).err(),
                Some((SERVICE_SPECIFIC, UNSUPPORTED_DESCRIPTOR))
            );
        }
        let mut forged = call(&bytes);
        forged.security_context = b"u:r:system_server:s0\0";
        assert_eq!(allocator.dispatch(&forged).err(), Some((SECURITY, 0)));
        forged = call(&bytes);
        forged.uid = 10009;
        assert_eq!(allocator.dispatch(&forged).err(), Some((SECURITY, 0)));
        assert_eq!(allocator.remaining, 16384);
    }
}
