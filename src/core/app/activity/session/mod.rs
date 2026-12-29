//! The lease, selected regime and generation belong to one opening. The
//! command and the Binder evaluator must share the same staged grants.
use super::*;

mod adapter;
pub(super) mod assets;
mod collection;

pub(super) use adapter::{Diagnostic, execute};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Launch {
    #[cfg(feature = "telemetry")]
    pub(super) generation: Option<[u8; 16]>,
    pub(super) entry: catalog::Entry,
    pub(super) marks: Option<(i64, i64)>,
    pub(super) regime: Regime,
}

#[derive(PartialEq)]
pub(super) enum Phase<'a> {
    Install,
    Prepare,
    Open,
    Preview(Option<Window<'a>>, Option<Launch>),
}

// Borrow the original launch and its marks throughout preparation, admission
// and collection. No child can extend a borrow past this call.
struct Session<'a> {
    store: &'a Path,
    client: &'a Path,
    digest: &'a str,
    phase: &'a Phase<'a>,
    logging: LaunchLogs,
    lease: Option<&'a volume::Lease>,
    logs: &'a Path,
    record: Option<&'a Record>,
    hosted: bool,
    regime: Regime,
}

impl Session<'_> {
    // The adapter writes into scratch for filtered diagnostics. All stages
    // must inspect that same tree before collection retires its owner.
    fn work<'a>(&'a self, scratch: Option<&'a diagnostics::Scratch>) -> &'a Path {
        scratch.map_or(self.logs, |s| &s.work)
    }
}

pub(super) fn session(
    workspace: &Path,
    store: &Path,
    client: &Path,
    digest: &str,
    phase: Phase,
    logging: LaunchLogs,
    lease: Option<&volume::Lease>,
) -> io::Result<bool> {
    let record = match phase {
        Phase::Preview(Some(window), _) => window.record(),
        _ => None,
    };
    let checkout = crate::platforms::runtime::root();
    let (logs, generation) = match &phase {
        #[cfg(feature = "telemetry")]
        Phase::Preview(
            _,
            Some(Launch {
                generation: Some(id),
                ..
            }),
        ) => session_destination(workspace, *id),
        _ => session_path(workspace)?,
    };
    let _rotation = diagnostics::Rotation(logging == LaunchLogs::Full);
    // Only the public visual launch uses the prebuilt host. The diagnostic
    // activity command retains its own instrumentation and negative cohort.
    let hosted = digest != APK && !matches!(phase, Phase::Preview(_, None));
    if hosted != lease.is_some() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    // AET-169 B4: the single regime decision of the session composition.
    let regime = match &phase {
        Phase::Preview(_, Some(launch)) => launch.regime,
        _ => Regime::default(),
    };
    if !regime.uses_system_server() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "QuickCore não usa o adaptador do SystemServer",
        ));
    }

    let session = Session {
        store,
        client,
        digest,
        phase: &phase,
        logging,
        lease,
        logs: &logs,
        record,
        hosted,
        regime,
    };
    let adapter::Prepared {
        command,
        observations,
        scratch,
        setup_grant,
        admission,
        audit,
    } = adapter::prepare(&session, checkout, generation)?;
    let session_logs = session.work(scratch.as_ref());
    let mut projection = None;
    let evaluator = if let Some(lease) = lease {
        let decisions = visual_request::Decisions {
            trace: logging == LaunchLogs::Full,
            setup: setup_grant,
            ..Default::default()
        };
        snapshot::create(session_logs, snapshot::Role::System)?;
        let defer = matches!(phase, Phase::Prepare | Phase::Preview(_, Some(_)));
        let deferred = reuse::measure(decisions.trace, session_logs, "system", || {
            system_profile::stage(session_logs, defer)
        })?;
        let apex = reuse::measure(decisions.trace, session_logs, "apex", || {
            role_apex::stage(session_logs)
        })?;
        let manifest = boot_files::stage(session_logs, &phase)?;
        if defer {
            decisions.bind_packages(package_cache::Pending::new(
                session_logs,
                deferred,
                manifest,
            )?)?;
        }
        let evaluator = binder_policy::Evaluator::prepare(
            &phase,
            scratch.as_ref(),
            &command,
            client,
            digest,
            decisions.clone(),
        )?;
        // Visual admission must see the same grants as the Binder evaluator.
        projection = Some((apex, decisions));
        Some((lease.binding, evaluator))
    } else {
        None
    };

    let running = collection::spawn(&session, session_logs, command, observations, evaluator)?;
    // No early return after spawn. Admission owns the stream and closes it
    // before the wait, including when sending the catalog entry failed.
    let authorized = adapter::authorize(
        &session,
        session_logs,
        admission,
        projection.as_ref(),
        audit,
    );
    collection::collect(&session, running, authorized, scratch)
}
