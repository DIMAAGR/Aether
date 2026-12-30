//! One private volume per hosted application. The directory flock is on
//! the store, never on data (whose independent writer is owned by Linux).
use super::*;
use crate::android::settings::Store;
use crate::core::constants::android::storage as storage_paths;
use std::os::fd::AsFd;

const DENIED: io::ErrorKind = io::ErrorKind::PermissionDenied;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(test, derive(Default))]
pub(super) struct Binding {
    root: (u64, u64),
    data: (u64, u64),
}

fn key(file: &File) -> io::Result<(u64, u64)> {
    checked_key(&file.metadata()?)
}

fn checked_key(m: &std::fs::Metadata) -> io::Result<(u64, u64)> {
    // SAFETY: geteuid takes no arguments and transfers no ownership.
    if !m.is_dir() || m.mode() & 0o7777 != 0o700 || m.uid() != unsafe { libc::geteuid() } {
        return Err(DENIED.into());
    }
    Ok((m.dev(), m.ino()))
}

use storage_paths::{CONFIG_SETTINGS, GLOBAL_SETTINGS};

/// All four table names have the same length. A longer future name or
/// suffix fails the bounded write before the filesystem sees a partial path.
fn probe_settings_files(
    name: &str,
    suffixes: &[&str],
    mut probe: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<()> {
    use std::io::Write;

    let mut path = [0; GLOBAL_SETTINGS.len() + ".fallback".len()];
    path.as_mut_slice().write_all(name.as_bytes())?;
    for suffix in suffixes {
        (&mut path[name.len()..]).write_all(suffix.as_bytes())?;
        probe(&path[..name.len() + suffix.len()])?;
    }
    Ok(())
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
    data: File,
    pub(super) binding: Binding,
}

pub(super) struct SettingsTables {
    pub(super) global: Store,
    pub(super) secure: Store,
    pub(super) system: Store,
    pub(super) config: Store,
}

impl SettingsTables {
    /// Only the new, authenticated, single-use product. Never recover a
    /// missing installed table by consulting these initial projections.
    pub(super) fn fresh() -> Self {
        Self {
            global: Store::fresh_global(),
            system: Store::fresh_system(),
            secure: Store::fresh_secure(),
            config: Store::default(),
        }
    }
}

impl Lease {
    pub(super) fn data(&self, store: &Path) -> io::Result<File> {
        self.binding.checked(store)?;
        if key(&self.data)? != self.binding.data {
            return Err(DENIED.into());
        }
        self.data.try_clone()
    }

    /// Enters the volume again for a record written after the opening. It may
    /// have been replaced since, so every call finds it by name and compares
    /// the pinned directories and the owner.
    pub(super) fn revisit(
        &self,
        store: &Path,
        owner: [u8; 16],
    ) -> impl Fn() -> io::Result<File> + Clone + Send + 'static + use<> {
        let binding = self.binding;
        let path = store.to_owned();
        move || {
            let root = binding.checked(&path)?;
            verify_owner(&path, &root, &owner)?;
            Ok(root)
        }
    }

    // No guest or Binder service can obtain this private one-shot endpoint.
    // Recheck the pinned tree after both workers have exited successfully.
    pub(super) fn initial_data(
        &self,
        store: &Path,
        logs: &Path,
        requests: &[crate::android::installd::DataRequest],
    ) -> io::Result<Vec<[u64; 2]>> {
        let data = self.data(store)?;
        let (policy, channel) = binder_policy::installation(logs)?;
        let (client, server) = UnixStream::pair()?;
        let mut command = crate::platforms::process::sealed(std::env::current_exe()?);
        command
            .env_clear()
            .current_dir(crate::platforms::runtime::root())
            .args(["__hosted", "installd"])
            .stdin(Stdio::null());
        process::inherit_adapter_endpoint(&mut command, channel);
        let fd = process::inherit_private_fd(&mut command, data.into());
        command.arg(fd.to_string()).arg("--fresh-data");
        process::inherit_adapter_endpoint(&mut command, server);
        let worker = app_worker::start_service(command, logs, "install-data")?;
        let pairs = crate::android::installd::request_data(client, self.binding.data, requests)?;
        worker.wait_success("installd", Duration::from_secs(5))?;
        policy.finish(Duration::from_secs(5))?;
        self.binding.checked(store)?;
        Ok(pairs)
    }

    /// The authenticated native-fresh origin is distinct from a reference
    /// Android ABX table. Refuse every competing table or recovery file;
    /// absence alone can never choose this path.
    pub(super) fn native_fresh_settings(
        &self,
        store: &Path,
        proof: &super::visual::NativeFreshSettingsProof,
    ) -> io::Result<SettingsTables> {
        self.binding.checked(store)?;
        proof.check_volume(&self.root)?;
        let user = user_directory(&self.root)?;
        let before = user.metadata()?;
        // Authorize the very snapshot compared against the reopened user
        // directory after all table and recovery names have been probed.
        checked_key(&before)?;
        for name in [
            GLOBAL_SETTINGS,
            storage_paths::SECURE_SETTINGS,
            storage_paths::SYSTEM_SETTINGS,
            CONFIG_SETTINGS,
        ] {
            probe_settings_files(name, &["", ".bak", ".new", ".fallback"], |path| {
                if private_files::entry_exists(&user, path)? {
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        "origem nativa de Settings com tabela ou recuperação concorrente",
                    ));
                }
                Ok(())
            })?;
        }
        private_files::same_version(&before, &user_directory(&self.root)?.metadata()?)?;
        self.binding.checked(store)?;
        proof.check_volume(&self.root)?;
        Ok(SettingsTables::fresh())
    }

    /// Only the admitted session reads this projection, before the worker
    /// starts. Refuse pending AtomicFile recovery without mutating the volume.
    pub(super) fn settings(&self) -> io::Result<SettingsTables> {
        let user = user_directory(&self.root)?;
        let before = user.metadata()?;
        let mut versions = Vec::with_capacity(4);
        let mut read = |name: &'static str| -> io::Result<Store> {
            probe_settings_files(name, &[".bak", ".new"], |path| {
                match private_files::open(&user, path, true, false, false) {
                    Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                    Err(error) => Err(error),
                    Ok(_) => Err(io::ErrorKind::Unsupported.into()),
                }
            })?;
            match private_files::read_versioned_object(
                &user,
                name.as_bytes(),
                storage_paths::MAX_SETTINGS_XML,
            ) {
                Ok((bytes, version)) => {
                    versions.push((name, version));
                    Store::read(&bytes)
                }
                Err(error)
                    if name == CONFIG_SETTINGS && error.kind() == io::ErrorKind::NotFound =>
                {
                    Ok(Store::default())
                }
                Err(error) => Err(error),
            }
        };
        let tables = SettingsTables {
            global: read(GLOBAL_SETTINGS)?,
            secure: read(storage_paths::SECURE_SETTINGS)?,
            system: read(storage_paths::SYSTEM_SETTINGS)?,
            config: read(CONFIG_SETTINGS)?,
        };
        for (name, version) in versions {
            let file = private_files::open(&user, name.as_bytes(), true, false, false)?;
            private_files::same_version(&version, &file.metadata()?)?;
        }
        private_files::same_version(&before, &user_directory(&self.root)?.metadata()?)?;
        if key(&private_files::open_directory(&self.root, b"data")?)? != self.binding.data {
            return Err(DENIED.into());
        }
        Ok(tables)
    }

    pub(super) fn acquire(parent: &File, create: bool) -> io::Result<Self> {
        if create {
            private_files::make_directory(parent, b"volume")?;
        }
        let root = private_files::open_directory(parent, b"volume")?;
        Self::lock_root(root, create)
    }

    /// The caller already selected an existing volume by opening it.
    /// Acquire that exact descriptor. Binding::checked still verifies the
    /// current directory entry after taking the lock.
    pub(super) fn existing(root: File) -> io::Result<Self> {
        Self::lock_root(root, false)
    }

    fn lock_root(root: File, create: bool) -> io::Result<Self> {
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
            data,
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

// A test that forks in parallel (through pre_exec) shares each open
// description until its exec. A lock released here stays visible until
// then: 307 of 2000 drop-then-lock cycles saw WouldBlock with a forking
// thread, none without (AET-149). Wait for that window, not for a leak.
#[cfg(test)]
pub(super) fn released<T>(mut attempt: impl FnMut() -> io::Result<T>) -> io::Result<T> {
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

    mod reconstrucao {
        use super::*;

        #[test]
        fn settings_probes_never_expose_partial_names() {
            for (name, suffix) in [
                ("settings_global.xml", ".fallback.extra"),
                ("settings_table_longer_than_the_buffer.xml", ""),
            ] {
                let result = probe_settings_files(name, &[suffix], |_| panic!("partial path"));
                assert_eq!(result.unwrap_err().kind(), io::ErrorKind::WriteZero);
            }
        }
    }

    #[test]
    fn settings_require_private_tables_and_an_unambiguous_generation() -> io::Result<()> {
        let (tree, _parent, lease) = fixture()?;
        let path = tree.0.join("volume/data/system/users/0");
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&path)?;
        let user = user_directory(&lease.root)?;
        let empty = b"ABX\0\x10\x32\xff\xff\0\x08settings\x33\0\0\x11";
        for name in [
            "settings_global.xml",
            "settings_system.xml",
            "settings_secure.xml",
        ] {
            assert!(lease.settings().is_err());
            private_files::publish(&user, name.as_bytes(), empty, false)?;
        }
        lease.settings()?;
        let config = b"settings_config.xml";
        private_files::publish(&user, config, b"invalid", false)?;
        assert!(lease.settings().is_err());
        private_files::remove(&user, config)?;
        symlink("settings_global.xml", path.join("settings_config.xml"))?;
        assert!(lease.settings().is_err());
        private_files::remove(&user, config)?;
        for name in ["settings_config.xml.bak", "settings_secure.xml.new"] {
            private_files::publish(&user, name.as_bytes(), empty, false)?;
            assert!(lease.settings().is_err());
            private_files::remove(&user, name.as_bytes())?;
        }
        private_files::publish(&user, config, empty, false)?;
        lease.settings()?;
        Ok(())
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
        let mut bad = crate::platforms::process::sealed(dir.0.join("missing"));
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
            let mut cmd = crate::platforms::process::sealed("/bin/sh");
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
            released(|| Lease::acquire(&parent, false))?;
        }
        Ok(())
    }
}
