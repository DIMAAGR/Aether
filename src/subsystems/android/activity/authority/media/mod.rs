//! `MediaStore` over the shared storage.
//!
//! r1 keeps an index of the volume in a database and repairs it with scans.
//! Here the folder is the only source: each request reads it again, so a file
//! put there by the Finder needs no scan. The identity of a row is the file
//! number that the volume of the Mac keeps when a file is renamed.
//!
//! An app sees every row with the access to all files, and otherwise only the
//! types it may read. The rows it may not see never reach its SQL.
use super::{
    cursor::{Cursors, Row},
    provider::*,
    *,
};
use crate::android::binder::bundle::{self, Extra, PrivateExtras, java_hash};
use crate::platforms::{
    private_files,
    table_query::{self, Failure, Kind, Value},
};

mod cursor;
mod inventory;
mod query;
use cursor::row;
use inventory::{downloaded, scan};
use query::target;

mod observed;
pub(super) use observed::Observed;

pub(super) const PROVIDER_NODE: u64 = FIRST_FACADE_NODE - 3;
pub(super) const AUTHORITY: &str = "media";
use crate::core::constants::android::storage::EMULATED_ROOT as ROOT;
const VOLUME: &str = "external_primary";
const MAX_ROWS: usize = 100_000;
const MAX_DEPTH: usize = 32;

const TYPE_NONE: i64 = 0;
const TYPE_IMAGE: i64 = 1;
const TYPE_AUDIO: i64 = 2;
const TYPE_VIDEO: i64 = 3;
const TYPE_DOCUMENT: i64 = 6;

/// What the app may read, by permission.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Access {
    pub(super) all: bool,
    pub(super) images: bool,
    pub(super) video: bool,
    pub(super) audio: bool,
}

/// One file or directory of the volume.
#[derive(Debug)]
struct Item {
    id: i64,
    parent: i64,
    /// Below [`ROOT`], with no slash at either end.
    path: String,
    size: i64,
    modified: i64,
    added: i64,
    /// Null for a directory, as in r1.
    media: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Collection {
    Files,
    Images,
    Video,
    Audio,
    Downloads,
}

/// The columns with a value here.
const COLUMNS: [(&str, Kind); 23] = [
    ("_id", Kind::Integer),
    ("_user_id", Kind::Integer),
    ("parent", Kind::Integer),
    ("volume_name", Kind::Text),
    ("_data", Kind::Text),
    ("_display_name", Kind::Text),
    ("title", Kind::Text),
    ("relative_path", Kind::Text),
    ("bucket_id", Kind::Integer),
    ("bucket_display_name", Kind::Text),
    ("mime_type", Kind::Text),
    ("media_type", Kind::Integer),
    ("format", Kind::Integer),
    ("_size", Kind::Integer),
    ("date_added", Kind::Integer),
    ("date_modified", Kind::Integer),
    ("is_download", Kind::Integer),
    ("is_drm", Kind::Integer),
    ("is_pending", Kind::Integer),
    ("is_trashed", Kind::Integer),
    ("is_favorite", Kind::Integer),
    ("generation_added", Kind::Integer),
    ("generation_modified", Kind::Integer),
];

/// What only the contents of the file, or a database, would tell.
const UNKNOWN: [&str; 28] = [
    "owner_package_name",
    "date_expires",
    "datetaken",
    "width",
    "height",
    "resolution",
    "orientation",
    "duration",
    "bitrate",
    "capture_framerate",
    "num_tracks",
    "artist",
    "album",
    "album_artist",
    "author",
    "composer",
    "writer",
    "genre",
    "year",
    "compilation",
    "disc_number",
    "cd_track_number",
    "xmp",
    "instance_id",
    "document_id",
    "original_document_id",
    "group_id",
    "group_key",
];

struct Target {
    /// The internal volume holds nothing of the user.
    empty: bool,
    collection: Collection,
    id: Option<i64>,
}

/// The arguments of `ContentResolver` that select rows.
#[derive(Debug, Default)]
struct Selection {
    clause: Option<String>,
    arguments: Vec<Value>,
    group: Option<String>,
    having: Option<String>,
    order: Option<String>,
    limit: Option<String>,
}

/// `MediaProvider.sMutableColumns` that a row of a file has.
const MUTABLE: [&str; 10] = [
    "_data",
    "relative_path",
    "_display_name",
    "is_pending",
    "is_trashed",
    "is_favorite",
    "mime_type",
    "media_type",
    "bookmark",
    "tags",
];

/// The app is not told why.
fn failed(error: io::Error) -> Refusal {
    eprintln!("media: the shared storage was not read: {error}");
    Refusal::Exception(EX_ILLEGAL_STATE, "the shared storage was not read".into())
}

fn missing() -> Refusal {
    Refusal::Exception(DB_FILE_NOT_FOUND, "No item at the given URI".into())
}

pub(super) struct Media {
    /// The directory that the app knows as [`ROOT`].
    pub(super) root: Option<File>,
    pub(super) access: Access,
}

#[cfg(test)]
mod tests;
