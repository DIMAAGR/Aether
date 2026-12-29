//! `IContentProvider` as the providers of this authority speak it.
use super::*;
use std::path::Path;

pub(super) const PROVIDER: &str = "android.content.IContentProvider";

// IContentProvider, Android 15 r1.
pub(super) const QUERY: u32 = 1;
pub(super) const GET_TYPE: u32 = 2;
pub(super) const DELETE: u32 = 4;
pub(super) const UPDATE: u32 = 10;
pub(super) const OPEN_FILE: u32 = 14;
pub(super) const OPEN_ASSET_FILE: u32 = 15;
pub(super) const CALL: u32 = 21;
pub(super) const GET_STREAM_TYPES: u32 = 22;
pub(super) const OPEN_TYPED_ASSET_FILE: u32 = 23;
pub(super) const CREATE_CANCELLATION_SIGNAL: u32 = 24;
pub(super) const CANONICALIZE: u32 = 25;
pub(super) const UNCANONICALIZE: u32 = 26;
pub(super) const CHECK_URI_PERMISSION: u32 = 28;
pub(super) const GET_TYPE_ASYNC: u32 = 29;

pub(super) const READ: i32 = 1;
pub(super) const WRITE: i32 = 2;
// `DatabaseUtils.writeExceptionToParcel`.
pub(super) const DB_FILE_NOT_FOUND: i32 = 1;
pub(super) const DB_ILLEGAL_ARGUMENT: i32 = 2;
pub(super) const DB_UNSUPPORTED: i32 = 3;
pub(super) const DB_SQLITE: i32 = 9;

/// `MimeTypeMap` of the extensions that the apps of the catalogue ask about.
pub(super) fn mime(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    // The longest recognized suffix is "markdown".
    let mut buffer = [0; "markdown".len()];
    let Some(bytes) = buffer.get_mut(..extension.len()) else {
        return "application/octet-stream";
    };
    bytes.copy_from_slice(extension.as_bytes());
    bytes.make_ascii_lowercase();
    match std::str::from_utf8(bytes).expect("ASCII folding preserves UTF-8") {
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
        "bmp" => "image/x-ms-bmp",
        "heic" => "image/heic",
        "heif" => "image/heif",
        "avif" => "image/avif",
        "dng" => "image/x-adobe-dng",
        "svg" => "image/svg+xml",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "ogg" => "audio/ogg",
        "opus" => "audio/ogg",
        "flac" => "audio/flac",
        "aac" => "audio/aac",
        "wav" => "audio/x-wav",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "3gp" => "video/3gpp",
        "mov" => "video/quicktime",
        "avi" => "video/avi",
        "apk" => "application/vnd.android.package-archive",
        _ => "application/octet-stream",
    }
}

/// `FileUtils.translateModeStringToPosix`.
pub(super) fn open_mode(mode: &str) -> Option<(i32, i32)> {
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

/// AttributionSourceState. The session already named the caller.
pub(super) fn skip_attribution(request: &mut Reader<'_>) -> io::Result<()> {
    let size = usize::try_from(request.i32()?)
        .ok()
        .and_then(|size| size.checked_sub(4))
        .ok_or(io::ErrorKind::InvalidData)?;
    request.take(size).map(drop)
}

pub(super) fn read_projection(request: &mut Reader<'_>) -> Result<Vec<String>, Refusal> {
    let count = request.i32().map_err(malformed)?;
    if !(0..=64).contains(&count) {
        return Err(malformed(io::ErrorKind::InvalidData.into()));
    }
    (0..count)
        .map(|_| request.string())
        .collect::<io::Result<_>>()
        .map_err(malformed)
}

/// `ContentProvider.openTypedAssetFile`: only the type the file has.
pub(super) fn typed(kind: &str, wanted: &str) -> Result<(), Refusal> {
    let matches = wanted == "*/*"
        || wanted == kind
        || (wanted.strip_suffix('*'))
            .is_some_and(|group| group.ends_with('/') && kind.starts_with(group));
    if matches {
        return Ok(());
    }
    Err(Refusal::Exception(
        DB_FILE_NOT_FOUND,
        "the file has another type".into(),
    ))
}

/// The descriptor of `file`, after the status that `reply` already carries.
pub(super) fn opened(file: File, mode: &str, code: u32, mut reply: Writer) -> Parcel {
    reply.i32(1).i32(0);
    let offsets = vec![reply.bytes.len() as u64];
    (reply.i32(crate::android::binder::TYPE_FD as i32))
        .i32(0)
        .i64(0)
        .i64(1);
    if code != OPEN_FILE {
        // The whole file, AssetFileDescriptor.UNKNOWN_LENGTH.
        reply.i64(0).i64(-1).i32(0);
    }
    let mut parcel = Parcel::new(reply.bytes, offsets);
    parcel.file = Some(Arc::new(file));
    parcel.document = true;
    parcel.write_only = mode.starts_with('w');
    parcel
}

/// What every binder answers about itself.
pub(super) fn greet(code: u32) -> Option<Parcel> {
    let mut reply = Writer::default();
    match code {
        PING => {}
        INTERFACE => {
            reply.string(PROVIDER);
        }
        _ => return None,
    }
    Some(Parcel::new(reply.bytes, Vec::new()))
}

pub(super) fn known(code: u32) -> bool {
    matches!(code, PING | INTERFACE) || (1..=28).contains(&code)
}

/// The URI and the callback of a one-way `IContentProvider.getTypeAsync`.
pub(super) fn type_question(call: &Call<'_>) -> io::Result<(String, u32)> {
    let mut request = Reader::with_objects(call.parcel, call.objects);
    request.interface(PROVIDER)?;
    if call.code != GET_TYPE_ASYNC {
        return Err(io::ErrorKind::Unsupported.into());
    }
    skip_attribution(&mut request)?;
    let uri = read_uri(&mut request).map_err(|_| io::ErrorKind::InvalidData)?;
    Ok((uri, request.handle()?))
}

/// The answer to the callback of a type question.
pub(super) fn type_answer(kind: Option<&str>) -> Parcel {
    let kind: Option<Vec<u16>> = kind.map(|kind| kind.encode_utf16().collect());
    let mut answer = Writer::default();
    answer.interface("android.os.IRemoteCallback").i32(1);
    let entries = vec![(
        "result",
        crate::android::binder::bundle::Reply::String(kind.as_deref()),
    )];
    crate::android::binder::bundle::write(&mut answer, entries);
    Parcel::new(answer.bytes, Vec::new())
}
