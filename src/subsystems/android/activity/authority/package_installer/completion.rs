//! Complete a handoff only after distinguishing a closed installer from
//! a publication that has not reached the package catalogue yet.

use super::*;
use crate::platforms::fd_events::{Interest, poll_one};

/// The installer removes the stage on close. Failed enumeration is not
/// evidence of removal. Match the spelling accepted by `install_staged`.
fn stage_empty(path: &Path) -> io::Result<bool> {
    let entries = match std::fs::read_dir(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(true),
        other => other?,
    };
    for entry in entries {
        if Path::new(&entry?.file_name())
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("apk"))
        {
            return Ok(false);
        }
    }
    Ok(true)
}

/// A writer may have published after changed_packages took its snapshot,
/// then deleted the last staged APK. Leave the signal for the next event
/// turn, which must deliver the broadcast before finishing that session.
fn quiet(fd: std::os::fd::BorrowedFd<'_>) -> bool {
    let read = Interest { fd, read: true, write: false };
    poll_one(read, Some(std::time::Duration::ZERO))
        .is_ok_and(|ready| !ready.read && !ready.error && !ready.hangup && !ready.invalid)
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(in super::super) fn finish_installs(&mut self) {
        let Some(others) = &self.start.others else {
            return;
        };
        let mut ended = Vec::new();
        let mut cancellations = false;
        for (&id, session) in &self.installer.sessions {
            if !session.kept {
                continue;
            }
            let installed = session.digest.as_deref().is_some_and(|d| others.has_apk(d));
            if !installed {
                if !matches!(stage_empty(&session.staging), Ok(true)) {
                    continue;
                }
                cancellations = true;
            }
            ended.push((id, installed));
        }
        // Probe once after inspecting *all* stages. A pending change can
        // invalidate a negative lookup, but need not delay a known match.
        let stable = !cancellations || others.packages_signal().is_none_or(quiet);
        for (id, installed) in ended {
            if installed {
                self.end_session(id, STATUS_SUCCESS, None);
            } else if stable {
                self.end_session(id, STATUS_FAILURE_ABORTED, Some(REJECTED));
            }
        }
    }
}
