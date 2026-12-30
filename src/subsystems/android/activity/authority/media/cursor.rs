use crate::core::constants::android::intent as intent_keys;
use super::*;

// The original MediaStore fixture resolves this node through cursor::.
#[cfg(test)]
pub(super) use super::super::cursor::FIRST_OPEN_NODE;

pub(super) fn row(item: &Item, extras: usize) -> Row {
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

impl Media {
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
            bundle::write(&mut reply, vec![(intent_keys::EXTRA_STREAM, stream)]);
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
                let (file, mode) = if call.code == OPEN_TYPED_ASSET_FILE {
                    let item = self.item(&uri)?;
                    typed(item.kind().unwrap_or_default(), &argument)?;
                    (self.open_item(&item, READ, libc::O_RDONLY)?, "r")
                } else {
                    (self.open(&uri, &argument)?, argument.as_str())
                };
                return Ok(opened(file, mode, call.code, reply));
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

    pub(in super::super) fn answer(&self, call: &Call<'_>, cursors: &mut Cursors) -> Parcel {
        if let Some(reply) = greet(call.code) {
            return reply;
        }
        (self.serve(call, cursors)).unwrap_or_else(|Refusal::Exception(code, reason)| {
            let mut reply = Writer::default();
            crate::android::binder::refusal::write_refusal(&mut reply, "media", call.code, code, &reason);
            Parcel::new(reply.bytes, Vec::new())
        })
    }
}
