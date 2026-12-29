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
use super::{
    TYPE_FD,
    wire::{Reader, Writer},
};
use super::kept::Kept;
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

fn invalid() -> io::Error {
    ErrorKind::InvalidData.into()
}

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

fn parcelables(list: &[u8]) -> Option<Vec<&[u8]>> {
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

fn validate_body(data: &[u8]) -> io::Result<()> {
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

const VAL_LIST: i32 = 11;
const VAL_STRINGARRAY: i32 = 14;
const VAL_INTARRAY: i32 = 18;
const VAL_BUNDLE: i32 = 3;
const VAL_BYTEARRAY: i32 = 13;
const VAL_SPARSEARRAY: i32 = 12;
const VAL_PARCELABLEARRAY: i32 = 16;
const VAL_OBJECTARRAY: i32 = 17;
const VAL_SERIALIZABLE: i32 = 21;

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

/// `MediaMetadata` as a typed object without its pictures. Their pixels are in
/// memory of the app, which does not go along, and a reader would fail on them.
pub(crate) fn without_pictures(object: &[u8]) -> io::Result<Vec<u8>> {
    let mut request = Reader::new(object);
    if request.i32()? == 0 {
        return Ok(object.to_vec());
    }
    let Some(data) = envelope(&mut request)?.filter(|data| !data.is_empty()) else {
        return Ok(object.to_vec());
    };
    let mut body = Reader::new(data);
    // Preserve opaque values byte for byte. Recording only rejected ranges
    // lets us allocate the final output once, even if every picture is gone.
    let mut removed = Vec::new();
    let mut size = data.len();
    let count = body.i32()?;
    for _ in 0..count {
        let start = body.position() as usize;
        body.nullable_string()?;
        let mut picture = false;
        match body.i32()? {
            VAL_NULL => {}
            VAL_STRING => drop(body.nullable_string()?),
            VAL_CHARSEQUENCE => drop(text(&mut body)?),
            VAL_INTEGER | VAL_FLOAT | VAL_BOOLEAN => drop(body.i32()?),
            VAL_LONG => drop(body.i64()?),
            VAL_PARCELABLE | VAL_LIST | VAL_MAP => {
                let length = usize::try_from(body.i32()?).map_err(|_| invalid())?;
                let class = Reader::new(body.take(length)?).nullable_string();
                picture = matches!(class, Ok(Some(class)) if class == "android.graphics.Bitmap");
            }
            _ => return Err(ErrorKind::Unsupported.into()),
        }
        if picture {
            let span = start..body.position() as usize;
            size -= span.len();
            removed.push(span);
        }
    }
    if !body.is_empty() {
        return Err(invalid());
    }
    let rest = request.take(request.remaining())?;
    let mut whole = Writer::default();
    whole.bytes.reserve_exact(12 + size + rest.len());
    whole
        .i32(1)
        .i32(size as i32)
        .i32(MAGIC)
        .i32(count - removed.len() as i32);
    let mut start = 4;
    for span in removed {
        whole.bytes.extend_from_slice(&data[start..span.start]);
        start = span.end;
    }
    whole.bytes.extend_from_slice(&data[start..]);
    whole.bytes.extend_from_slice(rest);
    Ok(whole.bytes)
}

impl PrivateExtras {
    /// The count of the entries and the entries.
    pub(crate) fn of(body: Vec<u8>) -> Self {
        Self {
            body: body.into(),
            ..Default::default()
        }
    }

    pub(crate) fn read(request: &mut Reader<'_>) -> io::Result<Option<Self>> {
        let Some(data) = envelope(request)? else {
            return Ok(None);
        };
        Self::from_field(request, data).map(Some)
    }

    /// A locally written body, with positions relative to its first byte.
    /// No outer envelope exists yet. Apply the same checks as for a received body.
    pub(crate) fn from_body_with_objects(body: &[u8], objects: &[u64]) -> io::Result<Self> {
        let mut request = Reader::with_objects(body, objects);
        let data = request.take(body.len())?;
        if !data.is_empty() {
            validate_body(data)?;
        }
        Self::from_field(&request, data)
    }

    fn from_field(request: &Reader<'_>, data: &[u8]) -> io::Result<Self> {
        use super::wire::Binder;

        if data.len() > super::MAX_PARCEL {
            return Err(invalid());
        }
        // Keep one entry per occurrence for hold/release. A listed null has
        // a place on the wire but never needs a node owner's permission.
        let mut local_binders = Vec::new();
        let mut handles = Vec::new();
        for (at, object) in request.objects_in(data) {
            match object {
                Binder::Null => local_binders.push((at, 0)),
                Binder::Local(node) => local_binders.push((at, node)),
                Binder::Handle(handle) => handles.push((at, handle)),
            }
        }
        Ok(Self {
            body: data.into(),
            local_binders: local_binders.into(),
            handles: handles.into(),
            kept: None,
        })
    }

    /// The references inside, each as often as it is there.
    pub(crate) fn handles(&self) -> Vec<u32> {
        self.handles.iter().map(|(_, handle)| *handle).collect()
    }

    /// The objects of this session inside.
    pub(crate) fn nodes(&self) -> Vec<u64> {
        self.local_binders.iter().map(|(_, node)| *node).collect()
    }

    /// How many objects of `objects` are not one that [`Self::keep`] passes on.
    pub(crate) fn strange(&self, objects: usize, owned: impl Fn(u64) -> bool) -> bool {
        let known = (self.local_binders.iter())
            .filter(|(_, node)| *node == 0 || owned(*node))
            .count();
        known + self.handles.len() != objects
    }

    /// From now on the copies carry these references and the nodes `owned`.
    pub(crate) fn keep(&mut self, references: Arc<Kept>, owned: impl Fn(u64) -> bool) {
        let nodes = (self.local_binders.iter())
            .filter(|(_, node)| *node != 0 && owned(*node))
            .map(|(at, _)| *at);
        self.kept = Some(Keeping {
            offsets: nodes.chain(self.handles.iter().map(|(at, _)| *at)).collect(),
            _references: references,
        });
    }

    /// `Intent.fillIn` of the extras: these, and those of `other` under keys
    /// that are not here. `None` when a value has no known length, or when
    /// `other` brings an object, whose place would change.
    pub(crate) fn filled(mut self, other: Self) -> Option<Self> {
        if !other.local_binders.is_empty() || !other.handles.is_empty() {
            return None;
        }
        if self.body.is_empty() {
            return Some(other);
        }
        // Validate both bodies even when every incoming key is shadowed.
        // Keep the original allocation and references until a key is added.
        let mut body = None;
        let count = {
            let own = self.spans(true).ok()?;
            let mut count = own.len();
            for entry in other.spans(true).ok()? {
                if own.iter().all(|kept| kept.key != entry.key) {
                    body.get_or_insert_with(|| self.body.to_vec())
                        .extend_from_slice(&other.body[entry.span]);
                    count += 1;
                }
            }
            i32::try_from(count)
                .ok()
                .filter(|count| *count <= MAX_ENTRIES)?
        };
        if let Some(mut body) = body {
            body[..4].copy_from_slice(&count.to_le_bytes());
            self.body = body.into();
        }
        Some(self)
    }

    /// The entries that an intent for the system may carry. A value without a
    /// known length ends the read with an error, never a guess.
    pub(crate) fn entries(&self) -> io::Result<Vec<(String, Extra<'_>)>> {
        Ok(self
            .spans(false)?
            .into_iter()
            .map(|entry| (entry.key, entry.value.unwrap_or(Extra::Other)))
            .collect())
    }

    /// The same, where an array or a map of the app may be there and is skipped.
    pub(crate) fn asked_entries(&self) -> io::Result<Vec<(String, Extra<'_>)>> {
        let entries = self.spans(true)?.into_iter();
        Ok(entries.map(|entry| (entry.key, entry.value.unwrap_or(Extra::Other))).collect())
    }

    /// Every entry with a value, of all the kinds whose length is known.
    pub(crate) fn whole_entries(&self) -> io::Result<Vec<(String, Extra<'_>)>> {
        let entries = self.spans(true)?.into_iter();
        Ok(entries.filter_map(|entry| Some((entry.key, entry.value?))).collect())
    }

    fn spans(&self, nested: bool) -> io::Result<Vec<Entry<'_>>> {
        if self.body.is_empty() {
            return Ok(Vec::new());
        }
        let mut body = Reader::new(&self.body);
        let count = body.i32()?;
        if !(0..=MAX_ENTRIES).contains(&count) {
            return Err(invalid());
        }
        let sized = |body: &mut Reader<'_>| {
            let length = usize::try_from(body.i32()?).map_err(|_| invalid())?;
            body.take(length).map(drop)
        };
        let entries = (0..count)
            .map(|_| {
                let start = body.position() as usize;
                let key = body.string()?;
                let value = match body.i32()? {
                    VAL_NULL => None,
                    VAL_STRING => body.nullable_string()?.map(Extra::Text),
                    VAL_CHARSEQUENCE => text(&mut body)?.map(Extra::Text),
                    VAL_INTEGER => Some(Extra::Integer(body.i32()?)),
                    VAL_BOOLEAN => Some(Extra::Boolean(body.i32()? != 0)),
                    VAL_FLOAT => {
                        body.i32()?;
                        Some(Extra::Other)
                    }
                    VAL_LONG => Some(Extra::Long(body.i64()?)),
                    VAL_STRINGARRAY => {
                        let count = body.i32()?;
                        if !(0..=MAX_STRINGS).contains(&count) {
                            return Err(invalid());
                        }
                        let strings = (0..count).map(|_| body.string());
                        Some(Extra::Strings(strings.collect::<io::Result<_>>()?))
                    }
                    VAL_PARCELABLE => {
                        let length = usize::try_from(body.i32()?).map_err(|_| invalid())?;
                        Some(Extra::Parcelable(body.take(length)?))
                    }
                    VAL_LIST => {
                        let length = usize::try_from(body.i32()?).map_err(|_| invalid())?;
                        let list = parcelables(body.take(length)?);
                        Some(list.map_or(Extra::Other, Extra::Parcelables))
                    }
                    VAL_MAP | VAL_SPARSEARRAY | VAL_PARCELABLEARRAY | VAL_OBJECTARRAY
                    | VAL_SERIALIZABLE | VAL_BYTEARRAY
                        if nested =>
                    {
                        sized(&mut body)?;
                        Some(Extra::Other)
                    }
                    VAL_INTARRAY if nested => {
                        let bytes = usize::try_from(body.i32()?).ok();
                        body.take(bytes.and_then(|n| n.checked_mul(4)).ok_or_else(invalid)?)?;
                        Some(Extra::Other)
                    }
                    VAL_BUNDLE if nested => envelope(&mut body)?.map(|_| Extra::Other),
                    _ => return Err(ErrorKind::Unsupported.into()),
                };
                Ok(Entry {
                    key,
                    value,
                    span: start..body.position() as usize,
                })
            })
            .collect::<io::Result<Vec<_>>>()?;
        if nested && !body.is_empty() {
            return Err(invalid());
        }
        Ok(entries)
    }

    /// Visit present values before opening the first child with this key.
    /// A null first occurrence still wins. Resolve it after the visitor so
    /// filter errors precede rejection of any objects inside the child.
    pub(crate) fn visit_with_inner(
        &self,
        key: &str,
        mut visit: impl FnMut(String, Extra<'_>) -> io::Result<()>,
    ) -> io::Result<Option<Self>> {
        let mut child = None;
        for entry in self.spans(true)? {
            if child.is_none() && entry.key == key {
                child = Some(entry.span);
            }
            if let Some(value) = entry.value {
                visit(entry.key, value)?;
            }
        }
        let Some(range) = child else {
            return Ok(None);
        };
        let span = range.start as u64..range.end as u64;
        let mut places = (self.local_binders.iter().map(|(at, _)| at))
            .chain(self.handles.iter().map(|(at, _)| at));
        if places.any(|at| span.contains(at)) {
            return Err(ErrorKind::Unsupported.into());
        }
        let mut value = Reader::new(&self.body[range]);
        value.string()?;
        match value.i32()? {
            VAL_BUNDLE => Self::read(&mut value),
            VAL_NULL => Ok(None),
            _ => Err(invalid()),
        }
    }

    /// Where the objects of `value` are in it, one of the parcelables here.
    pub(crate) fn objects_in(&self, value: &[u8]) -> Vec<u64> {
        let offset = (value.as_ptr() as usize).checked_sub(self.body.as_ptr() as usize);
        let Some(start) = offset.filter(|start| start + value.len() <= self.body.len()) else {
            return Vec::new();
        };
        let span = start as u64..(start + value.len()) as u64;
        (self.local_binders.iter().map(|(at, _)| *at))
            .chain(self.handles.iter().map(|(at, _)| *at))
            .filter(|at| span.contains(at))
            .map(|at| at - span.start)
            .collect()
    }

    /// The same Bundle without the keys `removed`, and with those of `added`
    /// in place of what they had. The rest stays byte for byte, and nobody
    /// keeps its references yet.
    pub(crate) fn with(&self, removed: &[&str], added: &[(&str, Extra<'_>)]) -> io::Result<Self> {
        // A retained entry may change position after the stable hash sort.
        // Rebase each occurrence directly into the final tables in wire order.
        fn relocate<T: Copy>(
            original: &[(u64, T)],
            target: &mut Vec<(u64, T)>,
            span: &std::ops::Range<u64>,
            start: u64,
        ) {
            for &(at, id) in original {
                if span.contains(&at) {
                    target.push((start + (at - span.start), id));
                }
            }
        }

        enum Part {
            Original(std::ops::Range<usize>),
            Added(Vec<u8>),
        }
        let mut entries = Vec::new();
        let mut size = 4;
        for entry in self.spans(true)? {
            let key = entry.key.as_str();
            if removed.contains(&key) || added.iter().any(|(other, _)| *other == key) {
                continue;
            }
            size += entry.span.len();
            entries.push((java_hash(key), Part::Original(entry.span)));
        }
        for (key, value) in added {
            let mut w = Writer::default();
            w.string(key);
            match value {
                Extra::Text(text) => w.i32(VAL_STRING).string(text),
                Extra::Integer(number) => w.i32(VAL_INTEGER).i32(*number),
                Extra::Long(number) => w.i32(VAL_LONG).i64(*number),
                Extra::Boolean(yes) => w.i32(VAL_BOOLEAN).i32((*yes).into()),
                _ => return Err(ErrorKind::Unsupported.into()),
            };
            size += w.bytes.len();
            entries.push((java_hash(key), Part::Added(w.bytes)));
        }
        entries.sort_by_key(|(hash, ..)| *hash);
        let (mut w, mut local_binders) = (Writer::default(), Vec::new());
        let mut handles = Vec::new();
        w.bytes.reserve_exact(size);
        w.i32(entries.len() as i32);
        for (_, part) in entries {
            match part {
                Part::Added(bytes) => w.bytes.extend(bytes),
                Part::Original(range) => {
                    let start = w.bytes.len() as u64;
                    let span = range.start as u64..range.end as u64;
                    relocate(&self.local_binders, &mut local_binders, &span, start);
                    relocate(&self.handles, &mut handles, &span, start);
                    w.bytes.extend_from_slice(&self.body[range]);
                }
            }
        }
        Ok(Self {
            body: w.bytes.into(),
            local_binders: local_binders.into(),
            handles: handles.into(),
            kept: None,
        })
    }

    /// The String[] under `key`, when the Bundle holds nothing else but,
    /// optionally, the integer `pinned` with that same value.
    pub(crate) fn strings(&self, key: &str, pinned: (&str, i32)) -> io::Result<Vec<String>> {
        let mut body = Reader::new(&self.body);
        let entries = body.i32()?;
        if !(1..=2).contains(&entries) {
            return Err(ErrorKind::Unsupported.into());
        }
        let (mut strings, mut seen) = (None, false);
        for _ in 0..entries {
            let name = body.string()?;
            match body.i32()? {
                VAL_STRINGARRAY if name == key && strings.is_none() => {
                    let count = body.i32()?;
                    if !(0..=MAX_ENTRIES).contains(&count) {
                        return Err(invalid());
                    }
                    let list = (0..count).map(|_| body.string());
                    strings = Some(list.collect::<io::Result<Vec<_>>>()?);
                }
                VAL_INTEGER if name == pinned.0 && !seen && body.i32()? == pinned.1 => seen = true,
                _ => return Err(ErrorKind::Unsupported.into()),
            }
        }
        if !body.is_empty() {
            return Err(invalid());
        }
        strings.ok_or_else(|| ErrorKind::Unsupported.into())
    }

    /// A Bundle with a String[] and an int[], in the order of `ArrayMap`.
    pub(crate) fn answers(strings: (&str, &[String]), numbers: (&str, &[i32])) -> Self {
        let mut entries = [
            (strings.0, VAL_STRINGARRAY, strings.1.len()),
            (numbers.0, VAL_INTARRAY, numbers.1.len()),
        ];
        entries.sort_by_key(|(key, ..)| java_hash(key));
        let mut w = Writer::default();
        w.i32(2);
        for (key, kind, count) in entries {
            w.string(key).i32(kind).i32(count as i32);
            if kind == VAL_STRINGARRAY {
                for string in strings.1 {
                    w.string(string);
                }
            } else {
                for &number in numbers.1 {
                    w.i32(number);
                }
            }
        }
        Self {
            body: w.bytes.into(),
            ..Default::default()
        }
    }

    pub(crate) fn write(&self, writer: &mut Writer) {
        writer.i32(self.body.len() as i32);
        if !self.body.is_empty() {
            writer.i32(MAGIC);
            writer.bytes.extend_from_slice(&self.body);
        }
    }

    pub(crate) fn write_with_objects(
        &self,
        writer: &mut Writer,
        objects: &mut Vec<u64>,
        allow_node: impl Fn(u64) -> bool,
    ) {
        writer.i32(self.body.len() as i32);
        if !self.body.is_empty() {
            writer.i32(MAGIC);
            let start = writer.bytes.len() as u64;
            writer.bytes.extend_from_slice(&self.body);
            let kept = self.kept.iter().flat_map(|kept| kept.offsets.iter());
            let mut passed: Vec<u64> = (self.local_binders.iter())
                .filter(|(_, node)| *node == 0 || allow_node(*node))
                .map(|(rel, _)| rel)
                .chain(kept)
                .map(|rel| start + rel)
                .collect();
            passed.sort_unstable();
            passed.dedup();
            objects.append(&mut passed);
        }
    }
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
