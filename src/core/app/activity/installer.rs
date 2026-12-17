//! The private shell worker receives only its Binder client, package inputs
//! and an independent read-only property projection. No volume FD crosses.
use super::*;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Install,
    Prepare,
    Launch,
    Dispatch,
    Complete,
}
impl Step {
    fn signal(&mut self, op: u8) -> io::Result<u8> {
        let (next, byte) = match (*self, op) {
            (Self::Prepare, b'U') => (Self::Complete, 2),
            (Self::Launch, b'U') => (Self::Dispatch, 1),
            (Self::Dispatch, b'D') => (Self::Complete, 3),
            _ => return Err(io::ErrorKind::PermissionDenied.into()),
        };
        *self = next;
        Ok(byte)
    }
}

pub(super) struct Plan {
    dispatch: visual_request::DispatchGate,
    trace: bool,
    input: PathBuf,
    app: VisualFixture,
    step: Step,
}

impl Plan {
    pub(super) fn new(
        dispatch: visual_request::DispatchGate,
        phase: &Phase,
        client: &Path,
        digest: &str,
        trace: bool,
    ) -> io::Result<Self> {
        let app = VisualFixture::from_digest(digest).ok_or(io::ErrorKind::InvalidInput)?;
        let mut input = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/differential/framework-probe/direct/client");
        let step = match phase {
            Phase::Install => {
                input = client
                    .parent()
                    .ok_or(io::ErrorKind::InvalidInput)?
                    .to_owned();
                Step::Install
            }
            Phase::Prepare => Step::Prepare,
            Phase::Preview(_, Some(launch)) if launch.entry.app == app => Step::Launch,
            _ => return Err(io::ErrorKind::PermissionDenied.into()),
        };
        Ok(Self {
            dispatch,
            trace,
            input,
            app,
            step,
        })
    }

    pub(super) fn bind(
        self,
        logs: &Path,
        endpoint: UnixStream,
        control: UnixStream,
    ) -> io::Result<Client> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let direct = self.step != Step::Install;
        let (signer, component) = catalog::Entry::pins(self.app)?;
        let framework = PROFILE
            .lines()
            .find_map(|line| line.strip_prefix("--framework-assets "))
            .ok_or(io::ErrorKind::InvalidData)?;
        let mut command = Command::new(std::env::current_exe()?);
        let fd = process::inherit_private_fd(&mut command, endpoint.into());
        let native = cfg!(feature = "native-launch-client") && self.step == Step::Launch;
        command.current_dir(root).env_clear().stdin(Stdio::piped());
        if native {
            command
                .args(["__hosted", "launch-client"])
                .arg(fd.to_string())
                .arg(self.app.digest());
        } else {
            command
                .args([
                    "__hosted",
                    "linux-launch",
                    "dex-high-heap",
                    "--no-trace",
                    "framework",
                ])
                .arg(root.join(framework))
                .arg(if direct {
                    "launch-activity"
                } else {
                    "install-activity"
                })
                .env(
                    "AETHER_TEST_ANDROID_SNAPSHOT",
                    logs.join("installer-session"),
                )
                .env("AETHER_TEST_MANAGED_BINDER_CONTEXT_FD", fd.to_string())
                .env(
                    "AETHER_TEST_LAUNCH_MODE",
                    if direct { "direct" } else { "hosted" },
                )
                .env("AETHER_TEST_ACTIVITY_INPUT", self.input)
                .env(
                    "AETHER_TEST_ACTIVITY_HASH",
                    if direct { signer } else { self.app.digest() },
                );
            if direct {
                command.env("AETHER_TEST_VISUAL_DIGEST", self.app.digest());
            }
        }
        Ok(Client {
            dispatch: self.dispatch,
            native,
            trace: self.trace,
            command,
            component,
            step: self.step,
            control,
            logs: logs.into(),
        })
    }
}

pub(super) struct Client {
    dispatch: visual_request::DispatchGate,
    native: bool,
    trace: bool,
    command: Command,
    component: &'static str,
    step: Step,
    control: UnixStream,
    logs: PathBuf,
}

impl Client {
    pub(super) fn serve(self) -> io::Result<()> {
        let Self {
            dispatch,
            native,
            trace,
            mut command,
            component,
            mut step,
            mut control,
            logs,
        } = self;
        let mut op = [0];
        control.read_exact(&mut op)?;
        if op[0] != b'C' {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        control.set_write_timeout(Some(Duration::from_secs(5)))?;
        if !native {
            snapshot::create(&logs, snapshot::Role::Installer)?;
        }
        command
            .stdout(log(&logs, "installer.stdout")?)
            .stderr(log(&logs, "installer.stderr")?);
        let mut child = Running(command.spawn()?);
        drop(command);
        let mut input = child.0.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
        if step != Step::Install && !native {
            if component.is_empty()
                || component.len() > 512
                || !component.is_ascii()
                || component.contains('\0')
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let mut frame = (component.len() as u16).to_be_bytes().to_vec();
            frame.extend_from_slice(component.as_bytes());
            frame.push(if step == Step::Prepare { 2 } else { 1 });
            input.write_all(&frame)?;
        }
        control.write_all(&child.0.id().to_le_bytes())?;
        loop {
            control.read_exact(&mut op)?;
            let status = match op[0] {
                b'P' => child.0.try_wait()?,
                b'W' => {
                    process::wait_for_exit(&mut child.0, Duration::from_secs(60), [], |_, _| {})?
                }
                b'U' | b'D' => {
                    let byte = step.signal(op[0])?;
                    if trace {
                        child_sample::record(
                            &logs,
                            &mut child,
                            if op[0] == b'U' {
                                "worker.installer.before_unlock"
                            } else {
                                "worker.installer.before_dispatch"
                            },
                        )?;
                    }
                    if op[0] == b'D' {
                        dispatch.forward(&mut input, byte)?;
                    } else {
                        input.write_all(&[byte])?;
                    }
                    control.write_all(b"+")?;
                    continue;
                }
                _ => return Err(io::ErrorKind::PermissionDenied.into()),
            };
            if let Some(status) = status {
                let result = status
                    .code()
                    .unwrap_or_else(|| -status.signal().unwrap_or(1));
                control.write_all(&result.to_le_bytes())?;
                return if status.success() && matches!(step, Step::Install | Step::Complete) {
                    Ok(())
                } else {
                    Err(io::Error::other(format!("installer {step:?}: {status}")))
                };
            }
            if op[0] != b'P' {
                return Err(io::ErrorKind::TimedOut.into());
            }
            control.write_all(&i32::MAX.to_le_bytes())?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn control_order_alone_cannot_release_dispatch_to_child() -> io::Result<()> {
        use std::os::unix::fs::DirBuilderExt;
        for ops in [b"CD".as_slice(), b"CUD", b"CUU", b"CU"] {
            let mut id = [0; 16];
            process::entropy(&mut id)?;
            let logs = std::env::temp_dir().join(format!("shell-{:032x}", u128::from_ne_bytes(id)));
            fs::DirBuilder::new().mode(0o700).create(&logs)?;
            let (control, mut adapter) = UnixStream::pair()?;
            let mut command = Command::new("/bin/dd");
            command
                .args(["bs=1", "count=2"])
                .env_clear()
                .stdin(Stdio::piped());
            let client = Client {
                dispatch: Default::default(),
                native: true,
                trace: false,
                command,
                component: "unused",
                step: Step::Launch,
                control,
                logs: logs.clone(),
            };
            adapter.write_all(ops)?;
            adapter.shutdown(std::net::Shutdown::Write)?;
            let error = client.serve().unwrap_err();
            let mut replies = Vec::new();
            adapter.read_to_end(&mut replies)?;
            assert_eq!(replies.len(), if ops == b"CD" { 4 } else { 5 });
            assert_eq!(
                error.kind(),
                if ops == b"CU" {
                    io::ErrorKind::UnexpectedEof
                } else {
                    io::ErrorKind::PermissionDenied
                }
            );
            let bytes = fs::read(logs.join("installer.stdout"))?;
            assert!(bytes.is_empty() || bytes == [1]);
            fs::remove_dir_all(logs)?;
        }
        Ok(())
    }

    #[test]
    fn provisioning_has_no_dispatch_and_unlock_cannot_repeat() {
        for mut step in [Step::Install, Step::Prepare, Step::Launch] {
            assert!(step.signal(b'D').is_err());
            let start = step;
            match start {
                Step::Install => assert!(step.signal(b'U').is_err()),
                Step::Prepare => assert_eq!(step.signal(b'U').unwrap(), 2),
                Step::Launch => assert_eq!(step.signal(b'U').unwrap(), 1),
                _ => unreachable!(),
            }
            assert!(step.signal(b'U').is_err());
            if start == Step::Launch {
                assert_eq!(step.signal(b'D').unwrap(), 3)
            }
            assert!(step.signal(b'D').is_err());
        }
    }
}
