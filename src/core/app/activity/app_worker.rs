//! Hosted visual worker. The binary, code, sequence and private data roots
//! are bound by the caller before either of the process endpoints is used.
use super::{
    binder_domain::{log, stream},
    binder_policy::Running,
    *,
};
use crate::platforms::{confinement, unix_rights};
use std::os::{
    fd::{AsFd, OwnedFd},
    unix::{ffi::OsStrExt, process::ExitStatusExt},
};

/// The worker applies this profile to itself before loading the linker.
pub(super) const CONFINEMENT: &str = "AETHER_HOST_CONFINEMENT";

/// What every hosted worker of a session may read (ADR 079): verified
/// artifacts and this session's logs. Other sessions, other environments,
/// suite logs and external APK copies are denied. Memory backings use the
/// exclusive temporary prefix. Nothing else is writable.
pub(super) fn hosted_base(root: &Path, logs: &Path) -> io::Result<confinement::Profile> {
    let target = root.join("target").canonicalize()?;
    let differential = target.join("differential");
    let mut profile = confinement::Profile::new();
    profile.read(&target)?;
    profile.deny_prefix(&differential.join("activity-"))?;
    profile.deny_prefix(&differential.join("installed-"))?;
    profile.deny(&differential.join("suites"))?;
    profile.deny(&differential.join("external"))?;
    profile.read(&logs.canonicalize()?)?;
    profile.prefix(&crate::platforms::memory::file::temporary_directory()?.join("aether-vm."))?;
    Ok(profile)
}

/// QuickCore grants of one visual worker: the hosted base, and only the
/// app's own private data directories are writable.
fn profile(
    root: &Path,
    logs: &Path,
    store: &Path,
    package: &str,
) -> io::Result<confinement::Profile> {
    let mut profile = hosted_base(root, logs)?;
    let store = store.canonicalize()?;
    profile.write(&store.join("data/data").join(package))?;
    profile.write(&store.join("data/user_de/0").join(package))?;
    Ok(profile)
}

// The admitted launch inputs are independent of who supplies the endpoints.
struct WorkerSpec<'a> {
    logs: &'a Path,
    store: &'a Path,
    installed: &'a File,
    app: AdmittedApp,
    sequence: u64,
    counter_text: bool,
    trace: bool,
}

impl WorkerSpec<'_> {
    fn command(
        self,
        endpoints: impl FnOnce() -> io::Result<(UnixStream, UnixStream)>,
    ) -> io::Result<Command> {
        let Self {
            logs,
            store,
            installed,
            app,
            sequence,
            counter_text,
            trace,
        } = self;
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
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
        let profile = profile(root, logs, store, app.package())?;
        let (binder, egl) = endpoints()?;
        let mut command = Command::new(std::env::current_exe()?);
        let fd = process::inherit_private_fd(&mut command, binder.into());
        let gpu = process::inherit_private_fd(&mut command, egl.into());
        command
            .current_dir(root)
            .env_clear()
            .args([
                "__hosted",
                "linux-launch",
                "dex-high-heap",
                "--no-trace",
                "framework",
            ])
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
                store.join("data/user_de/0").join(app.package()),
            )
            .env(
                "AETHER_TEST_PROBE_DATA",
                store.join("data/data").join(app.package()),
            )
            .env("AETHER_TEST_PROBE_SEQUENCE", sequence.to_string())
            .env("AETHER_TEST_INSTALLED_HASH", app.digest())
            .env("AETHER_TEST_INSTALLED_PATH", guest)
            .env(CONFINEMENT, profile.text())
            .stdin(Stdio::piped())
            .stdout(log(logs, "activity-probe.stdout")?)
            .stderr(log(logs, "activity-probe.stderr")?);
        if app.is(VisualFixture::Counter) && counter_text {
            command.env("AETHER_TEST_COUNTER_TEXT", "1");
        }
        if trace {
            command.env("AETHER_TEST_ARTIFACT_IO", "1");
        }
        Ok(command)
    }
}

pub(super) struct Worker {
    sequence: u64,
    child: Running,
}

impl Worker {
    fn spawn(mut command: Command, sequence: u64) -> io::Result<Self> {
        Ok(Self {
            sequence,
            child: Running(command.spawn()?),
        })
    }

    /// QuickCore owns the child through wait. The reference adapter has
    /// its own T command and cannot manufacture this drain confirmation.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "QuickCore worker composition AET-169 G12")
    )]
    pub(super) fn stop_after_drain(
        &mut self,
        drained: crate::android::activity::authority::DrainedActivity,
    ) -> io::Result<()> {
        let child = &mut self.child.0;
        if !drained.matches(child.id(), self.sequence) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if let Some(status) = child.try_wait()? {
            return Err(io::Error::other(format!(
                "visual worker exited before stop: {status}"
            )));
        }
        let status = process::terminate_and_wait(child, Duration::from_secs(12))?
            .ok_or(io::ErrorKind::TimedOut)?;
        if status.signal() != Some(libc::SIGTERM) {
            return Err(io::Error::other(format!("visual worker: {status}")));
        }
        Ok(())
    }
}

/// Only the managed adapter owns the control protocol and stdin handoff.
pub(super) struct ManagedWorker {
    worker: Worker,
    control: UnixStream,
    interactive: bool,
}

impl ManagedWorker {
    pub(super) fn start(
        channel: &mut UnixStream,
        host: &visual_request::Hosted<'_>,
        store: &Path,
        installed: &File,
        app: AdmittedApp,
        sequence: u64,
        interactive: bool,
    ) -> io::Result<Self> {
        let command = WorkerSpec {
            logs: host.logs,
            store,
            installed,
            app,
            sequence,
            counter_text: host.counter_text,
            trace: host.decisions.trace,
        }
        .command(|| Ok((stream(channel)?, stream(channel)?)))?;
        let (mut control, client) = UnixStream::pair()?;
        control.set_write_timeout(Some(Duration::from_secs(5)))?;
        let worker = Worker::spawn(command, sequence)?;
        unix_rights::send_marked_file(channel.as_fd(), &File::from(OwnedFd::from(client)))?;
        control.write_all(&worker.child.0.id().to_le_bytes())?;
        Ok(Self {
            worker,
            control,
            interactive,
        })
    }

    pub(super) fn id(&self) -> i32 {
        self.worker.child.0.id() as i32
    }

    pub(super) fn supervise(mut self) -> io::Result<()> {
        let mut op = [0];
        loop {
            self.control.read_exact(&mut op)?;
            let child = &mut self.worker.child.0;
            let status = match op[0] {
                b'R' if self.interactive => {
                    self.interactive = false;
                    let stdin = child.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
                    unix_rights::send_marked_file(
                        self.control.as_fd(),
                        &File::from(OwnedFd::from(stdin)),
                    )?;
                    continue;
                }
                b'P' => child.try_wait()?,
                b'T' => process::terminate_and_wait(child, Duration::from_secs(12))?,
                _ => return Err(io::ErrorKind::InvalidData.into()),
            };
            if let Some(status) = status {
                let code = status
                    .code()
                    .unwrap_or_else(|| -status.signal().unwrap_or(1));
                self.control.write_all(&code.to_le_bytes())?;
                if op[0] != b'T' || code != -libc::SIGTERM {
                    return Err(io::Error::other(format!(
                        "visual worker sequence {}: {status}",
                        self.worker.sequence
                    )));
                }
                return Ok(());
            }
            if op[0] != b'P' {
                return Err(io::ErrorKind::TimedOut.into());
            }
            self.control.write_all(&i32::MAX.to_le_bytes())?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sleeper(sequence: u64) -> io::Result<Worker> {
        let mut command = Command::new("/bin/sleep");
        command.arg("15");
        Worker::spawn(command, sequence)
    }

    #[test]
    fn managed_worker_reports_liveness_and_the_collected_stop_signal() -> io::Result<()> {
        let (control, mut client) = UnixStream::pair()?;
        client.set_read_timeout(Some(Duration::from_secs(5)))?;
        let managed = ManagedWorker {
            worker: sleeper(11)?,
            control,
            interactive: false,
        };
        assert_eq!(managed.id() as u32, managed.worker.child.0.id());
        let monitor = std::thread::spawn(move || managed.supervise());
        client.write_all(b"PT")?;
        let mut status = [0; 4];
        client.read_exact(&mut status)?;
        assert_eq!(i32::from_le_bytes(status), i32::MAX);
        client.read_exact(&mut status)?;
        assert_eq!(i32::from_le_bytes(status), -libc::SIGTERM);
        monitor.join().unwrap()
    }

    #[test]
    fn only_the_matching_destroyed_activity_can_stop_its_live_worker() -> io::Result<()> {
        use crate::android::activity::authority::captured_drain;
        let mut worker = sleeper(12)?;
        let pid = worker.child.0.id();
        assert_eq!(
            worker
                .stop_after_drain(captured_drain(pid))
                .unwrap_err()
                .kind(),
            io::ErrorKind::PermissionDenied
        );
        worker.sequence = 11;
        assert_eq!(
            worker
                .stop_after_drain(captured_drain(pid + 1))
                .unwrap_err()
                .kind(),
            io::ErrorKind::PermissionDenied
        );
        assert!(worker.child.0.try_wait()?.is_none());
        worker.stop_after_drain(captured_drain(pid))?;
        assert_eq!(
            worker.child.0.try_wait()?.unwrap().signal(),
            Some(libc::SIGTERM)
        );
        assert!(worker.stop_after_drain(captured_drain(pid)).is_err());
        Ok(())
    }

    #[test]
    fn grants_deny_other_environments_and_write_only_app_data() -> io::Result<()> {
        let mut id = [0; 8];
        process::entropy(&mut id)?;
        let root = std::env::temp_dir()
            .canonicalize()?
            .join(format!("aether-grants-{:016x}", u64::from_le_bytes(id)));
        let logs = root.join("target/differential/activity-0123.scratch/session");
        let store = root.join("target/differential/installed-dev.aether.probes.counter/volume");
        fs::create_dir_all(&logs)?;
        fs::create_dir_all(&store)?;
        let text = profile(&root, &logs, &store, "dev.aether.probes.counter")?
            .text()
            .to_owned();
        fs::remove_dir_all(&root)?;
        let target = root.join("target");
        let differential = target.join("differential");
        let line = |rule: &str, filter: &str, path: &Path| {
            format!("({rule} ({filter} \"{}\"))", path.display())
        };
        let order = |a: &str, b: &str| text.find(a).unwrap() < text.find(b).unwrap();
        let read_target = line("allow file-read*", "subpath", &target);
        let deny = line(
            "deny file-read* file-write*",
            "prefix",
            &differential.join("installed-"),
        );
        let own_data = line(
            "allow file-read* file-write*",
            "subpath",
            &store.join("data/data/dev.aether.probes.counter"),
        );
        // Later SBPL rules win: the denial follows the broad read and the
        // app's own grants follow the denial.
        assert!(order(&read_target, &deny) && order(&deny, &own_data));
        for denied in ["activity-", "installed-"] {
            assert!(text.contains(&line(
                "deny file-read* file-write*",
                "prefix",
                &differential.join(denied)
            )));
        }
        for denied in ["suites", "external"] {
            assert!(text.contains(&line(
                "deny file-read* file-write*",
                "subpath",
                &differential.join(denied)
            )));
        }
        assert!(text.contains(&line("allow file-read*", "subpath", &logs)));
        let writes: Vec<_> = text
            .lines()
            .filter(|l| l.contains("file-write*") && l.starts_with("(allow"))
            .collect();
        // The app's two private directories and its anonymous backings.
        assert_eq!(writes.len(), 3, "{writes:#?}");
        assert!(
            writes
                .iter()
                .any(|l| l.contains("/data/user_de/0/dev.aether.probes.counter\""))
        );
        assert!(
            writes
                .iter()
                .any(|l| l.contains("(prefix") && l.contains("/aether-vm.\""))
        );
        assert!(text.contains("(allow file-read* file-write-data (literal \"/dev/null\"))"));
        assert!(!text.contains(&store.join("data/system").display().to_string()));
        Ok(())
    }
}
