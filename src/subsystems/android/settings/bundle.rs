//! `android.os.Bundle` as r1 `BaseBundle.writeToParcelInner` and
//! `readFromParcelInner` lay it out, for the value types the settings calls
//! carry. A value of another type is refused, never skipped: most types
//! carry no length.
use crate::subsystems::android::binder::{
    TYPE_FD,
    wire::{Reader, Writer},
};
use std::io::{self, ErrorKind};

/// `BaseBundle.BUNDLE_MAGIC`, "BNDL".
const MAGIC: i32 = 0x4C44_4E42;
const VAL_NULL: i32 = -1;
const VAL_STRING: i32 = 0;
const VAL_INTEGER: i32 = 1;
const VAL_PARCELABLE: i32 = 4;
const VAL_LONG: i32 = 6;
const VAL_BOOLEAN: i32 = 9;
const MAX_ENTRIES: i32 = 64;

fn invalid() -> io::Error {
    ErrorKind::InvalidData.into()
}

/// A request value. The settings calls read only presence and integers.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Value {
    Null,
    String(String),
    Integer(i32),
    Long(i64),
    Boolean(bool),
}

/// `Parcel.readBundle`: `None` for a null bundle.
pub(super) fn read(request: &mut Reader<'_>) -> io::Result<Option<Vec<(String, Value)>>> {
    let length = request.i32()?;
    if length < 0 {
        return Ok(None);
    }
    if length == 0 {
        return Ok(Some(Vec::new()));
    }
    if length % 4 != 0 || request.i32()? != MAGIC {
        return Err(invalid());
    }
    let mut body = Reader::new(request.take(length as usize)?);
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

/// A reply value.
pub(super) enum Reply<'a> {
    /// A string as UTF-16 units, or null.
    String(Option<&'a [u16]>),
    Integer(i32),
    /// A `MemoryIntArray`: its `ParcelFileDescriptor`, without a comm fd.
    IntArray,
}

/// `String.hashCode`, the order `ArrayMap` keeps its keys in.
fn java_hash(key: &str) -> i32 {
    key.encode_utf16()
        .fold(0i32, |h, unit| h.wrapping_mul(31).wrapping_add(unit.into()))
}

pub(super) fn string16(writer: &mut Writer, units: &[u16]) {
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
pub(super) fn write(writer: &mut Writer, mut entries: Vec<(&str, Reply<'_>)>) -> Vec<u64> {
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
            Reply::Integer(value) => {
                writer.i32(VAL_INTEGER).i32(value);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_follow_the_java_hash_order() {
        assert_eq!(java_hash("_track_generation"), -2_065_480_981);
        assert_eq!(java_hash("value"), 111_972_721);
        assert_eq!(java_hash("_generation_index"), 302_802_250);
        assert_eq!(java_hash("_generation"), 1_394_015_927);
    }

    #[test]
    fn requests_round_trip_and_refuse_what_they_cannot_skip() {
        let mut writer = Writer::default();
        write(
            &mut writer,
            vec![("b", Reply::Integer(7)), ("a", Reply::String(None))],
        );
        let entries = read(&mut Reader::new(&writer.bytes)).unwrap().unwrap();
        assert_eq!(
            entries,
            [("a".into(), Value::Null), ("b".into(), Value::Integer(7))]
        );
        assert_eq!(
            read(&mut Reader::new(&(-1i32).to_le_bytes())).unwrap(),
            None
        );
        let mut parcelable = writer.bytes.clone();
        parcelable[20..24].copy_from_slice(&VAL_PARCELABLE.to_le_bytes());
        assert_eq!(
            read(&mut Reader::new(&parcelable)).unwrap_err().kind(),
            ErrorKind::Unsupported
        );
        let mut magic = writer.bytes.clone();
        magic[4] ^= 1;
        assert!(read(&mut Reader::new(&magic)).is_err());
    }
}
