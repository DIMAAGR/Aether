//! Android ABX. All strings remain opaque modified UTF-8 byte slices.
use std::{collections::BTreeMap, io};

const INVALID: io::ErrorKind = io::ErrorKind::InvalidData;
pub(super) type Attributes<'a> = BTreeMap<&'a [u8], (u8, &'a [u8])>;

struct Reader<'a> {
    bytes: &'a [u8],
    strings: Vec<&'a [u8]>,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> io::Result<&'a [u8]> {
        let (head, rest) = self.bytes.split_at_checked(n).ok_or(INVALID)?;
        self.bytes = rest;
        Ok(head)
    }
    fn size(&mut self) -> io::Result<usize> {
        Ok(u16::from_be_bytes(self.take(2)?.try_into().unwrap()) as usize)
    }
    fn text(&mut self) -> io::Result<&'a [u8]> {
        let n = self.size()?;
        self.take(n)
    }
    fn intern(&mut self) -> io::Result<&'a [u8]> {
        let index = self.size()?;
        if index != 65535 {
            return self.strings.get(index).copied().ok_or(INVALID.into());
        }
        let s = self.text()?;
        if self.strings.len() < 65535 {
            self.strings.push(s);
        }
        Ok(s)
    }
    fn value(&mut self, kind: u8) -> io::Result<&'a [u8]> {
        match kind {
            1 | 12 | 13 => self.take(0),
            2 | 4 | 5 => self.text(),
            3 => self.intern(),
            6 | 7 | 10 => self.take(4),
            8 | 9 | 11 => self.take(8),
            _ => Err(INVALID.into()),
        }
    }
}

pub(super) type Records<'a> = BTreeMap<&'a [u8], Attributes<'a>>;

#[cfg(any(test, feature = "keystore"))]
pub(super) fn named_records<'a>(
    bytes: &'a [u8],
    element: &[u8],
    parent: Option<&[u8]>,
) -> io::Result<Records<'a>> {
    read_records(bytes, element, parent, None, None)
}

/// A consumer without component-level overrides must not silently discard
/// child elements of its record. Unrelated records may have children.
#[cfg(feature = "keystore")]
pub(super) fn records_with_flat_entry<'a>(
    bytes: &'a [u8],
    element: &[u8],
    parent: &[u8],
    name: &[u8],
) -> io::Result<Records<'a>> {
    read_records(
        bytes,
        element,
        Some(parent),
        Some((name, &mut (0..0))),
        None,
    )
}

/// SettingsState writes a second top-level section for banned namespace
/// hashes. It is metadata for writes, never a source of setting values.
pub(super) fn settings_records(bytes: &[u8]) -> io::Result<Records<'_>> {
    read_records(
        bytes,
        b"setting",
        Some(b"settings"),
        None,
        Some((b"namespaceHashes", b"namespaceHash")),
    )
}

fn read_records<'a>(
    bytes: &'a [u8],
    element: &[u8],
    parent: Option<&[u8]>,
    mut flat: Option<(&[u8], &mut std::ops::Range<usize>)>,
    trailer: Option<(&[u8], &[u8])>,
) -> io::Result<Records<'a>> {
    enum EntryAttrs<'b> {
        Kept(Attributes<'b>),
        Skip {
            start: usize,
            overflow: Option<std::collections::BTreeSet<&'b [u8]>>,
        },
    }
    let mut input = Reader {
        bytes: bytes.strip_prefix(b"ABX\0").ok_or(INVALID)?,
        strings: Vec::new(),
    };
    let mut stack: Vec<(&[u8], EntryAttrs<'a>, bool)> = Vec::new();
    let mut seen_attrs: Vec<&'a [u8]> = Vec::new();
    let mut records = BTreeMap::new();
    let mut entry_start = 0;
    let mut root = false;
    let mut metadata = false;
    while !input.bytes.is_empty() {
        let token = input.take(1)?[0];
        match token {
            0x10 if !root => (),
            0x11 if stack.is_empty() && input.bytes.is_empty() => (),
            0x32 => {
                let tag = input.intern()?;
                if stack.is_empty() {
                    if let Some(expected) = parent {
                        if !root && tag != expected {
                            return Err(INVALID.into());
                        }
                        if root {
                            if metadata || trailer.map(|(section, _)| section) != Some(tag) {
                                return Err(INVALID.into());
                            }
                            metadata = true;
                        }
                    }
                    root = true;
                } else if metadata
                    && (stack.len() != 1 || trailer.map(|(_, entry)| entry) != Some(tag))
                {
                    return Err(INVALID.into());
                }
                if stack.len() >= 256 {
                    return Err(INVALID.into());
                }
                if let Some(parent) = stack.last_mut() {
                    parent.2 = true;
                }
                if flat.is_some() && stack.len() == 1 && tag == element {
                    entry_start = bytes.len() - input.bytes.len();
                }
                let keep = !metadata && tag == element && (parent.is_none() || stack.len() == 1);
                let attrs = if keep {
                    EntryAttrs::Kept(BTreeMap::new())
                } else {
                    EntryAttrs::Skip {
                        start: seen_attrs.len(),
                        overflow: None,
                    }
                };
                stack.push((tag, attrs, false));
            }
            0x33 => {
                let entry_end = bytes.len() - input.bytes.len() - 1;
                let (tag, attrs, children) = stack.pop().ok_or(INVALID)?;
                if input.intern()? != tag {
                    return Err(INVALID.into());
                }
                let fields = match attrs {
                    EntryAttrs::Kept(fields) => fields,
                    EntryAttrs::Skip { start, .. } => {
                        seen_attrs.truncate(start);
                        continue;
                    }
                };
                let name = fields.get(b"name".as_slice()).ok_or(INVALID)?.1;
                if let Some((target, span)) = flat.as_mut()
                    && *target == name
                {
                    if children {
                        return Err(io::ErrorKind::Unsupported.into());
                    }
                    **span = entry_start..entry_end;
                }
                if records.insert(name, fields).is_some() {
                    return Err(INVALID.into());
                }
            }
            v if v & 15 == 15 => {
                let name = input.intern()?;
                let kind = v >> 4;
                let field = (kind, input.value(kind)?);
                match &mut stack.last_mut().ok_or(INVALID)?.1 {
                    EntryAttrs::Kept(fields) => {
                        if fields.insert(name, field).is_some() {
                            return Err(INVALID.into());
                        }
                    }
                    EntryAttrs::Skip { start, overflow } => {
                        if let Some(set) = overflow {
                            if !set.insert(name) {
                                return Err(INVALID.into());
                            }
                        } else if seen_attrs[*start..].contains(&name) {
                            return Err(INVALID.into());
                        } else if seen_attrs.len() - *start >= 32 {
                            let mut set: std::collections::BTreeSet<&'a [u8]> =
                                seen_attrs[*start..].iter().copied().collect();
                            if !set.insert(name) {
                                return Err(INVALID.into());
                            }
                            *overflow = Some(set);
                        } else {
                            seen_attrs.push(name);
                        }
                    }
                }
            }
            _ => return Err(INVALID.into()),
        }
    }
    if !stack.is_empty() || !root {
        return Err(INVALID.into());
    }
    Ok(records)
}

#[cfg(feature = "keystore")]
pub(super) fn intern<'a>(
    strings: &mut BTreeMap<&'a [u8], u16>,
    out: &mut Vec<u8>,
    text: &'a [u8],
) -> io::Result<()> {
    use std::collections::btree_map::Entry;
    let next = strings.len();
    match strings.entry(text) {
        Entry::Occupied(entry) => out.extend(entry.get().to_be_bytes()),
        Entry::Vacant(entry) => {
            out.extend(u16::MAX.to_be_bytes());
            out.extend(
                u16::try_from(text.len())
                    .map_err(|_| INVALID)?
                    .to_be_bytes(),
            );
            out.extend_from_slice(text);
            if next < usize::from(u16::MAX) {
                entry.insert(next as u16);
            }
        }
    }
    Ok(())
}

/// Remove only boolean-true attributes from a checked flat record.
/// Dropping an inline name shifts all later string references, including
/// those in unrelated nested records. Re-intern in stream order as in
/// FastDataOutput.writeInternedUTF, preserving opaque modified UTF-8.
#[cfg(feature = "keystore")]
pub(super) fn without_true_fields(
    bytes: &[u8],
    element: &[u8],
    parent: &[u8],
    name: &[u8],
    keys: &[&[u8]],
    should_write: impl FnOnce(&Records<'_>) -> io::Result<bool>,
) -> io::Result<Option<Vec<u8>>> {
    let mut span = 0..0;
    let rows = read_records(bytes, element, Some(parent), Some((name, &mut span)), None)?;
    if !should_write(&rows)? {
        return Ok(None);
    }
    let fields = rows.get(name).ok_or(io::ErrorKind::NotFound)?;
    if !keys
        .iter()
        .all(|key| matches!(fields.get(key), None | Some((12, _))))
    {
        return Err(INVALID.into());
    }
    drop(rows);
    let mut input = Reader {
        bytes: &bytes[4..],
        strings: Vec::new(),
    };
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(b"ABX\0");
    let mut strings = BTreeMap::new();
    while !input.bytes.is_empty() {
        let at = bytes.len() - input.bytes.len();
        let token = input.take(1)?[0];
        if matches!(token, 0x10 | 0x11) {
            out.push(token);
            continue;
        }
        let key = input.intern()?;
        if span.contains(&at) && token == 0xcf && keys.contains(&key) {
            continue;
        }
        out.push(token);
        intern(&mut strings, &mut out, key)?;
        if token & 15 == 15 {
            let kind = token >> 4;
            let before = input.bytes;
            let value = input.value(kind)?;
            if kind == 3 {
                intern(&mut strings, &mut out, value)?;
            } else {
                out.extend_from_slice(&before[..before.len() - input.bytes.len()]);
            }
        }
    }
    Ok(Some(out))
}

#[cfg(feature = "keystore")]
pub(super) fn domain_ids(bytes: &[u8]) -> io::Result<BTreeMap<&[u8], [u8; 16]>> {
    let mut input = Reader {
        bytes: bytes.strip_prefix(b"ABX\0\x10").ok_or(INVALID)?,
        strings: Vec::new(),
    };
    let mut ids = BTreeMap::new();
    while input.bytes != [0x11] {
        let token = input.take(1)?[0];
        let tag = input.intern()?;
        if token == 0x32 && tag == b"package-state" {
            if input.take(1)? != [0x2f] || input.intern()? != b"packageName" {
                return Err(INVALID.into());
            }
            let name = input.text()?;
            if input.take(1)? != [0x2f] || input.intern()? != b"id" {
                return Err(INVALID.into());
            }
            let id = std::str::from_utf8(input.text()?).map_err(|_| INVALID)?;
            let compact;
            let digits = if id.contains('-') {
                compact = id.replace('-', "");
                compact.as_str()
            } else {
                id
            };
            let bytes = u128::from_str_radix(digits, 16)
                .map_err(|_| INVALID)?
                .to_be_bytes();
            if ids.insert(name, bytes).is_some() {
                return Err(INVALID.into());
            }
        } else if token & 15 == 15 {
            input.value(token >> 4)?;
        }
    }
    Ok(ids)
}

/// Compare retained sections independent of names interned in unrelated
/// sections. Keep typed attribute bytes and order, including binary values.
#[cfg(all(test, feature = "keystore"))]
pub(super) fn package_sections(bytes: &[u8], permissions: bool) -> io::Result<Vec<u8>> {
    let mut input = Reader {
        bytes: bytes.strip_prefix(b"ABX\0\x10").ok_or(INVALID)?,
        strings: Vec::new(),
    };
    let mut out = Vec::new();
    let mut strings = BTreeMap::new();
    let mut stack: Vec<&[u8]> = Vec::new();
    let mut selected = None;
    while input.bytes != [0x11] {
        let token = input.take(1)?[0];
        let key = input.intern()?;
        if token == 0x32 {
            let include = if permissions {
                matches!(
                    (stack.as_slice(), key),
                    ([b"packages"], b"permission-trees" | b"permissions")
                )
            } else {
                matches!(
                    (stack.as_slice(), key),
                    (
                        [b"packages", b"package"],
                        b"sigs" | b"proper-signing-keyset"
                    ) | ([b"packages"], b"keyset-settings")
                )
            };
            if include {
                selected = Some(stack.len());
            }
            stack.push(key);
        }
        let value = if token & 15 == 15 {
            input.value(token >> 4)?
        } else {
            &[]
        };
        if selected.is_some() {
            out.push(token);
            intern(&mut strings, &mut out, key)?;
            if matches!(token, 0x2f | 0x4f | 0x5f) {
                out.extend((value.len() as u16).to_be_bytes());
            }
            out.extend(value);
        }
        if token == 0x33 {
            if stack.pop() != Some(key) {
                return Err(INVALID.into());
            }
            if selected == Some(stack.len()) {
                selected = None;
            }
        }
    }
    if !stack.is_empty() {
        return Err(INVALID.into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_metadata_is_optional_and_cannot_introduce_rows() {
        let base = b"ABX\0\x10\x32\xff\xff\0\x08settings\x33\0\0";
        let hashes = b"\x32\xff\xff\0\x0fnamespaceHashes";
        let hash = b"\x32\xff\xff\0\x0dnamespaceHash\x2f\xff\xff\0\x09namespace\0\x01a\x2f\xff\xff\0\x0abannedHash\0\x011\x33\0\x02";
        let injected = b"\x32\xff\xff\0\x07setting\x2f\xff\xff\0\x04name\0\x01a\x33\0\x02";
        let end = b"\x33\0\x01\x11";
        for body in [b"".as_slice(), hash] {
            let data = [base.as_slice(), hashes, body, end].concat();
            assert!(settings_records(&data).unwrap().is_empty());
            assert!(named_records(&data, b"setting", Some(b"settings")).is_err());
        }
        for extra in [injected.as_slice(), b"\x33\0\x01\x32\0\x01", b"\x32\0\x01"] {
            let data = [base.as_slice(), hashes, extra, end].concat();
            assert!(settings_records(&data).is_err());
        }
        assert!(settings_records(&[base.as_slice(), hashes].concat()).is_err());
    }

    #[test]
    fn opaque_names_and_duplicate_records() {
        let prefix = b"ABX\0\x10\x32\xff\xff\0\x01r";
        let record = b"\x32\xff\xff\0\x01s\x2f\xff\xff\0\x04name\0\x02\xc0\x80\x33\0\x01";
        let end = b"\x33\0\0\x11";
        let data = [prefix.as_slice(), record, end].concat();
        assert!(
            named_records(&data, b"s", None)
                .unwrap()
                .contains_key(b"\xc0\x80".as_slice())
        );
        let duplicate = [prefix.as_slice(), record, record, end].concat();
        assert!(named_records(&duplicate, b"s", None).is_err());
        assert!(named_records(&data, b"s", Some(b"x")).is_err());
        assert!(named_records(b"ABX\0\x32\0\x01", b"s", None).is_err());
    }

    #[test]
    fn skipped_elements_still_reject_duplicate_attributes() {
        let prefix = b"ABX\0\x10\x32\xff\xff\0\x01r";
        let dup_skipped =
            b"\x32\xff\xff\0\x04skip\x2f\xff\xff\0\x01a\0\x01x\x2f\0\x02\0\x01y\x33\0\x01";
        let end = b"\x33\0\0\x11";
        let data = [prefix.as_slice(), dup_skipped, end].concat();
        assert!(named_records(&data, b"kept", Some(b"r")).is_err());
        let ok_skipped =
            b"\x32\xff\xff\0\x04skip\x2f\xff\xff\0\x01a\0\x01x\x2f\xff\xff\0\x01b\0\x01y\x33\0\x01";
        let ok_data = [prefix.as_slice(), ok_skipped, end].concat();
        assert!(named_records(&ok_data, b"kept", Some(b"r")).unwrap().is_empty());
    }
}
