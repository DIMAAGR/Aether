//! Own an installed session from admission through confirmed withdrawal.
//! The caller retains the volume lease while the direct broker runs.
use super::{
    AdmittedApp, LaunchLogs, package_cache, system_profile, visual_request, volume, workspace,
};
use crate::android::{package, permissions::decisions::Decisions};
use crate::core::constants::logs as log_files;
use crate::core::constants::session as session_files;
use crate::platforms::{session_control::SessionControl, stages};
use std::{
    io::{self, Write},
    path::Path,
    time::Duration,
};

mod binding;
mod settings;
pub(super) use settings::{SessionSettings, clock_millis, uptime_millis};

pub(super) struct Installed<'a> {
    #[cfg(feature = "telemetry")]
    pub(super) generation: Option<[u8; 16]>,
    pub(super) fresh: Option<volume::SettingsTables>,
    pub(super) lease: &'a volume::Lease,
    pub(super) owner: [u8; 16],
    pub(super) store: &'a Path,
    pub(super) hold: super::Window<'a>,
    /// What the user answered about the runtime permissions (AET-182).
    pub(super) choices: (Decisions, crate::android::activity::authority::UserChoices),
    pub(super) control: SessionControl,
    /// The directory that this session has locked.
    pub(super) directory: &'a std::fs::File,
    /// The volume of the installed app, not of an environment.
    pub(super) container: bool,
}

/// A launch plan is not a first use. Only the authorized release of the
/// visual worker may commit its pending transition.
pub(super) struct ComponentUse<'a> {
    lease: &'a volume::Lease,
    owner: [u8; 16],
    app: AdmittedApp,
    expected: package::settings::LaunchState,
}

impl ComponentUse<'_> {
    pub(super) fn commit(self, store: &Path) -> io::Result<()> {
        self.lease.binding.checked(store)?;
        let code = visual_request::InstalledCode::acquire(&self.lease.root, self.app)?;
        code.check_path(&self.lease.root, &self.expected.package.code_path)?;
        code.verify_dispatch_target(store, &self.lease.root, &self.owner)?;
        package_cache::component_used(self.lease, self.owner, self.app, &self.expected)
    }
}

/// Start with the admitted package and the platform registry. A reviewed
/// launcher is not a grant to invent an app id or reuse SystemServer state.
/// `bytes` must be the ones whose hash the caller matched to `app.digest()`.
pub(super) fn quickcore(
    app: AdmittedApp,
    bytes: impl std::ops::Deref<Target = [u8]>,
    preverified: Option<package::Outline>,
    logs: LaunchLogs,
    installed: Installed<'_>,
) -> io::Result<bool> {
    let Installed {
        #[cfg(feature = "telemetry")]
        generation,
        lease,
        owner,
        store,
        hold,
        ..
    } = installed;
    let (launch, component_use, control) =
        binding::prepare(app, bytes, preverified, logs, installed)?;
    if matches!(logs, LaunchLogs::Full | LaunchLogs::Terminal) {
        launch.log_plan();
    }
    stages::mark(session_files::QUICKCORE_PLAN);
    let root = workspace()?;
    #[cfg(feature = "telemetry")]
    let (dest, _) = match generation {
        Some(id) => super::session_destination(&root, id),
        None => super::session_path(&root)?,
    };
    #[cfg(not(feature = "telemetry"))]
    let (dest, _) = super::session_path(&root)?;
    let trace = logs == LaunchLogs::Full;
    let _rotation = super::diagnostics::Rotation(trace);
    let scratch = if trace {
        println!("evidência {}", dest.display());
        None
    } else {
        Some(super::diagnostics::Scratch::new(&dest)?)
    };
    let work = scratch
        .as_ref()
        .map_or(dest.as_path(), |(s, _)| s.work.as_path());
    use super::binder_domain::direct::{Session, presenter};
    if let Some(r) = hold.record() {
        r.services()?;
    }
    let session = Session {
        measure: hold.record().is_some(),
        component_use,
        store,
        logs: work,
        trace,
        compositor_timeout: Duration::from_secs(12),
        drain_timeout: Duration::from_secs(12),
    };
    let result = match hold {
        super::Window::Background => presenter::attend(launch, session, control),
        _ => presenter::show(launch, session, hold, control),
    };
    // show has joined the scoped broker and presenter and dropped all
    // worker guards, including on error. Only now may the suite move logs.
    if trace && work.is_dir() {
        // A staging failure can precede creation of the activation stream.
        if result.is_err() && !work.join(log_files::ACTIVATION).try_exists()? {
            super::binder_domain::log(work, log_files::ACTIVATION)?;
        }
        super::binder_domain::child_sample::mark(work, session_files::CORE_COLLECTED)?;
    }
    let result = result.and_then(|()| {
        if let Some(r) = hold.record() {
            r.collect(work, log_files::STARTUP)?;
        }
        lease.binding.checked(store)?;
        super::verify_owner(store, &lease.root, &owner)
    });
    if let Some((scratch, mut host)) = scratch {
        if let Err(e) = &result {
            writeln!(host, "quickcore · {e}")?;
        }
        scratch.finish(&dest, logs, result.is_ok())?;
    }
    result.map(|()| true)
}
