//! Own the adapter and its monitors from spawn through terminal evidence.
//! Drop the command before admission so the parent keeps no remote endpoints.
use super::*;
use std::thread::JoinHandle;

pub(super) struct Running {
    worker: std::process::Child,
    monitors: Option<[JoinHandle<io::Result<()>>; 3]>,
}

pub(super) fn spawn(
    session: &Session<'_>,
    session_logs: &Path,
    mut command: Command,
    observations: Option<[UnixStream; 3]>,
    evaluator: Option<(volume::Binding, binder_policy::Evaluator)>,
) -> io::Result<Running> {
    let Session {
        store,
        lease,
        record,
        ..
    } = *session;
    let hosted = match (observations, evaluator) {
        (Some(channels), Some(policy)) => Some((channels, policy)),
        (None, None) => None,
        _ => return Err(io::ErrorKind::InvalidData.into()),
    };
    if let Some(lease) = lease {
        lease.binding.checked(store)?;
    }
    if let Some(r) = record {
        r.services()?;
    }
    let worker = command.spawn()?;
    drop(command);
    let monitors = hosted.map(|([control, ui, installer], (binding, evaluator))| {
        let logs = session_logs.to_owned();
        let store = store.to_owned();
        [
            std::thread::spawn(move || evaluator.supervise(control, &logs, &store, binding)),
            std::thread::spawn(move || readiness::serve(ui)),
            std::thread::spawn(move || readiness::serve(installer)),
        ]
    });
    Ok(Running { worker, monitors })
}

pub(super) fn collect(
    session: &Session<'_>,
    running: Running,
    authorized: io::Result<visual_request::VisualOutcome>,
    scratch: Option<diagnostics::Scratch>,
) -> io::Result<bool> {
    let Session {
        store,
        phase,
        digest,
        logging,
        lease,
        logs,
        record,
        hosted,
        regime,
        ..
    } = *session;
    let Running {
        mut worker,
        monitors,
    } = running;
    let monitors = monitors.into_iter().flatten();
    let session_logs = session.work(scratch.as_ref());
    // A manifest write failure must not detach the monitors or retire their
    // scratch directory while the adapter is still winding down.
    let published = if hosted {
        let manifest = match phase {
            Phase::Preview(_, Some(launch)) => regime.visual_manifest(launch.entry.app),
            _ => regime.manifest(),
        };
        fs::write(session_logs.join("regime.json"), manifest)
    } else {
        Ok(())
    };
    let result = match worker.wait() {
        Ok(status) => status,
        // Without an exit status the channels may still be open. Do not
        // claim collection or hide the earlier publication error.
        Err(error) => return Err(published.err().unwrap_or(error)),
    };
    let mut observed = Ok(());
    for monitor in monitors {
        let outcome = monitor
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("session monitor failed")));
        observed = observed.and(outcome);
    }
    // A failed adapter leaves cleanup to the Core guards. Every monitor has
    // joined and reaped its children, so the Core states the terminal event.
    let collected = result.success() && observed.is_ok();
    let terminal = if hosted
        && logging == LaunchLogs::Full
        && !(collected && authorized.is_ok() && published.is_ok())
        && session_logs.join("activation.jsonl").is_file()
    {
        binder_domain::child_sample::mark(session_logs, "session.core.collected")
    } else {
        Ok(())
    };
    published.and(terminal)?;
    // The Core's own proof of PackageManager's record of the admitted app,
    // after every writer exited and before the session logs are retired.
    let recorded = match AdmittedApp::from_digest(digest) {
        Some(app) if hosted && collected => package_list::verify(session_logs, app),
        _ => Ok(()),
    };
    // A failed observation invalidates the sample but must still reach
    // terminal/filtered diagnostics before the transient directory is dropped.
    let recorded = recorded.and_then(|()| {
        if let Some(r) = record
            && collected
        {
            diagnostics::check_managed(session_logs)?;
            r.collect(session_logs, "authority.stdout")?;
        }
        Ok(())
    });
    if let Some(scratch) = scratch {
        scratch.finish(logs, logging, collected && recorded.is_ok())?;
    }
    recorded?;
    observed?;
    if let Some(lease) = lease {
        lease.binding.checked(store)?;
    }
    Ok(authorized? == visual_request::VisualOutcome::Complete && result.success())
}
