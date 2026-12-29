//! Only Binder's authorized activation channel can start a generation.
use super::*;
use crate::core::contracts::diagnostic_event::{ArtdPhase, ChildEvent};
use std::{ffi::OsString, path::PathBuf, time::Instant};

/// Grants of one artd generation (ADR 079): the hosted base, the volume
/// root it opens and labels, and the published packages. artd verifies code
/// and runs no dex2oat here, so nothing is writable, except the transient
/// clones that pin a mapped APK.
fn confinement(
    root: &Path,
    logs: &Path,
    store: &Path,
) -> io::Result<crate::platforms::confinement::Profile> {
    let mut profile = super::super::app_worker::hosted_base(root, logs)?;
    let data = store.join("data").canonicalize()?;
    profile.open_entry(&data)?;
    profile.read(&data.join("app"))?;
    // The volume pins each mapped APK as a read-only clone in its root,
    // unlinked before use (descriptors/volume.rs::apk_snapshot).
    profile.transient_entries(&data, &crate::subsystems::android::inode::deleted_pattern())?;
    Ok(profile)
}

pub(super) struct Supervisor {
    control: UnixStream,
    logs: PathBuf,
    store: PathBuf,
    binding: volume::Binding,
    program: OsString,
    env: Vec<(OsString, Option<OsString>)>,
    trace: bool,
    generation: u32,
    current: Option<Running>,
}

impl Supervisor {
    pub(super) fn new(
        parent: &Command,
        control: UnixStream,
        logs: &Path,
        store: &Path,
        binding: volume::Binding,
    ) -> Self {
        Self {
            control,
            logs: logs.into(),
            store: store.into(),
            binding,
            program: parent.get_program().into(),
            env: parent
                .get_envs()
                .map(|(k, v)| (k.into(), v.map(Into::into)))
                .collect(),
            trace: false,
            generation: 0,
            current: None,
        }
    }

    /// Apply the same session decision to every supervised generation.
    /// The child's environment alone cannot opt the supervisor into logging.
    pub(super) fn with_trace(mut self, trace: bool) -> Self {
        self.trace = trace;
        self
    }

    pub(super) fn serve(mut self) -> io::Result<()> {
        let queue = fd_events::ReadQueue::new()?;
        queue.change(self.control.as_fd(), Some(1))?;
        loop {
            let events = match queue.wait(2, None) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                other => other?,
            };
            if let Some(child) = &mut self.current
                && child.0.try_wait()?.is_some()
            {
                self.retire()?;
            }
            for event in events {
                if event.error {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                if event.token != 1 {
                    continue;
                }
                if event.hangup {
                    return self.retire();
                }
                let endpoint = stream(&self.control)?;
                self.control
                    .set_write_timeout(Some(Duration::from_secs(2)))?;
                if self.current.is_some() {
                    self.control.write_all(&[2])?;
                    continue;
                }
                if let Err(error) = self.start(endpoint, &queue) {
                    let _ = self.control.write_all(&[0]);
                    return Err(error);
                }
                self.control.write_all(&[1])?;
            }
        }
    }

    fn start(&mut self, endpoint: UnixStream, queue: &fd_events::ReadQueue) -> io::Result<()> {
        self.generation = self
            .generation
            .checked_add(1)
            .ok_or(io::ErrorKind::InvalidData)?;
        let name = format!("artd-{}", self.generation);
        let root = crate::platforms::runtime::root();
        let framework = PROFILE
            .lines()
            .find_map(|line| line.strip_prefix("--framework-assets "))
            .ok_or(io::ErrorKind::InvalidData)?;
        let profile = confinement(root, &self.logs, &self.store)?;
        let mut command = crate::platforms::process::sealed(&self.program);
        for (key, value) in &self.env {
            if let Some(value) = value {
                command.env(key, value);
            } else {
                command.env_remove(key);
            }
        }
        command
            .current_dir(root)
            .args(["__hosted", "linux-launch", "artd", "--no-trace"]);
        process::inherit_adapter_endpoint(&mut command, endpoint);
        command
            .arg(root.join("target/store/sha256"))
            .arg(root.join(framework))
            .env_remove("AETHER_VERIFIED_FRAMEWORK_CACHE")
            .env_remove("AETHER_TEST_ARTD_VERIFY")
            .env("AETHER_TEST_SESSION_PROPERTIES", self.logs.join("session"))
            .env("AETHER_TEST_ARTD_DATA", self.store.join("data"))
            .env("AETHER_TEST_TETHERING_APEX", "1")
            .env("AETHER_TEST_ROLE_APEX", self.logs.join("role-apex.tsv"))
            // env_clear removes the Darwin temporary directory hint. Use the
            // same canonical directory the Core resolved for this profile.
            .env(
                "TMPDIR",
                crate::platforms::memory::file::temporary_directory()?,
            )
            .env(super::super::app_worker::CONFINEMENT, profile.text())
            .stdin(Stdio::piped())
            .stdout(log(&self.logs, &format!("{name}.stdout"))?)
            .stderr(log(&self.logs, &format!("{name}.stderr"))?);
        self.binding.checked(&self.store)?;
        let mut child = Running(command.spawn()?);
        drop(command);
        self.event(&mut child, ArtdPhase::Started)?;
        let exited =
            process::watch_child(queue, &mut child.0, Instant::now(), Duration::from_secs(1))?
                .is_some();
        self.current = Some(child);
        if exited {
            self.retire()?;
        }
        Ok(())
    }

    fn retire(&mut self) -> io::Result<()> {
        let Some(mut child) = self.current.take() else {
            return Ok(());
        };
        self.event(&mut child, ArtdPhase::BeforeCleanup)?;
        let outcome = if child.0.try_wait()?.is_none() {
            child.0.kill()?;
            process::wait_for_exit(&mut child.0, Duration::from_secs(3), [], |_, _| {})?
                .ok_or(io::ErrorKind::TimedOut)?;
            ArtdPhase::KillRequestedReaped
        } else {
            ArtdPhase::AlreadyExitedReaped
        };
        self.event(&mut child, outcome)
    }

    fn event(&self, child: &mut Running, phase: ArtdPhase) -> io::Result<()> {
        if !self.trace {
            return Ok(());
        }
        child_sample::record(&self.logs, child, ChildEvent::Artd(self.generation, phase))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(dir: &Path) {
        for path in [
            "target/x",
            "essentials/art/x",
            "essentials/apps/installed-p/x",
            "logs/l",
            "store/data/app/p/base.apk",
            "store/data/data/a/f",
        ] {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"A").unwrap();
        }
        std::fs::create_dir_all(dir.join("store/data/system")).unwrap();
        use std::os::unix::fs::PermissionsExt;
        let private = std::fs::Permissions::from_mode(0o700);
        std::fs::set_permissions(dir.join("store/data"), private).unwrap();
        let data =
            std::ffi::CString::new(dir.join("store/data").as_os_str().as_encoded_bytes()).unwrap();
        // SAFETY: both strings are NUL-terminated and the value is one byte.
        let set = unsafe {
            libc::setxattr(
                data.as_ptr(),
                c"user.probe".as_ptr(),
                b"A".as_ptr().cast(),
                1,
                0,
                0,
            )
        };
        assert_eq!(set, 0);
        std::fs::write(dir.join("store/data/system/packages.list"), b"A").unwrap();
    }

    #[test]
    fn artd_profile_reads_published_packages_only() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("aether-artd-profile-{}", std::process::id()));
        layout(&dir);
        let dir = dir.canonicalize()?;
        let text = confinement(&dir, &dir.join("logs"), &dir.join("store"))?
            .text()
            .to_owned();
        std::fs::remove_dir_all(&dir)?;
        // Writable: /dev/null, the aether-vm. backings and the clone names.
        let writable: Vec<_> = text
            .lines()
            .filter(|line| line.starts_with("(allow") && line.contains("file-write"))
            .collect();
        assert_eq!(writable.len(), 3, "{writable:?}");
        let clone = |l: &&str| {
            l.starts_with("(allow file-read* file-write-create file-write-unlink (regex #")
                && l.ends_with("==deleted==$\"))")
        };
        assert!(
            writable
                .iter()
                .all(|l| l.contains("/dev/null") || l.contains("aether-vm.") || clone(l))
        );
        let data = dir.join("store/data");
        assert!(text.contains(&format!(
            "(allow file-read-metadata file-read-xattr (literal \"{}\"))",
            data.display()
        )));
        assert!(text.contains(&format!(
            "(allow file-read* (subpath \"{}/app\"))",
            data.display()
        )));
        assert!(!text.contains("data/data") && !text.contains("data/system"));
        Ok(())
    }

    /// Applies the artd profile in a copy of the test binary.
    #[test]
    #[ignore = "spawns a confined copy of the test binary"]
    fn confined_artd_denies_private_data_and_writes() {
        if let Some(dir) = std::env::var_os("AETHER_ARTD_CONFINEMENT_CHILD") {
            let dir = Path::new(&dir);
            let data = dir.join("store/data");
            let profile = confinement(dir, &dir.join("logs"), &dir.join("store")).unwrap();
            crate::platforms::memory::file::temporary_directory().unwrap();
            crate::platforms::confinement::apply(profile.text()).unwrap();
            // The worker opens the volume root for search only (m03 artd).
            let root = {
                use std::os::unix::fs::OpenOptionsExt;
                std::fs::OpenOptions::new()
                    .read(true)
                    .custom_flags(libc::O_SEARCH | libc::O_NOFOLLOW)
                    .open(&data)
                    .unwrap()
            };
            assert!(root.metadata().unwrap().is_dir());
            let mut label = [0u8; 8];
            // SAFETY: fgetxattr writes at most label.len() bytes into the buffer.
            let read = unsafe {
                libc::fgetxattr(
                    std::os::fd::AsRawFd::as_raw_fd(&root),
                    c"user.probe".as_ptr(),
                    label.as_mut_ptr().cast(),
                    label.len(),
                    0,
                    0,
                )
            };
            assert_eq!(read, 1, "{}", io::Error::last_os_error());
            // The volume descends one name at a time from the root.
            use crate::platforms::private_files as files;
            let app = files::open_directory(&root, b"app").unwrap();
            let package = files::open_directory(&app, b"p").unwrap();
            assert!(files::open(&package, b"base.apk", true, false, false).is_ok());
            let private = files::open_directory(&root, b"data");
            assert_eq!(private.unwrap_err().raw_os_error(), Some(libc::EPERM));
            let apk = files::open(&package, b"base.apk", true, false, false).unwrap();
            let name = crate::subsystems::android::inode::deleted_name().unwrap();
            let clone = files::readonly_clone(&root, &apk, &name).unwrap();
            assert_eq!(clone.metadata().unwrap().nlink(), 0);
            // No other name. An entry created under the clone pattern stays a
            // deleted name, hidden from the guest, and cannot be published.
            let other = files::open(&root, b"other", true, true, true);
            assert_eq!(other.unwrap_err().raw_os_error(), Some(libc::EPERM));
            let forged = crate::subsystems::android::inode::deleted_name().unwrap();
            drop(files::open(&root, forged.as_bytes(), true, true, true).unwrap());
            for (target, to) in [(&root, b"app".as_slice()), (&package, b"base.apk")] {
                let moved = files::rename(&root, forged.as_bytes(), target, to, true);
                assert_eq!(moved.unwrap_err().raw_os_error(), Some(libc::EPERM));
            }
            files::remove(&root, forged.as_bytes()).unwrap();
            assert_eq!(std::fs::read(data.join("app/p/base.apk")).unwrap(), b"A");
            assert_eq!(std::fs::read(dir.join("logs/l")).unwrap(), b"A");
            let denied = |result: io::Result<()>, what: &str| {
                let error = result.err().unwrap_or_else(|| panic!("{what} allowed"));
                assert_eq!(error.raw_os_error(), Some(libc::EPERM), "{what}");
            };
            let essentials = dir.join("essentials");
            assert_eq!(std::fs::read(essentials.join("art/x")).unwrap(), b"A");
            denied(
                std::fs::write(essentials.join("art/x"), b"B"),
                "write input",
            );
            denied(
                std::fs::read(essentials.join("apps/installed-p/x")).map(drop),
                "installed app",
            );
            denied(
                std::fs::read(data.join("data/a/f")).map(drop),
                "private data",
            );
            denied(
                std::fs::read(data.join("system/packages.list")).map(drop),
                "system",
            );
            denied(
                std::fs::write(data.join("app/p/base.apk"), b"B"),
                "write APK",
            );
            denied(
                std::fs::write(data.join("app/p/oat"), b"B"),
                "create in app",
            );
            denied(std::fs::write(dir.join("logs/new"), b"B"), "write logs");
            denied(std::fs::read_dir(&data).map(drop), "list volume root");
            denied(
                std::net::TcpStream::connect(("127.0.0.1", 9)).map(drop),
                "network",
            );
            assert!(
                crate::platforms::process::sealed("/bin/echo")
                    .status()
                    .is_err()
            );
            println!("confined artd ok");
            return;
        }
        let dir = std::env::temp_dir().join(format!("aether-artd-confine-{}", std::process::id()));
        layout(&dir);
        let dir = dir.canonicalize().unwrap();
        let output = crate::platforms::process::sealed(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "core::app::activity::binder_domain::artd::tests::confined_artd_denies_private_data_and_writes",
                "--include-ignored",
                "--nocapture",
            ])
            .env("AETHER_ARTD_CONFINEMENT_CHILD", &dir)
            .output()
            .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && stdout.contains("confined artd ok"),
            "{stdout}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    #[test]
    fn busy_generation_refuses_duplicate_and_reaps_on_disconnect() -> io::Result<()> {
        let (control, mut peer) = UnixStream::pair()?;
        peer.set_read_timeout(Some(Duration::from_secs(3)))?;
        let mut supervisor = Supervisor::new(
            &Command::new("unused"),
            control,
            Path::new("."),
            Path::new("."),
            Default::default(),
        );
        let mut child = Running(
            crate::platforms::process::sealed("/bin/sleep")
                .arg("30")
                .spawn()?,
        );
        assert!(process::child_usage(&mut child.0, false)?.timebase[1] > 0);
        supervisor.current = Some(child);
        let worker = std::thread::spawn(move || supervisor.serve());
        let (client, _server) = UnixStream::pair()?;
        unix_rights::send_marked_file(peer.as_fd(), &File::from(OwnedFd::from(client)))?;
        let mut reply = [0];
        peer.read_exact(&mut reply)?;
        assert_eq!(reply, [2]);
        drop(peer);
        worker.join().unwrap()
    }

    #[test]
    fn rejects_files_and_stops_on_withdrawal() -> io::Result<()> {
        for bad in [true, false] {
            let (control, peer) = UnixStream::pair()?;
            let supervisor = Supervisor::new(
                &Command::new("unused"),
                control,
                Path::new("."),
                Path::new("."),
                Default::default(),
            );
            if bad {
                unix_rights::send_marked_file(peer.as_fd(), &File::open("/dev/null")?)?;
            } else {
                drop(peer);
            }
            assert_eq!(supervisor.serve().is_err(), bad);
        }
        Ok(())
    }
}
