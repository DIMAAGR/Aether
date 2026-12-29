//! Confinement and command projection precede transfer to a worker owner.
use super::*;

/// What every hosted worker of a session may read (ADR 079): verified
/// artifacts and this session's logs. Other sessions, other environments,
/// suite logs and external APK copies are denied. Memory backings use the
/// exclusive temporary prefix. Nothing else is writable.
pub(in crate::core::app::activity) fn hosted_base(
    root: &Path,
    logs: &Path,
) -> io::Result<confinement::Profile> {
    let target = root.join("target").canonicalize()?;
    let differential = target.join("differential");
    let mut profile = confinement::Profile::new();
    profile.read(&target)?;
    profile.deny_prefix(&differential.join("activity-"))?;
    profile.deny(&differential.join("suites"))?;
    let essentials = root.join("essentials").canonicalize()?;
    profile.read(&essentials)?;
    profile.deny(&essentials.join("apps"))?;
    profile.read(&logs.canonicalize()?)?;
    profile.prefix(&crate::platforms::memory::file::temporary_directory()?.join("aether-vm."))?;
    Ok(profile)
}

/// QuickCore grants of one visual worker: the hosted base, and only the
/// app's own private data directories are writable.
pub(in super::super) fn profile(
    root: &Path,
    logs: &Path,
    store: &Path,
    package: &str,
    storage: Option<&SharedStorage>,
) -> io::Result<confinement::Profile> {
    let mut profile = hosted_base(root, logs)?;
    let store = store.canonicalize()?;
    profile.write(&store.join("data/data").join(package))?;
    profile.write(&store.join("data/user_de/0").join(package))?;
    if let Some(storage) = storage {
        let root = storage.root.canonicalize()?;
        let user = root.join("0");
        let android = user.join("Android");
        let media = android.join("media");
        profile.open_entry(&root)?;
        if storage.all_files {
            profile.write(&user)?;
        } else {
            profile.open_entry(&user)?;
            profile.open_entry(&android)?;
            profile.open_entry(&media)?;
            if storage.later.is_some() {
                profile.later(&user)?;
            }
        }
        let data = android.join("data");
        let obb = android.join("obb");
        for shared in [&data, &obb] {
            profile.deny(shared)?;
            profile.open_entry(shared)?;
        }
        for shared in [&data, &obb, &media] {
            profile.write(&shared.join(package))?;
        }
    }
    Ok(profile)
}

/// The storage that the apps share, and whether this one reaches all of it.
pub(in crate::core::app::activity) struct SharedStorage {
    pub(in crate::core::app::activity) root: std::path::PathBuf,
    pub(in crate::core::app::activity) all_files: bool,
    /// The end of the worker, when the user may still allow all of it.
    pub(in crate::core::app::activity) later: Option<UnixDatagram>,
}

impl SharedStorage {
    /// Open the whole storage to the running worker. Nothing of it reaches
    /// the directories that the profile denies after this grant.
    pub(in crate::core::app::activity) fn opener(
        &mut self,
    ) -> io::Result<Box<dyn FnMut() -> io::Result<()> + Send>> {
        let user = self.root.canonicalize()?.join("0");
        let (owner, worker) = UnixDatagram::pair()?;
        owner.set_nonblocking(true)?;
        self.later = Some(worker);
        Ok(Box::new(move || {
            let token = confinement::offer(&user)?;
            owner.send(token.as_bytes_with_nul()).map(drop)
        }))
    }
}

impl WorkerSpec<'_> {
    pub(super) fn command<T>(
        self,
        endpoints: impl FnOnce() -> io::Result<(UnixStream, UnixStream, T)>,
    ) -> io::Result<(PreparedWorker, T)> {
        let Self {
            log: name,
            logs,
            store,
            installed,
            app,
            sequence,
            counter_text,
            trace,
            storage,
        } = self;
        let root = crate::platforms::runtime::root();
        let option = |prefix: &str| {
            PROFILE
                .lines()
                .find_map(|s| s.strip_prefix(prefix))
                .map(|p| root.join(p))
                .ok_or(io::ErrorKind::InvalidData)
        };
        let path = private_files::path_of(installed)?;
        let relative = Path::new(std::ffi::OsStr::from_bytes(&path))
            .strip_prefix(store)
            .map_err(|_| io::ErrorKind::PermissionDenied)?;
        let guest = Path::new("/").join(relative);
        if !guest.starts_with("/data/app")
            || !guest.ends_with("base.apk")
            || installed.metadata()?.nlink() != 1
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let package = app.package();
        let profile = profile(root, logs, store, package, storage)?;
        let (binder, egl, owner) = endpoints()?;
        let mut command = crate::platforms::process::sealed(std::env::current_exe()?);
        let fd = process::inherit_private_fd(&mut command, binder.into());
        let gpu = process::inherit_private_fd(&mut command, egl.into());
        command
            .current_dir(root)
            .env_clear()
            .args(["__hosted", "linux-launch", "dex-high-heap"])
            // Audit builds can record every guest call of the app.
            .args(
                (!cfg!(feature = "counter-audit")
                    || std::env::var_os("AETHER_TRACE_APP").is_none())
                .then_some("--no-trace"),
            )
            .arg("framework")
            .arg(option("--framework-assets ")?)
            .arg("activity-thread")
            .env("AETHER_TEST_ANDROID_SNAPSHOT", logs.join("app-session"))
            .env("AETHER_TEST_MANAGED_BINDER_CONTEXT_FD", fd.to_string())
            .env("AETHER_TEST_EGL_FD", gpu.to_string())
            .env("AETHER_TEST_BOOT_ID", logs.join("boot-id"))
            .env(
                "AETHER_TEST_WINDOW_MANAGER_PROFILE",
                option("--window-manager-profile ")?,
            )
            .env("AETHER_TEST_ROLE_APEX", logs.join("role-apex.tsv"))
            .env("AETHER_TEST_TETHERING_APEX", "1")
            .env(
                "AETHER_TEST_PROBE_DEVICE_DATA",
                store.join("data/user_de/0").join(package),
            )
            .env(
                "AETHER_TEST_PROBE_DATA",
                store.join("data/data").join(package),
            )
            .env("AETHER_TEST_PROBE_SEQUENCE", sequence.to_string())
            .env("AETHER_TEST_INSTALLED_HASH", app.digest())
            .env("AETHER_TEST_INSTALLED_PATH", guest)
            // Read here: the confined process does not reach the zone files.
            .env(
                "AETHER_LOG_UTC_OFFSET",
                crate::platforms::process::utc_offset().to_string(),
            )
            // env_clear removes the Darwin temporary directory hint. Use the
            // same canonical directory the Core resolved for this profile.
            .env(
                "TMPDIR",
                crate::platforms::memory::file::temporary_directory()?,
            )
            .env(CONFINEMENT, profile.text())
            .stdin(Stdio::piped())
            .stdout(log(logs, &format!("{name}.stdout"))?)
            .stderr(log(logs, &format!("{name}.stderr"))?);
        let splits = app.splits();
        if !splits.is_empty() {
            // Android receives a single ordered list. Borrow both strings
            // from the admitted inventory, even for a companion process.
            let mut value = String::new();
            for (index, split) in splits.iter().enumerate() {
                if index != 0 {
                    value.push(',');
                }
                value.push_str(&split.name);
                value.push('=');
                value.push_str(&split.digest);
            }
            command.env("AETHER_TEST_INSTALLED_SPLITS", value);
        }
        if app.external() {
            let code = process::inherit_private_fd(&mut command, installed.try_clone()?.into());
            command.env("AETHER_HOST_INSTALLED_CODE_FD", code.to_string());
        }
        if app.is(VisualFixture::Counter) && counter_text {
            command.env("AETHER_TEST_COUNTER_TEXT", "1");
        }
        if let Some(storage) = storage {
            command.env("AETHER_APP_STORAGE", &storage.root);
            if storage.all_files {
                command.env("AETHER_APP_ALL_FILES", "1");
            } else if let Some(later) = &storage.later {
                let fd = process::inherit_private_fd(&mut command, later.try_clone()?.into());
                command.env("AETHER_APP_STORAGE_LATER_FD", fd.to_string());
            }
        }
        if trace {
            command.env(stages::VARIABLE, "1");
            command.env("AETHER_TEST_ARTIFACT_IO", "1");
            command.env("AETHER_TEST_WAL_TRACE", "1");
        }
        Ok((
            PreparedWorker {
                command,
                app,
                sequence,
            },
            owner,
        ))
    }
}
