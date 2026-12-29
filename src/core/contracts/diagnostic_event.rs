//! Closed names for child counter snapshots in activation.jsonl. These
//! observations also exist without the optional telemetry collector.
use std::fmt;

pub(crate) enum ArtdPhase {
    Started,
    BeforeCleanup,
    KillRequestedReaped,
    AlreadyExitedReaped,
}

pub(crate) enum ChildEvent {
    InstallerBeforeUnlock,
    InstallerBeforeDispatch,
    ShellWaitEnd,
    ManagedStarted,
    ServerPreflight,
    Artd(u32, ArtdPhase),
    InstalldStop,
    ProviderStop,
    GatekeeperStop,
    KeystoreStop,
    VoldStop,
}

impl ChildEvent {
    /// Only the five supervised services sampled on termination have labels.
    /// Pending owns the service name, independently of its diagnostic label.
    pub(crate) fn before_stop(service: &str) -> Option<Self> {
        Some(match service {
            "installd" => Self::InstalldStop,
            "provider" => Self::ProviderStop,
            "gatekeeper" => Self::GatekeeperStop,
            "keystore" => Self::KeystoreStop,
            "vold" => Self::VoldStop,
            _ => return None,
        })
    }
}

// Write directly into the record. Only decimal generation digits vary.
impl fmt::Display for ChildEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InstallerBeforeUnlock => "worker.installer.before_unlock",
            Self::InstallerBeforeDispatch => "worker.installer.before_dispatch",
            Self::ShellWaitEnd => "shell.wait.end",
            Self::ManagedStarted => "worker.managed.started",
            Self::ServerPreflight => "reuse.server.preflight",
            Self::InstalldStop => "worker.installd.before_stop",
            Self::ProviderStop => "worker.provider.before_stop",
            Self::GatekeeperStop => "worker.gatekeeper.before_stop",
            Self::KeystoreStop => "worker.keystore.before_stop",
            Self::VoldStop => "worker.vold.before_stop",
            Self::Artd(generation, phase) => {
                let suffix = match phase {
                    ArtdPhase::Started => "started",
                    ArtdPhase::BeforeCleanup => "before_cleanup",
                    ArtdPhase::KillRequestedReaped => "kill_requested.reaped",
                    ArtdPhase::AlreadyExitedReaped => "already_exited.reaped",
                };
                return write!(f, "worker.artd-{generation}.{suffix}");
            }
        })
    }
}
