use super::*;
use crate::core::constants::android::content as content_types;
use crate::core::constants::android::identity::PLATFORM_PACKAGE;

/// The last segment of the URI. An encoded slash belongs to a path inside the
/// provider.
pub(super) fn last_segment(uri: &str) -> String {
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
pub(super) fn visible(name: &str) -> String {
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
    source
        .i32(-1)
        .i32(uid as i32)
        .i32(0)
        .string(PLATFORM_PACKAGE);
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
    pub(in super::super) fn receive_files(&mut self, uris: &[String]) -> io::Result<Folder> {
        self.receive_files_in(uris, &std::env::temp_dir())
    }

    pub(in super::super) fn receive_files_in(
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
            let (file, name) = self.open_shared(uri)?;
            let name = name.unwrap_or_else(|| last_segment(uri));
            left -= folder.add_buffered(&name, &file, left, &mut buffer)?;
        }
        Ok(folder)
    }

    /// Stage one APK from a granted `content://` URI into a private folder as
    /// `package.apk` after checking ZIP/APK magic bytes.
    pub(in super::super) fn receive_apk(&mut self, uri: &str) -> io::Result<Folder> {
        let (file, _) = self.open_shared(uri)?;
        let folder = Folder::create(&std::env::temp_dir())?;
        folder.add_apk(&file, MAX_BYTES)?;
        Ok(folder)
    }

    /// The file, and its name when a system provider answers: there the last
    /// segment is only a number.
    fn open_shared(&mut self, uri: &str) -> io::Result<(Arc<File>, Option<String>)> {
        let authority = (uri.strip_prefix(content_types::URI_PREFIX))
            .and_then(|rest| rest.split('/').next())
            .ok_or(io::ErrorKind::InvalidInput)?;
        if authority == documents::AUTHORITY {
            let file = self.documents.shared(uri)?;
            return Ok((Arc::new(file), self.documents.name(uri)));
        }
        if authority == media::AUTHORITY {
            let (file, name) =
                (self.media().open_named(uri)).map_err(|_| io::ErrorKind::PermissionDenied)?;
            return Ok((Arc::new(file), Some(name)));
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
        let file = reply.file.take().ok_or(io::ErrorKind::InvalidData)?;
        Ok((file, None))
    }
}
