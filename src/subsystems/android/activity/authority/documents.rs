//! Documents and text that the user hands over through the Mac.
//!
//! r1 answers `ACTION_OPEN_DOCUMENT`, `ACTION_GET_CONTENT` and
//! `ACTION_CREATE_DOCUMENT` with DocumentsUI and the provider of the volume.
//! Here the native panels choose the file, and this provider serves only what
//! they chose. The app sees an opaque URI and never a path of the host.
//! `UriGrantsManager` keeps the grants the app asked to persist.
use super::{
    handoff::{START_ABORTED, START_INTENT_NOT_RESOLVED},
    *,
};
use crate::android::{activity::transaction::ActivityResult, intent::HostRequest};
use crate::platforms::window_actions::Panel;
use std::{
    fs::OpenOptions,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

/// Both sit right below the facades, away from the Activity tokens.
pub(super) const PROVIDER_NODE: u64 = FIRST_FACADE_NODE - 2;
/// `IBulkCursor` of any answer: the window already holds the only row.
pub(super) const CURSOR_NODE: u64 = FIRST_FACADE_NODE - 1;
pub(super) const AUTHORITY: &str = "aether.documents";
const PREFIX: &str = "content://aether.documents/document/";
const PROVIDER: &str = "android.content.IContentProvider";
const CURSOR: &str = "android.content.IBulkCursor";
const GRANTS: &str = facades::URI_GRANTS;

// IContentProvider, Android 15 r1.
const QUERY: u32 = 1;
const GET_TYPE: u32 = 2;
const OPEN_FILE: u32 = 14;
const OPEN_ASSET_FILE: u32 = 15;
const GET_STREAM_TYPES: u32 = 22;
const OPEN_TYPED_ASSET_FILE: u32 = 23;
const CREATE_CANCELLATION_SIGNAL: u32 = 24;
const CANONICALIZE: u32 = 25;
const UNCANONICALIZE: u32 = 26;
const CHECK_URI_PERMISSION: u32 = 28;
const GET_TYPE_ASYNC: u32 = 29;
// IBulkCursor.
const DEACTIVATE: u32 = 2;
const GET_EXTRAS: u32 = 5;
const CLOSE: u32 = 7;
// IUriGrantsManager.
const TAKE_PERSISTABLE: u32 = 1;
const RELEASE_PERSISTABLE: u32 = 2;
const GET_PERMISSIONS: u32 = 6;

const EX_ILLEGAL_ARGUMENT: i32 = -3;
const READ: i32 = 1;
const WRITE: i32 = 2;
const PERSISTABLE: i32 = 0x40;
/// `DatabaseUtils.writeExceptionToParcel` of a `FileNotFoundException`.
const DB_FILE_NOT_FOUND: i32 = 1;
const DB_UNSUPPORTED: i32 = 3;
const RESULT_OK: i32 = -1;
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

fn millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as i64)
}

/// `MimeTypeMap` of the extensions that text and calendar apps ask about.
fn mime(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "txt" | "text" | "log" | "conf" | "ini" => "text/plain",
        "md" | "markdown" => "text/markdown",
        "htm" | "html" => "text/html",
        "csv" => "text/csv",
        "ics" => "text/calendar",
        "vcf" => "text/x-vcard",
        "xml" => "text/xml",
        "json" => "application/json",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "ogg" => "audio/ogg",
        "wav" => "audio/x-wav",
        "mp4" => "video/mp4",
        _ => "application/octet-stream",
    }
}

/// `FileUtils.translateModeStringToPosix`.
fn open_mode(mode: &str) -> Option<(i32, i32)> {
    let (needs, access) = match mode {
        "r" => (READ, libc::O_RDONLY),
        "w" | "wt" | "wa" => (WRITE, libc::O_WRONLY),
        "rw" | "rwt" => (READ | WRITE, libc::O_RDWR),
        _ => return None,
    };
    let extra = match mode.as_bytes().last() {
        Some(b't') => libc::O_TRUNC,
        Some(b'a') => libc::O_APPEND,
        _ => 0,
    };
    Some((needs, access | extra))
}

pub(super) fn read_uri(request: &mut Reader<'_>) -> Result<String, Refusal> {
    match request.i32().map_err(malformed)? {
        1..=3 => (request.string8().map_err(malformed)?)
            .ok_or_else(|| malformed(io::ErrorKind::InvalidData.into())),
        _ => Err(malformed(io::ErrorKind::InvalidData.into())),
    }
}

impl Documents {
    /// `records` as [`Self::persist`] wrote them. A damaged line is dropped.
    pub(crate) fn new(records: &[u8], save: SaveGrants) -> Self {
        let entries = String::from_utf8_lossy(records)
            .lines()
            .filter_map(|line| {
                let mut fields = line.splitn(4, '\t');
                let id = fields
                    .next()
                    .filter(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))?;
                let persisted: i32 = fields.next()?.parse().ok()?;
                let since = fields.next()?.parse().ok()?;
                let path = PathBuf::from(fields.next()?);
                (matches!(persisted, 1..=3) && path.is_absolute()).then(|| Document {
                    id: id.into(),
                    path,
                    modes: persisted,
                    persistable: true,
                    persisted,
                    since,
                })
            })
            .take(MAX_DOCUMENTS)
            .collect();
        Self {
            entries,
            save: Some(save),
            asking: None,
        }
    }

    fn persist(&self) -> io::Result<()> {
        let Some(save) = &self.save else {
            return Err(io::ErrorKind::Unsupported.into());
        };
        let mut records = String::new();
        for entry in self.entries.iter().filter(|entry| entry.persisted != 0) {
            let path = entry.path.to_str().ok_or(io::ErrorKind::InvalidData)?;
            records += &format!(
                "{}\t{}\t{}\t{path}\n",
                entry.id, entry.persisted, entry.since
            );
        }
        save(records.as_bytes())
    }

    /// The URI of a file the user chose, the same while it stays granted.
    fn grant(&mut self, path: &Path, modes: i32, persistable: bool) -> io::Result<String> {
        let path = std::fs::canonicalize(path)?;
        if !std::fs::symlink_metadata(&path)?.is_file()
            || path.to_str().is_none_or(|path| path.contains(['\n', '\t']))
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.path == path) {
            entry.modes |= modes;
            entry.persistable |= persistable;
            return Ok(format!("{PREFIX}{}", entry.id));
        }
        if self.entries.len() == MAX_DOCUMENTS {
            let old = (self.entries.iter())
                .position(|entry| entry.persisted == 0)
                .ok_or(io::ErrorKind::QuotaExceeded)?;
            self.entries.remove(old);
        }
        let mut id = [0; 16];
        crate::platforms::process::entropy(&mut id)?;
        let id = format!("{:032x}", u128::from_ne_bytes(id));
        let uri = format!("{PREFIX}{id}");
        self.entries.push(Document {
            id,
            path,
            modes,
            persistable,
            persisted: 0,
            since: millis(),
        });
        Ok(uri)
    }

    fn find(&mut self, uri: &str) -> Option<&mut Document> {
        let id = uri.strip_prefix(PREFIX)?;
        self.entries.iter_mut().find(|entry| entry.id == id)
    }

    fn granted(&mut self, uri: &str, modes: i32) -> Result<&mut Document, Refusal> {
        self.find(uri)
            .filter(|entry| entry.modes & modes == modes)
            .ok_or_else(|| {
                Refusal::Exception(
                    EX_SECURITY,
                    "Permission Denial: document not granted".into(),
                )
            })
    }

    /// A document of this session that the app shares again.
    pub(super) fn shared(&mut self, uri: &str) -> io::Result<File> {
        self.open(uri, "r")
            .map_err(|_| io::ErrorKind::PermissionDenied.into())
    }

    fn open(&mut self, uri: &str, mode: &str) -> Result<File, Refusal> {
        let (needs, flags) =
            open_mode(mode).ok_or_else(|| Refusal::Exception(2, format!("Bad mode: {mode}")))?;
        let entry = self.granted(uri, needs)?;
        let missing = |_| Refusal::Exception(DB_FILE_NOT_FOUND, "document unavailable".into());
        let file = OpenOptions::new()
            // Even when the guest writes alone. See `Parcel::write_only`.
            .read(true)
            .write(needs & WRITE != 0)
            .custom_flags((flags & !libc::O_ACCMODE) | libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&entry.path)
            .map_err(missing)?;
        if !file.metadata().map_err(missing)?.is_file() {
            return Err(missing(io::ErrorKind::InvalidData.into()));
        }
        Ok(file)
    }

    /// One `MatrixCursor` row, as `FileSystemProvider.includeFile`.
    fn row(&mut self, uri: &str, projection: &[String]) -> Result<(Vec<String>, Vec<u8>), Refusal> {
        const DEFAULT: [&str; 6] = [
            "document_id",
            "mime_type",
            "_display_name",
            "last_modified",
            "flags",
            "_size",
        ];
        const SUPPORTS_WRITE: i64 = 2;
        let entry = self.granted(uri, READ)?;
        let metadata = std::fs::symlink_metadata(&entry.path)
            .map_err(|_| Refusal::Exception(DB_FILE_NOT_FOUND, "document unavailable".into()))?;
        let name = entry.path.file_name().unwrap_or_default().to_string_lossy();
        let columns: Vec<String> = if projection.is_empty() {
            DEFAULT.map(String::from).into()
        } else {
            projection.to_vec()
        };
        // CursorWindow.cpp: strings grow from the start and the 16-byte slots
        // from the end, the first column last.
        let (mut data, mut slots) = (Vec::new(), Vec::new());
        for column in &columns {
            let text = |data: &mut Vec<u8>, value: &str| {
                let at = data.len() as u32;
                data.extend_from_slice(value.as_bytes());
                data.push(0);
                let size = value.len() as u32 + 1;
                (3, u64::from(at) | u64::from(size) << 32)
            };
            let (kind, value) = match column.as_str() {
                "document_id" => text(&mut data, &entry.id),
                "mime_type" => text(&mut data, mime(&entry.path)),
                "_display_name" => text(&mut data, &name),
                "last_modified" => (1, (metadata.mtime() * 1000) as u64),
                "flags" => (
                    1,
                    if entry.modes & WRITE != 0 {
                        SUPPORTS_WRITE as u64
                    } else {
                        0
                    },
                ),
                "_size" => (1, metadata.len()),
                _ => (0i32, 0),
            };
            let mut slot = [0u8; 16];
            slot[..4].copy_from_slice(&kind.to_le_bytes());
            slot[4..12].copy_from_slice(&value.to_le_bytes());
            slots.push(slot);
        }
        data.resize(data.len().next_multiple_of(4), 0);
        for slot in slots.iter().rev() {
            data.extend_from_slice(slot);
        }
        Ok((columns, data))
    }

    fn serve(&mut self, call: &Call<'_>) -> Result<Parcel, Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(PROVIDER).map_err(malformed)?;
        let mut reply = Writer::default();
        reply.i32(0);
        if call.code == CREATE_CANCELLATION_SIGNAL {
            reply.null_binder();
            return Ok(Parcel::new(reply.bytes, Vec::new()));
        }
        // AttributionSourceState. The session already named the caller.
        let size = usize::try_from(request.i32().map_err(malformed)?)
            .ok()
            .and_then(|size| size.checked_sub(4))
            .ok_or_else(|| malformed(io::ErrorKind::InvalidData.into()))?;
        request.take(size).map_err(malformed)?;
        if !matches!(
            call.code,
            QUERY
                | GET_TYPE
                | OPEN_FILE
                | OPEN_ASSET_FILE
                | OPEN_TYPED_ASSET_FILE
                | GET_STREAM_TYPES
                | CANONICALIZE
                | UNCANONICALIZE
                | CHECK_URI_PERMISSION
        ) {
            return Err(Refusal::Exception(
                DB_UNSUPPORTED,
                format!("document operation {}", call.code),
            ));
        }
        let uri = read_uri(&mut request)?;
        let mut offsets = Vec::new();
        match call.code {
            QUERY => {
                let count = request.i32().map_err(malformed)?;
                if !(0..=64).contains(&count) {
                    return Err(malformed(io::ErrorKind::InvalidData.into()));
                }
                let projection = (0..count)
                    .map(|_| request.string())
                    .collect::<io::Result<Vec<_>>>()
                    .map_err(malformed)?;
                let (columns, window) = self.row(&uri, &projection)?;
                // BulkCursorDescriptor and its CursorWindow, inline.
                reply.i32(1);
                push_binder(&mut reply, &mut offsets, CURSOR_NODE);
                reply.i32(columns.len() as i32);
                for column in &columns {
                    reply.string(column);
                }
                reply.i32(0).i32(1).i32(1).i32(0);
                reply.string8(Some("documents"));
                reply
                    .i32(1)
                    .i32(columns.len() as i32)
                    .i32(window.len() as i32)
                    .i32(0);
                reply.bytes.extend_from_slice(&window);
            }
            GET_TYPE => {
                reply.string(mime(&self.granted(&uri, 0)?.path));
            }
            OPEN_FILE | OPEN_ASSET_FILE | OPEN_TYPED_ASSET_FILE => {
                let argument = request.string().map_err(malformed)?;
                let mode = if call.code == OPEN_TYPED_ASSET_FILE {
                    // ContentProvider.openTypedAssetFile of a matching type.
                    let kind = mime(&self.granted(&uri, READ)?.path);
                    let matches = argument == "*/*"
                        || argument == kind
                        || (argument.strip_suffix('*'))
                            .is_some_and(|group| group.ends_with('/') && kind.starts_with(group));
                    if !matches {
                        return Err(Refusal::Exception(
                            DB_FILE_NOT_FOUND,
                            "document has another type".into(),
                        ));
                    }
                    "r"
                } else {
                    argument.as_str()
                };
                let file = self.open(&uri, mode)?;
                reply.i32(1).i32(0);
                offsets.push(reply.bytes.len() as u64);
                (reply.i32(crate::android::binder::TYPE_FD as i32))
                    .i32(0)
                    .i64(0)
                    .i64(1);
                if call.code != OPEN_FILE {
                    // The whole file, AssetFileDescriptor.UNKNOWN_LENGTH.
                    reply.i64(0).i64(-1).i32(0);
                }
                let mut parcel = Parcel::new(reply.bytes, offsets);
                parcel.file = Some(Arc::new(file));
                parcel.document = true;
                parcel.write_only = mode.starts_with('w');
                return Ok(parcel);
            }
            CHECK_URI_PERMISSION => {
                let _uid = request.i32().map_err(malformed)?;
                let modes = request.i32().map_err(malformed)? & (READ | WRITE);
                reply.i32(if self.granted(&uri, modes).is_ok() {
                    0
                } else {
                    -1
                });
            }
            GET_STREAM_TYPES => {
                reply.i32(-1);
            }
            // No canonical form.
            _ => {
                reply.i32(0);
            }
        }
        Ok(Parcel::new(reply.bytes, offsets))
    }

    pub(super) fn answer(&mut self, call: &Call<'_>) -> Parcel {
        let mut reply = Writer::default();
        match call.code {
            PING => return Parcel::new(Vec::new(), Vec::new()),
            INTERFACE => {
                reply.string(if call.node == CURSOR_NODE {
                    CURSOR
                } else {
                    PROVIDER
                });
                return Parcel::new(reply.bytes, Vec::new());
            }
            _ => {}
        }
        if call.node == CURSOR_NODE {
            let mut request = Reader::with_objects(call.parcel, call.objects);
            let known = request.descriptor().is_ok_and(|name| {
                name == CURSOR && matches!(call.code, DEACTIVATE | GET_EXTRAS | CLOSE)
            });
            if known {
                reply.i32(0);
                if call.code == GET_EXTRAS {
                    reply.i32(0);
                }
            } else {
                eprintln!("documents: unanswered cursor code={}", call.code);
                reply.i32(EX_SECURITY).string("cursor operation").i32(0);
            }
            return Parcel::new(reply.bytes, Vec::new());
        }
        match self.serve(call) {
            Ok(parcel) => parcel,
            Err(Refusal::Exception(code, reason)) => {
                // The reason never names a file.
                eprintln!("documents: refused code={} reason={reason:?}", call.code);
                let mut reply = Writer::default();
                reply.i32(code).string(&reason).i32(0);
                Parcel::new(reply.bytes, Vec::new())
            }
        }
    }

    pub(super) fn known(node: u64, code: u32) -> bool {
        matches!(code, PING | INTERFACE)
            || match node {
                CURSOR_NODE => (1..=7).contains(&code),
                _ => (1..=28).contains(&code),
            }
    }

    /// `IContentProvider.getTypeAsync`, one-way.
    pub(super) fn type_async<A: App>(&mut self, app: &A, call: &Call<'_>) -> io::Result<()> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(PROVIDER)?;
        if call.code != GET_TYPE_ASYNC {
            return Err(io::ErrorKind::Unsupported.into());
        }
        let size = usize::try_from(request.i32()?)
            .ok()
            .and_then(|size| size.checked_sub(4))
            .ok_or(io::ErrorKind::InvalidData)?;
        request.take(size)?;
        let uri = read_uri(&mut request).map_err(|_| io::ErrorKind::InvalidData)?;
        let callback = request.handle()?;
        let kind: Option<Vec<u16>> = self
            .find(&uri)
            .map(|entry| mime(&entry.path).encode_utf16().collect());
        let mut answer = Writer::default();
        answer.interface("android.os.IRemoteCallback").i32(1);
        let entries = vec![(
            "result",
            crate::android::binder::bundle::Reply::String(kind.as_deref()),
        )];
        crate::android::binder::bundle::write(&mut answer, entries);
        app.send(callback, 1, Parcel::new(answer.bytes, Vec::new()))
    }

    /// `UriGrantsManagerService` for the documents of this session.
    fn grants(&mut self, call: &Call<'_>, package: &str) -> Result<Parcel, Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(GRANTS).map_err(malformed)?;
        let mut reply = Writer::default();
        reply.i32(0);
        match call.code {
            TAKE_PERSISTABLE | RELEASE_PERSISTABLE => {
                if request.i32().map_err(malformed)? != 1 {
                    return Err(malformed(io::ErrorKind::InvalidData.into()));
                }
                let uri = read_uri(&mut request)?;
                let modes = request.i32().map_err(malformed)?;
                let to = request.nullable_string().map_err(malformed)?;
                let user = request.i32().map_err(malformed)?;
                finish(&request)?;
                if to.is_some_and(|to| to != package) || user != 0 {
                    return Err(denied_grant());
                }
                if modes & !(READ | WRITE) != 0 || modes == 0 {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_ARGUMENT,
                        format!("Requested flags 0x{modes:x}, but only 0x3 are allowed"),
                    ));
                }
                let entry = self.find(&uri).ok_or_else(denied_grant)?;
                let before = entry.persisted;
                if call.code == TAKE_PERSISTABLE {
                    if !entry.persistable || entry.modes & modes == 0 {
                        return Err(denied_grant());
                    }
                    entry.persisted |= entry.modes & modes;
                    entry.since = millis();
                } else {
                    if before & modes == 0 {
                        return Err(denied_grant());
                    }
                    entry.persisted &= !modes;
                }
                if let Err(error) = self.persist() {
                    eprintln!("documents: grant not saved: {error}");
                    if let Some(entry) = self.find(&uri) {
                        entry.persisted = before;
                    }
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_STATE,
                        "grant not saved".into(),
                    ));
                }
            }
            GET_PERMISSIONS => {
                let name = request.nullable_string().map_err(malformed)?;
                let incoming = request.i32().map_err(malformed)? != 0;
                let persisted = request.i32().map_err(malformed)? != 0;
                finish(&request)?;
                if name.as_deref() != Some(package) {
                    return Err(denied_grant());
                }
                let granted: Vec<_> = (self.entries.iter())
                    .filter(|entry| incoming && (entry.persisted != 0 || !persisted))
                    .collect();
                reply.i32(1).i32(granted.len() as i32);
                if !granted.is_empty() {
                    reply.string("android.content.UriPermission");
                }
                for entry in granted {
                    // writeParcelable names the concrete class of the Uri.
                    reply.i32(1).string("android.net.Uri$StringUri").i32(1);
                    reply.string8(Some(&format!("{PREFIX}{}", entry.id)));
                    let modes = if persisted {
                        entry.persisted
                    } else {
                        entry.modes
                    };
                    reply.i32(modes);
                    // UriPermission.INVALID_TIME.
                    reply.i64(if entry.persisted != 0 {
                        entry.since
                    } else {
                        i64::MIN
                    });
                }
            }
            code => return Err(unanswered(format!("uri grants code {code}"))),
        }
        Ok(Parcel::new(reply.bytes, Vec::new()))
    }

    pub(super) fn answer_grants(&mut self, call: &Call<'_>, package: &str) -> Parcel {
        self.grants(call, package)
            .unwrap_or_else(|Refusal::Exception(code, reason)| {
                eprintln!(
                    "documents: refused grant code={} reason={reason:?}",
                    call.code
                );
                let mut reply = Writer::default();
                reply.i32(code).string(&reason).i32(0);
                Parcel::new(reply.bytes, Vec::new())
            })
    }
}

fn denied_grant() -> Refusal {
    Refusal::Exception(
        EX_SECURITY,
        "No persistable permission grants found for the document".into(),
    )
}

impl<A: App> ActivityAuthority<'_, A> {
    /// Hand the request to the Mac. The Activity stays on screen, and the
    /// answer of a panel arrives later as its result.
    pub(super) fn ask_host(
        &mut self,
        asked: HostRequest,
        wanted: Option<i32>,
    ) -> Result<i32, Refusal> {
        let token = self.token();
        let Some(actions) = &mut self.start.actions else {
            return Ok(START_INTENT_NOT_RESOLVED);
        };
        let failed = |error| {
            eprintln!("documents: the window did not answer: {error}");
            START_INTENT_NOT_RESOLVED
        };
        let (panel, kind) = match &asked {
            HostRequest::Share(text, files) => {
                let shared = if files.is_empty() {
                    actions.share(text.as_deref().unwrap_or_default())
                } else {
                    self.share_files(text.as_deref(), files)
                };
                return Ok(match shared {
                    Ok(true) => {
                        if let Some(request) = wanted {
                            // ChooserActivity ends without a result.
                            self.deliver(token, request, 0, None)?;
                        }
                        0
                    }
                    Ok(false) => START_ABORTED,
                    Err(error) => failed(error),
                });
            }
            HostRequest::Open(types) => (Panel::Open(types), Asked::Open),
            HostRequest::Content(types) => (Panel::Open(types), Asked::Content),
            HostRequest::Create(kind, name) => (Panel::Save(kind, name), Asked::Create),
        };
        let Some(request) = wanted else {
            return Ok(START_INTENT_NOT_RESOLVED);
        };
        if self.picker.is_some() || self.documents.asking.is_some() {
            return Ok(START_ABORTED);
        }
        Ok(match actions.choose_document(panel) {
            Ok(true) => {
                self.documents.asking = Some((token, request, kind));
                0
            }
            Ok(false) => START_ABORTED,
            Err(error) => failed(error),
        })
    }

    /// The window claims the click before anything is copied.
    fn share_files(&mut self, text: Option<&str>, files: &[String]) -> io::Result<bool> {
        let Some(actions) = &mut self.start.actions else {
            return Ok(false);
        };
        if !actions.claim_share(files.len())? {
            return Ok(false);
        }
        let folder = self.receive_files(files)?;
        let Some(actions) = &mut self.start.actions else {
            return Ok(false);
        };
        let shown = actions.share_files(text, folder.path())?;
        if shown {
            folder.keep();
        }
        Ok(shown)
    }

    /// The panel closed. `path` is what the user chose.
    pub(super) fn document_chosen(&mut self, path: Option<PathBuf>) -> io::Result<()> {
        let (token, request, asked) =
            (self.documents.asking.take()).ok_or(io::ErrorKind::InvalidData)?;
        let answer = path.and_then(|path| match self.hand_over(&path, asked) {
            Ok(intent) => Some(intent),
            Err(error) => {
                eprintln!("documents: chosen file not granted: {error}");
                None
            }
        });
        let code = if answer.is_some() { RESULT_OK } else { 0 };
        if let Err(Refusal::Exception(_, reason)) = self.deliver(token, request, code, answer) {
            eprintln!("documents: result not delivered: {reason}");
        }
        Ok(())
    }

    fn hand_over(&mut self, path: &Path, asked: Asked) -> io::Result<Intent> {
        if asked == Asked::Create {
            // DocumentsUI creates the document before it answers. The panel
            // already asked before replacing one.
            OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .custom_flags(libc::O_NOFOLLOW)
                .open(path)?;
        }
        let modes = if asked == Asked::Content {
            READ
        } else {
            READ | WRITE
        };
        let persistable = asked != Asked::Content;
        let uri = self.documents.grant(path, modes, persistable)?;
        Ok(Intent {
            uri: Some((1, uri)),
            flags: modes | if persistable { PERSISTABLE } else { 0 },
            content_user_hint: -2,
            ..Default::default()
        })
    }

    pub(super) fn deliver(
        &mut self,
        token: Token,
        request: i32,
        code: i32,
        data: Option<Intent>,
    ) -> Result<(), Refusal> {
        let result = ActivityResult {
            who: None,
            request,
            code,
            data: data.map(Box::new),
        };
        self.deliver_result(token, result)
    }

    pub(super) fn deliver_result(
        &mut self,
        token: Token,
        result: ActivityResult,
    ) -> Result<(), Refusal> {
        if self.token() == token && self.state == State::Resumed {
            return self.schedule(&[Item::Result { token, result }]);
        }
        let Token::Node(node) = token else {
            return Err(unanswered("result for another process"));
        };
        // r1 keeps the result of an Activity that is not on top.
        self.task.results.push((node, result));
        Ok(())
    }
}

#[cfg(test)]
mod tests;
