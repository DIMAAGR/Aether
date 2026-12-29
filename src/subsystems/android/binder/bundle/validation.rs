//! Bound lengths before decoding or publishing any supported type.
use super::*;

pub(super) fn invalid() -> io::Error {
    ErrorKind::InvalidData.into()
}

pub(super) fn parcelables(list: &[u8]) -> Option<Vec<&[u8]>> {
    let mut list = Reader::new(list);
    let count = list.i32().ok()?;
    if !(0..=MAX_ENTRIES).contains(&count) {
        return None;
    }
    (0..count)
        .map(|_| {
            if list.i32().ok()? != VAL_PARCELABLE {
                return None;
            }
            let length = usize::try_from(list.i32().ok()?).ok()?;
            list.take(length).ok()
        })
        .collect()
}

/// `TextUtils.writeToParcel` without spans.
pub(crate) fn text(reader: &mut Reader<'_>) -> io::Result<Option<String>> {
    let kind = reader.i32()?;
    if !matches!(kind, 0 | 1) {
        return Err(invalid());
    }
    let value = reader.string8()?;
    if kind == 0 && value.is_some() && reader.i32()? != 0 {
        return Err(ErrorKind::Unsupported.into());
    }
    Ok(value)
}

/// Bound the outer Java Bundle without instantiating its entries. Callers
/// consuming only this envelope must reject nested Binder objects separately.
pub(crate) fn envelope<'a>(request: &mut Reader<'a>) -> io::Result<Option<&'a [u8]>> {
    let length = request.i32()?;
    if length < 0 {
        return Ok(None);
    }
    if length == 0 {
        return Ok(Some(&[]));
    }
    if length % 4 != 0 || request.i32()? != MAGIC {
        return Err(invalid());
    }
    let data = request.take(length as usize)?;
    validate_body(data)?;
    Ok(Some(data))
}

pub(super) fn validate_body(data: &[u8]) -> io::Result<()> {
    let count = Reader::new(data).i32()?;
    if count < 0 || count as usize > (data.len() - 4) / 8 || (count == 0 && data.len() != 4) {
        return Err(invalid());
    }
    Ok(())
}

/// The texts at the start of a Bundle body, up to the first value of a type
/// without a known length. Never an error: the rest is only not told.
pub(crate) fn legible(data: &[u8]) -> Vec<(String, String)> {
    let mut texts = Vec::new();
    let mut body = Reader::new(data.get(4..).unwrap_or_default());
    let mut entry = |texts: &mut Vec<(String, String)>| -> io::Result<()> {
        let key = body.string()?;
        let words = match body.i32()? {
            VAL_NULL => 0,
            VAL_STRING => {
                texts.extend(body.nullable_string()?.map(|text| (key, text)));
                0
            }
            VAL_CHARSEQUENCE => {
                let kind = body.i32()?;
                if !matches!(kind, 0 | 1) {
                    return Err(invalid());
                }
                let text = body.string8()?;
                let written = text.is_some();
                texts.extend(text.map(|text| (key, text)));
                // The spans of a styled text have no length.
                if kind == 0 && written && body.i32()? != 0 {
                    return Err(ErrorKind::Unsupported.into());
                }
                0
            }
            // Integer, short, float, boolean, byte and char.
            1 | 5 | 7 | 9 | 20 | 29 => 1,
            // Long and double.
            6 | 8 => 2,
            // `Parcel.isLengthPrefixed`.
            2 | 4 | 11 | 12 | 16 | 17 | 21 => {
                let length = usize::try_from(body.i32()?).map_err(|_| invalid())?;
                body.take(length)?;
                0
            }
            _ => return Err(ErrorKind::Unsupported.into()),
        };
        body.take(words * 4).map(drop)
    };
    let mut count = [0; 4];
    if let Some(head) = data.get(..4) {
        count.copy_from_slice(head);
    }
    // The count is the first word of the body.
    for _ in 0..i32::from_le_bytes(count).clamp(0, MAX_ENTRIES) {
        if entry(&mut texts).is_err() {
            break;
        }
    }
    texts
}

/// `Parcel.readBundle`: `None` for a null bundle.
pub(crate) fn read(request: &mut Reader<'_>) -> io::Result<Option<Vec<(String, Value)>>> {
    let Some(data) = envelope(request)? else {
        return Ok(None);
    };
    if data.is_empty() {
        return Ok(Some(Vec::new()));
    }
    let mut body = Reader::new(data);
    let count = body.i32()?;
    if !(0..=MAX_ENTRIES).contains(&count) {
        return Err(invalid());
    }
    let mut entries = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let key = body.string()?;
        let value = match body.i32()? {
            VAL_NULL => Value::Null,
            VAL_STRING => body.nullable_string()?.map_or(Value::Null, Value::String),
            VAL_INTEGER => Value::Integer(body.i32()?),
            VAL_LONG => Value::Long(body.i64()?),
            VAL_FLOAT => Value::Float(f32::from_bits(body.i32()? as u32)),
            VAL_BOOLEAN => Value::Boolean(body.i32()? != 0),
            _ => return Err(ErrorKind::Unsupported.into()),
        };
        if entries.iter().any(|(k, _)| *k == key) {
            return Err(invalid());
        }
        entries.push((key, value));
    }
    if !body.is_empty() {
        return Err(invalid());
    }
    Ok(Some(entries))
}

/// `String.hashCode`, the order `ArrayMap` and `ArraySet` keep keys in.
pub(crate) fn java_hash(key: &str) -> i32 {
    key.encode_utf16()
        .fold(0i32, |h, unit| h.wrapping_mul(31).wrapping_add(unit.into()))
}

pub(crate) fn string16(writer: &mut Writer, units: &[u16]) {
    writer.i32(units.len() as i32);
    for unit in units.iter().chain(&[0]) {
        writer.bytes.extend_from_slice(&unit.to_le_bytes());
    }
    writer
        .bytes
        .resize(writer.bytes.len().next_multiple_of(4), 0);
}

/// `Parcel.writeBundle` of a non-null bundle. Returns the offsets of the
/// file objects written.
pub(crate) fn write(writer: &mut Writer, mut entries: Vec<(&str, Reply<'_>)>) -> Vec<u64> {
    let mut offsets = Vec::new();
    if entries.is_empty() {
        writer.i32(0);
        return offsets;
    }
    entries.sort_by_key(|(key, _)| java_hash(key));
    let length_at = writer.bytes.len();
    writer.i32(-1).i32(MAGIC);
    let start = writer.bytes.len();
    writer.i32(entries.len() as i32);
    for (key, value) in entries {
        writer.string(key);
        match value {
            Reply::String(None) => {
                writer.i32(VAL_NULL);
            }
            Reply::String(Some(units)) => {
                writer.i32(VAL_STRING);
                string16(writer, units);
            }
            // Parcel.writeValue selects VAL_MAP before Serializable.
            Reply::StringMap(rows) => {
                writer.i32(VAL_MAP);
                let at = writer.bytes.len();
                writer.i32(0).i32(rows.len() as i32);
                for (name, value) in rows {
                    writer.i32(VAL_STRING).string(name);
                    if let Some(units) = value {
                        writer.i32(VAL_STRING);
                        string16(writer, units);
                    } else {
                        writer.i32(VAL_NULL);
                    }
                }
                let size = (writer.bytes.len() - at - 4) as i32;
                writer.bytes[at..at + 4].copy_from_slice(&size.to_le_bytes());
            }
            Reply::Integer(value) => {
                writer.i32(VAL_INTEGER).i32(value);
            }
            Reply::Float(value) => {
                writer.i32(VAL_FLOAT).i32(value.to_bits() as i32);
            }
            Reply::Boolean(value) => {
                writer.i32(VAL_BOOLEAN).i32(value.into());
            }
            Reply::Uri(uri) => {
                writer.i32(VAL_PARCELABLE);
                let at = writer.bytes.len();
                (writer.i32(0).string("android.net.Uri$StringUri").i32(1)).string8(Some(uri));
                let size = (writer.bytes.len() - at - 4) as i32;
                writer.bytes[at..at + 4].copy_from_slice(&size.to_le_bytes());
            }
            Reply::Parcelable(class, fields) => {
                writer.i32(VAL_PARCELABLE);
                let at = writer.bytes.len();
                writer.i32(0).string(class);
                writer.bytes.extend_from_slice(fields);
                let size = (writer.bytes.len() - at - 4) as i32;
                writer.bytes[at..at + 4].copy_from_slice(&size.to_le_bytes());
            }
            Reply::IntArray => {
                writer.i32(VAL_PARCELABLE);
                let prefix = writer.bytes.len();
                writer
                    .i32(-1)
                    .string("android.util.MemoryIntArray")
                    .string("android.os.ParcelFileDescriptor")
                    .i32(0);
                offsets.push(writer.bytes.len() as u64);
                writer.i32(TYPE_FD as i32).i32(0).i64(0).i64(1);
                let size = (writer.bytes.len() - prefix - 4) as i32;
                writer.bytes[prefix..prefix + 4].copy_from_slice(&size.to_le_bytes());
            }
        }
    }
    let length = (writer.bytes.len() - start) as i32;
    writer.bytes[length_at..length_at + 4].copy_from_slice(&length.to_le_bytes());
    offsets
}
