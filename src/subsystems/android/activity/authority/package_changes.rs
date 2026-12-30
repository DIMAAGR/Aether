//! What an open session hears when the user installs, updates or removes an
//! app: the broadcasts of r1 and the end of the sessions of a store.
use crate::core::constants::android::intent as intent_keys;
use super::*;
use crate::android::binder::bundle::{self, PrivateExtras, Reply};

use crate::core::constants::android::intent::ACTION_PACKAGE_ADDED as ADDED;
use crate::core::constants::android::intent::ACTION_PACKAGE_REPLACED as REPLACED;
use crate::core::constants::android::intent::ACTION_PACKAGE_REMOVED as REMOVED;
use crate::core::constants::android::intent::ACTION_PACKAGE_FULLY_REMOVED as FULLY_REMOVED;
/// What `BroadcastHelper` sends here.
pub(super) const ACTIONS: [&str; 4] = [ADDED, REPLACED, REMOVED, FULLY_REMOVED];
/// `FLAG_RECEIVER_REGISTERED_ONLY_BEFORE_BOOT` and, as no manifest receiver
/// of a current app gets these, `FLAG_RECEIVER_REGISTERED_ONLY`.
const FLAGS: i32 = 0x4400_0000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Change {
    Added,
    Updated,
    Removed,
}

/// Another app that this one sees and that is not as it was.
#[derive(Clone, Debug)]
pub(crate) struct ChangedPackage {
    pub(crate) package: String,
    pub(crate) uid: u32,
    pub(crate) change: Change,
}

fn intent(action: &str, changed: &ChangedPackage) -> io::Result<Intent> {
    let mut entries = vec![
        (
            intent_keys::EXTRA_UID,
            Reply::Integer(changed.uid as i32),
        ),
        (intent_keys::EXTRA_USER_HANDLE, Reply::Integer(0)),
    ];
    if changed.change == Change::Updated {
        entries.push((intent_keys::EXTRA_REPLACING, Reply::Boolean(true)));
    }
    if [REMOVED, FULLY_REMOVED].contains(&action) {
        let gone = changed.change == Change::Removed;
        entries.push((intent_keys::EXTRA_DATA_REMOVED, Reply::Boolean(gone)));
        entries.push((
            intent_keys::EXTRA_REMOVED_FOR_ALL_USERS,
            Reply::Boolean(gone),
        ));
    }
    let mut extras = Writer::default();
    bundle::write(&mut extras, entries);
    Ok(Intent {
        action: Some(action.into()),
        flags: FLAGS,
        uri: Some((1, format!("package:{}", changed.package))),
        extras: PrivateExtras::read(&mut Reader::new(&extras.bytes))?,
        ..Default::default()
    })
}

impl<A: App> ActivityAuthority<'_, A> {
    /// Follows the installed apps while somebody here waits for one.
    pub(super) fn attend_packages(&mut self) {
        let waited = self.installer.awaited();
        let wanted = !waited.is_empty() || self.broadcasts.listens(&ACTIONS);
        let Some(others) = &mut self.start.others else {
            return;
        };
        let changes = match others.changed_packages(wanted.then_some(waited.as_slice())) {
            Ok(changes) => changes,
            Err(error) => {
                eprintln!("packages: changes not followed: {error}");
                return;
            }
        };
        for changed in &changes {
            let actions: &[&str] = match changed.change {
                Change::Added => &[ADDED],
                Change::Updated => &[REMOVED, ADDED, REPLACED],
                Change::Removed => &[REMOVED, FULLY_REMOVED],
            };
            for action in actions {
                let sent = (intent(action, changed).map_err(|e| unanswered(e.to_string())))
                    .and_then(|intent| self.deliver_broadcast(&intent, &[], &[]));
                if let Err(Refusal::Exception(_, reason)) = sent {
                    eprintln!("packages: {reason}");
                }
            }
        }
        self.finish_installs();
    }
}
