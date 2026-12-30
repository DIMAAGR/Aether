//! Additional processes share the admitted code, never the first channel.
use super::*;

// Bound the local handoff like the direct Binder manager handshake.
// The activity attach deadline is separate.
const COMPANION_READY_TIMEOUT: Duration = Duration::from_secs(12);

/// What starts another process of an app that is already open. It has the
/// code, data and limits of the first one, and no channel in common with it.
pub(super) struct Companions {
    pub(super) arrivals: std::sync::mpsc::Sender<Arrival>,
    pub(super) logs: std::path::PathBuf,
    pub(super) store: std::path::PathBuf,
    pub(super) installed: File,
    pub(super) app: AdmittedApp,
    pub(super) storage: Option<SharedStorage>,
    pub(super) trace: bool,
    pub(super) network: bool,
    pub(super) code_server: Option<visual::neighbors::CodeServer>,
    /// They end with the session, or before it by themselves.
    pub(super) running: Vec<Worker>,
}

impl Companions {
    pub(super) fn start(&mut self, sequence: u64) -> io::Result<StartedProcess> {
        // Reap the ones that ended.
        self.running
            .retain_mut(|worker| worker.require_live().is_ok());
        let (server, client) = UnixStream::pair()?;
        // It draws no window, so nothing answers on this one.
        let (egl, _) = UnixStream::pair()?;
        let (mut prepared, ()) = WorkerSpec {
            log: &format!("companion-{sequence}"),
            logs: &self.logs,
            store: &self.store,
            installed: &self.installed,
            app: self.app,
            sequence,
            counter_text: false,
            trace: self.trace,
            storage: self.storage.as_ref(),
        }
        .command(|| Ok((client, egl, ())))?;
        prepared.command.env(WAIT_FOR_ACTIVITY, "1");
        if self.network {
            grant_network(&mut prepared.command)?;
        }
        if let Some(server) = &self.code_server {
            grant_neighbor_code(&mut prepared.command, server)?;
        }
        let (elapsed_millis, uptime_millis) = start_millis()?;
        let mut worker = timed_result("companion.spawn", 0, || prepared.spawn_observed(None))?;
        worker.require_live()?;
        timed_result("companion.binder", 0, || -> io::Result<()> {
            let (installed, ready) = std::sync::mpsc::sync_channel(0);
            self.arrivals
                .send(Arrival::Process(server, installed))
                .map_err(|_| io::ErrorKind::NotConnected)?;
            // Enqueueing alone does not guarantee a live reader. A rendezvous
            // also prevents a late receiver from accepting an abandoned channel.
            ready
                .recv_timeout(COMPANION_READY_TIMEOUT)
                .map_err(|error| match error {
                    std::sync::mpsc::RecvTimeoutError::Timeout => io::ErrorKind::TimedOut,
                    std::sync::mpsc::RecvTimeoutError::Disconnected => io::ErrorKind::NotConnected,
                })?;
            Ok(())
        })?;
        worker.release_activity(|_| Ok(()))?;
        let pid = worker.child.0.id();
        self.running.push(worker);
        Ok(StartedProcess {
            pid,
            elapsed_millis,
            uptime_millis,
        })
    }
}

/// Each process of the app has its own channel, which ends with it.
pub(super) fn grant_network(command: &mut Command) -> io::Result<()> {
    let (app, own) = UnixStream::pair()?;
    crate::android::netd::serve_app(own)?;
    let fd = process::inherit_private_fd(command, app.into());
    command.env("AETHER_APP_NETWORK_FD", fd.to_string());
    Ok(())
}

pub(super) fn grant_neighbor_code(
    command: &mut Command,
    server: &visual::neighbors::CodeServer,
) -> io::Result<()> {
    let (app, own) = UnixStream::pair()?;
    server.serve(own)?;
    let fd = process::inherit_private_fd(command, app.into());
    command.env("AETHER_APP_PACKAGES_FD", fd.to_string());
    Ok(())
}
