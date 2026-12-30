//! Documents and text that the user hands over through the Mac.
//!
//! r1 answers `ACTION_OPEN_DOCUMENT`, `ACTION_GET_CONTENT` and
//! `ACTION_CREATE_DOCUMENT` with DocumentsUI and the provider of the volume.
//! Here the native panels choose the file, and this provider serves only what
//! they chose. The app sees an opaque URI and never a path of the host.
//! `UriGrantsManager` keeps the grants the app asked to persist.

use crate::core::constants::android::activity::RESULT_OK;

use super::{
    cursor::{Cursors, Row},
    handoff::{START_ABORTED, START_INTENT_NOT_RESOLVED},
    provider::*,
    *,
};
use crate::android::{activity::transaction::ActivityResult, intent::HostRequest};
use crate::platforms::{table_query::Value, window_actions::Panel};
use std::{
    fs::OpenOptions,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

mod permissions;
mod picker;
mod protocol;

/// Right below the facades, away from the Activity tokens.
pub(super) const PROVIDER_NODE: u64 = FIRST_FACADE_NODE - 2;
pub(super) const AUTHORITY: &str = "aether.documents";
const PREFIX: &str = "content://aether.documents/document/";
const GRANTS: &str = facades::URI_GRANTS;

// IUriGrantsManager.
const TAKE_PERSISTABLE: u32 = 1;
const RELEASE_PERSISTABLE: u32 = 2;
const GET_PERMISSIONS: u32 = 6;

use crate::core::constants::android::intent::GRANT_PERSISTABLE_URI_PERMISSION as PERSISTABLE;
const MAX_DOCUMENTS: usize = 128;

pub(crate) type SaveGrants = Box<dyn Fn(&[u8]) -> io::Result<()> + Send>;

#[derive(Clone, Debug, PartialEq)]
struct Document {
    id: String,
    path: PathBuf,
    /// What the panel granted for this session.
    modes: i32,
    persistable: bool,
    persisted: i32,
    since: i64,
}

/// The documents of one application, on the host side only.
#[derive(Default)]
pub(crate) struct Documents {
    entries: Vec<Document>,
    save: Option<SaveGrants>,
    /// Who waits for the panel on screen.
    asking: Option<(Token, i32, Asked)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Asked {
    Open,
    Content,
    Create,
}

#[cfg(test)]
mod tests;
