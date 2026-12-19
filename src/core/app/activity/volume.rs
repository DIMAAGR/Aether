//! One private volume per hosted application. The directory flock is on
//! the store, never on data (whose independent writer is owned by Linux).
use super::*;
use std::os::fd::AsFd;

const DENIED: io::ErrorKind = io::ErrorKind::PermissionDenied;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(test, derive(Default))]
pub(super) struct Binding {
    root: (u64, u64),
    data: (u64, u64),
}

fn key(file: &File) -> io::Result<(u64, u64)> {
    let m = file.metadata()?;
    // SAFETY: geteuid takes no arguments and transfers no ownership.
    if !m.is_dir() || m.mode() & 0o7777 != 0o700 || m.uid() != unsafe { libc::geteuid() } {
        return Err(DENIED.into());
    }
    Ok((m.dev(), m.ino()))
}

impl Binding {
    pub(super) fn checked(self, path: &Path) -> io::Result<File> {
        let root = package_cache::directory(path)?;
        if key(&root)? != self.root
            || key(&private_files::open_directory(&root, b"data")?)? != self.data
        {
            return Err(DENIED.into());
        }
        Ok(root)
    }
}

#[derive(Debug)]
pub(super) struct Lease {
    pub(super) root: File,
    // Pin data as well so its inode cannot be recycled during this session.
    _data: File,
    pub(super) binding: Binding,
}

impl Lease {
    pub(super) fn acquire(parent: &File, create: bool) -> io::Result<Self> {
        if create {
            private_files::make_directory(parent, b"volume")?;
        }
        let root = private_files::open_directory(parent, b"volume")?;
        let id = key(&root)?;
        crate::platforms::memory::file::lock_exclusive(root.as_fd())?;
        if create {
            for child in [b"anchor".as_slice(), b"objects", b"data"] {
                private_files::make_directory(&root, child)?;
            }
        }
        let data = private_files::open_directory(&root, b"data")?;
        let binding = Binding {
            root: id,
            data: key(&data)?,
        };
        Ok(Self {
            root,
            _data: data,
            binding,
        })
    }

    // The adapter must keep the same open description until its cleanup ends,
    // even on parent exit. Never issue LOCK_UN on one of these duplicates.
    pub(super) fn inherit(&self, command: &mut Command) -> io::Result<()> {
        let fd = process::inherit_private_fd(command, self.root.try_clone()?.into());
        command
            .arg(fd.to_string())
            .arg(self.binding.data.0.to_string())
            .arg(self.binding.data.1.to_string());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt, symlink};

    struct Tree(std::path::PathBuf);
    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn fixture() -> io::Result<(Tree, File, Lease)> {
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let dir =
            Tree(std::env::temp_dir().join(format!("volume-{:032x}", u128::from_ne_bytes(id))));
        fs::DirBuilder::new().mode(0o700).create(&dir.0)?;
        let parent = File::open(&dir.0)?;
        let lease = Lease::acquire(&parent, true)?;
        Ok((dir, parent, lease))
    }

    #[test]
    fn exclusive_volume_preserves_independent_data_writer() -> io::Result<()> {
        let (dir, parent, lease) = fixture()?;
        let store = dir.0.join("volume");
        assert_eq!(
            Lease::acquire(&parent, true).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(
            Lease::acquire(&parent, false).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        let legacy = File::open(&store)?;
        assert_eq!(
            crate::platforms::memory::file::lock_exclusive(legacy.as_fd())
                .unwrap_err()
                .kind(),
            io::ErrorKind::WouldBlock
        );
        let data = File::open(store.join("data"))?;
        crate::platforms::memory::file::lock_exclusive(data.as_fd())?;
        for part in ["anchor", "objects", "data"] {
            assert_eq!(store.join(part).metadata()?.mode() & 0o7777, 0o700);
        }
        let mut bad = Command::new(dir.0.join("missing"));
        lease.inherit(&mut bad)?;
        assert!(bad.spawn().is_err());
        drop(bad);
        drop(lease);
        released(|| crate::platforms::memory::file::lock_exclusive(legacy.as_fd()))?;
        assert_eq!(
            Lease::acquire(&parent, false).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        drop(legacy);
        released(|| Lease::acquire(&parent, false))?;
        Ok(())
    }

    // A test that forks in parallel (through pre_exec) shares each open
    // description until its exec. A lock released here stays visible until
    // then: 307 of 2000 drop-then-lock cycles saw WouldBlock with a forking
    // thread, none without (AET-149). Wait for that window, not for a leak.
    fn released<T>(mut attempt: impl FnMut() -> io::Result<T>) -> io::Result<T> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            match attempt() {
                Err(e)
                    if e.kind() == io::ErrorKind::WouldBlock
                        && std::time::Instant::now() < deadline =>
                {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                other => return other,
            }
        }
    }

    #[test]
    fn rejects_replaced_volume_or_data() -> io::Result<()> {
        let (dir, parent, lease) = fixture()?;
        let store = dir.0.join("volume");
        let data = store.join("data");
        let old = store.join("old");
        lease.binding.checked(&store)?;
        fs::set_permissions(&data, fs::Permissions::from_mode(0o755))?;
        assert!(lease.binding.checked(&store).is_err());
        fs::set_permissions(&data, fs::Permissions::from_mode(0o700))?;
        fs::rename(&data, &old)?;
        symlink(&old, &data)?;
        assert!(lease.binding.checked(&store).is_err());
        fs::remove_file(&data)?;
        fs::DirBuilder::new().mode(0o700).create(&data)?;
        assert!(lease.binding.checked(&store).is_err());
        fs::rename(&store, dir.0.join("prior"))?;
        symlink(dir.0.join("prior"), &store)?;
        assert!(Lease::acquire(&parent, false).is_err());
        fs::remove_file(&store)?;
        let replacement = Lease::acquire(&parent, true)?;
        replacement.binding.checked(&store)?;
        assert!(lease.binding.checked(&store).is_err());
        Ok(())
    }

    #[test]
    fn last_owner_releases_lock_across_exec() -> io::Result<()> {
        for parent_first in [false, true] {
            let (_dir, parent, lease) = fixture()?;
            let mut cmd = Command::new("/bin/sh");
            cmd.args(["-c", "exec /bin/cat", "keeper"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped());
            lease.inherit(&mut cmd)?;
            let mut child = cmd.spawn()?;
            drop(cmd);
            let mut input = child.stdin.take().unwrap();
            input.write_all(b"ready")?;
            let mut reply = [0; 5];
            child.stdout.take().unwrap().read_exact(&mut reply)?;
            assert_eq!(&reply, b"ready");
            let mut owner = Some(lease);
            if parent_first {
                drop(owner.take());
            } else {
                drop(input);
                assert!(child.wait()?.success());
            }
            assert_eq!(
                Lease::acquire(&parent, false).unwrap_err().kind(),
                io::ErrorKind::WouldBlock
            );
            if parent_first {
                child.kill()?;
                child.wait()?;
            }
            drop(owner);
            Lease::acquire(&parent, false)?;
        }
        Ok(())
    }
}
