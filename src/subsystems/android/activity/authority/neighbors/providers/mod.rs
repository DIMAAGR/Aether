//! Content providers of other installed apps, on both sides (AET-200).
//!
//! `getContentProvider` answers at once with a holder that has no provider,
//! as r1 does while the process of the provider starts. The app waits by
//! itself for `notifyContentProviderPublishStatus`.
use super::*;
use crate::android::package::parcel_info::{PathPermission, ProviderInfo};

mod acquisition;
mod dispatch;
mod paths;
pub(super) use paths::authority_of;
pub(in super::super) use paths::names;

pub(in super::super) const NOTIFY_PUBLISHED: u32 = 58;
const REF_PROVIDER: u32 = 32;
const CHECK_URI: u32 = 53;
const GRANT_URI: u32 = 56;
const REVOKE_URI: u32 = 57;
pub(in super::super) const REMOVE_PROVIDER: u32 = 71;
const UNSTABLE_DIED: u32 = 137;
/// The connections an app has to providers of others.
const FIRST_LINK_NODE: u64 = 1 << 35;

const MODES: i32 = provider::READ | provider::WRITE;
const PREFIX: i32 = 0x80;
use crate::core::constants::android::intent::GRANT_PERSISTABLE_URI_PERMISSION as PERSISTABLE;
const MAX_WANTED: usize = 256;
const MAX_LEASES: usize = 1024;
const MAX_GRANTS: usize = 1024;

/// The provider of an authority, in an app that this one sees.
pub(crate) struct OtherProvider {
    pub(crate) package: String,
    pub(crate) uid: u32,
    pub(crate) info: ProviderInfo,
    /// Why the manifest does not let this app in.
    pub(crate) refusal: Option<String>,
}

/// A provider that this app uses.
pub(super) struct Wanted {
    id: u32,
    authority: String,
    info: ProviderInfo,
    pub(super) provider: Option<u32>,
    /// The threads that wait for it.
    waiting: Vec<u32>,
    stable: i32,
    unstable: i32,
    /// The other app ended before it answered, and was brought back.
    again: bool,
}

/// A provider of this app that another app uses, by the session that asked.
pub(super) struct Lease {
    pub(super) session: u32,
    id: u32,
}

/// `Context.grantUriPermission`, until the session ends.
struct Grant {
    package: String,
    uri: String,
    modes: i32,
    prefix: bool,
}

#[derive(Default)]
pub(super) struct Providers {
    pub(super) issued: u32,
    pub(super) leases: Vec<Lease>,
    grants: Vec<Grant>,
    /// What other apps asked before this one was ready.
    pub(super) early: Vec<(u32, u32, u32, String)>,
}

pub(in super::super) fn answers(code: u32) -> bool {
    matches!(
        code,
        REF_PROVIDER | CHECK_URI | GRANT_URI | REVOKE_URI | UNSTABLE_DIED
    )
}

/// Whether the node is the connection to a provider of another app.
pub(in super::super) fn is_link(node: u64) -> bool {
    (FIRST_LINK_NODE..FIRST_LINK_NODE << 1).contains(&node)
}
