//! Documents and text that the user hands over through the Mac.
//!
//! r1 answers `ACTION_OPEN_DOCUMENT`, `ACTION_GET_CONTENT` and
//! `ACTION_CREATE_DOCUMENT` with DocumentsUI and the provider of the volume.
//! Here the native panels choose the file, and this provider serves only what
//! they chose. The app sees an opaque URI and never a path of the host.
//! `UriGrantsManager` keeps the grants the app asked to persist.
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

/// Right below the facades, away from the Activity tokens.
pub(super) const PROVIDER_NODE: u64 = FIRST_FACADE_NODE - 2;
pub(super) const AUTHORITY: &str = "aether.documents";
const PREFIX: &str = "content://aether.documents/document/";
const GRANTS: &str = facades::URI_GRANTS;

// IUriGrantsManager.
const TAKE_PERSISTABLE: u32 = 1;
const RELEASE_PERSISTABLE: u32 = 2;
const GET_PERMISSIONS: u32 = 6;

const PERSISTABLE: i32 = 0x40;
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
        use std::fmt::Write as _;
        let mut records = String::new();
        for entry in self.entries.iter().filter(|entry| entry.persisted != 0) {
            let path = entry.path.to_str().ok_or(io::ErrorKind::InvalidData)?;
            writeln!(
                records,
                "{}\t{}\t{}\t{path}",
                entry.id, entry.persisted, entry.since
            )
            .expect("writing to a String cannot fail");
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
        // Refuse a full persisted table before requesting an id, but keep
        // the transient grant until its replacement can actually be added.
        let evict = if self.entries.len() == MAX_DOCUMENTS {
            let old = (self.entries.iter())
                .position(|entry| entry.persisted == 0)
                .ok_or(io::ErrorKind::QuotaExceeded)?;
            Some(old)
        } else {
            None
        };
        let mut id = [0; 16];
        crate::platforms::process::entropy(&mut id)?;
        let id = format!("{:032x}", u128::from_ne_bytes(id));
        let uri = format!("{PREFIX}{id}");
        if let Some(old) = evict {
            self.entries.remove(old);
        }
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

    fn index_of(&self, uri: &str) -> Option<usize> {
        let id = uri.strip_prefix(PREFIX)?;
        self.entries.iter().position(|entry| entry.id == id)
    }

    fn find(&mut self, uri: &str) -> Option<&mut Document> {
        let at = self.index_of(uri)?;
        Some(&mut self.entries[at])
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
    fn row(&mut self, uri: &str, projection: &[String]) -> Result<(Vec<String>, Row), Refusal> {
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
        let row = (columns.iter())
            .map(|column| match column.as_str() {
                "document_id" => Value::Text(entry.id.clone()),
                "mime_type" => Value::Text(mime(&entry.path).into()),
                "_display_name" => Value::Text(name.to_string()),
                "last_modified" => Value::Integer(metadata.mtime() * 1000),
                "flags" => Value::Integer(if entry.modes & WRITE != 0 {
                    SUPPORTS_WRITE
                } else {
                    0
                }),
                "_size" => Value::Integer(metadata.len() as i64),
                _ => Value::Null,
            })
            .collect();
        Ok((columns, row))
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
        skip_attribution(&mut request).map_err(malformed)?;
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
                let projection = read_projection(&mut request)?;
                let (columns, row) = self.row(&uri, &projection)?;
                Cursors::default().describe(&columns, vec![row], &mut reply, &mut offsets)?;
            }
            GET_TYPE => {
                reply.string(mime(&self.granted(&uri, 0)?.path));
            }
            OPEN_FILE | OPEN_ASSET_FILE | OPEN_TYPED_ASSET_FILE => {
                let argument = request.string().map_err(malformed)?;
                let mode = if call.code == OPEN_TYPED_ASSET_FILE {
                    typed(mime(&self.granted(&uri, READ)?.path), &argument)?;
                    "r"
                } else {
                    argument.as_str()
                };
                return Ok(opened(self.open(&uri, mode)?, mode, call.code, reply));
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
        if let Some(reply) = greet(call.code) {
            return reply;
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

    pub(super) fn name(&mut self, uri: &str) -> Option<String> {
        let name = self.find(uri)?.path.file_name()?;
        Some(name.to_string_lossy().into_owned())
    }

    pub(super) fn kind(&mut self, uri: &str) -> Option<&'static str> {
        self.find(uri).map(|entry| mime(&entry.path))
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
                let at = self.index_of(&uri).ok_or_else(denied_grant)?;
                let entry = &mut self.entries[at];
                let before = (entry.persisted, entry.since);
                if call.code == TAKE_PERSISTABLE {
                    // UriGrantsManagerService requires the entire request
                    // to be covered by one eligible grant before persisting.
                    if !entry.persistable || entry.modes & modes != modes {
                        return Err(denied_grant());
                    }
                    entry.persisted |= modes;
                    entry.since = millis();
                } else {
                    if entry.persisted & modes == 0 {
                        return Err(denied_grant());
                    }
                    entry.persisted &= !modes;
                }
                if let Err(error) = self.persist() {
                    eprintln!("documents: grant not saved: {error}");
                    // persist only borrows the table. Restore both fields
                    // reported by GET_PERMISSIONS at the same position.
                    let entry = &mut self.entries[at];
                    (entry.persisted, entry.since) = before;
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
            HostRequest::View(uri, kind, choose) => {
                return Ok(match self.view_file(uri, kind, *choose) {
                    Ok(0) => {
                        if let Some(request) = wanted {
                            self.deliver(token, request, 0, None)?;
                        }
                        0
                    }
                    Ok(code) => code,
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

    /// A program of the Mac shows a copy of the file, after a click.
    fn view_file(&mut self, uri: &str, kind: &str, choose: bool) -> io::Result<i32> {
        let Some(actions) = &mut self.start.actions else {
            return Ok(START_INTENT_NOT_RESOLVED);
        };
        if !actions.claim_share(1)? {
            return Ok(START_ABORTED);
        }
        let folder = self.receive_files(&[uri.to_owned()])?;
        folder.read_only()?;
        let Some(actions) = &mut self.start.actions else {
            return Ok(START_INTENT_NOT_RESOLVED);
        };
        if !actions.view_file(folder.path(), kind, choose)? {
            return Ok(START_INTENT_NOT_RESOLVED);
        }
        folder.keep();
        Ok(0)
    }

    /// Stage one APK from a granted `content://` URI and hand it to Aether
    /// Installer for explicit user review and confirmation.
    pub(super) fn install_apk(&mut self, uri: &str) -> io::Result<i32> {
        let Some(actions) = &mut self.start.actions else {
            return Ok(START_INTENT_NOT_RESOLVED);
        };
        if !actions.claim_share(1)? {
            return Ok(START_ABORTED);
        }
        let folder = self.receive_apk(uri)?;
        let caller = self.start.bind.package_name.clone();
        let _ = super::package_installer::write_source_metadata(folder.path(), &caller, 1);
        folder.read_only()?;
        let Some(actions) = &mut self.start.actions else {
            return Ok(START_INTENT_NOT_RESOLVED);
        };
        if !actions.open_installer(folder.path())? {
            return Ok(START_INTENT_NOT_RESOLVED);
        }
        folder.keep();
        Ok(0)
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
