//! Private XNU Mach rendezvous for zero-copy `IOSurface` sharing between
//! trusted host workers (`angle_display` and `aether-window`).
//!
//! No `kIOSurfaceIsGlobal`, no `launchd` registration, no filesystem paths, and
//! no Mach rights are ever passed to an Android guest process.
use std::{
    collections::{HashMap, VecDeque},
    ffi::CString,
    fs::File,
    io,
    os::{
        raw::{c_char, c_int, c_short, c_void},
        unix::{ffi::OsStrExt, process::ExitStatusExt},
    },
    process::ExitStatus,
    sync::{Arc, Condvar, Mutex},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

pub(crate) const IOSURFACE_MAGIC: u64 = 0x494f_5346_5a30_3421; // "IOSFZ04!"
pub(crate) const MSG_IOSURFACE_SLOT: i32 = 0x4145_5448; // "AETH"
pub(crate) const MSG_PRESENTER_PORT: i32 = 0x4145_5449; // "AETI"
pub(crate) const MSG_RETIRE: i32 = 0x4145_5452; // "AETR": the producer let go
pub(crate) const MSG_EVICT: i32 = 0x4145_5445; // "AETE": no frame names it any more
const MSG_STOP: i32 = 0x4145_5453; // "AETS"
/// Three Android buffers can each hold a frame while a fourth one is drawn.
pub(crate) const MAX_IOS_SLOTS: u32 = 4;
/// A frame may still be on its way when its producer retires the surface.
const RETIRED_GRACE: Duration = Duration::from_secs(5);
const RETIRED_KEPT: usize = 16;
/// The registration is sent before the frame. This only covers the relay.
const REGISTRATION: Duration = Duration::from_millis(500);
const MAX_AXIS: u32 = 4096;

const MACH_PORT_RIGHT_RECEIVE: u32 = 1;
const MACH_MSG_TYPE_MOVE_SEND: u8 = 17;
const MACH_MSG_TYPE_COPY_SEND: u32 = 19;
const MACH_MSG_TYPE_MAKE_SEND: u32 = 20;
const MACH_MSG_PORT_DESCRIPTOR: u8 = 0;
const MACH_MSGH_BITS_COMPLEX: u32 = 0x8000_0000;
const MACH_SEND_MSG: i32 = 0x0000_0001;
const MACH_RCV_MSG: i32 = 0x0000_0002;
const MACH_SEND_TIMEOUT: i32 = 0x0000_0010;
const MACH_RCV_TIMEOUT: i32 = 0x0000_0100;
const MACH_RCV_TIMED_OUT: i32 = 0x1000_4003;
const KERN_SUCCESS: i32 = 0;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct MachMsgHeader {
    msgh_bits: u32,
    msgh_size: u32,
    msgh_remote_port: u32,
    msgh_local_port: u32,
    msgh_voucher_port: u32,
    msgh_id: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct MachMsgBody {
    msgh_descriptor_count: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct MachMsgPortDescriptor {
    name: u32,
    pad1: u32,
    pad2: u16,
    disposition: u8,
    kind: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SlotMeta {
    pub(crate) token: u64,
    pub(crate) slot: u32,
    pub(crate) generation: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) bytes_per_row: u32,
    pub(crate) opaque: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SlotMsgSend {
    hdr: MachMsgHeader,
    body: MachMsgBody,
    desc: MachMsgPortDescriptor,
    meta: SlotMeta,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SlotMsgRecv {
    hdr: MachMsgHeader,
    body: MachMsgBody,
    desc: MachMsgPortDescriptor,
    meta: SlotMeta,
    trailer: [[u8; 32]; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct StopMsg {
    hdr: MachMsgHeader,
}

/// Names one slot, without any right.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct NoteMsg {
    hdr: MachMsgHeader,
    meta: SlotMeta,
}

unsafe extern "C" {
    fn mach_task_self() -> u32;
    fn mach_port_allocate(task: u32, right: u32, name: *mut u32) -> i32;
    fn mach_port_insert_right(task: u32, name: u32, poly: u32, poly_poly: u32) -> i32;
    fn mach_port_mod_refs(task: u32, name: u32, right: u32, delta: i32) -> i32;
    fn mach_port_deallocate(task: u32, name: u32) -> i32;
    fn mach_ports_lookup(task: u32, init_port_set: *mut *mut u32, count: *mut u32) -> i32;
    fn mach_ports_register(task: u32, init_port_set: *mut u32, count: u32) -> i32;
    fn vm_deallocate(task: u32, addr: usize, size: usize) -> i32;
    fn mach_msg(
        msg: *mut c_void,
        option: i32,
        send_size: u32,
        rcv_size: u32,
        rcv_name: u32,
        timeout: u32,
        notify: u32,
    ) -> i32;
}

#[link(name = "IOSurface", kind = "framework")]
unsafe extern "C" {
    fn IOSurfaceLookupFromMachPort(port: u32) -> *mut c_void;
    fn IOSurfaceLock(surface: *mut c_void, options: u32, seed: *mut u32) -> i32;
    fn IOSurfaceUnlock(surface: *mut c_void, options: u32, seed: *mut u32) -> i32;
    fn IOSurfaceGetBaseAddress(surface: *mut c_void) -> *const u8;
    fn IOSurfaceGetBytesPerRow(surface: *mut c_void) -> usize;
    fn IOSurfaceGetWidth(surface: *mut c_void) -> usize;
    fn IOSurfaceGetHeight(surface: *mut c_void) -> usize;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(cf: *const c_void);
}

const IOSURFACE_LOCK_READ_ONLY: u32 = 1;

/// The presenter's private receive port, shared by the hub and its slots.
#[derive(Default)]
struct Presenter(Mutex<u32>);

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

/// One registered image. The hub keeps it while the producer does. Every
/// frame that names it holds it too, so a resize never takes the pixels of a
/// frame that is still queued or on screen.
pub(crate) struct Slot {
    ptr: *mut c_void,
    meta: SlotMeta,
    presenter: Arc<Presenter>,
}

// SAFETY: `IOSurfaceRef` is a kernel-backed CoreFoundation object safe to send
// and access across threads under `IOSurfaceLock` / `CFRelease` ownership.
unsafe impl Send for Slot {}
// SAFETY: as above. Nothing in `Slot` changes after it is made.
unsafe impl Sync for Slot {}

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

#[cfg(any(test, feature = "zephyr-core"))]
#[link(name = "IOSurface", kind = "framework")]
unsafe extern "C" {
    fn IOSurfaceCreate(properties: *const c_void) -> *mut c_void;
    fn IOSurfaceCreateMachPort(surface: *mut c_void) -> u32;
    static kIOSurfaceWidth: *const c_void;
    static kIOSurfaceHeight: *const c_void;
    static kIOSurfaceBytesPerElement: *const c_void;
    static kIOSurfaceBytesPerRow: *const c_void;
    static kIOSurfacePixelFormat: *const c_void;
}
#[cfg(any(test, feature = "zephyr-core"))]
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFNumberCreate(a: *const c_void, kind: isize, value: *const i32) -> *const c_void;
    fn CFDictionaryCreate(
        a: *const c_void,
        keys: *const *const c_void,
        values: *const *const c_void,
        n: isize,
        k: *const c_void,
        v: *const c_void,
    ) -> *const c_void;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
}

/// A BGRA surface that only this process knows, or null. The caller owns it.
#[cfg(any(test, feature = "zephyr-core"))]
fn create(width: i32, height: i32, row: i32) -> *mut c_void {
    // SAFETY: plain CoreFoundation construction. The dictionary keeps what it
    // holds, and every reference made here is released here.
    unsafe {
        let keys = [
            kIOSurfaceWidth,
            kIOSurfaceHeight,
            kIOSurfaceBytesPerElement,
            kIOSurfaceBytesPerRow,
            kIOSurfacePixelFormat,
        ];
        let format = i32::from_be_bytes(*b"BGRA");
        let values =
            [width, height, 4, row, format].map(|n| CFNumberCreate(std::ptr::null(), 9, &n));
        let dictionary = CFDictionaryCreate(
            std::ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            keys.len() as isize,
            &raw const kCFTypeDictionaryKeyCallBacks,
            &raw const kCFTypeDictionaryValueCallBacks,
        );
        let surface = IOSurfaceCreate(dictionary);
        CFRelease(dictionary);
        values.iter().for_each(|value| CFRelease(*value));
        surface
    }
}

type Key = (u64, u32, u32);

fn key(meta: &SlotMeta) -> Key {
    (meta.token, meta.slot, meta.generation)
}

#[derive(Default)]
struct HubState {
    slots: HashMap<Key, Arc<Slot>>,
    retired: VecDeque<(Key, Instant)>,
    pending_forward: Vec<(u32, SlotMeta)>,
}

impl HubState {
    /// Takes out what the producer retired long enough ago. The caller drops
    /// the result after it lets go of the state.
    fn expired(&mut self, now: Instant) -> Vec<Arc<Slot>> {
        let mut out = Vec::new();
        while let Some(&(key, since)) = self.retired.front() {
            if self.retired.len() <= RETIRED_KEPT && now.duration_since(since) < RETIRED_GRACE {
                break;
            }
            self.retired.pop_front();
            out.extend(self.slots.remove(&key));
        }
        out
    }
}

impl Drop for HubState {
    fn drop(&mut self) {
        for (port, _) in self.pending_forward.drain(..) {
            // SAFETY: rights that never reached a presenter are still owned.
            unsafe { mach_port_deallocate(mach_task_self(), port) };
        }
    }
}

#[derive(Default)]
struct Shared {
    state: Mutex<HubState>,
    registered: Condvar,
    presenter: Arc<Presenter>,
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

fn forward_slot(presenter_port: u32, ios_port: u32, meta: SlotMeta) -> bool {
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

pub(crate) struct IosurfaceHub {
    recv_port: u32,
    send_port: u32,
    shared: Arc<Shared>,
    relay: Mutex<Option<JoinHandle<()>>>,
}

impl IosurfaceHub {
    pub(crate) fn new() -> io::Result<Self> {
        let mut recv_port = 0u32;
        // SAFETY: allocates a private Mach receive right owned by this struct
        // and derives one send right; cleaned up in `Drop` on error or exit.
        unsafe {
            let task = mach_task_self();
            if mach_port_allocate(task, MACH_PORT_RIGHT_RECEIVE, &mut recv_port) != KERN_SUCCESS {
                return Err(io::Error::other("mach_port_allocate failed"));
            }
            if mach_port_insert_right(task, recv_port, recv_port, MACH_MSG_TYPE_MAKE_SEND)
                != KERN_SUCCESS
            {
                mach_port_mod_refs(task, recv_port, MACH_PORT_RIGHT_RECEIVE, -1);
                return Err(io::Error::other("mach_port_insert_right failed"));
            }
        }
        let shared = Arc::new(Shared::default());
        let worker = Arc::clone(&shared);
        let relay = thread::Builder::new()
            .name("iosurface-hub".into())
            .spawn(move || relay_loop(recv_port, &worker))
            .inspect_err(|_| {
                // SAFETY: no thread took the port. Both rights end here.
                unsafe {
                    let task = mach_task_self();
                    mach_port_deallocate(task, recv_port);
                    mach_port_mod_refs(task, recv_port, MACH_PORT_RIGHT_RECEIVE, -1);
                }
            })?;
        Ok(Self {
            recv_port,
            send_port: recv_port,
            shared,
            relay: Mutex::new(Some(relay)),
        })
    }

    pub(crate) fn send_port(&self) -> u32 {
        self.send_port
    }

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

    fn registered(&self, key: Key, size: [u32; 2], wait: Duration) -> Option<Arc<Slot>> {
        let state = self.shared.state.lock().ok()?;
        let mut found = None;
        // A present name ends the wait even if the frame claims the wrong size.
        // Take the matching reference during that same protected lookup.
        let (_state, _) = (self.shared.registered)
            .wait_timeout_while(state, wait, |state| {
                let Some(slot) = state.slots.get(&key) else {
                    return true;
                };
                if [slot.meta.width, slot.meta.height] == size {
                    found = Some(Arc::clone(slot));
                }
                false
            })
            .ok()?;
        found
    }
}

impl Drop for IosurfaceHub {
    fn drop(&mut self) {
        let mut stop = StopMsg {
            hdr: MachMsgHeader {
                msgh_bits: MACH_MSG_TYPE_COPY_SEND,
                msgh_size: size_of::<StopMsg>() as u32,
                msgh_remote_port: self.send_port,
                msgh_local_port: 0,
                msgh_voucher_port: 0,
                msgh_id: MSG_STOP,
            },
        };
        // SAFETY: sends a trivial non-complex stop message to our own receive port.
        unsafe {
            mach_msg(
                (&mut stop as *mut StopMsg).cast(),
                MACH_SEND_MSG | MACH_SEND_TIMEOUT,
                size_of::<StopMsg>() as u32,
                0,
                0,
                500,
                0,
            );
        }
        if let Ok(mut guard) = self.relay.lock()
            && let Some(handle) = guard.take()
        {
            let _ = handle.join();
        }
        // SAFETY: relay thread has exited; release our send and receive rights.
        unsafe {
            let task = mach_task_self();
            mach_port_deallocate(task, self.send_port);
            mach_port_mod_refs(task, self.recv_port, MACH_PORT_RIGHT_RECEIVE, -1);
        }
    }
}

fn relay_loop(recv_port: u32, shared: &Shared) {
    // The hub starts empty and only this relay retires pictures. A new
    // source of retirements would also need to wake the blocked receiver.
    let mut waiting = false;
    loop {
        let mut msg = SlotMsgRecv::default();
        // SAFETY: receives one message into stack buffer sized to include trailer.
        let kr = unsafe {
            mach_msg(
                (&mut msg as *mut SlotMsgRecv).cast(),
                MACH_RCV_MSG | if waiting { MACH_RCV_TIMEOUT } else { 0 },
                0,
                size_of::<SlotMsgRecv>() as u32,
                recv_port,
                1000,
                0,
            )
        };
        if waiting {
            waiting = false;
            if let Ok(mut state) = shared.state.lock() {
                let expired = state.expired(Instant::now());
                waiting = !state.retired.is_empty();
                // The last frame can send an eviction when released.
                drop(state);
                drop(expired);
            }
        }
        if kr == MACH_RCV_TIMED_OUT {
            continue;
        }
        if kr != KERN_SUCCESS {
            break;
        }
        let complex = msg.hdr.msgh_bits & MACH_MSGH_BITS_COMPLEX != 0;
        let right = (complex
            && msg.body.msgh_descriptor_count == 1
            && msg.desc.kind == MACH_MSG_PORT_DESCRIPTOR
            && msg.desc.name != 0)
            .then_some(msg.desc.name);
        let whole = msg.hdr.msgh_size as usize == size_of::<SlotMsgSend>();
        match (msg.hdr.msgh_id, right) {
            (MSG_STOP, None) => break,
            (MSG_PRESENTER_PORT, Some(port)) => welcome(shared, port),
            (MSG_IOSURFACE_SLOT, Some(port)) if whole && valid_meta(&msg.meta) => {
                register(shared, port, msg.meta);
            }
            (MSG_RETIRE, None) if msg.hdr.msgh_size as usize == size_of::<NoteMsg>() => {
                // SAFETY: both are plain `repr(C)` data, and the message has
                // the whole length of the smaller one.
                let note = unsafe { (&raw const msg).cast::<NoteMsg>().read() };
                if let Ok(mut state) = shared.state.lock() {
                    let key = key(&note.meta);
                    if state.slots.contains_key(&key)
                        && !state.retired.iter().any(|(old, _)| *old == key)
                    {
                        state.retired.push_back((key, Instant::now()));
                        waiting = true;
                    }
                }
            }
            // Drop the right of any other message so that none leaks.
            // SAFETY: the message transferred this right to the task.
            (_, Some(port)) => unsafe {
                mach_port_deallocate(mach_task_self(), port);
            },
            _ => {}
        }
    }
}

fn welcome(shared: &Shared, port: u32) {
    // The state is held over the switch, so no registration is left behind.
    let Ok(mut state) = shared.state.lock() else {
        // SAFETY: the right came with the message and nobody else has it.
        unsafe { mach_port_deallocate(mach_task_self(), port) };
        return;
    };
    if let Ok(mut presenter) = shared.presenter.0.lock() {
        if *presenter != 0 {
            // SAFETY: the previous window's send right was owned here.
            unsafe { mach_port_deallocate(mach_task_self(), *presenter) };
        }
        *presenter = port;
    }
    for (surface, meta) in std::mem::take(&mut state.pending_forward) {
        forward_slot(port, surface, meta);
    }
}

/// The window gets the picture before any frame can name it.
fn introduce(shared: &Shared, state: &mut HubState, port: u32, meta: SlotMeta) {
    let presenter = shared.presenter.0.lock().map_or(0, |port| *port);
    if presenter != 0 {
        forward_slot(presenter, port, meta);
    } else {
        state.pending_forward.push((port, meta));
    }
}

fn register(shared: &Shared, port: u32, meta: SlotMeta) {
    // SAFETY: the lookup borrows the right and returns an owned reference,
    // released below unless a slot takes it.
    let ptr = unsafe { IOSurfaceLookupFromMachPort(port) };
    // SAFETY: a non-null reference is live here.
    let fits = !ptr.is_null()
        && unsafe {
            IOSurfaceGetWidth(ptr) == meta.width as usize
                && IOSurfaceGetHeight(ptr) == meta.height as usize
                && IOSurfaceGetBytesPerRow(ptr) == meta.bytes_per_row as usize
        };
    // One name is one picture for the whole session.
    let state =
        (shared.state.lock().ok()).filter(|state| fits && !state.slots.contains_key(&key(&meta)));
    let Some(mut state) = state else {
        eprintln!("iosurface: refused registration of slot={}", meta.slot);
        // SAFETY: neither the reference nor the right was handed on.
        unsafe {
            if !ptr.is_null() {
                CFRelease(ptr);
            }
            mach_port_deallocate(mach_task_self(), port);
        }
        return;
    };
    introduce(shared, &mut state, port, meta);
    let slot = Slot {
        ptr,
        meta,
        presenter: Arc::clone(&shared.presenter),
    };
    state.slots.insert(key(&meta), Arc::new(slot));
    drop(state);
    shared.registered.notify_all();
}

static INIT_PORTS_LOCK: Mutex<()> = Mutex::new(());

const POSIX_SPAWN_CLOEXEC_DEFAULT: c_short = 0x4000;

unsafe extern "C" {
    fn posix_spawn_file_actions_addinherit_np(
        actions: *mut libc::posix_spawn_file_actions_t,
        filedes: c_int,
    ) -> c_int;
    fn posix_spawn_file_actions_addchdir_np(
        actions: *mut libc::posix_spawn_file_actions_t,
        path: *const c_char,
    ) -> c_int;
}

/// Owned child started via `posix_spawn` so XNU preserves `init_ports[2]` while
/// closing every non-explicit descriptor atomically (`POSIX_SPAWN_CLOEXEC_DEFAULT`).
pub(crate) struct SpawnedProc {
    pid: libc::pid_t,
    status: Option<ExitStatus>,
}

impl SpawnedProc {
    pub(crate) fn id(&self) -> u32 {
        self.pid as u32
    }

    pub(crate) fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.collect(libc::WNOHANG)
    }

    fn wait(&mut self) -> io::Result<ExitStatus> {
        self.collect(0)?.ok_or(io::ErrorKind::InvalidData.into())
    }

    /// A cached collection ends all use of the PID. Only WNOHANG can
    /// report a live child. EINTR says nothing about the child's state.
    fn collect(&mut self, options: c_int) -> io::Result<Option<ExitStatus>> {
        if self.status.is_some() {
            return Ok(self.status);
        }
        let mut raw = 0;
        loop {
            // SAFETY: positive PID from posix_spawn, private status slot
            // valid until return. This owner is the only collector.
            let rc = unsafe { libc::waitpid(self.pid, &mut raw, options) };
            if rc == 0 {
                return Ok(None);
            }
            if rc > 0 {
                self.status = Some(ExitStatus::from_raw(raw));
                return Ok(self.status);
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
    }

    pub(crate) fn wait_success(mut self, name: &str, timeout: Duration) -> io::Result<()> {
        let status = match self.status {
            Some(status) => status,
            None => super::process::wait_for_exit(&mut self, timeout, [], |_, _| {})?
                .ok_or(io::ErrorKind::TimedOut)?,
        };
        if !status.success() {
            return Err(io::Error::other(format!("{name}: {status}")));
        }
        Ok(())
    }
}

impl Drop for SpawnedProc {
    fn drop(&mut self) {
        if let Ok(None) = self.try_wait() {
            // SAFETY: WNOHANG confirmed this unreaped child. No other
            // thread can free the PID before we wait. Even a refused
            // signal leaves collection to this last owner.
            unsafe { libc::kill(self.pid, libc::SIGKILL) };
            let _ = self.wait();
        }
    }
}

impl super::process::WaitChild for SpawnedProc {
    fn id(&self) -> u32 {
        self.id()
    }
    fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.try_wait()
    }
    fn wait(&mut self) -> io::Result<ExitStatus> {
        self.wait()
    }
}

/// Spawns a trusted host helper (`angle_display` or `aether-window`) via
/// `posix_spawn` so `init_ports[2]` reaches the child intact (unlike `fork()`).
/// Enforces `POSIX_SPAWN_CLOEXEC_DEFAULT` atomically in XNU.
///
/// # Security
/// Never call this for an untrusted Android guest process.
///
/// Only the program, arguments, folder and variables set on `command` are used.
/// Nothing is inherited from the environment of the Core.
pub(crate) fn spawn_sealed_with_port(
    command: &std::process::Command,
    [stdin_fd, stdout_fd, stderr_fd]: [c_int; 3],
    keep_fds: &[c_int],
    send_port: u32,
) -> io::Result<SpawnedProc> {
    let prog = CString::new(command.get_program().as_bytes())?;
    let mut c_args = vec![prog.clone()];
    for a in command.get_args() {
        c_args.push(CString::new(a.as_bytes())?);
    }
    let mut argv: Vec<*mut c_char> = c_args.iter().map(|s| s.as_ptr().cast_mut()).collect();
    argv.push(std::ptr::null_mut());

    let mut c_envs = Vec::new();
    for (k, v) in command.get_envs() {
        let Some(v) = v else { continue };
        c_envs.push(CString::new([k.as_bytes(), b"=", v.as_bytes()].concat())?);
    }
    let mut envp: Vec<*mut c_char> = c_envs.iter().map(|s| s.as_ptr().cast_mut()).collect();
    envp.push(std::ptr::null_mut());

    let c_cwd = (command.get_current_dir())
        .map(|p| CString::new(p.as_os_str().as_bytes()))
        .transpose()?;

    let check = |rc: c_int| match rc {
        0 => Ok(()),
        code => Err(io::Error::from_raw_os_error(code)),
    };

    let _guard = INIT_PORTS_LOCK
        .lock()
        .map_err(|_| io::Error::other("init_ports lock poisoned"))?;
    // SAFETY: initializes opaque spawn attr/file_actions, updates slot 2 only
    // while `INIT_PORTS_LOCK` is held, runs `posix_spawn`, restores slot 2,
    // and destroys attr/file_actions on every exit path.
    unsafe {
        let mut attr: libc::posix_spawnattr_t = std::ptr::null_mut();
        check(libc::posix_spawnattr_init(&mut attr))?;
        let mut actions: libc::posix_spawn_file_actions_t = std::ptr::null_mut();
        if let Err(e) = check(libc::posix_spawn_file_actions_init(&mut actions)) {
            libc::posix_spawnattr_destroy(&mut attr);
            return Err(e);
        }
        let setup = (|| -> io::Result<()> {
            check(libc::posix_spawnattr_setflags(
                &mut attr,
                POSIX_SPAWN_CLOEXEC_DEFAULT,
            ))?;
            check(libc::posix_spawn_file_actions_adddup2(
                &mut actions,
                stdin_fd,
                0,
            ))?;
            check(libc::posix_spawn_file_actions_adddup2(
                &mut actions,
                stdout_fd,
                1,
            ))?;
            check(libc::posix_spawn_file_actions_adddup2(
                &mut actions,
                stderr_fd,
                2,
            ))?;
            for &fd in keep_fds {
                check(posix_spawn_file_actions_addinherit_np(&mut actions, fd))?;
            }
            if let Some(dir) = &c_cwd {
                check(posix_spawn_file_actions_addchdir_np(
                    &mut actions,
                    dir.as_ptr(),
                ))?;
            }
            Ok(())
        })();
        if let Err(e) = setup {
            libc::posix_spawn_file_actions_destroy(&mut actions);
            libc::posix_spawnattr_destroy(&mut attr);
            return Err(e);
        }

        let task = mach_task_self();
        let mut orig_ptr: *mut u32 = std::ptr::null_mut();
        let mut orig_count = 0u32;
        if mach_ports_lookup(task, &mut orig_ptr, &mut orig_count) != KERN_SUCCESS {
            libc::posix_spawn_file_actions_destroy(&mut actions);
            libc::posix_spawnattr_destroy(&mut attr);
            return Err(io::Error::other("mach_ports_lookup failed"));
        }
        let mut orig = [0u32; 3];
        if !orig_ptr.is_null() && orig_count > 0 {
            let slice = std::slice::from_raw_parts(orig_ptr, orig_count as usize);
            for (dst, src) in orig.iter_mut().zip(slice.iter()) {
                *dst = *src;
            }
            vm_deallocate(
                task,
                orig_ptr as usize,
                orig_count as usize * size_of::<u32>(),
            );
        }
        let mut next = [orig[0], orig[1], send_port];
        if mach_ports_register(task, next.as_mut_ptr(), 3) != KERN_SUCCESS {
            libc::posix_spawn_file_actions_destroy(&mut actions);
            libc::posix_spawnattr_destroy(&mut attr);
            return Err(io::Error::other("mach_ports_register failed"));
        }
        let mut pid: libc::pid_t = 0;
        let rc = libc::posix_spawn(
            &mut pid,
            prog.as_ptr(),
            &actions,
            &attr,
            argv.as_ptr(),
            envp.as_ptr(),
        );
        let _ = mach_ports_register(task, orig.as_mut_ptr(), 3);
        libc::posix_spawn_file_actions_destroy(&mut actions);
        libc::posix_spawnattr_destroy(&mut attr);
        check(rc)?;
        Ok(SpawnedProc { pid, status: None })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn tag_and_meta_reject_invalid_inputs() {
        assert!(parse_tag(&[0u8; 32]).is_none());
        let mut tag = [0u8; 32];
        tag[0..8].copy_from_slice(&IOSURFACE_MAGIC.to_le_bytes());
        tag[8..16].copy_from_slice(&42u64.to_le_bytes());
        tag[16..20].copy_from_slice(&1u32.to_le_bytes());
        tag[20..24].copy_from_slice(&7u32.to_le_bytes());
        tag[24..28].copy_from_slice(&1080u32.to_le_bytes());
        tag[28..32].copy_from_slice(&2400u32.to_le_bytes());
        assert_eq!(parse_tag(&tag), Some((42, 1, 7, 1080, 2400)));

        let ok = SlotMeta {
            token: 1,
            slot: 2,
            generation: 1,
            width: 1080,
            height: 2400,
            bytes_per_row: 1080 * 4,
            opaque: 1,
        };
        assert!(valid_meta(&ok));
        assert!(!valid_meta(&SlotMeta { slot: 4, ..ok }));
        assert!(!valid_meta(&SlotMeta { token: 0, ..ok }));
        assert!(!valid_meta(&SlotMeta { width: 4097, ..ok }));
        assert!(!valid_meta(&SlotMeta {
            bytes_per_row: 100,
            ..ok
        }));
        assert!(!valid_meta(&SlotMeta { opaque: 2, ..ok }));
    }

    pub(crate) const W: i32 = 16;
    pub(crate) const H: i32 = 4;

    /// A picture of `W` by `H` in GPU memory, for the tests of its readers.
    pub(crate) fn slot(generation: u32) -> io::Result<Arc<Slot>> {
        let hub = IosurfaceHub::new()?;
        let meta = meta(0, generation, 1);
        send(&hub, meta);
        let slot = hub.resolve(&buffer(Some(meta)), [W, H], W)?;
        slot.ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    /// A picture whose BGRA pixels are given from its top left corner.
    #[cfg(feature = "zephyr-core")]
    pub(crate) fn painted(
        [width, height]: [i32; 2],
        opaque: bool,
        pixel: impl Fn(i32, i32) -> [u8; 4],
    ) -> Arc<Slot> {
        let ptr = create(width, height, (width * 4 + 63) & !63);
        // SAFETY: a new surface, locked while its rows are written.
        let bytes_per_row = unsafe {
            assert_eq!(IOSurfaceLock(ptr, 0, std::ptr::null_mut()), 0);
            let row = IOSurfaceGetBytesPerRow(ptr);
            let base = IOSurfaceGetBaseAddress(ptr).cast_mut();
            for y in 0..height {
                for x in 0..width {
                    let at = (height - 1 - y) as usize * row + x as usize * 4;
                    base.add(at).cast::<[u8; 4]>().write(pixel(x, y));
                }
            }
            IOSurfaceUnlock(ptr, 0, std::ptr::null_mut());
            row as u32
        };
        Arc::new(Slot {
            ptr,
            meta: SlotMeta {
                token: 1,
                slot: 0,
                generation: 1,
                width: width as u32,
                height: height as u32,
                bytes_per_row,
                opaque: u32::from(opaque),
            },
            presenter: Arc::default(),
        })
    }

    #[cfg(feature = "zephyr-core")]
    #[test]
    fn a_picture_of_the_compositor_has_a_name_that_no_buffer_can_use() -> io::Result<()> {
        let hub = IosurfaceHub::new()?;
        let [a, b] = [hub.publish([W, H])?, hub.publish([W, H])?];
        assert!(valid_meta(&a.meta()) && a.meta().opaque == 1);
        assert_ne!(a.meta().token, b.meta().token);
        // The window that comes later still learns both.
        assert_eq!(hub.shared.state.lock().unwrap().pending_forward.len(), 2);
        let named = hub.resolve(&buffer(Some(a.meta())), [W, H], W);
        assert_eq!(named.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        for size in [[0, 1], [1, -1], [4097, 1]] {
            assert!(hub.publish(size).is_err());
        }
        Ok(())
    }

    /// A surface whose BGRA rows hold their own number, bottom row first.
    pub(crate) fn surface() -> *mut c_void {
        // SAFETY: plain CoreFoundation construction of a small test object.
        unsafe {
            let surface = create(W, H, W * 4);
            assert!(!surface.is_null());
            assert_eq!(IOSurfaceLock(surface, 0, std::ptr::null_mut()), 0);
            let base = IOSurfaceGetBaseAddress(surface).cast_mut();
            for y in 0..H as usize {
                for x in 0..W as usize {
                    let pixel = [3, 2, y as u8, 0x40]; // B, G, R, A
                    std::ptr::copy(pixel.as_ptr(), base.add((y * W as usize + x) * 4), 4);
                }
            }
            IOSurfaceUnlock(surface, 0, std::ptr::null_mut());
            surface
        }
    }

    fn meta(slot: u32, generation: u32, opaque: u32) -> SlotMeta {
        SlotMeta {
            token: 42,
            slot,
            generation,
            width: W as u32,
            height: H as u32,
            bytes_per_row: W as u32 * 4,
            opaque,
        }
    }

    fn send(hub: &IosurfaceHub, meta: SlotMeta) {
        let surface = surface();
        // SAFETY: the port keeps the surface alive by itself.
        let port = unsafe { IOSurfaceCreateMachPort(surface) };
        unsafe { CFRelease(surface) };
        assert!(forward_slot(hub.send_port(), port, meta));
    }

    fn note(hub: &IosurfaceHub, id: i32, meta: SlotMeta) {
        let mut msg = NoteMsg {
            hdr: MachMsgHeader {
                msgh_bits: MACH_MSG_TYPE_COPY_SEND,
                msgh_size: size_of::<NoteMsg>() as u32,
                msgh_remote_port: hub.send_port(),
                msgh_id: id,
                ..MachMsgHeader::default()
            },
            meta,
        };
        let size = size_of::<NoteMsg>() as u32;
        // SAFETY: a plain message to the hub's own port.
        let kr = unsafe { mach_msg((&raw mut msg).cast(), MACH_SEND_MSG, size, 0, 0, 0, 0) };
        assert_eq!(kr, KERN_SUCCESS);
    }

    fn buffer(meta: Option<SlotMeta>) -> File {
        use crate::platforms::memory::file::{Pixels, shared_memory};
        let (writer, reader) = shared_memory(16384, true).unwrap();
        if let Some(m) = meta {
            let mut tag = Vec::new();
            tag.extend(IOSURFACE_MAGIC.to_le_bytes());
            tag.extend(m.token.to_le_bytes());
            for n in [m.slot, m.generation, m.width, m.height] {
                tag.extend(n.to_le_bytes());
            }
            let mut canvas = Pixels::canvas(&writer, 16384).unwrap();
            for (to, from) in canvas.pixels().iter_mut().zip(tag.chunks_exact(4)) {
                *to = u32::from_ne_bytes(from.try_into().unwrap());
            }
        }
        reader.unwrap()
    }

    /// The first consumer used `pread`, which Darwin refuses on shared memory,
    /// and showed the name of the picture instead of the picture.
    #[test]
    fn a_frame_in_shared_memory_finds_its_picture_and_nothing_else_does() -> io::Result<()> {
        let hub = IosurfaceHub::new()?;
        let good = meta(3, 1, 0);
        send(&hub, good);
        let find = |file: &File| hub.resolve(file, [W, H], W);
        let slot = find(&buffer(Some(good)))?.expect("registered");
        assert_eq!(slot.meta(), good);
        assert!(find(&buffer(None))?.is_none(), "ordinary pixels pass");
        for bad in [
            SlotMeta { token: 7, ..good },
            SlotMeta { slot: 2, ..good },
            SlotMeta {
                generation: 2,
                ..good
            },
            SlotMeta { width: 17, ..good },
        ] {
            let error = find(&buffer(Some(bad))).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        }
        // Another session has another registry.
        let other = IosurfaceHub::new()?;
        assert!(other.resolve(&buffer(Some(good)), [W, H], W).is_err());
        Ok(())
    }

    #[test]
    fn pixels_are_android_rows_with_their_channels_in_place() -> io::Result<()> {
        let hub = IosurfaceHub::new()?;
        for (generation, opaque, alpha) in [(1, 0, 0x40), (2, 1, 0xff)] {
            let meta = meta(0, generation, opaque);
            send(&hub, meta);
            let slot = hub.resolve(&buffer(Some(meta)), [W, H], W)?.unwrap();
            let stride = W + 4;
            let file = slot.pixels(stride)?;
            let source = crate::platforms::memory::file::Pixels::source(&file, 16384)?;
            for y in 0..H {
                let mut row = [0; 1];
                source.read((y * stride + 5) as usize, &mut row);
                assert_eq!(row[0].to_le_bytes(), [(H - 1 - y) as u8, 2, 3, alpha]);
            }
            assert!(slot.pixels(W - 1).is_err());
        }
        Ok(())
    }

    #[test]
    fn a_retired_picture_outlives_its_producer_while_a_frame_holds_it() -> io::Result<()> {
        let hub = IosurfaceHub::new()?;
        let old = meta(0, 1, 1);
        send(&hub, old);
        let held = hub.resolve(&buffer(Some(old)), [W, H], W)?.unwrap();
        note(&hub, MSG_RETIRE, old);
        // A frame that was already on its way still finds it.
        send(&hub, meta(0, 2, 1));
        assert!(
            hub.resolve(&buffer(Some(meta(0, 2, 1))), [W, H], W)?
                .is_some()
        );
        assert!(hub.resolve(&buffer(Some(old)), [W, H], W)?.is_some());
        let later = Instant::now() + RETIRED_GRACE + Duration::from_secs(1);
        let expired = hub.shared.state.lock().unwrap().expired(later);
        assert_eq!(expired.len(), 1);
        drop(expired);
        assert!(hub.registered(key(&old), [16, 4], Duration::ZERO).is_none());
        assert!(held.pixels(W).is_ok(), "the frame keeps its pixels");
        assert_eq!(Arc::strong_count(&held), 1);
        Ok(())
    }

    #[test]
    fn malformed_and_repeated_registrations_change_nothing() -> io::Result<()> {
        let hub = IosurfaceHub::new()?;
        send(
            &hub,
            SlotMeta {
                bytes_per_row: 80,
                ..meta(0, 1, 0)
            },
        );
        send(
            &hub,
            SlotMeta {
                slot: MAX_IOS_SLOTS,
                ..meta(0, 1, 0)
            },
        );
        note(&hub, MSG_IOSURFACE_SLOT, meta(0, 1, 0)); // without its right
        note(&hub, MSG_RETIRE, meta(1, 1, 0)); // never registered
        send(&hub, meta(0, 1, 0));
        send(&hub, meta(0, 1, 1)); // the same name again
        send(&hub, meta(1, 1, 0));
        assert!(hub.registered((42, 1, 1), [16, 4], REGISTRATION).is_some());
        let state = hub.shared.state.lock().unwrap();
        assert_eq!(state.slots.len(), 2);
        assert_eq!(state.slots[&(42, 0, 1)].meta.opaque, 0);
        assert!(state.retired.is_empty());
        Ok(())
    }

    #[test]
    fn hub_allocates_and_stops_cleanly() -> io::Result<()> {
        let hub = IosurfaceHub::new()?;
        assert_ne!(hub.send_port(), 0);
        assert!(
            hub.registered((1, 0, 1), [100; 2], Duration::ZERO)
                .is_none()
        );
        drop(hub);
        Ok(())
    }
}

#[cfg(test)]
mod reconstrucao_posix;
