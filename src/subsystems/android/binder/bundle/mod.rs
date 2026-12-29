//! `android.os.Bundle` as r1 `BaseBundle.writeToParcelInner` and
//! `readFromParcelInner` lay it out, for the value types the settings calls
//! and `bindApplication` carry. A value of another type is refused, never
//! skipped: most types carry no length.
#![cfg_attr(
    not(any(test, feature = "keystore")),
    expect(
        dead_code,
        reason = "composed by the QuickCore regime (AET-169 G12); remove when it lands"
    )
)]

mod images;
mod objects;
mod validation;

pub(crate) use images::without_pictures;
use validation::{invalid, parcelables, validate_body};
pub(crate) use validation::{envelope, java_hash, legible, read, string16, text, write};

use super::{
    TYPE_FD,
    kept::Kept,
    wire::{Reader, Writer},
};
use std::{
    io::{self, ErrorKind},
    sync::Arc,
};

/// `BaseBundle.BUNDLE_MAGIC`, "BNDL".
const MAGIC: i32 = 0x4C44_4E42;
const VAL_NULL: i32 = -1;
const VAL_STRING: i32 = 0;
const VAL_MAP: i32 = 2;
const VAL_INTEGER: i32 = 1;
pub(crate) const VAL_PARCELABLE: i32 = 4;
const VAL_LONG: i32 = 6;
const VAL_FLOAT: i32 = 7;
const VAL_BOOLEAN: i32 = 9;
const VAL_CHARSEQUENCE: i32 = 10;
pub(crate) const MAX_ENTRIES: i32 = 512;
/// The arguments one SQLite statement of the app may bind.
const MAX_STRINGS: i32 = 999;

const VAL_LIST: i32 = 11;
const VAL_STRINGARRAY: i32 = 14;
const VAL_INTARRAY: i32 = 18;
const VAL_BUNDLE: i32 = 3;
const VAL_BYTEARRAY: i32 = 13;
const VAL_SPARSEARRAY: i32 = 12;
const VAL_PARCELABLEARRAY: i32 = 16;
const VAL_OBJECTARRAY: i32 = 17;
const VAL_SERIALIZABLE: i32 = 21;

/// A value read from a bundle.
#[derive(Debug, PartialEq)]
pub(crate) enum Value {
    Null,
    String(String),
    Integer(i32),
    Long(i64),
    Float(f32),
    Boolean(bool),
}

/// A value of the extras of an intent for the system.
#[derive(Debug, PartialEq)]
pub(crate) enum Extra<'a> {
    Text(String),
    Strings(Vec<String>),
    Integer(i32),
    Long(i64),
    Boolean(bool),
    Parcelable(&'a [u8]),
    /// A list of nothing but parcelables.
    Parcelables(Vec<&'a [u8]>),
    /// Skipped, but known to be there.
    Other,
}

/// One entry of a Bundle and where it is in the body.
struct Entry<'a> {
    key: String,
    /// `None` is a null value.
    value: Option<Extra<'a>>,
    span: std::ops::Range<usize>,
}

/// Marshalled data travelling back to the very same app process. Never
/// resolve its class names, log its contents or propagate live foreign
/// binder/FD objects; only null `TYPE_BINDER` markers and caller-verified
/// local authority nodes (e.g. session `PendingIntent` tokens inside
/// `Notification` extras) retain their offsets when re-emitted.
#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct PrivateExtras {
    body: Box<[u8]>,
    local_binders: Box<[(u64, u64)]>,
    handles: Box<[(u64, u32)]>,
    kept: Option<Keeping>,
}

/// What the owner agreed to pass on, and the references that this keeps.
#[derive(Clone, PartialEq, Eq)]
struct Keeping {
    offsets: Box<[u64]>,
    _references: Arc<Kept>,
}

impl std::fmt::Debug for PrivateExtras {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("PrivateExtras")
            .field(&self.body.len())
            .finish()
    }
}

/// A reply value.
pub(crate) enum Reply<'a> {
    /// A string as UTF-16 units, or null.
    String(Option<&'a [u16]>),
    StringMap(Vec<(&'a str, Option<&'a [u16]>)>),
    Integer(i32),
    Float(f32),
    Boolean(bool),
    /// A `Uri`.
    Uri(&'a str),
    /// A `MemoryIntArray`: its `ParcelFileDescriptor`, without a comm fd.
    IntArray,
    /// The class name and the fields of a parcelable without objects.
    Parcelable(&'a str, &'a [u8]),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extras_that_fill_in_do_not_replace_and_bring_no_object() {
        let extras = |entries: &[(&str, i32)]| {
            let mut body = Writer::default();
            body.i32(entries.len() as i32);
            for (key, value) in entries {
                body.string(key).i32(VAL_INTEGER).i32(*value);
            }
            PrivateExtras::of(body.bytes)
        };
        let both = extras(&[("id", 1), ("own", 2)]).filled(extras(&[("id", 9), ("status", 3)]));
        let expected = [("id", 1), ("own", 2), ("status", 3)]
            .map(|(key, value)| (key.to_string(), Extra::Integer(value)));
        assert_eq!(both.unwrap().asked_entries().unwrap(), expected);
        assert_eq!(PrivateExtras::default().filled(extras(&[("a", 1)])), Some(extras(&[("a", 1)])));
        assert_eq!(extras(&[("a", 1)]).filled(PrivateExtras::default()), Some(extras(&[("a", 1)])));
        let mut live = extras(&[("b", 1)]);
        live.handles = [(0, 7)].into();
        assert_eq!(extras(&[("a", 1)]).filled(live), None);
        let mut unknown = Writer::default();
        unknown.i32(1).string("x").i32(99).i32(0);
        assert_eq!(PrivateExtras::of(unknown.bytes).filled(extras(&[("a", 1)])), None);
    }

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

    #[test]
    fn an_int_array_carries_one_file_object() {
        let mut writer = Writer::default();
        writer.i32(0);
        let offsets = write(&mut writer, vec![("t", Reply::IntArray)]);
        // Status, length, magic, count, key "t" (8), type, parcelable size,
        // two class names (60 and 68), and the comm-fd flag.
        assert_eq!(offsets, [4 + 4 + 4 + 4 + 8 + 4 + 4 + 60 + 68 + 4]);
        let at = offsets[0] as usize;
        assert_eq!(writer.bytes[at..at + 4], TYPE_FD.to_le_bytes());
        assert_eq!(writer.bytes.len(), at + 24);
    }

    #[test]
    fn a_rebuilt_bundle_keeps_the_rest_and_moves_its_binders() {
        let first = PrivateExtras::default()
            .with(
                &[],
                &[
                    ("authtoken", Extra::Text("secret".into())),
                    ("accountType", Extra::Text("org.example".into())),
                    ("time", Extra::Long(-1)),
                ],
            )
            .unwrap();
        let shown = first
            .with(&["authtoken"], &[("time", Extra::Long(5)), ("ok", Extra::Boolean(true))])
            .unwrap();
        let mut entries = shown.whole_entries().unwrap();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            entries,
            [
                ("accountType".to_owned(), Extra::Text("org.example".into())),
                ("ok".to_owned(), Extra::Boolean(true)),
                ("time".to_owned(), Extra::Long(5)),
            ]
        );
        assert!(!shown.body.windows(12).any(|w| w == *b"s\0e\0c\0r\0e\0t\0"));

        // A binder goes along with its entry, wherever that one ends up.
        let mut w = Writer::default();
        w.i32(2).string("a").i32(VAL_NULL).string("b").i32(VAL_PARCELABLE).i32(24);
        let at = w.bytes.len() as u64;
        w.bytes.extend([7; 24]);
        let with_binder = PrivateExtras {
            body: w.bytes.into(),
            local_binders: Box::new([(at, 9)]),
            ..Default::default()
        };
        let moved = with_binder.with(&["a"], &[]).unwrap();
        let [(now, 9)] = *moved.local_binders else {
            panic!("the binder is lost")
        };
        assert!(now < at);
        assert_eq!(moved.body[now as usize..][..24], [7; 24]);
        assert!(with_binder.with(&["b"], &[]).unwrap().local_binders.is_empty());
    }

    #[test]
    fn private_extras_preserves_only_allowed_local_binder_offsets() {
        const TYPE_BINDER: u32 = 0x7362_2a85;
        const SENDER_NODE: u64 = 1 << 33;
        const FOREIGN_NODE: u64 = 99;
        let mut body = Writer::default();
        body.i32(1); // valid Bundle entry count header
        // Null TYPE_BINDER at 4, allowed sender node at 28, disallowed local node at 52,
        // mismatched binder/cookie at 76, TYPE_FD at 100.
        let null_off = body.bytes.len() as u64;
        body.i32(TYPE_BINDER as i32).i32(0).i64(0).i64(0);
        let sender_off = body.bytes.len() as u64;
        body.i32(TYPE_BINDER as i32)
            .i32(19)
            .i64(SENDER_NODE as i64)
            .i64(SENDER_NODE as i64);
        let foreign_off = body.bytes.len() as u64;
        body.i32(TYPE_BINDER as i32)
            .i32(0)
            .i64(FOREIGN_NODE as i64)
            .i64(FOREIGN_NODE as i64);
        let mismatch_off = body.bytes.len() as u64;
        body.i32(TYPE_BINDER as i32).i32(0).i64(11).i64(22);
        let fd_off = body.bytes.len() as u64;
        body.i32(TYPE_FD as i32).i32(0).i64(5).i64(0);
        let mut wire = Writer::default();
        wire.i32(99);
        wire.i32(body.bytes.len() as i32).i32(MAGIC);
        let start = wire.bytes.len() as u64;
        wire.bytes.extend_from_slice(&body.bytes);
        let offsets = [
            start + null_off,
            start + sender_off,
            start + foreign_off,
            start + mismatch_off,
            start + fd_off,
        ];
        let mut reader = Reader::with_objects(&wire.bytes, &offsets);
        assert_eq!(reader.i32().unwrap(), 99);
        let extras = PrivateExtras::read(&mut reader).unwrap().unwrap();
        let mut out = Writer::default();
        let mut out_offsets = Vec::new();
        out.i32(7);
        extras.write_with_objects(&mut out, &mut out_offsets, |node| node == SENDER_NODE);
        // Header (4) + len (4) + MAGIC (4) + {null_off (4), sender_off (28)}.
        assert_eq!(out_offsets, vec![16, 40]);
    }
}
