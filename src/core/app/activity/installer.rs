//! The private shell worker receives only its Binder client, package inputs
//! and an independent read-only property projection. No volume FD crosses.
use super::*;
use std::{
    io::{Seek, SeekFrom},
    path::PathBuf,
    process::ChildStdin,
    sync::{Arc, Mutex, OnceLock, Weak},
};

const DENIED: io::ErrorKind = io::ErrorKind::PermissionDenied;

struct Shell {
    child: Running,
    input: ChildStdin,
    output: Option<File>,
    package: &'static str,
    component: &'static str,
    signed: bool,
    finished: Option<std::sync::mpsc::Sender<()>>,
    step: Step,
    trace: bool,
    logs: PathBuf,
}

// Only the installer owns the shell. A disconnected supervisor cannot
// leave a queued dispatch or transfer the pipe to the adapter.
#[derive(Default, Clone)]
pub(in crate::core::app::activity) struct DispatchGate(Arc<OnceLock<Weak<Mutex<Shell>>>>);

impl DispatchGate {
    fn arm(&self, shell: &Arc<Mutex<Shell>>) -> io::Result<()> {
        self.0.set(Arc::downgrade(shell)).map_err(|_| DENIED.into())
    }

    pub(super) fn preflight(&self) -> io::Result<()> {
        let live = self.0.get().and_then(Weak::upgrade).ok_or(DENIED)?;
        let mut shell = live.lock().map_err(|_| DENIED)?;
        if shell.signed || !matches!(shell.step, Step::Launch | Step::Prepare) {
            return Err(DENIED.into());
        }
        let pid = shell.child.0.id();
        readiness::resolved(
            shell.output.as_mut().ok_or(DENIED)?,
            pid,
            b"direct: signed component waiting for user",
        )?;
        if shell.child.0.try_wait()?.is_some() {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        shell.signed = true;
        Ok(())
    }

    // Only the managed supervisor can call this after it observes the
    // ordered server milestones. Neither U nor R is an adapter command.
    pub(super) fn unlock(&self) -> io::Result<()> {
        let live = self.0.get().and_then(Weak::upgrade).ok_or(DENIED)?;
        let mut guard = live.lock().map_err(|_| DENIED)?;
        let Shell {
            child,
            input,
            step,
            output,
            package,
            component,
            signed,
            trace,
            logs,
            ..
        } = &mut *guard;
        if !std::mem::take(signed) {
            return Err(DENIED.into());
        }
        let mut file = output.take().ok_or(DENIED)?;
        let mut next = std::mem::replace(step, Step::Consumed);
        let byte = next.signal(b'U')?;
        if child.0.try_wait()?.is_some() {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        if *trace {
            child_sample::record(logs, child, "worker.installer.before_unlock")?;
        }
        file.seek(SeekFrom::End(0))?;
        input.write_all(&[byte])?;
        if next == Step::Dispatch {
            let marker = format!(
                "PackageManager resolved {} uid=10009",
                crate::android::admission::short_component(package, component)
            );
            readiness::resolved(&mut file, child.0.id(), marker.as_bytes())?;
            if child.0.try_wait()?.is_some() {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
        }
        *step = next;
        Ok(())
    }

    pub(in crate::core::app::activity) fn send(
        &self,
        verify: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<std::sync::mpsc::Receiver<()>> {
        let live = self.0.get().and_then(Weak::upgrade).ok_or(DENIED)?;
        let mut guard = live.lock().map_err(|_| DENIED)?;
        let Shell {
            child,
            input,
            step,
            trace,
            logs,
            ..
        } = &mut *guard;
        let byte = step.signal(b'D')?;
        if child.0.try_wait()?.is_some() {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        verify()?;
        if *trace {
            child_sample::mark(logs, "core.visual.dispatch")?;
            child_sample::record(logs, child, "worker.installer.before_dispatch")?;
        }
        input.write_all(&[byte])?;
        *step = Step::Complete;
        let (sender, receiver) = std::sync::mpsc::channel();
        guard.finished = Some(sender);
        Ok(receiver)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Install,
    Prepare,
    Launch,
    Dispatch,
    Consumed,
    Complete,
}
impl Step {
    fn signal(&mut self, op: u8) -> io::Result<u8> {
        let (next, byte) = match (*self, op) {
            (Self::Prepare, b'U') => (Self::Complete, 2),
            (Self::Launch, b'U') => (Self::Dispatch, 1),
            (Self::Dispatch, b'D') => (Self::Consumed, 3),
            _ => return Err(io::ErrorKind::PermissionDenied.into()),
        };
        *self = next;
        Ok(byte)
    }
}

pub(super) struct Plan {
    dispatch: DispatchGate,
    trace: bool,
    input: PathBuf,
    app: AdmittedApp,
    step: Step,
}

impl Plan {
    pub(super) fn new(
        dispatch: DispatchGate,
        phase: &Phase,
        client: &Path,
        digest: &str,
        trace: bool,
    ) -> io::Result<Self> {
        let app = AdmittedApp::from_digest(digest).ok_or(io::ErrorKind::InvalidInput)?;
        let mut input =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("essentials/framework/direct/client");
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
        let mut command = crate::platforms::process::sealed(std::env::current_exe()?);
        let fd = process::inherit_private_fd(&mut command, endpoint.into());
        let native = self.step == Step::Launch && !cfg!(feature = "art-launch-client");
        command.current_dir(root).env_clear().stdin(Stdio::piped());
        if native {
            command
                .args(["__hosted", "launch-client"])
                .arg(fd.to_string())
                .arg(self.app.digest());
            #[cfg(feature = "counter-audit")]
            if let Some(fault) = std::env::var_os("AETHER_TEST_CLIENT_FAULT") {
                command.env("AETHER_TEST_CLIENT_FAULT", fault);
            }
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
            if self.trace {
                command.env("AETHER_TEST_ARTIFACT_IO", "1");
            }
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
            package: self.app.package(),
            step: self.step,
            control,
            logs: logs.into(),
        })
    }
}

pub(super) struct Client {
    dispatch: DispatchGate,
    native: bool,
    trace: bool,
    command: Command,
    component: &'static str,
    package: &'static str,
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
            package,
            step,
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
        let output = log(&logs, "installer.stdout")?;
        let reader = (step != Step::Install)
            .then(|| log_reader(&logs, "installer.stdout", &output))
            .transpose()?;
        command
            .stdout(output)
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
        let pid = child.0.id();
        let shell = Arc::new(Mutex::new(Shell {
            child,
            input,
            output: reader,
            package,
            component,
            signed: false,
            finished: None,
            step,
            trace,
            logs,
        }));
        if step != Step::Install {
            dispatch.arm(&shell)?;
        }
        control.write_all(&pid.to_le_bytes())?;
        loop {
            // Never hold this lock across the wait for the next adapter request.
            control.read_exact(&mut op)?;
            let mut guard = shell.lock().map_err(|_| DENIED)?;
            let Shell {
                child,
                step,
                finished,
                trace,
                logs,
                ..
            } = &mut *guard;
            let status = match op[0] {
                b'P' => child.0.try_wait()?,
                b'W' if matches!(*step, Step::Install | Step::Complete) => {
                    process::wait_for_exit(&mut child.0, Duration::from_secs(60), [], |_, _| {})?
                }
                _ => return Err(DENIED.into()),
            };
            if let Some(status) = status {
                let result = status
                    .code()
                    .unwrap_or_else(|| -status.signal().unwrap_or(1));
                if let Some(done) = finished.take() {
                    if *trace {
                        child_sample::record(logs, child, "shell.wait.end")?;
                    }
                    if status.success() {
                        done.send(()).map_err(|_| io::ErrorKind::BrokenPipe)?;
                    }
                }
                control.write_all(&result.to_le_bytes())?;
                return if status.success() && matches!(*step, Step::Install | Step::Complete) {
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
        for ops in [b"CD".as_slice(), b"CU", b"CR", b"CW"] {
            let mut id = [0; 16];
            process::entropy(&mut id)?;
            let logs = std::env::temp_dir().join(format!("shell-{:032x}", u128::from_ne_bytes(id)));
            fs::DirBuilder::new().mode(0o700).create(&logs)?;
            let (control, mut adapter) = UnixStream::pair()?;
            let mut command = crate::platforms::process::sealed("/bin/dd");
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
                package: "pkg",
                step: Step::Launch,
                control,
                logs: logs.clone(),
            };
            adapter.write_all(ops)?;
            adapter.shutdown(std::net::Shutdown::Write)?;
            let error = client.serve().unwrap_err();
            let mut replies = Vec::new();
            adapter.read_to_end(&mut replies)?;
            assert_eq!(replies.len(), 4);
            assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
            let bytes = fs::read(logs.join("installer.stdout"))?;
            assert!(bytes.is_empty());
            fs::remove_dir_all(logs)?;
        }
        Ok(())
    }

    #[test]
    fn resolution_precedes_one_core_dispatch_and_requires_live_supervision() -> io::Result<()> {
        use std::os::unix::fs::DirBuilderExt;
        for fault in [
            "ok",
            "reject",
            "owner",
            "cancel",
            "external",
            "early_wait",
            "uid",
            "class",
            "prefix",
            "partial",
            "exit",
            "stale",
        ] {
            let mut id = [0; 16];
            process::entropy(&mut id)?;
            let logs =
                std::env::temp_dir().join(format!("resolve-{:032x}", u128::from_ne_bytes(id)));
            fs::DirBuilder::new().mode(0o700).create(&logs)?;
            let (control, mut adapter) = UnixStream::pair()?;
            adapter.set_read_timeout(Some(Duration::from_secs(5)))?;
            let dispatch = DispatchGate::default();
            let marker = "PackageManager resolved pkg/Activity uid=10009";
            let mut command = crate::platforms::process::sealed("/bin/sh");
            command
                .current_dir(&logs)
                .env_clear()
                .stdin(Stdio::piped())
                .args([
                    "-c",
                    r#"
                if [ "$1" = stale ]; then printf '%s\n' "$2"; fi
                printf 'direct: signed component waiting for user\n'
                /bin/dd bs=1 count=1 of=unlock 2>/dev/null
                case "$1" in
                  uid) printf 'PackageManager resolved pkg/Activity uid=10010\n'; exit 1;;
                  class) printf 'PackageManager resolved pkg/Other uid=10009\n'; exit 1;;
                  prefix) printf 'wrong %s\n' "$2"; exit 1;;
                  partial) printf '%s' "$2"; exit 1;;
                  stale) exit 1;;
                  exit) printf '%s\n' "$2"; exit 1;;
                esac
                printf '%s\n' "$2"
                if [ "$1" = reject ]; then
                    /bin/dd bs=1 count=1 of=dispatch 2>/dev/null
                    exit 1
                fi
                # On cancellation the supervisor must reap the reader itself.
                exec /bin/dd bs=1 count=1 of=dispatch 2>/dev/null
            "#,
                    "fixture",
                    fault,
                    marker,
                ]);
            let client = Client {
                dispatch: dispatch.clone(),
                native: true,
                trace: false,
                command,
                component: "Activity",
                package: "pkg",
                step: Step::Launch,
                control,
                logs: logs.clone(),
            };
            let thread = std::thread::spawn(move || client.serve());
            adapter.write_all(b"C")?;
            let mut raw = [0; 4];
            adapter.read_exact(&mut raw)?;
            assert!(dispatch.send(|| Ok(())).is_err());
            assert!(dispatch.unlock().is_err());
            dispatch.preflight()?;
            assert!(dispatch.preflight().is_err());
            let confirmed = dispatch.unlock().is_ok();
            assert!(dispatch.unlock().is_err());
            if matches!(fault, "uid" | "class" | "prefix" | "partial" | "stale") {
                assert!(!confirmed, "{fault}");
            } else if fault != "exit" {
                assert!(confirmed, "{fault}");
                assert_eq!(fs::read(logs.join("unlock"))?, [1]);
                assert!(
                    !logs.join("dispatch").exists()
                        || fs::metadata(logs.join("dispatch"))?.len() == 0
                );
                match fault {
                    "ok" | "reject" => {
                        let done = dispatch.send(|| Ok(()))?;
                        assert!(matches!(
                            done.try_recv(),
                            Err(std::sync::mpsc::TryRecvError::Empty)
                        ));
                        assert!(dispatch.send(|| Ok(())).is_err());
                        adapter.write_all(b"W")?;
                        adapter.read_exact(&mut raw)?;
                        if fault == "ok" {
                            assert_eq!(raw, [0; 4]);
                            done.recv_timeout(Duration::from_secs(1)).unwrap();
                        } else {
                            assert_eq!(i32::from_le_bytes(raw), 1);
                            assert_eq!(
                                done.recv_timeout(Duration::from_secs(1)),
                                Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
                            );
                        }
                        assert!(done.try_recv().is_err());
                    }
                    "owner" => {
                        assert!(dispatch.send(|| Err(DENIED.into())).is_err());
                        assert!(dispatch.send(|| Ok(())).is_err());
                    }
                    "external" => adapter.write_all(b"D")?,
                    "early_wait" => adapter.write_all(b"W")?,
                    _ => (),
                }
            } else if confirmed {
                adapter.write_all(b"W")?;
            }
            drop(adapter);
            let result = thread.join().unwrap();
            assert_eq!(result.is_ok(), fault == "ok", "{fault}");
            assert!(dispatch.send(|| Ok(())).is_err());
            let bytes = fs::read(logs.join("dispatch")).or_else(|e| {
                if e.kind() == io::ErrorKind::NotFound {
                    Ok(vec![])
                } else {
                    Err(e)
                }
            })?;
            assert_eq!(
                bytes,
                if matches!(fault, "ok" | "reject") {
                    vec![3]
                } else {
                    vec![]
                },
                "{fault}"
            );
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
