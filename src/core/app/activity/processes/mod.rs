//! A worker owns one child and sequence. The app_worker facade alone can
//! construct raw guards for its protocol tests. Clients use launch plans.
use super::*;

mod companions;
mod direct;
mod initial;
mod managed;
mod profile;

use companions::{Companions, grant_neighbor_code, grant_network};
pub(in crate::core::app::activity) use direct::{DirectLaunch, OpeningChannels, start_service};
pub(in crate::core::app::activity) use initial::{InitialActivity, VisualProfile};
pub(in crate::core::app::activity) use managed::ManagedWorker;
#[cfg(test)]
pub(super) use profile::profile as test_profile;
pub(in crate::core::app::activity) use profile::{SharedStorage, hosted_base};

// The admitted launch inputs are independent of who supplies the endpoints.
struct WorkerSpec<'a> {
    /// The prefix of what the process prints.
    log: &'a str,
    logs: &'a Path,
    store: &'a Path,
    installed: &'a File,
    app: AdmittedApp,
    sequence: u64,
    counter_text: bool,
    trace: bool,
    storage: Option<&'a SharedStorage>,
}

/// Same pair and order as ProcessList.startProcessLocked and the guest
/// clock_gettime paths. Presentation and wall time do not enter.
fn start_millis() -> io::Result<(i64, i64)> {
    let millis = |clock| {
        let (seconds, nanos) = process::clock_time(clock)?;
        crate::core::foundation::time::clock_millis(seconds, nanos)
    };
    let uptime = millis(process::Clock::Monotonic)?;
    Ok((millis(process::Clock::BootTime)?, uptime))
}

/// The footprint an app may reach, in megabytes: half of this Mac. Java alone
/// is bounded by the runtime; this also bounds native code. A test can only
/// ask for less.
fn memory_limit() -> io::Result<u32> {
    let limit = (crate::platforms::memory_pressure::physical_memory()? / 2).max(2048);
    let asked = std::env::var("AETHER_APP_MEMORY_MB")
        .ok()
        .and_then(|value| value.parse().ok());
    Ok(asked.map_or(limit, |asked: u32| asked.clamp(256, limit)))
}

pub(super) fn killed(peak: u64, limit: Option<u32>) -> String {
    match limit {
        Some(limit) if peak.saturating_add(16) >= u64::from(limit) => {
            format!("{KILLED} ao passar do limite de {limit} MB de memória")
        }
        _ => format!("{KILLED} com SIGKILL, com pico de {peak} MB de memória"),
    }
}

// Consumed on spawn. The identity and sequence come from the same spec as
// the inherited channels and command environment.
pub(super) struct PreparedWorker {
    pub(super) command: Command,
    pub(super) app: AdmittedApp,
    pub(super) sequence: u64,
}

impl PreparedWorker {
    #[cfg(test)]
    pub(super) fn spawn(self) -> io::Result<Worker> {
        self.spawn_observed(None)
    }
    fn spawn_observed(mut self, record: Option<&Record>) -> io::Result<Worker> {
        let before = record.map(|_| uptime_ns()).transpose()?;
        let limit_mb = memory_limit()?;
        process::limit_memory(&mut self.command, limit_mb)?;
        let child = self.command.spawn().map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("visual worker {}: {error}", self.app.package()),
            )
        })?;

        let mut child = Running(child);
        if let (Some(record), Some(before)) = (record, before) {
            record.spawned(before, &mut child.0)?;
        }
        Ok(Worker {
            sequence: self.sequence,
            limit_mb: Some(limit_mb),
            child,
        })
    }
}

pub(super) struct Worker {
    pub(super) sequence: u64,
    /// Limit passed to the host at spawn. A test child can be unbounded.
    pub(super) limit_mb: Option<u32>,
    pub(super) child: Running,
}

impl Worker {
    pub(super) fn require_live(&mut self) -> io::Result<()> {
        if let Some(status) = self.child.try_wait()? {
            return Err(io::Error::new(
                io::ErrorKind::NotConnected,
                format!("visual worker exited: {status}"),
            ));
        }
        Ok(())
    }

    // A companion needs only the release byte. Borrow the writer until the
    // handoff succeeds and consume it even if the supervisor refuses.
    pub(super) fn release_activity(
        &mut self,
        ready: impl FnOnce(BorrowedFd<'_>) -> io::Result<()>,
    ) -> io::Result<()> {
        self.require_live()?;
        let mut input = self.child.0.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
        ready(input.as_fd())?;
        input.write_all(&[RUN_ACTIVITY])
    }

    /// QuickCore owns the child through wait. The reference adapter has
    /// its own T command and cannot manufacture this drain confirmation.
    pub(super) fn stop_after_drain(
        &mut self,
        drained: crate::android::activity::authority::DrainedActivity,
    ) -> io::Result<()> {
        if !drained.matches(self.child.0.id(), self.sequence) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.child.stop("visual worker")
    }
}

impl Worker {
    pub(super) fn serve(
        mut self,
        mut start: Start,
        app: AdmittedApp,
        connect: impl FnOnce() -> io::Result<VisualHost>,
        compositor_timeout: Duration,
        drain_timeout: Duration,
        ready: impl FnOnce(u32, FinishRequest, File) -> io::Result<()>,
    ) -> io::Result<()> {
        let pid = self.child.0.id();
        if pid != start.pid
            || crate::core::contracts::activity::start_sequence(self.sequence)
                != Some(start.start_seq)
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.require_live()?;
        // The presenter keeps its own writer, even if the window will only
        // be shown later. Duplicate before ready can commit component use.
        let presenter_input = |input: BorrowedFd<'_>| input.try_clone_to_owned().map(File::from);
        let waits = if start.background {
            let mut input = self.child.0.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
            let copy = presenter_input(input.as_fd())?;
            start.wake = Some(Box::new(move || input.write_all(&[RUN_ACTIVITY])));
            Some(copy)
        } else {
            None
        };
        let drained = start.serve_visual(
            connect,
            app,
            compositor_timeout,
            drain_timeout,
            |finish| match waits {
                Some(input) => ready(pid, finish, input),
                None => self.release_activity(|input| ready(pid, finish, presenter_input(input)?)),
            },
        );
        match drained {
            Ok(drained) => self.stop_after_drain(drained),
            Err(error) => Err(self.explain(error)),
        }
    }

    /// The channels close when the app dies. Say so when macOS killed it, or
    /// when the app itself asked to end.
    pub(super) fn explain(&self, error: io::Error) -> io::Error {
        if error.kind() != io::ErrorKind::NotConnected {
            return error;
        }
        match process::ending(&self.child.0, Duration::from_secs(1)) {
            Some(process::Ending::Killed(Some(peak))) => {
                io::Error::new(error.kind(), killed(peak, self.limit_mb))
            }
            Some(process::Ending::Exited(0)) => io::Error::new(error.kind(), ENDED),
            _ => error,
        }
    }
}

/// Both invocations pass Binder and the leased data directory before any
/// mode-specific arguments. The caller owns admission and the reply channel.
pub(in crate::core::app::activity) fn installd_command(
    endpoint: UnixStream,
    data: File,
) -> io::Result<Command> {
    let mut command = crate::platforms::process::sealed(std::env::current_exe()?);
    command
        .env_clear()
        .current_dir(crate::platforms::runtime::root())
        .args(["__hosted", "installd"])
        .stdin(Stdio::null());
    process::inherit_adapter_endpoint(&mut command, endpoint);
    let fd = process::inherit_private_fd(&mut command, data.into());
    command.arg(fd.to_string());
    Ok(command)
}

#[test]
fn installd_prefix_preserves_endpoint_then_data_before_mode() -> io::Result<()> {
    use std::os::fd::AsRawFd;

    let (endpoint, _peer) = UnixStream::pair()?;
    let data = File::open(".")?;
    let binder_fd = endpoint.as_raw_fd().to_string();
    let data_fd = data.as_raw_fd().to_string();
    let command = installd_command(endpoint, data)?;
    assert_eq!(command.get_program(), std::env::current_exe()?.as_os_str());
    assert_eq!(
        command.get_current_dir(),
        Some(crate::platforms::runtime::root())
    );
    assert!(
        command
            .get_args()
            .eq(["__hosted", "installd", &binder_fd, &data_fd])
    );
    Ok(())
}
