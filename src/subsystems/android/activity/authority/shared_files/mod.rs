//! Files that the app shares through the Mac.
//!
//! r1 grants the receiver the reading of each URI in `EXTRA_STREAM`, and the
//! receiver calls `openFile` on the provider of the app. Here the authority is
//! that receiver. It copies what the provider opens to a private folder, and
//! only the picker of the Mac, which the user operates, or the program that
//! shows the file takes it from there.

use crate::core::constants::android::provider::OPEN_FILE;
use crate::core::constants::units::GIB;
use acquisition::visible;

use super::*;
mod acquisition;
mod staging;
#[cfg(test)]
use acquisition::last_segment;

use std::{
    fs::{DirBuilder, OpenOptions, Permissions},
    io::Write,
    os::unix::fs::{DirBuilderExt, FileExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    time::Duration,
};

use crate::core::constants::android::interfaces::CONTENT_PROVIDER as PROVIDER;
/// `IActivityManager.checkUriPermission`, Android 15 r1.
const CHECK_URI_PERMISSION: u32 = 53;
const READ: i32 = 1;
/// The receiver of the grant, as the system.
use crate::core::constants::android::identity::SYSTEM_UID;
const MAX_FILES: usize = 32;

const MAX_BYTES: u64 = GIB;
const FOLDER: &str = "aether-share-";
/// By then whoever received the files has its own copy.
const KEEP: Duration = Duration::from_secs(24 * 60 * 60);

/// The copies. They go away unless the window took them.
pub(super) struct Folder {
    path: PathBuf,
    taken: bool,
}

#[cfg(test)]
mod tests;
