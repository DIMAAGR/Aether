//! Hosted visual worker. The binary, code, sequence and private data roots
//! are bound by the caller before either of the process endpoints is used.
use super::{
    binder_domain::{log, stream},
    binder_policy::Running,
    *,
};
use crate::platforms::unix_rights;
use std::os::{
    fd::{AsFd, OwnedFd},
    unix::{ffi::OsStrExt, process::ExitStatusExt},
};

pub(super) struct Worker {
    child: Running,
    control: UnixStream,
    interactive: bool,
}

impl Worker {
    pub(super) fn start(
        channel: &mut UnixStream,
        host: &visual_request::Hosted<'_>,
        store: &Path,
        installed: &File,
        app: VisualFixture,
        sequence: u64,
        interactive: bool,
    ) -> io::Result<Self> {
        let logs = host.logs;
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
        let binder = stream(channel)?;
        let egl = stream(channel)?;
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
            .stdin(Stdio::piped())
            .stdout(log(logs, "activity-probe.stdout")?)
            .stderr(log(logs, "activity-probe.stderr")?);
        if app == VisualFixture::Counter && host.counter_text {
            command.env("AETHER_TEST_COUNTER_TEXT", "1");
        }
        if host.decisions.trace {
            command.env("AETHER_TEST_ARTIFACT_IO", "1");
        }
        let (mut control, client) = UnixStream::pair()?;
        control.set_write_timeout(Some(Duration::from_secs(5)))?;
        let child = Running(command.spawn()?);
        drop(command);
        unix_rights::send_marked_file(channel.as_fd(), &File::from(OwnedFd::from(client)))?;
        control.write_all(&child.0.id().to_le_bytes())?;
        Ok(Self {
            child,
            control,
            interactive,
        })
    }

    pub(super) fn id(&self) -> i32 {
        self.child.0.id() as i32
    }

    pub(super) fn supervise(mut self) -> io::Result<()> {
        let mut op = [0];
        loop {
            self.control.read_exact(&mut op)?;
            let child = &mut self.child.0;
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
                    return Err(io::Error::other(format!("visual worker: {status}")));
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
