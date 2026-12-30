use super::*;

impl PackageAuthority {
    /// The apps to look for before `call` is answered.
    pub(crate) fn unknown(&self, call: &Call<'_>) -> Vec<Subject> {
        let mut subjects = named(call).unwrap_or_default();
        let known = |package: &Installed, subject: &Subject| match subject {
            Subject::Name(name) => package.manifest.package == *name,
            Subject::Uid(uid) => package.state.app_id as u32 == *uid,
            Subject::Authority(authority) => {
                app_info::provider_class(&package.manifest, authority).is_ok_and(|c| c.is_some())
            }
            Subject::All => false,
        };
        subjects.retain(|subject| {
            !matches!(subject, Subject::Name(name) if name != PLATFORM
                && SYSTEM_PACKAGE_NAMES.contains(&name.as_str()))
                && !self.everyone().any(|package| known(package, subject))
        });
        subjects
    }

    pub(crate) fn admit(&mut self, other: Other) {
        if let Some(existing) = self
            .others
            .iter_mut()
            .find(|item| item.installed.manifest.package == other.installed.manifest.package)
        {
            *existing = other;
        } else {
            self.others.push(other);
        }
    }

    pub(in super::super) fn everyone(&self) -> impl Iterator<Item = &Installed> {
        (self.packages.iter()).chain(self.others.iter().map(|other| &other.installed))
    }

    pub(in super::super) fn other(&self, uid: u32, name: &str) -> Option<&Other> {
        (self.others.iter())
            .find(|other| other.installed.manifest.package == name)
            .filter(|_| self.packages.iter().any(|p| p.state.app_id as u32 == uid))
    }

    /// The caller's own package, or another one that it sees.
    pub(in super::super) fn seen(&self, uid: u32, name: &str) -> Result<&Installed, Refusal> {
        match self.other(uid, name) {
            Some(other) => Ok(&other.installed),
            None => self.own(uid, name),
        }
    }

    pub(super) fn named_app(&self, uid: u32, name: &str) -> Result<Named<'_>, Refusal> {
        if self.absent(uid, name) {
            return Ok(Named::Absent);
        }
        if name == PLATFORM {
            return Ok(Named::Platform);
        }
        self.seen(uid, name).map(Named::App)
    }

    /// An app that this session does not know may be one of the system.
    pub(super) fn app_of(&self, caller: u32, uid: u32) -> Result<Named<'_>, Refusal> {
        use crate::core::constants::android::identity::SYSTEM_UID;
        if uid == SYSTEM_UID {
            return Ok(Named::Platform);
        }
        (self.everyone())
            .find(|package| package.state.app_id as u32 == uid)
            .filter(|_| caller >= FIRST_APPLICATION_UID)
            .map(Named::App)
            .ok_or_else(|| unanswered(format!("uid {uid}")))
    }
}
