//! Mapeamento Darwin de dados a partir de um objeto de arquivo já aberto.
use super::{Protection, page_size};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::{fs::File, io};

enum LockMode {
    Shared,
    Exclusive,
}

pub(crate) fn lock_exclusive(file: BorrowedFd<'_>) -> io::Result<()> {
    try_lock(file, LockMode::Exclusive)
}

pub(crate) fn lock_shared(file: BorrowedFd<'_>) -> io::Result<()> {
    try_lock(file, LockMode::Shared)
}

/// Held and WriterLease keep the open description alive. Return contention
/// immediately with its original errno so the caller can reject or retry.
fn try_lock(file: BorrowedFd<'_>, mode: LockMode) -> io::Result<()> {
    let operation = match mode {
        LockMode::Shared => libc::LOCK_SH,
        LockMode::Exclusive => libc::LOCK_EX,
    };
    // SAFETY: the caller keeps the descriptor live throughout flock.
    if unsafe { libc::flock(file.as_raw_fd(), operation | libc::LOCK_NB) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Exclusive ownership of a volume writer, shared with its live mappings.
/// Closing an individual duplicate does not establish synchronous withdrawal.
#[derive(Debug)]
pub(crate) enum WriterLease {
    Volume(File),
    Inode { file: File, byte: libc::off_t },
}

impl WriterLease {
    pub(crate) fn acquire(root: &File) -> io::Result<Self> {
        let pin = root.try_clone()?;
        lock_exclusive(pin.as_fd())?;
        Ok(Self::Volume(pin))
    }

    /// Lock one byte on an independent host file. Never duplicate or close
    /// the SQLite descriptor here: close would drop its POSIX record locks.
    pub(crate) fn inode(file: File, inode: u64) -> io::Result<Self> {
        let byte = (inode & (i64::MAX as u64 >> 1)) as libc::off_t;
        lock_byte(&file, byte, libc::F_WRLCK)?;
        Ok(Self::Inode { file, byte })
    }
}

fn lock_byte(file: &File, byte: libc::off_t, kind: libc::c_short) -> io::Result<()> {
    let lock = libc::flock {
        l_start: byte,
        l_len: 1,
        l_pid: 0,
        l_type: kind,
        l_whence: libc::SEEK_SET as _,
    };
    // SAFETY: F_OFD_SETLK consumes a valid flock synchronously, on a
    // descriptor that the caller keeps open.
    if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_OFD_SETLK, &raw const lock) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

impl Drop for WriterLease {
    fn drop(&mut self) {
        // The close is not enough. A process that another thread is creating
        // holds a copy of the description until it runs its program, and the
        // next owner would find the lock taken.
        match self {
            Self::Volume(file) => unlock(file.as_fd()),
            Self::Inode { file, byte } => {
                // Without the unlock, the last close still releases it.
                let _ = lock_byte(file, *byte, libc::F_UNLCK);
            }
        }
    }
}

pub(crate) fn unlock(file: BorrowedFd<'_>) {
    // SAFETY: the descriptor remains live through flock. Closing the last
    // descriptor also releases the lock if explicit unlock fails.
    unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_UN) };
}

/// # Safety
/// The caller keeps this aligned, shared file mapping live for the entire
/// call. No address in the range may be unmapped or replaced concurrently.
pub(crate) unsafe fn sync_shared(start: usize, length: usize) -> io::Result<()> {
    // SAFETY: the caller holds the address space and the backing file pin.
    if unsafe { libc::msync(start as *mut _, length, libc::MS_SYNC) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// # Safety
/// Um endereço fixo deve pertencer integralmente ao espaço que chamou a função.
pub(crate) unsafe fn map(
    file: BorrowedFd<'_>,
    fixed: Option<usize>,
    len: usize,
    offset: i64,
    shared: bool,
    protection: Protection,
) -> io::Result<usize> {
    let page = page_size();
    if len == 0
        || len % page != 0
        || offset < 0
        || offset % page as i64 != 0
        || fixed.is_some_and(|addr| addr % page != 0 || addr.checked_add(len).is_none())
        || protection == Protection::ReadExecute
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "mapeamento de arquivo fora do perfil",
        ));
    }
    let flags = if shared {
        libc::MAP_SHARED
    } else {
        libc::MAP_PRIVATE
    };
    let flags = flags | if fixed.is_some() { libc::MAP_FIXED } else { 0 };
    // SAFETY: o FD fica emprestado durante a syscall. Endereço fixo só pode
    // substituir páginas sob controle do chamador.
    let out = unsafe {
        libc::mmap(
            fixed.unwrap_or(0) as *mut _,
            len,
            protection.to_native(),
            flags,
            file.as_raw_fd(),
            offset,
        )
    };
    if out == libc::MAP_FAILED {
        return Err(io::Error::last_os_error());
    }
    Ok(out as usize)
}

/// Private read-only mapping of an immutable host file (`PROT_READ | MAP_PRIVATE`).
/// Keeps the descriptor alive for the lifetime of the mapping so unlink cannot
/// invalidate the backing inode, and unmaps on drop.
pub(crate) struct ReadOnlyMap {
    addr: *const u8,
    len: usize,
    map_len: usize,
    _file: File,
}

// SAFETY: the mapping is immutable (`PROT_READ`) and backed by a private file
// descriptor verified not to be concurrently writable by guests.
unsafe impl Send for ReadOnlyMap {}
unsafe impl Sync for ReadOnlyMap {}

impl std::ops::Deref for ReadOnlyMap {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        // SAFETY: `addr` points to `map_len >= len` readable bytes mapped for
        // the lifetime of `self`, and `self` never writes through it.
        unsafe { std::slice::from_raw_parts(self.addr, self.len) }
    }
}

impl Drop for ReadOnlyMap {
    fn drop(&mut self) {
        // SAFETY: `addr` and `map_len` come verbatim from a successful `mmap`
        // call owned exclusively by `self`.
        unsafe {
            libc::munmap(self.addr as *mut libc::c_void, self.map_len);
        }
    }
}

impl ReadOnlyMap {
    pub(crate) fn metadata(&self) -> io::Result<std::fs::Metadata> {
        self._file.metadata()
    }

    /// Maps `file` read-only from offset 0 for exact byte length `len`.
    /// Callers must verify ownership, link count, and version stability before
    /// and after reading so no concurrent truncation can raise SIGBUS.
    pub(crate) fn new(file: File, len: usize) -> io::Result<Self> {
        let page = page_size();
        let map_len = len
            .checked_next_multiple_of(page)
            .filter(|&n| len > 0 && n > 0)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid map length"))?;
        // SAFETY: `file` is live and open for reading; `map_len` is positive and
        // page-aligned; Darwin zero-fills the trailing partial page.
        let out = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                map_len,
                libc::PROT_READ,
                libc::MAP_PRIVATE,
                file.as_raw_fd(),
                0,
            )
        };
        if out == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            addr: out.cast::<u8>(),
            len,
            map_len,
            _file: file,
        })
    }
}

/// Zeroed memory that several mappings can share. It has no name left.
pub(crate) fn shared_memory(length: u64, reader: bool) -> io::Result<(File, Option<File>)> {
    let length = libc::off_t::try_from(length).map_err(|_| io::ErrorKind::InvalidInput)?;
    let mut nonce = [0; 8];
    crate::platforms::process::entropy(&mut nonce)?;
    let name = format!("/aether.{:016x}\0", u64::from_ne_bytes(nonce));
    let flags = libc::O_RDWR | libc::O_CREAT | libc::O_EXCL;
    // SAFETY: the name is NUL-terminated. Darwin sets close-on-exec itself.
    let fd = unsafe { libc::shm_open(name.as_ptr().cast(), flags, 0o600) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a successful shm_open has transferred ownership of this descriptor.
    let file = unsafe { File::from_raw_fd(fd) };
    // dup would retain O_RDWR. Acquire a distinct O_RDONLY description
    // before unlink, but truncate only after removing the private name.
    let view = reader.then(|| {
        // SAFETY: same process-private, NUL-terminated name as above.
        let fd = unsafe { libc::shm_open(name.as_ptr().cast(), libc::O_RDONLY, 0) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the new open description is owned by this call.
        Ok(unsafe { File::from_raw_fd(fd) })
    });
    // SAFETY: the same buffer contains the name given to shm_open.
    if unsafe { libc::shm_unlink(name.as_ptr().cast()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    let view = view.transpose()?;
    if let Some(view) = &view
        && view.metadata()?.len() != 0
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // SAFETY: the newly created descriptor remains owned by file.
    if unsafe { libc::ftruncate(fd, length) } < 0 {
        return Err(io::Error::last_os_error());
    }
    if let Some(view) = &view
        && !readonly_shm(view, length as u64)?
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok((file, view))
}

pub(crate) fn readonly_shm(file: &File, length: u64) -> io::Result<bool> {
    check_shm(file, length, libc::O_RDONLY)
}

pub(crate) fn writable_shm(file: &File, length: u64) -> io::Result<bool> {
    check_shm(file, length, libc::O_RDWR)
}

fn check_shm(file: &File, length: u64, access: i32) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    // Darwin shm_open objects have no vnode type or link. Check the actual
    // status flags as well as the size, independently of the wire tag.
    let meta = file.metadata()?;
    // SAFETY: F_GETFL only inspects this live descriptor.
    let flags = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETFL) };
    if flags < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(length > 0
        && meta.len() == length
        && meta.mode() & u32::from(libc::S_IFMT) == 0
        && meta.nlink() == 0
        && flags & libc::O_ACCMODE == access)
}

/// The user's private Darwin temporary directory, with symbolic links
/// resolved, as confinement grants need it. Never a guest path or global /tmp.
/// Resolved once: confstr no longer works after the worker is confined, so
/// the worker calls this before applying its profile.
/// Borrow the cached path even for callers that build a child path. Joining
/// a child or setting TMPDIR copies what the caller needs into its own buffer.
pub(crate) fn temporary_directory() -> io::Result<&'static std::path::Path> {
    static RESOLVED: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    if let Some(path) = RESOLVED.get() {
        return Ok(path.as_path());
    }
    let path = resolve_temporary_directory()?;
    Ok(RESOLVED.get_or_init(|| path).as_path())
}

fn resolve_temporary_directory() -> io::Result<std::path::PathBuf> {
    let mut path = vec![0u8; libc::PATH_MAX as usize];
    // SAFETY: confstr writes at most path.len() bytes including the NUL.
    let size = unsafe {
        libc::confstr(
            libc::_CS_DARWIN_USER_TEMP_DIR,
            path.as_mut_ptr().cast(),
            path.len(),
        )
    };
    if size < 2 || size > path.len() || path[0] != b'/' || path[size - 1] != 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    path.truncate(size - 1);
    std::path::Path::new(std::ffi::OsStr::from_bytes(&path)).canonicalize()
}

/// Zeroed memory without a name, as far as a confined worker may create it.
pub(crate) fn anonymous(length: u64) -> io::Result<File> {
    let file = empty_backing()?;
    file.set_len(length)?;
    Ok(file)
}

/// A private empty object for views whose unpopulated pages must fault with SIGBUS.
pub(crate) fn empty_backing() -> io::Result<File> {
    const PREFIX: &[u8] = b"/aether-vm.";
    const ENTROPY_BYTES: usize = 12;
    let dir = temporary_directory()?.as_os_str().as_bytes();
    // Allocate once for the directory, prefix, two digits per byte and NUL.
    // A collision replaces only the suffix, preserving the original buffer.
    let mut path = Vec::with_capacity(dir.len() + PREFIX.len() + 2 * ENTROPY_BYTES + 1);
    path.extend_from_slice(dir);
    // Exclusive creation of a random name, not mkstemp. A confined worker
    // may create files only under the aether-vm. prefix, and mkstemp also
    // inspects the directory itself (ADR 079).
    path.extend_from_slice(PREFIX);
    let base = path.len();
    let fd = loop {
        let mut random = [0u8; ENTROPY_BYTES];
        // SAFETY: getentropy fills at most 256 bytes of this live buffer.
        if unsafe { libc::getentropy(random.as_mut_ptr().cast(), random.len()) } != 0 {
            return Err(io::Error::last_os_error());
        }
        path.truncate(base);
        crate::shared::algorithms::digest::append_hex(&mut path, &random);
        path.push(0);
        // SAFETY: path is NUL-terminated. O_EXCL creates a new object or fails.
        let fd = unsafe {
            libc::open(
                path.as_ptr().cast(),
                libc::O_RDWR | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC,
                0o600,
            )
        };
        if fd >= 0 {
            break fd;
        }
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::AlreadyExists {
            return Err(error);
        }
    };
    // SAFETY: a successful exclusive open has transferred ownership of this descriptor.
    let file = unsafe { File::from_raw_fd(fd) };
    // SAFETY: the same buffer contains the name created above.
    if unsafe { libc::unlink(path.as_ptr().cast()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the newly created descriptor remains owned by file.
    if unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    #[test]
    fn a_dropped_inode_lease_is_free_while_a_copy_of_its_file_lives() -> io::Result<()> {
        let path = std::env::temp_dir().join(format!("aet-lease-{}", std::process::id()));
        let open = || {
            let mut options = std::fs::OpenOptions::new();
            options.read(true).write(true).create(true).truncate(false);
            options.open(&path)
        };
        let file = open()?;
        // What a process has between its fork and its program.
        let copy = file.try_clone()?;
        let lease = WriterLease::inode(file, 7)?;
        let taken = WriterLease::inode(open()?, 7).unwrap_err();
        assert_eq!(taken.kind(), io::ErrorKind::WouldBlock);
        let other = WriterLease::inode(open()?, 8)?;
        drop(lease);
        let again = WriterLease::inode(open()?, 7);
        drop((copy, other));
        std::fs::remove_file(&path)?;
        again.map(drop)
    }

    #[test]
    fn unnamed_read_only_views_survive_writer_retirement_and_reacquisition() -> io::Result<()> {
        use super::super::Reservation;

        let page = page_size();
        let (writer, reader) = shared_memory(page as u64, true)?;
        let reader = reader.unwrap();
        let written = Reservation::new(page)?;
        // SAFETY: written owns the complete aligned range. This is the sole
        // writable mapping, and the test has not exposed any read view yet.
        unsafe {
            assert_eq!(
                map(
                    writer.as_fd(),
                    Some(written.base()),
                    page,
                    0,
                    true,
                    Protection::ReadWrite
                )?,
                written.base()
            );
            (written.base() as *mut u8).write(0x27);
            (written.base() as *mut u8).add(page - 1).write(0x91);
        }
        drop(written);
        drop(writer);
        assert!(readonly_shm(&reader, page as u64)?);
        assert!(reader.set_len(page as u64 + 1).is_err());
        // SAFETY: no fixed address is requested. If the kernel incorrectly
        // allows a shared write view, release that new mapping before failing.
        let writable = unsafe { map(reader.as_fd(), None, page, 0, true, Protection::ReadWrite) };
        match writable {
            Ok(address) => {
                // SAFETY: the test owns this unexpected writable range.
                unsafe { super::super::anonymous::unmap(address, page)? };
                panic!("read-only shared object accepted a writable shared view");
            }
            Err(error) => assert!(matches!(
                error.raw_os_error(),
                Some(libc::EACCES | libc::EPERM)
            )),
        }
        let view = |file: &File| -> io::Result<Reservation> {
            let reservation = Reservation::new(page)?;
            // SAFETY: each reservation is exclusive and completely covers
            // the requested read-only mapping. All writer views are retired.
            let mapped = unsafe {
                map(
                    file.as_fd(),
                    Some(reservation.base()),
                    page,
                    0,
                    true,
                    Protection::Read,
                )?
            };
            assert_eq!(mapped, reservation.base());
            Ok(reservation)
        };
        let verify = |reservation: &Reservation| {
            // SAFETY: this read-only mapping remains owned by reservation and
            // there are no writable descriptors or mappings in this fixture.
            unsafe {
                assert_eq!((reservation.base() as *const u8).read(), 0x27);
                assert_eq!((reservation.base() as *const u8).add(page - 1).read(), 0x91);
            }
        };
        let second = reader.try_clone()?;
        let first_view = view(&reader)?;
        let second_view = view(&second)?;
        verify(&first_view);
        verify(&second_view);
        drop(first_view);
        drop(reader);
        verify(&second_view);
        let reacquired = second.try_clone()?;
        assert!(readonly_shm(&reacquired, page as u64)?);
        let third_view = view(&reacquired)?;
        drop(second_view);
        drop(second);
        verify(&third_view);
        Ok(())
    }

    #[test]
    fn binder_backing_has_no_name_content_or_exec_inheritance() {
        let file = empty_backing().unwrap();
        let meta = file.metadata().unwrap();
        assert_eq!(
            (meta.len(), meta.nlink(), meta.mode() & 0o777),
            (0, 0, 0o600)
        );
        // SAFETY: file keeps this owned descriptor live throughout the call.
        let flags = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETFD) };
        assert!(flags >= 0 && flags & libc::FD_CLOEXEC != 0);
        #[cfg(feature = "keystore")]
        assert_eq!(
            ReadOnlyMap::new(file, 0).err().unwrap().kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[cfg(feature = "keystore")]
    #[test]
    fn read_only_map_reads_exact_bytes_across_page_boundary() -> io::Result<()> {
        let mut nonce = [0; 8];
        crate::platforms::process::entropy(&mut nonce)?;
        let path = temporary_directory()?.join(format!("aet-ro-map-{:x}", u64::from_ne_bytes(nonce)));
        let payload = vec![0x5a_u8; page_size() + 7];
        std::fs::write(&path, &payload)?;
        let file = File::open(&path)?;
        let _ = std::fs::remove_file(&path);
        let map = ReadOnlyMap::new(file, payload.len())?;
        assert_eq!(&*map, payload.as_slice());
        assert_eq!(map.metadata()?.len(), payload.len() as u64);
        Ok(())
    }
}

/// One shared mapping of 32-bit pixels, unmapped when dropped. Its producer
/// may still be writing in another process, so a source is copied out and
/// never borrowed.
#[derive(Debug)]
pub(crate) struct Pixels {
    base: std::ptr::NonNull<u32>,
    words: usize,
    writable: bool,
}

impl Pixels {
    fn new(file: &File, bytes: u64, writable: bool) -> io::Result<Self> {
        let valid = if writable {
            writable_shm(file, bytes)?
        } else {
            readonly_shm(file, bytes)?
        };
        let len = usize::try_from(bytes).map_err(|_| io::ErrorKind::InvalidInput)?;
        if !valid {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let protection = if writable {
            Protection::ReadWrite
        } else {
            Protection::Read
        };
        // SAFETY: no fixed address. The length was checked against the object.
        let base = unsafe { map(file.as_fd(), None, len, 0, true, protection)? };
        Ok(Self {
            base: std::ptr::NonNull::new(base as *mut u32).ok_or(io::ErrorKind::InvalidData)?,
            words: len / 4,
            writable,
        })
    }

    pub(crate) fn source(file: &File, bytes: u64) -> io::Result<Self> {
        Self::new(file, bytes, false)
    }

    /// The caller holds the only writable descriptor of this object.
    pub(crate) fn canvas(file: &File, bytes: u64) -> io::Result<Self> {
        Self::new(file, bytes, true)
    }

    /// Copies the words from `at` on. Panics outside the mapping.
    pub(crate) fn read(&self, at: usize, out: &mut [u32]) {
        assert!(
            at.checked_add(out.len())
                .is_some_and(|end| end <= self.words)
        );
        // SAFETY: the range is inside this live mapping. The copy makes no
        // assumption about the words, which another process may change.
        unsafe {
            std::ptr::copy_nonoverlapping(self.base.as_ptr().add(at), out.as_mut_ptr(), out.len());
        }
    }

    /// The canvas itself. Panics for a source.
    pub(crate) fn pixels(&mut self) -> &mut [u32] {
        assert!(self.writable);
        // SAFETY: page-aligned mapping of `words` initialized (zeroed) words,
        // written only through this exclusive borrow.
        unsafe { std::slice::from_raw_parts_mut(self.base.as_ptr(), self.words) }
    }
}

impl Drop for Pixels {
    fn drop(&mut self) {
        // SAFETY: this value owns exactly this mapping, and no borrow of it
        // outlives the value.
        unsafe { libc::munmap(self.base.as_ptr().cast(), self.words * 4) };
    }
}

#[cfg(test)]
mod reconstrucao_directory {
    use super::*;

    #[test]
    fn temporary_path_is_shared_across_callers() {
        let first = temporary_directory().unwrap();
        let second = temporary_directory().unwrap();
        assert!(first.is_absolute());
        assert!(std::ptr::eq(first.as_os_str(), second.as_os_str()));
    }
}
