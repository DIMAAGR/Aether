//! Native operations on one component relative to an already open private directory.
use std::{
    ffi::{CStr, CString},
    fs::File,
    io,
    os::fd::{AsFd, AsRawFd, FromRawFd},
};

pub(crate) fn same_version(
    before: &std::fs::Metadata,
    after: &std::fs::Metadata,
) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    let key = |m: &std::fs::Metadata| {
        (
            m.dev(),
            m.ino(),
            m.len(),
            m.nlink(),
            m.mode(),
            m.uid(),
            m.ctime(),
            m.ctime_nsec(),
            m.mtime(),
            m.mtime_nsec(),
        )
    };
    if key(before) != key(after) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

pub(crate) fn read_object(dir: &File, name: &[u8], limit: usize) -> io::Result<(Vec<u8>, u64)> {
    use std::os::unix::fs::MetadataExt;
    read_versioned_object(dir, name, limit).map(|(bytes, metadata)| (bytes, metadata.ino()))
}

/// Validate the descriptor, not a prior directory entry. Readers, mappers
/// and streaming hash checks require the same ownership, type, link count
/// and mode. The returned metadata describes the start of the operation.
pub(crate) fn open_private_object(
    dir: &File,
    name: &[u8],
    limit: u64,
) -> io::Result<(File, std::fs::Metadata)> {
    use std::os::unix::fs::MetadataExt;
    let file = open(dir, name, true, false, false)?;
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.mode() & 0o7777 != 0o600
        || metadata.nlink() != 1
        || metadata.uid() != dir.metadata()?.uid()
        || metadata.len() > limit
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok((file, metadata))
}

/// Read one private object, retaining its source metadata for a later
/// consistency check across a group of files.
pub(crate) fn read_versioned_object(
    dir: &File,
    name: &[u8],
    limit: usize,
) -> io::Result<(Vec<u8>, std::fs::Metadata)> {
    use std::io::Read;
    let (file, metadata) = open_private_object(dir, name, limit as u64)?;
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    // The observed length is already bounded. A single extra byte detects
    // growth without reading all the way to a caller's larger limit.
    file.take(metadata.len().saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 != metadata.len() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok((bytes, metadata))
}

#[cfg(feature = "keystore")]
pub(crate) fn map_versioned_object(
    dir: &File,
    name: &[u8],
    limit: usize,
) -> io::Result<(super::memory::file::ReadOnlyMap, std::fs::Metadata)> {
    let (file, metadata) = open_private_object(dir, name, limit as u64)?;
    // Empty objects are readable but cannot back a mapping.
    if metadata.len() == 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let after = file.metadata()?;
    same_version(&metadata, &after)?;
    let map = super::memory::file::ReadOnlyMap::new(file, metadata.len() as usize)?;
    Ok((map, metadata))
}

#[cfg(all(test, feature = "keystore"))]
thread_local! {
    pub(crate) static INTERRUPT_BEFORE_RENAME: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

// Install fully written bytes by rename relative to a private, pinned directory.
// A crash before rename leaves an unreferenced staging name.
pub(crate) fn publish(dir: &File, name: &[u8], bytes: &[u8], replace: bool) -> io::Result<u64> {
    use std::{io::Write, os::unix::fs::MetadataExt};
    let mut nonce = [0; 16];
    super::process::entropy(&mut nonce)?;
    let stage = format!("stage-{:032x}", u128::from_be_bytes(nonce)).into_bytes();
    let mut file = open(dir, &stage, false, true, true)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        #[cfg(all(test, feature = "keystore"))]
        if INTERRUPT_BEFORE_RENAME.get() && name.starts_with(b"synthetic_password_") {
            eprintln!("keystore: interrupted after sync before protector publication");
            std::process::exit(42);
        }
        let ino = file.metadata()?.ino();
        rename(dir, &stage, dir, name, replace)?;
        dir.sync_all()?;
        Ok(ino)
    })();
    if result.is_err() {
        let _ = remove(dir, &stage);
    }
    result
}

// The CStr type (or CString constructor) separately excludes interior NUL.
fn validate_component(name: &[u8]) -> io::Result<()> {
    if name.is_empty() || matches!(name, b"." | b"..") || name.contains(&b'/') {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(())
}

fn component(name: &[u8]) -> io::Result<CString> {
    validate_component(name)?;
    CString::new(name).map_err(Into::into)
}

pub(crate) fn open(
    dir: &File,
    name: &[u8],
    read: bool,
    write: bool,
    create_new: bool,
) -> io::Result<File> {
    let access = match (read, write) {
        (true, true) => libc::O_RDWR,
        (false, true) => libc::O_WRONLY,
        (true, false) => libc::O_RDONLY,
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    };
    let creation = if create_new {
        libc::O_CREAT | libc::O_EXCL
    } else {
        0
    };
    open_with(dir, name, access | creation)
}

/// Open a permanent lock file without truncating or replacing its inode.
/// Each contender needs a new open description for flock. The caller must
/// still check the descriptor and acquire the lock before reading state.
pub(crate) fn open_lock(dir: &File, name: &[u8]) -> io::Result<File> {
    open_with(dir, name, libc::O_RDWR | libc::O_CREAT)
}

/// Open an existing private file for appending, optionally also for reading.
pub(crate) fn open_for_append(dir: &File, name: &[u8], read: bool) -> io::Result<File> {
    let access = if read { libc::O_RDWR } else { libc::O_WRONLY };
    open_with(dir, name, access | libc::O_APPEND)
}

fn open_with(dir: &File, name: &[u8], flags: libc::c_int) -> io::Result<File> {
    let name = component(name)?;
    let flags = flags | libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NONBLOCK;
    // SAFETY: the directory and NUL-terminated component live through openat.
    // The variadic mode is promoted to int. Existing entries are never truncated here.
    let fd = unsafe { libc::openat(dir.as_raw_fd(), name.as_ptr(), flags, 0o600 as libc::c_int) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: successful openat transferred sole ownership of fd.
    Ok(unsafe { File::from_raw_fd(fd) })
}

pub(crate) fn remove(dir: &File, name: &[u8]) -> io::Result<()> {
    let name = component(name)?;
    // SAFETY: unlinkat receives one validated component and a live directory descriptor.
    if unsafe { libc::unlinkat(dir.as_raw_fd(), name.as_ptr(), 0) } < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub(crate) fn rename(
    from: &File,
    old: &[u8],
    to: &File,
    new: &[u8],
    replace: bool,
) -> io::Result<()> {
    let old = component(old)?;
    let new = component(new)?;
    // SAFETY: both pinned directories and terminated components outlive the call.
    let status = unsafe {
        libc::renameatx_np(
            from.as_raw_fd(),
            old.as_ptr(),
            to.as_raw_fd(),
            new.as_ptr(),
            if replace { 0 } else { libc::RENAME_EXCL },
        )
    };
    if status < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub(crate) fn open_directory(dir: &File, name: &[u8]) -> io::Result<File> {
    let file = directory_at(dir, &component(name)?)?;
    // The default APFS volume folds case. Android names do not, so an entry
    // reached by another spelling is not the entry that was asked for.
    if path_of(&file)?.rsplit(|byte| *byte == b'/').next() != Some(name) {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    Ok(file)
}

pub(crate) fn path_of(file: &File) -> io::Result<Vec<u8>> {
    let mut path = vec![0_u8; libc::PATH_MAX as usize];
    // SAFETY: F_GETPATH writes at most PATH_MAX bytes to a live buffer.
    if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETPATH, path.as_mut_ptr()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    let end = path.iter().position(|byte| *byte == 0);
    path.truncate(end.unwrap_or_default());
    Ok(path)
}

/// Writes a short text that appears whole or not at all, with no staged file
/// for a dead process to leave. It is the target of a link nobody follows.
#[cfg(feature = "keystore")]
pub(crate) fn create_note(dir: &File, name: &[u8], text: &str) -> io::Result<()> {
    let (name, text) = (component(name)?, CString::new(text)?);
    // SAFETY: a live directory and two terminated strings.
    if unsafe { libc::symlinkat(text.as_ptr(), dir.as_raw_fd(), name.as_ptr()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(feature = "keystore")]
pub(crate) fn read_note(dir: &File, name: &[u8]) -> io::Result<String> {
    // The container index and transaction checks need the whole identity.
    // readlinkat can succeed with a truncated prefix. One spare byte keeps
    // an exact fit valid without resolving the same name a second time.
    const NOTE_LIMIT: usize = 128;
    let name = component(name)?;
    let mut text = vec![0_u8; NOTE_LIMIT + 1];
    // SAFETY: a live directory, a terminated name and a buffer of that length.
    let length = unsafe {
        libc::readlinkat(
            dir.as_raw_fd(),
            name.as_ptr(),
            text.as_mut_ptr().cast(),
            text.len(),
        )
    };
    let length = usize::try_from(length).map_err(|_| io::Error::last_os_error())?;
    if length > NOTE_LIMIT {
        return Err(io::ErrorKind::InvalidData.into());
    }
    text.truncate(length);
    String::from_utf8(text).map_err(|_| io::ErrorKind::InvalidData.into())
}

/// A name inside a private directory, examined without opening it. Closing any
/// descriptor of a regular file would release the record locks this process
/// holds on it.
pub(crate) struct Entry {
    path: CString,
    pub(crate) metadata: std::fs::Metadata,
}

pub(crate) fn entry(dir: &File, name: &[u8]) -> io::Result<Entry> {
    use std::os::unix::ffi::OsStrExt;
    component(name)?;
    // Volume lookups and inotify scans need a fresh path per entry. Reuse
    // the space left by F_GETPATH after truncating its output to the path.
    let mut path = path_of(dir)?;
    path.push(b'/');
    path.extend_from_slice(name);
    let metadata = std::fs::symlink_metadata(std::ffi::OsStr::from_bytes(&path))?;
    let path = CString::new(path)?;
    if !stored_name_matches(&path, name)? {
        // Another spelling on a volume that folds case, as in open_directory.
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    Ok(Entry { path, metadata })
}

/// Compare the exact spelling on disk while the attribute buffer is live.
fn stored_name_matches(path: &CStr, name: &[u8]) -> io::Result<bool> {
    // SAFETY: attrlist is a plain C structure for which all zeroes is valid.
    let mut wanted: libc::attrlist = unsafe { std::mem::zeroed() };
    wanted.bitmapcount = libc::ATTR_BIT_MAP_COUNT;
    wanted.commonattr = libc::ATTR_CMN_NAME;
    // A length, an attrreference (offset and length) and NAME_MAX UTF-8 bytes.
    let mut reply = [0_u8; 4 + 8 + 3 * 256];
    // SAFETY: the path and both buffers live through the call, which writes
    // at most the length given.
    let status = unsafe {
        libc::getattrlist(
            path.as_ptr(),
            (&raw mut wanted).cast(),
            reply.as_mut_ptr().cast(),
            reply.len(),
            libc::FSOPT_NOFOLLOW,
        )
    };
    if status < 0 {
        return Err(io::Error::last_os_error());
    }
    let word = |at: usize| u32::from_ne_bytes(reply[at..at + 4].try_into().expect("four bytes"));
    let (start, length) = (4 + word(4) as usize, word(8) as usize);
    reply
        .get(start..start + length.saturating_sub(1))
        .map(|stored| stored == name)
        .ok_or_else(|| io::ErrorKind::InvalidData.into())
}

impl Entry {
    /// An extended attribute, or None if it is absent.
    pub(crate) fn attribute(&self, name: &CStr) -> io::Result<Option<Vec<u8>>> {
        let mut value = vec![0; 1024];
        // SAFETY: path, name and the writable buffer live through the call.
        let size = unsafe {
            libc::getxattr(
                self.path.as_ptr(),
                name.as_ptr(),
                value.as_mut_ptr().cast(),
                value.len(),
                0,
                libc::XATTR_NOFOLLOW,
            )
        };
        read_attribute(size, value)
    }

    pub(crate) fn set_attribute(&self, name: &CStr, value: &[u8]) -> io::Result<()> {
        // SAFETY: path, name and value live through the call.
        let status = unsafe {
            libc::setxattr(
                self.path.as_ptr(),
                name.as_ptr(),
                value.as_ptr().cast(),
                value.len(),
                0,
                libc::XATTR_NOFOLLOW,
            )
        };
        if status < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

/// The volume of the Mac that holds an open file, in blocks of `block` bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Space {
    pub(crate) block: u64,
    pub(crate) blocks: u64,
    pub(crate) free: u64,
    pub(crate) available: u64,
    pub(crate) files: u64,
    pub(crate) free_files: u64,
}

pub(crate) fn space(file: &File) -> io::Result<Space> {
    // SAFETY: a zeroed statfs is valid, and fstatfs writes only into it.
    let mut info: libc::statfs = unsafe { std::mem::zeroed() };
    // SAFETY: the borrowed descriptor and the local live through the call.
    if unsafe { libc::fstatfs(file.as_raw_fd(), &mut info) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(Space {
        block: info.f_bsize.into(),
        blocks: info.f_blocks,
        free: info.f_bfree,
        available: info.f_bavail,
        files: info.f_files,
        free_files: info.f_ffree,
    })
}

/// The root of a tree that this process may go through and not list.
pub(crate) fn open_search_root(path: &std::path::Path) -> io::Result<File> {
    use std::os::unix::ffi::OsStrExt;
    let path = CString::new(path.as_os_str().as_bytes())?;
    let flags = libc::O_SEARCH | libc::O_NOFOLLOW | libc::O_CLOEXEC;
    // SAFETY: the terminated path lives through the call.
    let fd = unsafe { libc::open(path.as_ptr(), flags) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a successful open transferred sole ownership of fd.
    Ok(unsafe { File::from_raw_fd(fd) })
}

fn directory_at(dir: &File, name: &CStr) -> io::Result<File> {
    let open = |access| {
        let flags = access | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
        // SAFETY: the directory and NUL-terminated component live through openat.
        unsafe { libc::openat(dir.as_raw_fd(), name.as_ptr(), flags) }
    };
    let mut fd = open(libc::O_RDONLY);
    let searched = fd < 0 && io::Error::last_os_error().raw_os_error() == Some(libc::EPERM);
    if searched {
        // A sandbox that lets this process go through and not list.
        fd = open(libc::O_SEARCH);
    }
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: successful openat transferred sole ownership of fd.
    let file = unsafe { File::from_raw_fd(fd) };
    if searched {
        // macOS lets any directory be opened this way. Only one whose metadata
        // the sandbox grants is on the way to something allowed.
        file.metadata()?;
    }
    Ok(file)
}

pub(crate) fn make_directory(dir: &File, name: &[u8]) -> io::Result<()> {
    let name = component(name)?;
    // SAFETY: mkdirat receives one validated component and a live directory descriptor.
    if unsafe { libc::mkdirat(dir.as_raw_fd(), name.as_ptr(), 0o700) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(feature = "keystore")]
pub(crate) fn same_directory(a: &std::fs::Metadata, b: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    a.is_dir() && b.is_dir() && (a.dev(), a.ino(), a.uid()) == (b.dev(), b.ino(), b.uid())
}

/// Removes a directory the caller holds open. Each directory is checked
/// against its named entry before it is traversed, and names are unlinked
/// through pinned descriptors: no link and no other volume is reached.
#[cfg(feature = "keystore")]
pub(crate) fn remove_tree(parent: &File, name: &[u8], directory: &File) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    const DENIED: io::ErrorKind = io::ErrorKind::PermissionDenied;
    let before = directory.metadata()?;
    let check_named = || -> io::Result<()> {
        if !same_directory(&before, &open_directory(parent, name)?.metadata()?) {
            return Err(DENIED.into());
        }
        Ok(())
    };
    check_named()?;
    if before.mode() & 0o700 != 0o700 {
        // An app may close a directory of its own data to itself.
        // SAFETY: the descriptor is live and names a directory of this user.
        if unsafe { libc::fchmod(directory.as_raw_fd(), 0o700) } < 0 {
            return Err(io::Error::last_os_error());
        }
    }
    for (child, is_directory) in entries(directory)? {
        check_named()?;
        let entry = entry(directory, &child)?;
        if entry.metadata.dev() != before.dev() || entry.metadata.uid() != before.uid() {
            return Err(DENIED.into());
        }
        if is_directory {
            let nested = open_directory(directory, &child)?;
            if !same_directory(&entry.metadata, &nested.metadata()?) {
                return Err(DENIED.into());
            }
            remove_tree(directory, &child, &nested)?;
        } else {
            remove(directory, &child)?;
        }
    }
    check_named()?;
    remove_directory(parent, name)
}

/// A lock on an open directory, given back when dropped. The explicit unlock
/// keeps a duplicate that is alive for a moment during process creation from
/// extending it. The kernel gives it back when the process dies.
#[derive(Debug)]
pub(crate) struct Held(pub(crate) File);

impl Held {
    pub(crate) fn exclusive(file: File) -> io::Result<Self> {
        super::memory::file::lock_exclusive(file.as_fd())?;
        Ok(Self(file))
    }

    pub(crate) fn shared(file: File) -> io::Result<Self> {
        super::memory::file::lock_shared(file.as_fd())?;
        Ok(Self(file))
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        super::memory::file::unlock(self.0.as_fd());
    }
}

/// Removes the directories a dead operation left. Whoever works in one holds
/// its lock, so a directory that can be locked has no owner. `mine` must
/// accept only names that this program creates.
#[cfg(feature = "keystore")]
pub(crate) fn reclaim(parent: &File, mine: impl Fn(&[u8]) -> bool) -> io::Result<usize> {
    let mut removed = 0;
    for (name, is_directory) in entries(parent)? {
        if !is_directory || !mine(&name) {
            continue;
        }
        let held = match open_directory(parent, &name).and_then(Held::exclusive) {
            Ok(held) => held,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::NotFound
                ) =>
            {
                continue;
            }
            Err(e) => return Err(e),
        };
        remove_tree(parent, &name, &held.0)?;
        removed += 1;
    }
    Ok(removed)
}

/// `prefix`, 32 hexadecimal digits and `suffix`: the names given to work in
/// progress, each with its own nonce.
#[cfg(feature = "keystore")]
pub(crate) fn staged(name: &[u8], prefix: &str, suffix: &str) -> bool {
    name.strip_prefix(prefix.as_bytes())
        .and_then(|rest| rest.strip_suffix(suffix.as_bytes()))
        .is_some_and(|nonce| nonce.len() == 32 && nonce.iter().all(u8::is_ascii_hexdigit))
}

pub(crate) fn remove_directory(dir: &File, name: &[u8]) -> io::Result<()> {
    let name = component(name)?;
    // SAFETY: unlinkat receives one validated component and a live directory descriptor.
    if unsafe { libc::unlinkat(dir.as_raw_fd(), name.as_ptr(), libc::AT_REMOVEDIR) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Names inside a directory, and whether each one is itself a directory.
pub(crate) fn entries(dir: &File) -> io::Result<Vec<(Vec<u8>, bool)>> {
    // A new open file description: the caller's directory offset does not move.
    let file = directory_at(dir, c".")?;
    // SAFETY: fdopendir takes ownership of the descriptor only on success.
    let stream = unsafe { libc::fdopendir(file.as_raw_fd()) };
    if stream.is_null() {
        return Err(io::Error::last_os_error());
    }
    std::mem::forget(file);
    let mut found = Vec::new();
    let result = loop {
        // SAFETY: errno is thread local. The stream is live and used by this
        // thread alone; each entry is copied before the next readdir.
        unsafe {
            *libc::__error() = 0;
            let entry = libc::readdir(stream);
            if entry.is_null() {
                break match *libc::__error() {
                    0 => Ok(found),
                    code => Err(io::Error::from_raw_os_error(code)),
                };
            }
            let name = CStr::from_ptr((*entry).d_name.as_ptr()).to_bytes();
            if !matches!(name, b"." | b"..") {
                found.push((name.to_vec(), (*entry).d_type == libc::DT_DIR));
            }
        }
    };
    // SAFETY: closes the stream and its descriptor exactly once.
    unsafe { libc::closedir(stream) };
    result
}

/// A name inside a directory as the volume has it, never through a link.
pub(crate) fn status_of(dir: &File, name: &[u8]) -> io::Result<libc::stat> {
    status_of_component(dir, &CString::new(name)?)
}

/// Inspect a borrowed component without allocating a terminated copy. The
/// result describes the entry itself, including a dangling link, at lookup time.
pub(crate) fn status_of_component(dir: &File, name: &CStr) -> io::Result<libc::stat> {
    validate_component(name.to_bytes())?;
    let mut status = std::mem::MaybeUninit::uninit();
    // SAFETY: the directory and the component live through the call, which
    // fills the buffer when it succeeds.
    unsafe {
        let found = libc::fstatat(
            dir.as_raw_fd(),
            name.as_ptr(),
            status.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        );
        if found < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(status.assume_init())
    }
}

/// An extended attribute of an open file, or None if it is absent.
pub(crate) fn attribute(file: &File, name: &CStr) -> io::Result<Option<Vec<u8>>> {
    let mut value = vec![0; 1024];
    // SAFETY: name and the writable buffer live through the call.
    let size = unsafe {
        libc::fgetxattr(
            file.as_raw_fd(),
            name.as_ptr(),
            value.as_mut_ptr().cast(),
            value.len(),
            0,
            0,
        )
    };
    read_attribute(size, value)
}

fn read_attribute(size: isize, mut value: Vec<u8>) -> io::Result<Option<Vec<u8>>> {
    match usize::try_from(size) {
        Ok(size) => {
            value.truncate(size);
            Ok(Some(value))
        }
        Err(_) => match io::Error::last_os_error() {
            error if error.raw_os_error() == Some(libc::ENOATTR) => Ok(None),
            error => Err(error),
        },
    }
}

/// Write what the file has back to its device, like fsync of other systems: the
/// device may still hold it in its own cache.
pub(crate) fn flush(file: &File) -> io::Result<()> {
    // SAFETY: fsync only takes a live descriptor.
    if unsafe { libc::fsync(file.as_raw_fd()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LockKind {
    Shared,
    Exclusive,
    None,
}

/// An advisory lock of a byte range, owned by the process.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RecordLock {
    pub(crate) kind: LockKind,
    /// SEEK_SET, SEEK_CUR or SEEK_END.
    pub(crate) whence: i16,
    pub(crate) start: i64,
    pub(crate) length: i64,
    /// The owner, in an answer.
    pub(crate) pid: i32,
}

impl RecordLock {
    fn native(self) -> libc::flock {
        libc::flock {
            l_start: self.start,
            l_len: self.length,
            l_pid: 0,
            l_type: match self.kind {
                LockKind::Shared => libc::F_RDLCK,
                LockKind::Exclusive => libc::F_WRLCK,
                LockKind::None => libc::F_UNLCK,
            },
            l_whence: self.whence,
        }
    }

    /// Take, change or release the lock without waiting.
    pub(crate) fn set(self, file: &File) -> io::Result<()> {
        let lock = self.native();
        // SAFETY: F_SETLK reads a live flock structure.
        if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_SETLK, &raw const lock) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// The lock of another process that would refuse this one.
    pub(crate) fn conflict(self, file: &File) -> io::Result<Self> {
        let mut lock = self.native();
        // SAFETY: F_GETLK reads and writes a live flock structure.
        if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETLK, &raw mut lock) } < 0 {
            return Err(io::Error::last_os_error());
        }
        if lock.l_type == libc::F_UNLCK {
            return Ok(Self {
                kind: LockKind::None,
                ..self
            });
        }
        Ok(Self {
            kind: if lock.l_type == libc::F_WRLCK {
                LockKind::Exclusive
            } else {
                LockKind::Shared
            },
            whence: lock.l_whence,
            start: lock.l_start,
            length: lock.l_len,
            pid: lock.l_pid,
        })
    }
}

pub(crate) fn set_attribute(file: &File, name: &CStr, value: &[u8]) -> io::Result<()> {
    write_attribute(file, name, value, 0)
}

pub(crate) fn create_attribute(file: &File, name: &CStr, value: &[u8]) -> io::Result<()> {
    write_attribute(file, name, value, libc::XATTR_CREATE)
}

fn write_attribute(file: &File, name: &CStr, value: &[u8], options: libc::c_int) -> io::Result<()> {
    // SAFETY: name and value live through the call.
    let status = unsafe {
        libc::fsetxattr(
            file.as_raw_fd(),
            name.as_ptr(),
            value.as_ptr().cast(),
            value.len(),
            0,
            options,
        )
    };
    if status < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Return a read-only capability to a nameless regular file. The supervisor
/// supplies a private directory. No writable handle survives publication.
pub(crate) fn readonly_snapshot(dir: &File, bytes: &[u8]) -> io::Result<File> {
    use std::{io::Write, os::unix::fs::MetadataExt};
    let meta = dir.metadata()?;
    // SAFETY: geteuid takes no arguments and transfers no ownership.
    if !meta.is_dir() || meta.mode() & 0o7777 != 0o700 || meta.uid() != unsafe { libc::geteuid() } {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut nonce = [0; 16];
    super::process::entropy(&mut nonce)?;
    let name = format!("aether-{:032x}", u128::from_ne_bytes(nonce));
    let mut writer = open(dir, name.as_bytes(), false, true, true)?;
    let reader = open(dir, name.as_bytes(), true, false, false);
    remove(dir, name.as_bytes())?;
    let reader = reader?;
    let read_meta = reader.metadata()?;
    let write_meta = writer.metadata()?;
    if read_meta.nlink() != 0
        || (read_meta.dev(), read_meta.ino()) != (write_meta.dev(), write_meta.ino())
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    writer.write_all(bytes)?;
    drop(writer);
    Ok(reader)
}

#[cfg(feature = "keystore")]
pub(crate) fn clone_file(source: &File, dir: &File, name: &[u8]) -> io::Result<()> {
    let name = component(name)?;
    if !source.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    // SAFETY: the source file, directory and checked name remain live and
    // borrowed. A new file is created exclusively and no FD is transferred.
    if unsafe { libc::fclonefileat(source.as_raw_fd(), dir.as_raw_fd(), name.as_ptr(), 0) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Clone a private tree on the same APFS volume. Never overwrite a prior session.
#[cfg(feature = "keystore")]
pub(crate) fn clone_directory(
    parent: &File,
    source: &[u8],
    destination: &File,
    name: &[u8],
) -> io::Result<()> {
    let source = component(source)?;
    let name = component(name)?;
    let _directory = directory_at(parent, &source)?;
    // SAFETY: both descriptors and checked, NUL-terminated single components
    // remain live through this synchronous call. No descriptor is transferred.
    if unsafe {
        libc::clonefileat(
            parent.as_raw_fd(),
            source.as_ptr(),
            destination.as_raw_fd(),
            name.as_ptr(),
            0,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Pin a CoW snapshot so truncating the staging file cannot cause SIGBUS.
/// The caller holds the private volume lock and supplies a fresh hidden name.
pub(crate) fn readonly_clone(dir: &File, source: &File, name: &str) -> io::Result<File> {
    use std::os::unix::fs::MetadataExt;
    let name = CString::new(name).map_err(|_| io::ErrorKind::InvalidInput)?;
    if name.as_bytes().contains(&b'/') {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let meta = dir.metadata()?;
    if !meta.is_dir() || meta.mode() & 0o7777 != 0o700 || source.metadata()?.uid() != meta.uid() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    // SAFETY: both capabilities and the NUL-terminated relative name stay
    // live. fclonefileat creates a new inode and never overwrites an entry.
    if unsafe { libc::fclonefileat(source.as_raw_fd(), dir.as_raw_fd(), name.as_ptr(), 0) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let reader = open(dir, name.as_bytes(), true, false, false);
    remove(dir, name.as_bytes())?;
    let reader = reader?;
    let cloned = reader.metadata()?;
    if !cloned.is_file() || cloned.nlink() != 0 || cloned.len() != source.metadata()?.len() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(reader)
}

/// Reserve physical storage before exposing the logical length of a fresh file.
/// F_PEOFPOSMODE allocates after physical EOF, not at an arbitrary byte offset.
pub(crate) fn allocate_empty(file: &File, length: i64) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.nlink() != 1
        || metadata.len() != 0
        || metadata.blocks() != 0
        || length <= 0
    {
        return Err(io::Error::from_raw_os_error(libc::ENOTSUP));
    }
    let mut request = libc::fstore_t {
        fst_flags: libc::F_ALLOCATEALL,
        fst_posmode: libc::F_PEOFPOSMODE,
        fst_offset: 0,
        fst_length: length,
        fst_bytesalloc: 0,
    };
    // SAFETY: F_PREALLOCATE takes a pointer to an initialized, exclusive fstore_t.
    // The caller pins the writable descriptor and serializes guest mutations.
    if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_PREALLOCATE, &mut request) } < 0 {
        return Err(io::Error::last_os_error());
    }
    if request.fst_bytesalloc < length {
        return Err(io::Error::from_raw_os_error(libc::ENOSPC));
    }
    file.set_len(length as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        io::Read,
        os::unix::fs::{DirBuilderExt, MetadataExt},
    };

    #[test]
    fn snapshot_retains_verified_bytes_with_no_link_or_writer() {
        let mut nonce = [0; 8];
        super::super::process::entropy(&mut nonce).unwrap();
        let root = std::env::temp_dir().join(format!(
            "aether-snapshot-{:016x}",
            u64::from_ne_bytes(nonce)
        ));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        let directory = File::open(&root).unwrap();
        let mut input = b"signed fixture".to_vec();
        let mut file = readonly_snapshot(&directory, &input).unwrap();
        input.fill(0);
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
        assert_eq!(file.metadata().unwrap().nlink(), 0);
        assert!(crate::platforms::unix_rights::read_only_regular(&file).unwrap());
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, b"signed fixture");
        fs::remove_dir(root).unwrap();
    }
}
