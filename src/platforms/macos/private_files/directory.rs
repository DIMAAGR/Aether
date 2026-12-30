//! Operate on one component at a time under an admitted directory handle.

use super::*;

// The CStr type (or CString constructor) separately excludes interior NUL.
fn validate_component(name: &[u8]) -> io::Result<()> {
    if name.is_empty() || matches!(name, b"." | b"..") || name.contains(&b'/') {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(())
}

pub(super) fn component(name: &[u8]) -> io::Result<CString> {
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
    open_component(dir, &component(name)?, flags)
}

fn open_component(dir: &File, name: &CStr, flags: libc::c_int) -> io::Result<File> {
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
    remove_component(dir, &component(name)?)
}

fn remove_component(dir: &File, name: &CStr) -> io::Result<()> {
    // SAFETY: unlinkat receives one validated component and a live directory descriptor.
    if unsafe { libc::unlinkat(dir.as_raw_fd(), name.as_ptr(), 0) } < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub(super) fn unlinked_reader(dir: &File, name: &CStr) -> io::Result<File> {
    validate_component(name.to_bytes())?;
    let reader = open_component(dir, name, libc::O_RDONLY);
    // Always unlink, even after a failed open. Report a cleanup failure first.
    remove_component(dir, name)?;
    reader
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

/// Probe the entry itself, including dangling links. Only NotFound means
/// absence. Keep the spelling checks of entry on case-folding volumes.
pub(crate) fn entry_exists(dir: &File, name: &[u8]) -> io::Result<bool> {
    match entry(dir, name) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

pub(crate) fn entry(dir: &File, name: &[u8]) -> io::Result<Entry> {
    use std::os::unix::ffi::OsStrExt;
    // This lookup passes only the complete path to Darwin. Avoid creating
    // a discarded CString while preserving the component error for NUL.
    validate_component(name)?;
    if name.contains(&0) {
        component(name)?;
    }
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

pub(super) fn directory_at(dir: &File, name: &CStr) -> io::Result<File> {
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

/// Returns true only for the caller that actually created the component.
/// AlreadyExists says nothing about its type or identity. Open it before use.
pub(crate) fn make_directory_if_missing(dir: &File, name: &[u8]) -> io::Result<bool> {
    match make_directory(dir, name) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        Err(error) => Err(error),
    }
}

/// Even for a fresh entry, use the same no-follow and exact-spelling checks.
pub(crate) fn ensure_directory(dir: &File, name: &[u8]) -> io::Result<File> {
    make_directory_if_missing(dir, name)?;
    open_directory(dir, name)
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

/// Removes the directories a dead operation left. Whoever works in one holds
/// its lock, so a directory that can be locked has no owner. `mine` must
/// accept only names that this program creates.
#[cfg(feature = "keystore")]
pub(crate) fn reclaim(parent: &File, mine: impl Fn(&[u8]) -> bool) -> io::Result<usize> {
    let mut removed = 0;
    visit_staged(parent, mine, |name, held| {
        remove_tree(parent, name, &held.0)?;
        removed += 1;
        Ok(())
    })?;
    Ok(removed)
}

/// Snapshot only names owned by this operation. Finish enumeration before
/// mutating the directory. The caller decides what to do under each lock.
#[cfg(feature = "keystore")]
pub(crate) fn visit_staged(
    parent: &File,
    mine: impl Fn(&[u8]) -> bool,
    mut visit: impl FnMut(&[u8], &Held) -> io::Result<()>,
) -> io::Result<()> {
    let selected = entries_matching(parent, |name, directory| directory && mine(name))?;
    for (name, _) in selected {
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
        visit(&name, &held)?;
    }
    Ok(())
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
    entries_matching(dir, |_, _| true)
}

pub(crate) fn entries_matching(
    dir: &File,
    select: impl Fn(&[u8], bool) -> bool,
) -> io::Result<Vec<(Vec<u8>, bool)>> {
    struct Stream(*mut libc::DIR);
    impl Drop for Stream {
        fn drop(&mut self) {
            // SAFETY: fdopendir succeeded. This guard alone owns the stream
            // and its descriptor, including during unwinding in select.
            unsafe { libc::closedir(self.0) };
        }
    }

    // A new open file description: the caller's directory offset does not move.
    let file = directory_at(dir, c".")?;
    // SAFETY: fdopendir takes ownership of the descriptor only on success.
    let stream = unsafe { libc::fdopendir(file.as_raw_fd()) };
    if stream.is_null() {
        return Err(io::Error::last_os_error());
    }
    std::mem::forget(file);
    let stream = Stream(stream);
    let mut found = Vec::new();
    loop {
        // SAFETY: errno is thread local. The stream is live and used by this
        // thread alone. The borrowed name expires at the next readdir and
        // cannot escape the predicate. Copy selected names before advancing.
        let (name, directory) = unsafe {
            *libc::__error() = 0;
            let entry = libc::readdir(stream.0);
            if entry.is_null() {
                break match *libc::__error() {
                    0 => Ok(found),
                    code => Err(io::Error::from_raw_os_error(code)),
                };
            }
            let name = CStr::from_ptr((*entry).d_name.as_ptr()).to_bytes();
            (name, (*entry).d_type == libc::DT_DIR)
        };
        if !matches!(name, b"." | b"..") && select(name, directory) {
            found.push((name.to_vec(), directory));
        }
    }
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

#[cfg(test)]
mod reconstrucao_diretorios {
    use super::*;
    use std::fs;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, symlink};

    #[test]
    fn presence_distinguishes_missing_links_and_errors() -> io::Result<()> {
        let mut nonce = [0; 8];
        crate::platforms::process::entropy(&mut nonce)?;
        let root = std::env::temp_dir().join(format!(
            "aether-presence-{:016x}",
            u64::from_ne_bytes(nonce)
        ));
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        let parent = File::open(&root)?;
        assert!(!entry_exists(&parent, b"marker")?);
        symlink("missing", root.join("marker"))?;
        assert!(entry_exists(&parent, b"marker")?);
        assert!(entry_exists(&parent, b"../marker").is_err());
        assert!(entry_exists(&parent, b"bad\0name").is_err());
        fs::remove_file(root.join("marker"))?;
        fs::write(root.join("marker"), b"")?;
        assert!(entry_exists(&parent, b"marker")?);
        let alias = entry(&parent, b"MARKER").err().unwrap().kind();
        match alias {
            io::ErrorKind::NotFound => assert!(!entry_exists(&parent, b"MARKER")?),
            io::ErrorKind::AlreadyExists => {
                assert_eq!(entry_exists(&parent, b"MARKER").unwrap_err().kind(), alias)
            }
            other => panic!("unexpected lookup error {other:?}"),
        }
        fs::remove_dir_all(root)
    }

    #[cfg(feature = "keystore")]
    #[test]
    fn staged_scan_releases_each_lock() -> io::Result<()> {
        let mut nonce = [0; 8];
        crate::platforms::process::entropy(&mut nonce)?;
        let root = std::env::temp_dir().join(format!(
            "aether-stage-scan-{:016x}",
            u64::from_ne_bytes(nonce)
        ));
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        let parent = File::open(&root)?;
        for name in ["stage-a", "stage-b", "keep"] {
            fs::create_dir(root.join(name))?;
        }
        fs::write(root.join("stage-file"), b"keep")?;
        symlink("keep", root.join("stage-link"))?;
        let busy = Held::exclusive(open_directory(&parent, b"stage-b")?)?;
        let seen = std::cell::Cell::new(0);
        let mut visited = 0;
        visit_staged(
            &parent,
            |name| {
                seen.set(seen.get() + 1);
                name.starts_with(b"stage-")
            },
            |name, held| {
                assert_eq!(seen.get(), 3);
                assert_eq!(name, b"stage-a");
                assert_eq!(
                    held.0.metadata()?.ino(),
                    fs::metadata(root.join("stage-a"))?.ino()
                );
                let lock = Held::exclusive(open_directory(&parent, name)?);
                assert!(matches!(lock, Err(e) if e.kind() == io::ErrorKind::WouldBlock));
                visited += 1;
                Ok(())
            },
        )?;
        assert_eq!(visited, 1);
        let error = visit_staged(
            &parent,
            |name| name == b"stage-a",
            |_, _| Err(io::ErrorKind::NotFound.into()),
        )
        .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert_eq!(reclaim(&parent, |n| n.starts_with(b"stage-"))?, 1);
        assert!(root.join("stage-b").is_dir());
        drop(busy);
        assert_eq!(reclaim(&parent, |n| n.starts_with(b"stage-"))?, 1);
        assert!(root.join("keep").is_dir());
        assert!(root.join("stage-link").is_symlink());
        assert_eq!(fs::read(root.join("stage-file"))?, b"keep");
        fs::remove_dir_all(root)
    }

    #[test]
    fn creation_keeps_directory_checks() {
        let mut nonce = [0; 8];
        crate::platforms::process::entropy(&mut nonce).unwrap();
        let root = std::env::temp_dir().join(format!(
            "aether-private-dir-{:016x}",
            u64::from_ne_bytes(nonce)
        ));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        let parent = File::open(&root).unwrap();
        let start = std::sync::Barrier::new(2);
        let winners = std::thread::scope(|scope| {
            let create = || {
                start.wait();
                make_directory_if_missing(&parent, b"data").unwrap()
            };
            let a = scope.spawn(create);
            let b = scope.spawn(create);
            [a.join().unwrap(), b.join().unwrap()]
        });
        assert_ne!(winners[0], winners[1]);
        let data = ensure_directory(&parent, b"data").unwrap();
        let expected = fs::metadata(root.join("data")).unwrap();
        assert_eq!(data.metadata().unwrap().ino(), expected.ino());
        assert_eq!(expected.mode() & 0o077, 0);
        assert!(ensure_directory(&parent, b"cache").is_ok());
        fs::write(root.join("file"), b"preserve").unwrap();
        symlink("data", root.join("link")).unwrap();
        for name in [b"file".as_slice(), b"link", b"data/nested", b".."] {
            assert!(ensure_directory(&parent, name).is_err());
        }
        assert_eq!(fs::read(root.join("file")).unwrap(), b"preserve");
        assert!(!root.join("data/nested").exists());
        fs::remove_dir_all(root).unwrap();
    }
}
