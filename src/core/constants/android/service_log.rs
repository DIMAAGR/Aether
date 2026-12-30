//! Diagnósticos fixos dos serviços Android, incluindo a quebra de linha.

pub(crate) const STORAGED_EMPTY_HISTORY: &[u8] = b"storaged: loaded empty CE history for user 0\n";
pub(crate) const STORAGED_USER_STARTED: &[u8] = b"storaged: started user 0\n";

pub(crate) const NETD_ACTIVE: &[u8] = b"netd control: active\n";
pub(crate) const NETD_DENYLIST_UNCHANGED: &[u8] =
    b"netd: initial denylist unchanged, no IP grants\n";

pub(crate) const DNS_ABSENT: &[u8] = b"dnsresolver: absent\n";
pub(crate) const DNS_ALIVE: &[u8] = b"dnsresolver: alive\n";

pub(crate) const VOLD_MONITOR: &[u8] = b"vold: monitor\n";
pub(crate) const VOLD_STORAGE_RETIRED: &[u8] = b"vold: application storage retired before replay\n";
pub(crate) const VOLD_RESET_USERS: &[u8] = b"vold: reset user inventory, no volumes\n";
pub(crate) const VOLD_USER_STARTED: &[u8] = b"vold: started user 0\n";
pub(crate) const VOLD_USER_RESTORED: &[u8] = b"vold: restored user 0 after keyguard replay\n";
pub(crate) const VOLD_CE_PROTECTION: &[u8] =
    b"vold: setCeStorageProtection user 0, Android FBE absent\n";
pub(crate) const VOLD_CE_PREPARED: &[u8] =
    b"vold: prepareUserStorage internal CE user 0, layout verified\n";
pub(crate) const VOLD_COMMIT_NO_CHECKPOINT: &[u8] =
    b"vold: commitChanges without active checkpoint\n";
pub(crate) const VOLD_TRIM_FINISHED: &[u8] = b"vold: fstrim finished without block targets\n";
pub(crate) const VOLD_LISTENER_DIED: &[u8] = b"vold: listener died\n";
pub(crate) const VOLD_NEEDS_CHECKPOINT: &[u8] = b"vold: needsCheckpoint true\n";
pub(crate) const VOLD_NO_CHECKPOINT: &[u8] = b"vold: needsCheckpoint false\n";
