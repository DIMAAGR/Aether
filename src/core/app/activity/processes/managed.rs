//! Only the managed controller can ask for stdin, a poll or a stop.
use super::*;

/// Only the managed adapter owns the control protocol and stdin handoff.
pub(in crate::core::app::activity) struct ManagedWorker {
    pub(in super::super) worker: Worker,
    pub(in super::super) control: UnixStream,
    pub(in super::super) interactive: bool,
}

impl ManagedWorker {
    pub(in crate::core::app::activity) fn start(
        channel: &mut UnixStream,
        host: &visual_request::Hosted<'_>,
        store: &Path,
        installed: &File,
        app: AdmittedApp,
        sequence: u64,
        interactive: bool,
    ) -> io::Result<Self> {
        let (command, ()) = WorkerSpec {
            log: "activity-probe",
            logs: host.logs,
            store,
            installed,
            app,
            sequence,
            counter_text: host.counter_text,
            trace: host.decisions.trace,
            storage: None,
        }
        .command(|| Ok((stream(channel)?, stream(channel)?, ())))?;
        let (mut control, client) = UnixStream::pair()?;
        control.set_write_timeout(Some(Duration::from_secs(5)))?;
        let worker = command.spawn_observed(host.record)?;
        unix_rights::send_marked_file(channel.as_fd(), &File::from(OwnedFd::from(client)))?;
        control.write_all(&worker.child.0.id().to_le_bytes())?;
        Ok(Self {
            worker,
            control,
            interactive,
        })
    }

    pub(in crate::core::app::activity) fn id(&self) -> i32 {
        self.worker.child.0.id() as i32
    }

    pub(in crate::core::app::activity) fn supervise(mut self) -> io::Result<()> {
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
                b'T' => {
                    return self.worker.child.stop_reporting(
                        format_args!("visual worker sequence {}", self.worker.sequence),
                        |code| self.control.write_all(&code.to_le_bytes()),
                    );
                }
                _ => return Err(io::ErrorKind::InvalidData.into()),
            };
            if let Some(status) = status {
                let code = Running::reported_code(status);
                self.control.write_all(&code.to_le_bytes())?;
                return Err(io::Error::other(format!(
                    "visual worker sequence {}: {status}",
                    self.worker.sequence
                )));
            }
            self.control.write_all(&i32::MAX.to_le_bytes())?;
        }
    }
}
