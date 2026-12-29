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

mod observed;
pub(super) use observed::Observed;

pub(super) const PROVIDER_NODE: u64 = FIRST_FACADE_NODE - 3;
pub(super) const AUTHORITY: &str = "media";
const ROOT: &str = "/storage/emulated/0";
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

impl Access {
    fn sees(self, item: &Item) -> bool {
        self.all
            || match item.media {
                Some(TYPE_IMAGE) => self.images,
                Some(TYPE_VIDEO) => self.video,
                Some(TYPE_AUDIO) => self.audio,
                _ => false,
            }
    }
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

impl Item {
    fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or_default()
    }

    fn folder(&self) -> &str {
        self.path.rsplit_once('/').map_or("", |(folder, _)| folder)
    }

    fn kind(&self) -> Option<&'static str> {
        self.media.map(|_| mime(std::path::Path::new(&self.path)))
    }

    fn uri(&self) -> String {
        let collection = match self.media {
            Some(TYPE_IMAGE) => "images/media",
            Some(TYPE_VIDEO) => "video/media",
            Some(TYPE_AUDIO) => "audio/media",
            _ => "file",
        };
        format!("content://media/{VOLUME}/{collection}/{}", self.id)
    }
}

fn media_type(kind: &str) -> i64 {
    match kind.split('/').next() {
        Some("image") => TYPE_IMAGE,
        Some("video") => TYPE_VIDEO,
        Some("audio") => TYPE_AUDIO,
        Some("text") => TYPE_DOCUMENT,
        _ if kind == "application/pdf" => TYPE_DOCUMENT,
        _ => TYPE_NONE,
    }
}

/// `ModernMediaScanner` leaves out what belongs to one app, and gives no type
/// to what is hidden.
fn scan(root: &File) -> io::Result<Vec<Item>> {
    let mut found = Vec::new();
    let status = root.metadata()?;
    let id = std::os::unix::fs::MetadataExt::ino(&status) as i64;
    visit(root, "", id, false, 0, &mut found)?;
    Ok(found)
}

fn visit(
    directory: &File,
    path: &str,
    parent: i64,
    hidden: bool,
    depth: usize,
    found: &mut Vec<Item>,
) -> io::Result<()> {
    let mut entries = private_files::entries(directory)?;
    entries.sort();
    let hidden = hidden || entries.iter().any(|(name, _)| name == b".nomedia");
    for (name, _) in entries {
        // Whatever leaves during the walk is no longer a row.
        let (Ok(status), Ok(name)) = (
            private_files::status_of(directory, &name),
            String::from_utf8(name),
        ) else {
            continue;
        };
        let below = if path.is_empty() {
            name.clone()
        } else {
            format!("{path}/{name}")
        };
        let is_directory = match status.st_mode & libc::S_IFMT {
            libc::S_IFDIR => true,
            libc::S_IFREG => false,
            _ => continue,
        };
        if matches!(below.as_str(), "Android/data" | "Android/obb") {
            continue;
        }
        if found.len() == MAX_ROWS {
            return Err(io::Error::other("more files than the index holds"));
        }
        let hidden = hidden || name.starts_with('.');
        let id = status.st_ino as i64;
        found.push(Item {
            id,
            parent,
            size: status.st_size,
            modified: status.st_mtime,
            added: status.st_birthtime,
            media: (!is_directory).then(|| {
                if hidden {
                    TYPE_NONE
                } else {
                    media_type(mime(std::path::Path::new(&name)))
                }
            }),
            path: below.clone(),
        });
        if is_directory && depth < MAX_DEPTH {
            match private_files::open_directory(directory, name.as_bytes()) {
                Ok(child) => visit(&child, &below, id, hidden, depth + 1, found)?,
                Err(error) => eprintln!("media: a directory was not read: {error}"),
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Collection {
    Files,
    Images,
    Video,
    Audio,
    Downloads,
}

impl Collection {
    fn holds(self, item: &Item) -> bool {
        match self {
            Self::Files => true,
            Self::Images => item.media == Some(TYPE_IMAGE),
            Self::Video => item.media == Some(TYPE_VIDEO),
            Self::Audio => item.media == Some(TYPE_AUDIO),
            Self::Downloads => item.media.is_some() && downloaded(item),
        }
    }

    /// `MediaStore.*.CONTENT_TYPE`.
    fn kind(self) -> Option<&'static str> {
        Some(match self {
            Self::Files => return None,
            Self::Images => "vnd.android.cursor.dir/image",
            Self::Video => "vnd.android.cursor.dir/video",
            Self::Audio => "vnd.android.cursor.dir/audio",
            Self::Downloads => "vnd.android.cursor.dir/download",
        })
    }

    /// Null columns that only this collection declares.
    fn extras(self) -> &'static [&'static str] {
        match self {
            Self::Images => &[
                "description",
                "picasa_id",
                "latitude",
                "longitude",
                "f_number",
                "iso",
                "exposure_time",
                "scene_capture_type",
                "mini_thumb_magic",
                "isprivate",
            ],
            Self::Video => &[
                "description",
                "language",
                "latitude",
                "longitude",
                "color_transfer",
                "color_standard",
                "color_range",
                "tags",
                "category",
                "bookmark",
                "mini_thumb_magic",
                "isprivate",
            ],
            Self::Downloads => &["description", "download_uri", "referer_uri"],
            Self::Files | Self::Audio => &[],
        }
    }
}

fn downloaded(item: &Item) -> bool {
    let folder = item.path.split('/').next().unwrap_or_default();
    folder.eq_ignore_ascii_case("Download") && item.path.len() > folder.len()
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

fn row(item: &Item, extras: usize) -> Row {
    let text = |text: &str| Value::Text(text.into());
    let file = item.media.is_some();
    let or_null = |value: Value| if file { value } else { Value::Null };
    let name = item.name();
    let folder = item.folder();
    // Directories have no title or bucket. Do not compute discarded values.
    let (title, bucket_id, bucket_name) = if file {
        let title = match name.rsplit_once('.') {
            Some((title, _)) if !title.is_empty() => title,
            _ => name,
        };
        let bucket = if folder.is_empty() {
            ROOT.into()
        } else {
            format!("{ROOT}/{folder}")
        };
        (
            text(title),
            Value::Integer(java_hash(&bucket.to_lowercase()).into()),
            text(bucket.rsplit('/').next().unwrap_or_default()),
        )
    } else {
        (Value::Null, Value::Null, Value::Null)
    };
    // MtpConstants, by the group of the type.
    let format = match item.media {
        None => 0x3001,
        Some(TYPE_IMAGE) => 0x3800,
        Some(TYPE_AUDIO) => 0xb900,
        Some(TYPE_VIDEO) => 0xb980,
        Some(_) => 0x3000,
    };
    let width = COLUMNS.len() + UNKNOWN.len() + extras;
    let mut row = Vec::with_capacity(width);
    row.extend([
        Value::Integer(item.id),
        Value::Integer(0),
        Value::Integer(item.parent),
        text(VOLUME),
        Value::Text(format!("{ROOT}/{}", item.path)),
        text(name),
        title,
        Value::Text(format!("{folder}/")),
        bucket_id,
        bucket_name,
        item.kind().map_or(Value::Null, text),
        item.media.map_or(Value::Null, Value::Integer),
        Value::Integer(format),
        or_null(Value::Integer(item.size)),
        or_null(Value::Integer(item.added)),
        Value::Integer(item.modified),
        Value::Integer((file && downloaded(item)).into()),
        or_null(Value::Integer(0)),
    ]);
    row.resize(COLUMNS.len(), Value::Integer(0));
    row.resize(width, Value::Null);
    row
}

struct Target {
    /// The internal volume holds nothing of the user.
    empty: bool,
    collection: Collection,
    id: Option<i64>,
}

fn target(uri: &str) -> Result<Target, Refusal> {
    let unknown = || {
        Refusal::Exception(
            DB_ILLEGAL_ARGUMENT,
            "Unknown or unsupported URL".to_string(),
        )
    };
    let path = (uri.strip_prefix("content://media/")).ok_or_else(unknown)?;
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let mut parts = path.trim_end_matches('/').split('/');
    let empty = match parts.next() {
        Some("external" | VOLUME) => false,
        Some("internal") => true,
        volume => {
            return Err(Refusal::Exception(
                DB_ILLEGAL_ARGUMENT,
                format!("Volume {} not found", volume.unwrap_or("null")),
            ));
        }
    };
    let collection = match (parts.next(), parts.clone().next()) {
        (Some("file"), _) => Collection::Files,
        (Some("downloads"), _) => Collection::Downloads,
        (Some(group @ ("images" | "video" | "audio")), Some("media")) => {
            parts.next();
            match group {
                "images" => Collection::Images,
                "video" => Collection::Video,
                _ => Collection::Audio,
            }
        }
        _ => return Err(unknown()),
    };
    let id = (parts.next())
        .map(|id| id.parse().map_err(|_| unknown()))
        .transpose()?;
    if parts.next().is_some() {
        return Err(unknown());
    }
    Ok(Target {
        empty,
        collection,
        id,
    })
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

impl Selection {
    /// `DatabaseUtils.resolveQueryArgs`.
    fn read(request: &mut Reader<'_>) -> Result<Self, Refusal> {
        let mut selection = Self::default();
        let Some(extras) = PrivateExtras::read(request).map_err(malformed)? else {
            return Ok(selection);
        };
        let (mut columns, mut sorted, mut collated) = (Vec::new(), None, false);
        let (mut rows, mut offset) = (None, None);
        for (key, value) in extras.entries().map_err(malformed)? {
            let Some(name) = key.strip_prefix("android:query-arg-") else {
                continue;
            };
            match (name, value) {
                ("sql-selection", Extra::Text(text)) => selection.clause = Some(text),
                ("sql-selection-args", Extra::Strings(list)) => {
                    selection.arguments = list.into_iter().map(Value::Text).collect();
                }
                ("sql-group-by", Extra::Text(text)) => selection.group = Some(text),
                ("sql-having", Extra::Text(text)) => selection.having = Some(text),
                ("sql-sort-order", Extra::Text(text)) => selection.order = Some(text),
                ("sql-limit", Extra::Text(text)) => selection.limit = Some(text),
                ("sort-columns", Extra::Strings(list)) => columns = list,
                ("sort-direction", Extra::Integer(value)) => sorted = Some(value),
                // Collator.PRIMARY and SECONDARY.
                ("sort-collation", Extra::Integer(value)) => collated = matches!(value, 0 | 1),
                ("limit", Extra::Integer(value)) => rows = Some(value),
                ("offset", Extra::Integer(value)) => offset = Some(value),
                (_, Extra::Other) => {}
                _ => eprintln!("media: a query argument was not used"),
            }
        }
        let filled = |text: &Option<String>| text.as_ref().is_some_and(|text| !text.is_empty());
        if !columns.is_empty() && !filled(&selection.order) {
            let collation = if collated { " COLLATE NOCASE" } else { "" };
            let direction = match sorted {
                Some(0) => " ASC",
                Some(1) => " DESC",
                _ => "",
            };
            selection.order = Some(columns.join(", ") + collation + direction);
        }
        if let Some(rows) = rows.filter(|_| !filled(&selection.limit)) {
            selection.limit = Some(match offset {
                Some(offset) => format!("{rows} OFFSET {offset}"),
                None => rows.to_string(),
            });
        }
        Ok(selection)
    }

    fn sql<'a>(&self, projection: impl Iterator<Item = &'a str> + Clone) -> String {
        let names = projection.clone().map(|name| name.len() + 2).sum::<usize>();
        let mut sql = String::with_capacity("SELECT  FROM files".len() + names);
        sql.push_str("SELECT ");
        for (index, column) in projection.enumerate() {
            if index != 0 {
                sql.push_str(", ");
            }
            sql.push_str(column);
        }
        sql.push_str(" FROM files");
        for (word, text, close) in [
            (" WHERE (", &self.clause, ")"),
            (" GROUP BY ", &self.group, ""),
            (" HAVING ", &self.having, ""),
            (" ORDER BY ", &self.order, ""),
            (" LIMIT ", &self.limit, ""),
        ] {
            if let Some(text) = text.as_ref().filter(|text| !text.is_empty()) {
                sql += word;
                sql += text;
                sql += close;
            }
        }
        sql
    }
}

/// `SQLiteQueryBuilder.computeSingleProjection`: a declared column, or an
/// aggregate, which SQLite then checks.
fn declared(column: &str, columns: &[(&str, Kind)]) -> bool {
    const AGGREGATES: [&str; 7] = ["avg", "count", "max", "min", "sum", "total", "group_concat"];
    columns.iter().any(|(name, _)| *name == column)
        || column.split_once('(').is_some_and(|(name, _)| {
            AGGREGATES.contains(&name.trim_ascii().to_ascii_lowercase().as_str())
        })
}

/// `ContentValues` reduced to its column names.
fn read_columns(request: &mut Reader<'_>) -> io::Result<Vec<String>> {
    let count = request.i32()?;
    if request.i32()? != count || !(0..=bundle::MAX_ENTRIES).contains(&count) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    (0..count)
        .map(|_| {
            let name = request.string()?;
            match request.i32()? {
                -1 => {}
                0 => drop(request.nullable_string()?),
                1 | 5 | 7 | 9 | 20 => drop(request.i32()?),
                6 | 8 => drop(request.i64()?),
                _ => return Err(io::ErrorKind::Unsupported.into()),
            }
            Ok(name)
        })
        .collect()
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

impl Media {
    fn items(&self, target: &Target) -> Result<Vec<Item>, Refusal> {
        let Some(root) = self.root.as_ref().filter(|_| !target.empty) else {
            return Ok(Vec::new());
        };
        if self.access == Access::default() {
            return Ok(Vec::new());
        }
        let mut items = scan(root).map_err(failed)?;
        items.retain(|item| {
            self.access.sees(item)
                && target.collection.holds(item)
                && target.id.is_none_or(|id| id == item.id)
        });
        Ok(items)
    }

    fn item(&self, uri: &str) -> Result<Item, Refusal> {
        let target = target(uri)?;
        if target.id.is_none() {
            return Err(missing());
        }
        self.items(&target)?.pop().ok_or_else(missing)
    }

    fn select(
        &self,
        target: &Target,
        projection: &[String],
        selection: &Selection,
    ) -> Result<table_query::Answer, Refusal> {
        let extras = target.collection.extras();
        let columns: Vec<_> = (COLUMNS.into_iter())
            .chain(UNKNOWN.iter().chain(extras).map(|name| (*name, Kind::Text)))
            .collect();
        if let Some(column) = projection.iter().find(|name| !declared(name, &columns)) {
            return Err(Refusal::Exception(
                DB_ILLEGAL_ARGUMENT,
                format!("Invalid column {column}"),
            ));
        }
        let items = self.items(target)?;
        let rows = items.iter().map(|item| row(item, extras.len()));
        // Only caller-supplied names require validation. The default is
        // exactly the schema already passed to the host table.
        let sql = if projection.is_empty() {
            selection.sql(columns.iter().map(|(name, _)| *name))
        } else {
            selection.sql(projection.iter().map(String::as_str))
        };
        table_query::select(&columns, rows, &sql, &selection.arguments).map_err(|failure| {
            match failure {
                Failure::Statement(reason) => Refusal::Exception(DB_SQLITE, reason),
                Failure::Host(error) => failed(error),
            }
        })
    }

    fn parent(&self, item: &Item) -> io::Result<File> {
        let root = self.root.as_ref().ok_or(io::ErrorKind::NotFound)?;
        let mut directory = root.try_clone()?;
        for part in item.folder().split('/').filter(|part| !part.is_empty()) {
            directory = private_files::open_directory(&directory, part.as_bytes())?;
        }
        Ok(directory)
    }

    pub(super) fn open(&self, uri: &str, mode: &str) -> Result<File, Refusal> {
        let (needs, flags) = open_mode(mode)
            .ok_or_else(|| Refusal::Exception(DB_ILLEGAL_ARGUMENT, format!("Bad mode: {mode}")))?;
        let item = self.item(uri)?;
        if item.media.is_none() {
            return Err(missing());
        }
        if needs & WRITE != 0 && !self.access.all {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "the app has no access to modify this item".into(),
            ));
        }
        let open = || {
            let directory = self.parent(&item)?;
            let name = item.name().as_bytes();
            // Even when the guest writes alone. See `Parcel::write_only`.
            let file = if flags & libc::O_APPEND != 0 {
                private_files::open_for_append(&directory, name, true)?
            } else {
                private_files::open(&directory, name, true, needs & WRITE != 0, false)?
            };
            let status = file.metadata()?;
            if !status.is_file() || std::os::unix::fs::MetadataExt::ino(&status) as i64 != item.id {
                return Err(io::ErrorKind::NotFound.into());
            }
            if flags & libc::O_TRUNC != 0 {
                file.set_len(0)?;
            }
            Ok(file)
        };
        open().map_err(|_: io::Error| missing())
    }

    /// `MediaProvider.delete` also removes the file.
    fn delete(&self, uri: &str, selection: &Selection) -> Result<i32, Refusal> {
        let target = target(uri)?;
        if !self.access.all {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "the app has no access to delete these items".into(),
            ));
        }
        let (_, chosen) = self.select(&target, &["_id".into()], selection)?;
        let mut items = self.items(&target)?;
        // A second scan preserves changes during the query. Use its order,
        // with membership by id only, including repeated file numbers.
        let mut ids = std::collections::HashSet::with_capacity(chosen.len());
        for row in chosen {
            if let Some(Value::Integer(id)) = row.first() {
                ids.insert(*id);
            }
        }
        items.retain(|item| ids.contains(&item.id));
        let mut count = 0;
        // What is inside a directory comes after it, and leaves before it.
        for item in items.iter().rev() {
            let removed = self.parent(item).and_then(|directory| {
                let name = item.name().as_bytes();
                if item.media.is_some() {
                    private_files::remove(&directory, name)
                } else {
                    private_files::remove_directory(&directory, name)
                }
            });
            match removed {
                Ok(()) => count += 1,
                Err(error) => eprintln!("media: an item was not deleted: {error}"),
            }
        }
        Ok(count)
    }

    /// The path of a row is where its file is, so writing `_data` changes
    /// nothing here. r1 ignores the columns that the scanner owns.
    fn update(&self, uri: &str, columns: &[String], selection: &Selection) -> Result<i32, Refusal> {
        let target = target(uri)?;
        let changed: Vec<_> = (columns.iter())
            .filter(|name| MUTABLE.contains(&name.as_str()))
            .collect();
        if changed.is_empty() {
            return Ok(0);
        }
        if !changed.iter().any(|name| *name == "_data") {
            return Err(Refusal::Exception(
                DB_UNSUPPORTED,
                format!("update of {changed:?}"),
            ));
        }
        let (_, rows) = self.select(&target, &["_id".into()], selection)?;
        Ok(rows.len() as i32)
    }

    pub(super) fn name(&self, uri: &str) -> Option<String> {
        self.item(uri).ok().map(|item| item.name().to_owned())
    }

    pub(super) fn kind(&self, uri: &str) -> Option<&'static str> {
        let target = target(uri).ok()?;
        if target.id.is_none() {
            return target.collection.kind();
        }
        self.item(uri).ok()?.kind()
    }

    /// `MediaStore.scanFile`: nothing to index, only the row to name.
    fn scanned(&self, path: &str) -> Result<Option<String>, Refusal> {
        let below = ["/storage/emulated/0/", "/sdcard/", "/storage/self/primary/"]
            .iter()
            .find_map(|root| path.strip_prefix(root));
        let everything = Target {
            empty: false,
            collection: Collection::Files,
            id: None,
        };
        let items = self.items(&everything)?;
        Ok(below.and_then(|below| {
            let below = below.trim_end_matches('/');
            (items.iter().find(|item| item.path == below)).map(Item::uri)
        }))
    }

    fn serve(&self, call: &Call<'_>, cursors: &mut Cursors) -> Result<Parcel, Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(PROVIDER).map_err(malformed)?;
        let mut reply = Writer::default();
        reply.i32(0);
        if call.code == CREATE_CANCELLATION_SIGNAL {
            reply.null_binder();
            return Ok(Parcel::new(reply.bytes, Vec::new()));
        }
        skip_attribution(&mut request).map_err(malformed)?;
        if call.code == CALL {
            let authority = request.string().map_err(malformed)?;
            let method = request.string().map_err(malformed)?;
            let argument = request.nullable_string().map_err(malformed)?;
            if authority != AUTHORITY || method != "scan_file" {
                return Err(Refusal::Exception(
                    DB_UNSUPPORTED,
                    format!("Unsupported call: {method}"),
                ));
            }
            let found = argument.map(|path| self.scanned(&path)).transpose()?;
            let found = found.flatten();
            let stream = match &found {
                Some(uri) => bundle::Reply::Uri(uri),
                None => bundle::Reply::String(None),
            };
            bundle::write(&mut reply, vec![("android.intent.extra.STREAM", stream)]);
            return Ok(Parcel::new(reply.bytes, Vec::new()));
        }
        let uri = read_uri(&mut request)?;
        let mut offsets = Vec::new();
        match call.code {
            QUERY => {
                let projection = read_projection(&mut request)?;
                let selection = Selection::read(&mut request)?;
                let (columns, rows) = self.select(&target(&uri)?, &projection, &selection)?;
                cursors.describe(&columns, rows, &mut reply, &mut offsets)?;
            }
            GET_TYPE => {
                match self.kind(&uri) {
                    Some(kind) => reply.string(kind),
                    None => reply.i32(-1),
                };
            }
            DELETE => {
                let selection = Selection::read(&mut request)?;
                reply.i32(self.delete(&uri, &selection)?);
            }
            UPDATE => {
                let columns = read_columns(&mut request).map_err(malformed)?;
                let selection = Selection::read(&mut request)?;
                reply.i32(self.update(&uri, &columns, &selection)?);
            }
            OPEN_FILE | OPEN_ASSET_FILE | OPEN_TYPED_ASSET_FILE => {
                let argument = request.string().map_err(malformed)?;
                let mode = if call.code == OPEN_TYPED_ASSET_FILE {
                    typed(self.item(&uri)?.kind().unwrap_or_default(), &argument)?;
                    "r"
                } else {
                    argument.as_str()
                };
                return Ok(opened(self.open(&uri, mode)?, mode, call.code, reply));
            }
            CHECK_URI_PERMISSION => {
                let _uid = request.i32().map_err(malformed)?;
                let modes = request.i32().map_err(malformed)?;
                let allowed = self.item(&uri).is_ok() && (modes & WRITE == 0 || self.access.all);
                reply.i32(if allowed { 0 } else { -1 });
            }
            GET_STREAM_TYPES => {
                reply.i32(-1);
            }
            // The URIs are already canonical, and there is nothing to refresh.
            CANONICALIZE | UNCANONICALIZE => {
                reply.i32(1).string8(Some(&uri));
            }
            code => {
                return Err(Refusal::Exception(
                    DB_UNSUPPORTED,
                    format!("media operation {code}"),
                ));
            }
        }
        Ok(Parcel::new(reply.bytes, offsets))
    }

    pub(super) fn answer(&self, call: &Call<'_>, cursors: &mut Cursors) -> Parcel {
        if let Some(reply) = greet(call.code) {
            return reply;
        }
        (self.serve(call, cursors)).unwrap_or_else(|Refusal::Exception(code, reason)| {
            eprintln!("media: refused code={} reason={reason:?}", call.code);
            let mut reply = Writer::default();
            reply.i32(code).string(&reason).i32(0);
            Parcel::new(reply.bytes, Vec::new())
        })
    }
}

#[cfg(test)]
mod tests;
