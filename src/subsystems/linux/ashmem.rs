//! Android shared memory. Each open of the device is one region: the opener
//! names it and gives it a size, and the first mapping fixes both. The owner
//! may then take protections away from later mappings, and never give one back.
use super::{
    FILES, PAGE_SIZE, Pending,
    errno::{EFAULT, EINVAL},
    memory::{read_control as read, write_control as write},
};
use crate::platforms::memory::file;
use std::{
    fs::File,
    io::ErrorKind,
    sync::{Arc, Mutex},
};

const DEVICE: &[u8] = b"/dev/ashmem";
pub(super) const BOOT_IDENTIFIER: &[u8] = b"/proc/sys/kernel/random/boot_id";

// include/uapi/linux/ashmem.h, ARM64.
const SET_NAME: u32 = 0x4100_7701;
const GET_NAME: u32 = 0x8100_7702;
const SET_SIZE: u32 = 0x4008_7703;
const GET_SIZE: u32 = 0x7704;
const SET_PROT_MASK: u32 = 0x4008_7705;
const GET_PROT_MASK: u32 = 0x7706;
const PIN: u32 = 0x4008_7707;
const UNPIN: u32 = 0x4008_7708;
const PURGE_ALL_CACHES: u32 = 0x770a;

const NAME_LENGTH: usize = 256;
const PROT_WRITE: u64 = 2;
const PROT_ALL: u64 = 7;
const EPERM: i64 = 1;
const EBADF: i64 = 9;
const ENOMEM: i64 = 12;
const ENOTTY: i64 = 25;
// No session region grows past this, whatever the host has left.
const MAX_SIZE: u64 = 1 << 30;

/// Where libcutils looks for the device.
pub(super) fn device_path(boot_identifier: &[u8]) -> Option<Vec<u8>> {
    let id = boot_identifier
        .strip_suffix(b"\n")
        .unwrap_or(boot_identifier);
    uuid_text(id).then(|| [DEVICE, id].concat())
}

/// fstat of an open device, as the reference answers it.
pub(super) fn metadata() -> [u8; 128] {
    let mut stat = [0; 128];
    for (offset, value) in [(0, 0x12_u64), (8, 814), (32, 10 << 8 | 125)] {
        stat[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
    }
    for (offset, value) in [(16, 0o20666_u32), (20, 1), (56, PAGE_SIZE as u32)] {
        stat[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    stat
}

/// The size in whole pages. Linux wraps around too.
fn pages(size: u64) -> u64 {
    size.checked_next_multiple_of(PAGE_SIZE as u64).unwrap_or(0)
}

// GenerationRegistry uses the maximum MemoryIntArray (1024 atomic ints)
// and Android names each array with a random UUID. Shape only identifies
// a candidate. Binder independently authorizes the provider reply.
const SETTINGS_BYTES: u64 = 1024 * 4;
fn settings_array(name: &[u8], size: u64) -> bool {
    size == SETTINGS_BYTES
        && uuid_text(name)
        && name[14] == b'4'
        && matches!(name[19], b'8' | b'9' | b'a' | b'b')
}

/// Canonical lowercase UUID text. Version and variant depend on the issuer.
fn uuid_text(value: &[u8]) -> bool {
    use crate::shared::algorithms::digest::hex_text;
    if value.len() != 36 {
        return false;
    }
    let Ok(text) = std::str::from_utf8(value) else {
        return false;
    };
    let mut fields = text.split('-');
    [8, 4, 4, 4, 12]
        .into_iter()
        .all(|len| fields.next().is_some_and(|field| hex_text(field, len)))
        && fields.next().is_none()
}

pub(super) struct Region(Mutex<State>);

struct State {
    credit: Option<Arc<File>>,
    graphics: Option<[u8; 28]>,
    name: Vec<u8>,
    size: u64,
    /// The protections a new mapping may ask for.
    allowed: u64,
    memory: Option<Arc<File>>,
    reader: Option<Arc<File>>,
}

pub(super) struct View {
    pub(super) credit: Option<Arc<File>>,
    pub(super) memory: Arc<File>,
    /// How the mapping appears in /proc/self/maps.
    pub(super) name: Vec<u8>,
    /// Whether mprotect may add writing to it later.
    pub(super) may_write: bool,
}

impl Region {
    pub(super) fn new() -> Self {
        Self(Mutex::new(State {
            graphics: None,
            credit: None,
            name: Vec::new(),
            size: 0,
            allowed: PROT_ALL,
            memory: None,
            reader: None,
        }))
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// What a shared mapping of `length` bytes sees.
    pub(super) fn view(&self, length: u64, protection: u64) -> Result<View, i64> {
        let mut state = self.state();
        if state.size == 0 || length > pages(state.size) {
            return Err(-EINVAL);
        }
        if protection & !state.allowed != 0 {
            return Err(-EPERM);
        }
        let memory = match &state.memory {
            Some(memory) => Arc::clone(memory),
            None => {
                if state.size > MAX_SIZE {
                    return Err(-ENOMEM);
                }
                let shared = state.name == b"fontMap" || settings_array(&state.name, state.size);
                let (memory, reader) = match file::shared_memory(pages(state.size), shared) {
                    // A confined app creates no object in the namespace of the
                    // host. Its region stays its own, in an anonymous file.
                    Err(error) if error.kind() == ErrorKind::PermissionDenied && !shared => {
                        file::anonymous(pages(state.size)).map(|memory| (memory, None))
                    }
                    created => created,
                }
                .map_err(|error| {
                    eprintln!("ashmem: region of {} bytes refused: {error}", state.size);
                    -ENOMEM
                })?;
                state.reader = reader.map(Arc::new);
                let memory = Arc::new(memory);
                state.memory = Some(Arc::clone(&memory));
                memory
            }
        };
        let name = [DEVICE, b"/", state.name.as_slice(), b" (deleted)"].concat();
        Ok(View {
            credit: state.credit.clone(),
            memory,
            name,
            may_write: state.allowed & PROT_WRITE != 0,
        })
    }

    /// `Bitmap::allocateAshmemBitmap`, always made by the app itself.
    pub(super) fn is_bitmap(&self) -> bool {
        let state = self.state();
        state.name == b"bitmap" && state.graphics.is_none()
    }

    // android-15.0.0_r1 HWUI ProfileData, LP64. Only the service owns
    // the original writable mapping. The broker binds the suffix to the caller.
    pub(super) fn profile(&self) -> Option<(u32, Arc<File>)> {
        let state = self.state();
        let suffix = state.name.strip_prefix(b"GFXStats-")?;
        // The decimal parser accepts a leading '+' and zeroes. Neither is canonical.
        if !matches!(suffix.first(), Some(b'1'..=b'9'))
            || state.size != 584
            || state.allowed & 3 != 3
        {
            return None;
        }
        let pid = std::str::from_utf8(suffix).ok()?.parse::<u32>().ok()?;
        Some((pid, state.memory.clone()?))
    }
    pub(super) fn received_profile(pid: u32, memory: File) -> Option<Self> {
        if pid != std::process::id() || !file::writable_shm(&memory, pages(584)).ok()? {
            return None;
        }
        Some(Self(Mutex::new(State {
            name: format!("GFXStats-{pid}").into_bytes(),
            size: 584,
            allowed: 3,
            memory: Some(Arc::new(memory)),
            reader: None,
            graphics: None,
            credit: None,
        })))
    }

    pub(super) fn settings_reader(&self) -> Option<([u8; 36], Arc<File>)> {
        let state = self.state();
        if state.allowed != 1 || !settings_array(&state.name, state.size) {
            return None;
        }
        Some((
            state.name.as_slice().try_into().ok()?,
            state.reader.clone()?,
        ))
    }

    pub(super) fn received_settings(name: [u8; 36], memory: File) -> Option<Self> {
        if !settings_array(&name, SETTINGS_BYTES) {
            return None;
        }
        Self::received(name.to_vec(), SETTINGS_BYTES, memory)
    }

    pub(super) fn font_map(&self) -> Option<(u64, Arc<File>)> {
        let state = self.state();
        if state.allowed != 1 || state.name != b"fontMap" {
            return None;
        }
        Some((state.size, state.reader.clone()?))
    }

    pub(super) fn received_graphics(
        size: u64,
        memory: File,
        reader: File,
        words: [u8; 28],
        credit: Option<Arc<File>>,
    ) -> Option<Self> {
        if !crate::android::graphics_allocator::valid_buffer_size(size) {
            return None;
        }
        let mapped_size = pages(size);
        if !file::writable_shm(&memory, mapped_size).ok()?
            || !file::readonly_shm(&reader, mapped_size).ok()?
        {
            return None;
        }
        Some(Self(Mutex::new(State {
            name: b"graphics".to_vec(),
            size,
            allowed: 3,
            memory: Some(Arc::new(memory)),
            reader: Some(Arc::new(reader)),
            graphics: Some(words),
            credit,
        })))
    }

    pub(super) fn graphics_credit(&self) -> Option<Arc<File>> {
        self.state().credit.clone()
    }

    // Android 15 GraphicBuffer::flatten, prefixed by Parcel's length and
    // descriptor count. Match the immutable words issued with this region.
    pub(super) fn drawing(&self, prefix: &[u8]) -> Option<(u64, Arc<File>)> {
        let state = self.state();
        let issued = state.graphics?;
        let blob = prefix.get(prefix.len().checked_sub(88)?..)?;
        let word = |i: usize| crate::shared::codecs::binary::little_endian::u32_at(blob, i * 4);
        if word(0) != 80
            || word(1) != 1
            || word(2) != crate::android::graphics_allocator::GRAPHIC_BUFFER_MAGIC
            || word(7) != 1
            || word(12) != 1
            || word(13) != 7
            || word(14) != 0
            || blob[60..] != issued
            || blob[12..28] != issued[..16]
            || blob[32..36] != issued[16..20]
        {
            return None;
        }
        Some((state.size, state.reader.clone()?))
    }

    pub(super) fn received_fonts(size: u64, memory: File) -> Option<Self> {
        Self::received(b"fontMap".to_vec(), size, memory)
    }

    fn received(name: Vec<u8>, size: u64, memory: File) -> Option<Self> {
        if size == 0 || size > MAX_SIZE || !file::readonly_shm(&memory, pages(size)).ok()? {
            return None;
        }
        Some(Self(Mutex::new(State {
            graphics: None,
            credit: None,
            name,
            size,
            allowed: 1,
            memory: Some(Arc::new(memory)),
            reader: None,
        })))
    }

    fn set_name(&self, name: &[u8]) -> i64 {
        let mut state = self.state();
        if state.memory.is_some() {
            return -EINVAL;
        }
        name.clone_into(&mut state.name);
        0
    }

    fn set_size(&self, size: u64) -> i64 {
        let mut state = self.state();
        if state.memory.is_some() {
            return -EINVAL;
        }
        state.size = size;
        0
    }

    fn set_allowed(&self, protection: u64) -> i64 {
        let mut state = self.state();
        if protection & !state.allowed != 0 {
            return -EINVAL;
        }
        state.allowed = protection;
        0
    }

    /// Android takes back unpinned pages when memory runs out. The host pages
    /// them itself, so none is ever lost and pinning only checks the range.
    fn pin(&self, offset: u32, length: u32) -> i64 {
        let state = self.state();
        let page = PAGE_SIZE as u64;
        let end = pages(state.size);
        let offset = u64::from(offset);
        let length = match u64::from(length) {
            0 => end.wrapping_sub(offset),
            length => length,
        };
        if state.memory.is_none()
            || offset % page != 0
            || length % page != 0
            || offset.checked_add(length).is_none_or(|last| last > end)
        {
            return -EINVAL;
        }
        0
    }
}

pub(super) fn ioctl(args: [u64; 6]) -> Result<i64, Pending> {
    let [fd, request, address, ..] = args;
    let region = match FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .shared_memory(fd as i32)
    {
        Some(Some(region)) => region,
        Some(None) => return Ok(-ENOTTY),
        None => return Ok(-EBADF),
    };
    let at = address as usize;
    Ok(match request as u32 {
        SET_NAME => match read_name(at, &mut [0; NAME_LENGTH - 1])? {
            Some(name) => region.set_name(name),
            None => -EFAULT,
        },
        GET_NAME => {
            // All producers leave room for NUL. Snapshot under the region
            // lock, then release it before write_control acquires SPACE.
            let mut bytes = [0; NAME_LENGTH];
            let len = {
                let state = region.state();
                let name = if state.name.is_empty() {
                    b"dev/ashmem".as_slice()
                } else {
                    &state.name
                };
                bytes[..name.len()].copy_from_slice(name);
                name.len()
            };
            if write(at, &bytes[..=len])? {
                0
            } else {
                -EFAULT
            }
        }
        SET_SIZE => region.set_size(address),
        GET_SIZE => region.state().size as i64,
        SET_PROT_MASK => region.set_allowed(address),
        GET_PROT_MASK => region.state().allowed as i64,
        PIN | UNPIN => {
            let mut range = [0; 8];
            if !read(at, &mut range)? {
                return Ok(-EFAULT);
            }
            let [offset, length] = [&range[..4], &range[4..]]
                .map(|field| u32::from_le_bytes(field.try_into().expect("four bytes")));
            region.pin(offset, length)
        }
        PURGE_ALL_CACHES => -EPERM,
        _ => return Err(Pending("ioctl de ashmem fora do perfil")),
    })
}

/// A name that may end right before memory the guest does not have.
/// Stage one page fragment at a time in the caller's bounded buffer.
fn read_name(at: usize, name: &mut [u8; NAME_LENGTH - 1]) -> Result<Option<&[u8]>, Pending> {
    let mut used = 0;
    while used < name.len() {
        let Some(next) = at.checked_add(used) else {
            return Ok(None);
        };
        let length = (PAGE_SIZE - next % PAGE_SIZE).min(name.len() - used);
        let block = &mut name[used..used + length];
        if !read(next, block)? {
            return Ok(None);
        }
        if let Some(end) = block.iter().position(|byte| *byte == 0) {
            return Ok(Some(&name[..used + end]));
        }
        used += length;
    }
    Ok(Some(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: u64 = PAGE_SIZE as u64;

    fn region(size: u64) -> Region {
        let region = Region::new();
        assert_eq!(region.set_name(b"test"), 0);
        assert_eq!(region.set_size(size), 0);
        region
    }

    #[test]
    fn hwui_profile_requires_exact_size_and_recipient() {
        let pid = std::process::id();
        for (name, size) in [
            (format!("GFXStats-0{pid}"), 584),
            (format!("GFXStats-{pid}"), 585),
            ("GFXStats-0".into(), 584),
        ] {
            let source = region(size);
            assert_eq!(source.set_name(name.as_bytes()), 0);
            source.view(PAGE, 3).unwrap();
            assert!(source.profile().is_none());
        }
        let source = region(584);
        assert_eq!(source.set_name(format!("GFXStats-{pid}").as_bytes()), 0);
        source.view(PAGE, 3).unwrap();
        let (owner, file) = source.profile().unwrap();
        assert_eq!(owner, pid);
        assert!(Region::received_profile(pid + 1, file.try_clone().unwrap()).is_none());
        let peer = Region::received_profile(pid, file.try_clone().unwrap()).unwrap();
        assert!(peer.view(PAGE, 3).is_ok());
        assert!(peer.set_allowed(7) < 0);
        assert_eq!(source.set_allowed(1), 0);
        assert!(source.profile().is_none());
    }

    #[test]
    fn graphics_export_checks_issued_layout_and_forbids_writer_forwarding() {
        let words = [67u32, 13, 68, 1, 0x933, 0x12345678, 0x9abcdef0];
        let issued: [u8; 28] = words.map(u32::to_le_bytes).concat().try_into().unwrap();
        let header = [
            80u32,
            1,
            u32::from_be_bytes(*b"GB01"),
            67,
            13,
            68,
            1,
            1,
            0x933,
            12,
            23,
            0,
            1,
            7,
            0,
        ];
        let mut bytes = header.map(u32::to_le_bytes).concat();
        bytes.extend_from_slice(&issued);
        let (memory, reader) = file::shared_memory(PAGE, true).unwrap();
        let source =
            Region::received_graphics(3536, memory, reader.unwrap(), issued, None).unwrap();
        assert!(region(3536).drawing(&bytes).is_none());
        for end in 0..bytes.len() {
            assert!(source.drawing(&bytes[..end]).is_none());
        }
        for i in (0..36).chain(48..88) {
            bytes[i] ^= 1;
            assert!(source.drawing(&bytes).is_none());
            bytes[i] ^= 1;
        }
        let (size, reader) = source.drawing(&bytes).unwrap();
        drop(source);
        let receiver =
            Region::received(b"graphics".to_vec(), size, Arc::try_unwrap(reader).unwrap()).unwrap();
        assert!(receiver.view(PAGE, 1).is_ok());
        assert!(matches!(receiver.view(PAGE,3),Err(n) if n == -EPERM));
        assert!(receiver.drawing(&bytes).is_none());
        assert!(receiver.font_map().is_none());
        assert!(receiver.settings_reader().is_none());
    }

    #[test]
    fn generation_view_is_live_read_only_and_not_reexportable() {
        use crate::platforms::memory::{Protection, anonymous};
        use std::os::fd::AsFd;
        let name = *b"2aca1958-57e1-42d9-bd70-e6b1c0fe4492";
        let source = region(SETTINGS_BYTES);
        assert_eq!(source.set_name(&name), 0);
        let writer = source.view(PAGE, 3).unwrap();
        assert!(source.settings_reader().is_none());
        assert_eq!(source.set_allowed(1), 0);
        let (label, reader) = source.settings_reader().unwrap();
        assert_eq!(label, name);
        assert!(source.font_map().is_none());
        assert!(Region::received_settings(label, writer.memory.try_clone().unwrap()).is_none());
        let peer = Region::received_settings(label, reader.try_clone().unwrap()).unwrap();
        assert!(peer.settings_reader().is_none());
        assert_eq!(peer.view(PAGE, 3).err(), Some(-EPERM));
        assert_eq!(peer.set_allowed(3), -EINVAL);
        let read = peer.view(PAGE, 1).unwrap();
        // SAFETY: fresh page-aligned mappings, same backing, single thread.
        // Access only the first aligned word while both mappings are live.
        unsafe {
            let w = file::map(
                writer.memory.as_fd(),
                None,
                PAGE_SIZE,
                0,
                true,
                Protection::ReadWrite,
            )
            .unwrap();
            let r = file::map(
                read.memory.as_fd(),
                None,
                PAGE_SIZE,
                0,
                true,
                Protection::Read,
            )
            .unwrap();
            for generation in [1, 2, 42] {
                (w as *mut i32).write_volatile(generation);
                assert_eq!((r as *const i32).read_volatile(), generation);
            }
            anonymous::unmap(r, PAGE_SIZE).unwrap();
            anonymous::unmap(w, PAGE_SIZE).unwrap();
        }
        assert!(!settings_array(&name, SETTINGS_BYTES + 4));
        assert!(!settings_array(b"fontMap", SETTINGS_BYTES));
    }

    #[test]
    fn font_map_transfer_requires_an_existing_read_only_view() {
        use crate::platforms::unix_rights;
        use std::os::{fd::AsFd, unix::net::UnixStream};
        let source = region(PAGE + 1);
        assert_eq!(source.set_name(b"fontMap"), 0);
        assert!(source.font_map().is_none());
        let writer = source.view(PAGE, 3).unwrap();
        assert!(source.font_map().is_none());
        assert_eq!(source.set_allowed(1), 0);
        let (size, reader) = source.font_map().unwrap();
        assert_eq!(size, PAGE + 1);
        assert!(Region::received_fonts(size, writer.memory.try_clone().unwrap()).is_none());
        assert!(Region::received_fonts(PAGE, reader.try_clone().unwrap()).is_none());
        let (a, b) = UnixStream::pair().unwrap();
        unix_rights::send_marked_file(a.as_fd(), &reader).unwrap();
        drop((source, reader, writer));
        let copy = Region::received_fonts(
            size,
            unix_rights::receive_marked_descriptor(b.as_fd()).unwrap(),
        )
        .unwrap();
        assert!(copy.font_map().is_none());
        assert!(!copy.view(PAGE * 2, 1).unwrap().may_write);
        assert_eq!(copy.view(PAGE, 3).err(), Some(-EPERM));
        assert_eq!(copy.set_allowed(3), -EINVAL);
        let unrelated = region(PAGE);
        unrelated.view(PAGE, 3).unwrap();
        unrelated.set_allowed(1);
        assert!(unrelated.font_map().is_none());
    }

    #[test]
    fn the_first_mapping_fixes_the_name_and_the_size() {
        let region = region(100);
        assert_eq!(region.pin(0, 0), -EINVAL);
        let view = region.view(PAGE, 3).unwrap();
        assert_eq!(view.name, b"/dev/ashmem/test (deleted)");
        assert!(view.may_write);
        assert_eq!(region.set_size(200), -EINVAL);
        assert_eq!(region.set_name(b"other"), -EINVAL);
        let again = region.view(PAGE, 1).unwrap();
        assert!(Arc::ptr_eq(&view.memory, &again.memory));
        assert_eq!(region.pin(0, 0), 0);
        assert_eq!(region.pin(1, 0), -EINVAL);
        assert_eq!(region.pin(0, 2 * PAGE as u32), -EINVAL);
        assert_eq!(region.pin(2 * PAGE as u32, 0), -EINVAL);
    }

    #[test]
    fn a_mapping_stays_within_the_region_and_its_protections() {
        assert_eq!(Region::new().view(PAGE, 1).err(), Some(-EINVAL));
        assert_eq!(self::region(u64::MAX).view(PAGE, 1).err(), Some(-EINVAL));
        let region = region(PAGE + 1);
        assert_eq!(region.view(3 * PAGE, 1).err(), Some(-EINVAL));
        assert!(region.view(2 * PAGE, 3).is_ok());
        assert_eq!(region.set_allowed(1), 0);
        assert_eq!(region.view(PAGE, 3).err(), Some(-EPERM));
        assert!(!region.view(PAGE, 1).unwrap().may_write);
        assert_eq!(region.set_allowed(3), -EINVAL);
        assert_eq!(
            self::region(MAX_SIZE + 1).view(PAGE, 1).err(),
            Some(-ENOMEM)
        );
    }

    #[test]
    fn the_device_is_named_after_the_boot() {
        let id = "b71a314e-967c-40ae-a102-fc36edd3cce3";
        let path = format!("/dev/ashmem{id}").into_bytes();
        assert_eq!(device_path(id.as_bytes()), Some(path.clone()));
        assert_eq!(device_path(format!("{id}\n").as_bytes()), Some(path));
        for bad in ["", "b71a314e", "../../../../../../../../../../../../"] {
            assert_eq!(device_path(bad.as_bytes()), None, "{bad}");
        }
    }
}
