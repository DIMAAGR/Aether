//! The CLI owns the evaluator until broker withdrawal. The adapter can request
//! its preselected phase once, but cannot choose an executable or policy file.
use super::*;
pub(super) use crate::core::services::supervision::Running;
use crate::platforms::unix_rights;
use std::os::fd::{AsFd, OwnedFd};

pub(super) struct Evaluator {
    command: Command,
    phase: u8,
    domain: binder_domain::Domain,
}

impl Running {
    /// Only a live, owned child can acknowledge an intentional stop.
    pub(super) fn stop(&mut self, name: &str) -> io::Result<()> {
        self.stop_reporting(name, |_| Ok(()))
    }

    /// The private protocol and the transition log use negative signals.
    /// Keep that encoding separate from the decision to accept a stop.
    pub(super) fn reported_code(status: std::process::ExitStatus) -> i32 {
        use std::os::unix::process::ExitStatusExt;
        status
            .code()
            .unwrap_or_else(|| -status.signal().unwrap_or(1))
    }

    /// A status is evidence of exit, even when this request did not send
    /// a signal. Deliver it once before deciding the supervisor outcome.
    pub(super) fn stop_reporting(
        &mut self,
        name: impl std::fmt::Display,
        report: impl FnOnce(i32) -> io::Result<()>,
    ) -> io::Result<()> {
        let exit = process::terminate_observed(&mut self.0, Duration::from_secs(12))?
            .ok_or(io::ErrorKind::TimedOut)?;
        let status = exit.status;
        let code = Self::reported_code(status);
        report(code)?;
        if !exit.sent {
            return Err(io::Error::new(
                io::ErrorKind::NotConnected,
                format!("{name} exited: {status}"),
            ));
        }
        if code != -libc::SIGTERM {
            return Err(io::Error::other(format!("{name}: {status}")));
        }
        Ok(())
    }

    pub(super) fn finish(self, timeout: Duration) -> io::Result<()> {
        self.wait_success("check-policy", timeout)
    }

    pub(super) fn wait_success(mut self, name: &str, timeout: Duration) -> io::Result<()> {
        let status = process::wait_for_exit(&mut self.0, timeout, [], |_, _| {})?
            .ok_or(io::ErrorKind::TimedOut)?;
        if !status.success() {
            return Err(io::Error::other(format!("{name}: {status}")));
        }
        Ok(())
    }
}

fn policy_command() -> Command {
    let root = crate::platforms::runtime::root();
    let source = root.join("essentials/android/uapi/source");
    let mut command = crate::platforms::process::sealed(source.join("check-policy"));
    command
        .current_dir(root)
        .arg(source.join("policy/precompiled_sepolicy"))
        .arg("--socket")
        .stdin(Stdio::null());
    command
}

pub(super) fn direct(logs: &Path) -> io::Result<(Running, UnixStream)> {
    logged_policy(logs, false)
}

pub(super) fn installation(logs: &Path) -> io::Result<(Running, UnixStream)> {
    logged_policy(logs, true)
}

fn logged_policy(logs: &Path, install: bool) -> io::Result<(Running, UnixStream)> {
    let name = if install {
        "install-policy.stderr"
    } else {
        "policy.stderr"
    };
    let mut command = policy_command();
    command
        .env_clear()
        .stdout(Stdio::null())
        .stderr(binder_domain::log(logs, name)?);
    start_policy(command, install)
}

fn start_policy(mut command: Command, install: bool) -> io::Result<(Running, UnixStream)> {
    let (client, server) = UnixStream::pair()?;
    process::inherit_adapter_endpoint(&mut command, server);
    let child = Running(command.spawn()?);
    drop(command);
    let client = crate::android::binder::visual_property_policy(client, install)?;
    Ok((child, client))
}

impl Evaluator {
    pub(super) fn prepare(
        phase: &Phase,
        scratch: Option<&diagnostics::Scratch>,
        adapter: &Command,
        client: &Path,
        digest: &str,
        decisions: visual_request::Decisions,
    ) -> io::Result<Self> {
        let domain = binder_domain::Domain::prepare(phase, adapter, client, digest, decisions)?;
        let phase = match phase {
            Phase::Install => b'I',
            Phase::Prepare => b'P',
            Phase::Preview(_, Some(_)) => b'V',
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        };
        let mut command = policy_command();
        for (key, value) in adapter.get_envs() {
            if let Some(value) = value {
                command.env(key, value);
            } else {
                command.env_remove(key);
            }
        }
        if let Some(scratch) = scratch {
            command.stdout(Stdio::null()).stderr(scratch.host_log()?);
        }
        Ok(Self {
            command,
            phase,
            domain,
        })
    }

    pub(super) fn supervise(
        self,
        mut control: UnixStream,
        logs: &Path,
        store: &Path,
        binding: volume::Binding,
    ) -> io::Result<()> {
        let mut phase = [0];
        control.read_exact(&mut phase)?;
        if phase[0] != self.phase {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let (child, client) = start_policy(self.command, self.phase == b'I')?;
        // The adapter only receives the management channel, never the policy.
        let (owner, remote) = UnixStream::pair()?;
        unix_rights::send_marked_file(control.as_fd(), &File::from(OwnedFd::from(remote)))?;
        let broker = self.domain.launch(owner, client, logs, store, binding)?;
        // Keep the child and control endpoint inside the scope. Unwinding
        // drops them before the scope joins a still-running broker monitor.
        std::thread::scope(move |scope| -> io::Result<()> {
            let monitor =
                std::thread::Builder::new().spawn_scoped(scope, move || broker.supervise())?;
            let observed = readiness::serve(control);
            monitor
                .join()
                .map_err(|_| io::Error::other("broker monitor failed"))??;
            observed?;
            child.finish(Duration::from_secs(3))
        })
    }
}

/// The two hosted control paths carry identical status bytes. Exercise
/// both with the same independent child and the same prior-exit control.
#[cfg(test)]
pub(super) fn check_stop_reply(
    supervise: impl Fn(Running, std::os::unix::net::UnixStream) -> io::Result<()>,
) -> io::Result<()> {
    use std::io::{Read, Write};
    use std::os::unix::process::ExitStatusExt;
    for prior in [false, true] {
        let (control, mut peer) = UnixStream::pair()?;
        peer.set_read_timeout(Some(Duration::from_secs(2)))?;
        let child = if prior {
            let mut child = Running(
                process::sealed("/bin/sh")
                    .args(["-c", "kill -TERM $$"])
                    .spawn()?,
            );
            assert_eq!(child.0.wait()?.signal(), Some(libc::SIGTERM));
            child
        } else {
            Running(process::sealed("/bin/sleep").arg("15").spawn()?)
        };
        peer.write_all(b"T")?;
        let result = supervise(child, control);
        let mut bytes = [0; 4];
        peer.read_exact(&mut bytes)?;
        assert_eq!(i32::from_le_bytes(bytes), -libc::SIGTERM);
        assert_eq!(peer.read(&mut bytes)?, 0);
        if prior {
            assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotConnected);
        } else {
            result?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mismatched_phase_cannot_start_evaluator() {
        let (one, mut two) = UnixStream::pair().unwrap();
        two.write_all(b"V").unwrap();
        let pending = Evaluator::prepare(
            &Phase::Install,
            None,
            &Command::new("unused"),
            Path::new("counter.apk"),
            VisualFixture::Counter.app().digest(),
            Default::default(),
        )
        .unwrap();
        assert_eq!(
            pending
                .supervise(one, Path::new("."), Path::new("."), Default::default())
                .unwrap_err()
                .kind(),
            io::ErrorKind::PermissionDenied
        );
        assert!(
            Evaluator::prepare(
                &Phase::Open,
                None,
                &Command::new("unused"),
                Path::new("counter.apk"),
                VisualFixture::Counter.app().digest(),
                Default::default()
            )
            .is_err()
        );
    }

    #[test]
    fn evaluator_exit_failure_and_timeout_are_distinct() {
        let launch = |code: &str| {
            Running(
                crate::platforms::process::sealed("/bin/sh")
                    .args(["-c", code])
                    .spawn()
                    .unwrap(),
            )
        };
        launch("exit 0").finish(Duration::from_secs(2)).unwrap();
        assert_eq!(
            launch("exit 9")
                .finish(Duration::from_secs(2))
                .unwrap_err()
                .kind(),
            io::ErrorKind::Other
        );
        assert_eq!(
            launch("exec /bin/sleep 10")
                .finish(Duration::from_millis(30))
                .unwrap_err()
                .kind(),
            io::ErrorKind::TimedOut
        );
    }
}
