use super::*;

impl Session {
    pub(super) fn belongs_to(&self, package: &str) -> bool {
        self.installer_package == package
    }
}

// Absence and foreign ownership must remain indistinguishable to the caller.
fn unknown(id: i32) -> Refusal {
    Refusal::Exception(EX_SECURITY, format!("Unknown session {id}"))
}

/// Preserve the borrow returned by the map. The mutable path must not look
/// the ID up again after authorizing it, or clone the owning package.
fn owned<S: std::ops::Deref<Target = Session>>(
    session: Option<S>,
    package: &str,
    id: i32,
) -> Result<S, Refusal> {
    session
        .filter(|s| s.belongs_to(package))
        .ok_or_else(|| unknown(id))
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(super) fn own_session(&self, id: i32) -> Result<&Session, Refusal> {
        owned(
            self.installer.sessions.get(&id),
            &self.start.bind.package_name,
            id,
        )
    }

    pub(super) fn own_session_mut(&mut self, id: i32) -> Result<&mut Session, Refusal> {
        owned(
            self.installer.sessions.get_mut(&id),
            &self.start.bind.package_name,
            id,
        )
    }

    pub(super) fn abandon_session(&mut self, id: i32) -> Result<(), Refusal> {
        use std::collections::btree_map::Entry;
        // Consume the checked entry before either callback can observe it.
        match self.installer.sessions.entry(id) {
            Entry::Occupied(entry) if entry.get().belongs_to(&self.start.bind.package_name) => {
                drop(entry.remove());
            }
            _ => return Err(unknown(id)),
        }
        self.installer
            .notify(self.app, ON_SESSION_ACTIVE_CHANGED, |w| {
                w.i32(id).i32(0);
            });
        self.installer.notify(self.app, ON_SESSION_FINISHED, |w| {
            w.i32(id).i32(0);
        });
        Ok(())
    }
}
