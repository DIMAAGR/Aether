//! Files that the app shares through the Mac.
//!
//! r1 grants the receiver the reading of each URI in `EXTRA_STREAM`, and the
//! receiver calls `openFile` on the provider of the app. Here the authority is
//! that receiver. It copies what the provider opens to a private folder, and
//! only the picker of the Mac, which the user operates, or the program that
//! shows the file takes it from there.
use super::*;
use std::{
    fs::{DirBuilder, OpenOptions, Permissions},
    io::Write,
    os::unix::fs::{DirBuilderExt, FileExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    time::Duration,
};

const PROVIDER: &str = "android.content.IContentProvider";
const OPEN_FILE: u32 = 14;
/// `IActivityManager.checkUriPermission`, Android 15 r1.
const CHECK_URI_PERMISSION: u32 = 53;
const READ: i32 = 1;
/// The receiver of the grant, as the system.
const SYSTEM_UID: u32 = 1000;
const MAX_FILES: usize = 32;
const MAX_BYTES: u64 = 1 << 30;
const FOLDER: &str = "aether-share-";
/// By then whoever received the files has its own copy.
const KEEP: Duration = Duration::from_secs(24 * 60 * 60);

/// The copies. They go away unless the window took them.
pub(super) struct Folder {
    path: PathBuf,
    taken: bool,
}

impl Folder {
    fn create(parent: &Path) -> io::Result<Self> {
        for old in std::fs::read_dir(parent)?.flatten() {
            let expired = || old.metadata().ok()?.modified().ok()?.elapsed().ok();
            if old.file_name().to_string_lossy().starts_with(FOLDER)
                && old.file_type().is_ok_and(|kind| kind.is_dir())
                && expired().is_some_and(|age| age > KEEP)
            {
                let _ = std::fs::remove_dir_all(old.path());
            }
        }
        let mut id = [0; 16];
        crate::platforms::process::entropy(&mut id)?;
        let path = parent.join(format!("{FOLDER}{:032x}", u128::from_ne_bytes(id)));
        DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self { path, taken: false })
    }

    /// Copy `file` under a visible `name`. Returns its size.
    fn add(&self, name: &str, file: &File, limit: u64) -> io::Result<u64> {
        self.add_buffered(name, file, limit, &mut Vec::new())
    }

    fn add_buffered(
        &self,
        name: &str,
        file: &File,
        limit: u64,
        buffer: &mut Vec<u8>,
    ) -> io::Result<u64> {
        let name = visible(name);
        let (stem, extension) = name.rsplit_once('.').unwrap_or((&name, ""));
        let mut target = (1..=MAX_FILES)
            .find_map(|copy| {
                let path = match (copy, extension) {
                    (1, _) => self.path.join(&name),
                    (_, "") => self.path.join(format!("{stem} {copy}")),
                    _ => self.path.join(format!("{stem} {copy}.{extension}")),
                };
                let open = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(path);
                match open {
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => None,
                    done => Some(done),
                }
            })
            .ok_or(io::ErrorKind::AlreadyExists)??;
        // The app shares the position of this open file. Never rely on it.
        // Allocate only after both files are open. The same scratch space
        // serves this batch, but only freshly read bytes may be written.
        buffer.resize(1 << 18, 0);
        let mut at = 0;
        loop {
            let size = file.read_at(buffer, at)?;
            if size == 0 {
                return Ok(at);
            }
            at += size as u64;
            if at > limit {
                return Err(io::ErrorKind::FileTooLarge.into());
            }
            target.write_all(&buffer[..size])?;
        }
    }

    /// Copy one APK candidate as `package.apk` after verifying ZIP magic.
    fn add_apk(&self, file: &File, limit: u64) -> io::Result<u64> {
        let mut magic = [0u8; 4];
        if file.read_at(&mut magic, 0)? != 4 || &magic != b"PK\x03\x04" {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "staged content is not a valid APK archive",
            ));
        }
        self.add("package.apk", file, limit)
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    /// What a program of the Mac changes in a copy never reaches the app.
    pub(super) fn read_only(&self) -> io::Result<()> {
        for copy in std::fs::read_dir(&self.path)? {
            std::fs::set_permissions(copy?.path(), Permissions::from_mode(0o400))?;
        }
        Ok(())
    }

    pub(super) fn keep(mut self) {
        self.taken = true;
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if !self.taken {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}

/// The last segment of the URI. An encoded slash belongs to a path inside the
/// provider.
fn last_segment(uri: &str) -> String {
    let path = uri.split(['?', '#']).next().unwrap_or_default();
    let last = path.rsplit('/').next().unwrap_or_default().as_bytes();
    let (mut bytes, mut at) = (Vec::with_capacity(last.len()), 0);
    while at < last.len() {
        let code = (last[at] == b'%')
            .then(|| std::str::from_utf8(last.get(at + 1..at + 3)?).ok())
            .flatten()
            .and_then(|digits| u8::from_str_radix(digits, 16).ok());
        bytes.push(code.unwrap_or(last[at]));
        at += if code.is_some() { 3 } else { 1 };
    }
    let decoded = String::from_utf8_lossy(&bytes);
    decoded.rsplit('/').next().unwrap_or_default().into()
}

/// `name` as a visible file name of the Mac.
fn visible(name: &str) -> String {
    let name: String = (name.chars())
        .filter(|c| !c.is_control() && *c != ':')
        .collect();
    let mut name = name.trim_matches(['.', ' ']);
    while name.len() > 120 {
        // The extension tells the Mac what the file is.
        let cut = (name.len() - 120..)
            .find(|at| name.is_char_boundary(*at))
            .unwrap_or(name.len());
        name = name[cut..].trim_start_matches(['.', ' ']);
    }
    if name.is_empty() {
        "file".into()
    } else {
        name.into()
    }
}

/// `openFile(attributionSource, uri, "r", null)`. The broker attests the
/// caller, so the attribution names the system and nothing else.
fn open_request(uid: u32, uri: &str) -> Parcel {
    let mut request = Writer::default();
    request.interface(PROVIDER);
    let mut source = Writer::default();
    // AttributionSourceState: pid, uid, device, package, tag, token,
    // renounced permissions and next.
    source.i32(-1).i32(uid as i32).i32(0).string("android");
    source.i32(-1);
    source.null_binder();
    source.i32(-1).i32(0);
    request.i32(source.bytes.len() as i32 + 4);
    request.bytes.extend_from_slice(&source.bytes);
    request.i32(1).string8(Some(uri));
    request.string("r");
    request.null_binder();
    Parcel::new(request.bytes, Vec::new())
}

/// Whether the provider asks about this very URI, for reading.
fn asks_reading(call: &Call<'_>, uri: &str) -> bool {
    let mut request = Reader::with_objects(call.parcel, call.objects);
    let asked = |request: &mut Reader<'_>| -> io::Result<bool> {
        request.interface(ACTIVITY_MANAGER)?;
        if request.i32()? != 1 {
            return Ok(false);
        }
        let named = provider::read_uri(request).map_err(|_| io::ErrorKind::InvalidData)?;
        let (_pid, _uid) = (request.i32()?, request.i32()?);
        Ok(named == uri && request.i32()? == READ && request.i32()? == 0)
    };
    call.node == ACTIVITY_MANAGER_NODE
        && call.code == CHECK_URI_PERMISSION
        && asked(&mut request).unwrap_or(false)
}

impl<A: App> ActivityAuthority<'_, A> {
    /// Everything the app shares, or nothing.
    pub(super) fn receive_files(&mut self, uris: &[String]) -> io::Result<Folder> {
        self.receive_files_in(uris, &std::env::temp_dir())
    }

    pub(super) fn receive_files_in(
        &mut self,
        uris: &[String],
        parent: &Path,
    ) -> io::Result<Folder> {
        if !(1..=MAX_FILES).contains(&uris.len()) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let folder = Folder::create(parent)?;
        let mut buffer = Vec::new();
        let mut left = MAX_BYTES;
        for uri in uris {
            let file = self.open_shared(uri)?;
            // An item of the system providers has a number for a segment.
            let name = (self.media().name(uri))
                .or_else(|| self.documents.name(uri))
                .unwrap_or_else(|| last_segment(uri));
            left -= folder.add_buffered(&name, &file, left, &mut buffer)?;
        }
        Ok(folder)
    }

    /// Stage one APK from a granted `content://` URI into a private folder as
    /// `package.apk` after checking ZIP/APK magic bytes.
    pub(super) fn receive_apk(&mut self, uri: &str) -> io::Result<Folder> {
        let file = self.open_shared(uri)?;
        let folder = Folder::create(&std::env::temp_dir())?;
        folder.add_apk(&file, MAX_BYTES)?;
        Ok(folder)
    }

    fn open_shared(&mut self, uri: &str) -> io::Result<Arc<File>> {
        let authority = (uri.strip_prefix("content://"))
            .and_then(|rest| rest.split('/').next())
            .ok_or(io::ErrorKind::InvalidInput)?;
        if authority == documents::AUTHORITY {
            return (self.documents.shared(uri)).map(Arc::new);
        }
        if authority == media::AUTHORITY {
            let file = self.media().open(uri, "r");
            return (file.map(Arc::new)).map_err(|_| io::ErrorKind::PermissionDenied.into());
        }
        let (provider, handle) = (self.start.bind.providers.iter())
            .enumerate()
            .find(|(_, provider)| {
                (provider.authority.as_deref())
                    .is_some_and(|names| names.split(';').any(|name| name == authority))
            })
            .and_then(|(at, provider)| {
                let known = self.providers.iter().find(|(place, _)| *place == at)?;
                Some((provider, known.1))
            })
            // Another application answers for it, and there is none here.
            .ok_or(io::ErrorKind::NotFound)?;
        let grants = provider.grant_uri_permissions;
        let uid = self.start.uid;
        let mut expected = |call: &Call<'_>| {
            let own =
                call.uid == uid && FixturePrincipal::matches_visual_context(call.security_context);
            asks_reading(call, uri).then(|| {
                let mut reply = Writer::default();
                reply.i32(0).i32(if own && grants { 0 } else { -1 });
                Parcel::new(reply.bytes, Vec::new())
            })
        };
        let request = open_request(SYSTEM_UID, uri);
        let mut reply = (self.app).ask(handle, OPEN_FILE, &request, &mut expected)?;
        let mut answer = Reader::new(&reply.bytes);
        // No exception, a ParcelFileDescriptor and no status channel.
        if (answer.i32()?, answer.i32()?, answer.i32()?) != (0, 1, 0) || !reply.provided {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        (reply.file.take()).ok_or_else(|| io::ErrorKind::InvalidData.into())
    }
}

#[cfg(test)]
mod tests;
