//! On-demand base APK LocaleConfig, Android 15 r1. This reader accepts one
//! unqualified XML file. It never guesses among configuration variants.
use super::{
    MAX_ENTRY_SIZE,
    axml::{self, Event, StringPool, Value},
    manifest,
};
use crate::shared::codecs::{
    binary::little_endian::{u16_at, u32_at},
    zip::ZipArchive,
};
use std::{
    collections::BTreeSet,
    io::{self, ErrorKind::InvalidData},
};

/// The caller owns the authenticated APK and its ApplicationInfo.
pub(crate) fn languages(apk: &[u8], resource: i32) -> io::Result<Vec<String>> {
    if resource == 0 {
        return Ok(Vec::new());
    }
    let archive = ZipArchive::parse(apk).map_err(|_| InvalidData)?;
    let path = {
        let table = archive.find("resources.arsc").ok_or(InvalidData)?;
        let bytes = archive
            .read(table, MAX_ENTRY_SIZE)
            .map_err(|_| InvalidData)?;
        xml_path(&bytes, resource as u32)?
    };
    let entry = archive.find(&path).ok_or(InvalidData)?;
    // A flat language list must not exhaust the budget for an entire manifest.
    let xml = archive.read(entry, 64 * 1024).map_err(|_| InvalidData)?;
    if xml.len() < 8 || u32_at(&xml, 4) as usize != xml.len() {
        return Err(InvalidData.into());
    }
    parse(axml::parse(&xml).map_err(|_| InvalidData)?)
}

const DEFAULT: manifest::AndroidAttr = manifest::AndroidAttr {
    name: "defaultLocale",
    id: 0x0101_0688,
};

fn parse(events: Vec<Event>) -> io::Result<Vec<String>> {
    let mut events = events.into_iter();
    let Some(Event::Start { name, attributes }) = events.next() else {
        return Err(InvalidData.into());
    };
    if name != "locale-config" || attributes.len() > 1 {
        return Err(InvalidData.into());
    }
    let default = match manifest::find(&attributes, DEFAULT) {
        Some(Value::Str(tag)) => Some(tag),
        None if attributes.is_empty() => None,
        _ => return Err(InvalidData.into()),
    };
    let mut result = Vec::new();
    let mut seen = BTreeSet::new();
    loop {
        match events.next() {
            Some(Event::End { name }) if name == "locale-config" => break,
            Some(Event::Start { name, attributes })
                if name == "locale" && attributes.len() == 1 =>
            {
                let Some(Value::Str(tag)) = manifest::find(&attributes, manifest::NAME) else {
                    return Err(InvalidData.into());
                };
                if !valid_tag(tag)
                    || !matches!(events.next(), Some(Event::End { name }) if name == "locale")
                {
                    return Err(InvalidData.into());
                }
                if seen.insert(tag.to_ascii_lowercase()) {
                    result.push(tag.clone());
                }
            }
            _ => return Err(InvalidData.into()),
        }
    }
    if events.next().is_some() || default.is_some_and(|tag| !result.contains(tag)) {
        return Err(InvalidData.into());
    }
    Ok(result)
}

// Supported BCP 47 subset: language, optional script, optional region.
fn valid_tag(tag: &str) -> bool {
    let letters = |s: &str| s.bytes().all(|b| b.is_ascii_alphabetic());
    let mut parts = tag.split('-');
    let language = parts.next().unwrap_or_default();
    if !(2..=3).contains(&language.len()) || !letters(language) {
        return false;
    }
    let mut region = parts.next();
    if region.is_some_and(|s| s.len() == 4 && letters(s)) {
        region = parts.next();
    }
    region.is_none_or(|s| {
        (s.len() == 2 && letters(s)) || (s.len() == 3 && s.bytes().all(|b| b.is_ascii_digit()))
    }) && parts.next().is_none()
}

fn chunk<'a>(input: &mut &'a [u8]) -> io::Result<(u16, usize, &'a [u8])> {
    let (kind, header, size) =
        axml::chunk_header(input, 0, input.len()).map_err(|_| InvalidData)?;
    let (bytes, tail) = input.split_at(size);
    *input = tail;
    Ok((kind, header, bytes))
}

fn xml_path(mut bytes: &[u8], resource: u32) -> io::Result<String> {
    let (kind, header, table) = chunk(&mut bytes)?;
    if kind != 2 || header < 12 || !bytes.is_empty() || u32_at(table, 8) != 1 {
        return Err(InvalidData.into());
    }
    let mut children = &table[header..];
    let (1, header, strings) = chunk(&mut children)? else {
        return Err(InvalidData.into());
    };
    let pool = StringPool::parse(strings, header).map_err(|_| InvalidData)?;
    let (0x0200, header, package) = chunk(&mut children)? else {
        return Err(InvalidData.into());
    };
    if header < 284 || !children.is_empty() || u32_at(package, 8) != resource >> 24 {
        return Err(InvalidData.into());
    }
    let offset = if header >= 288 {
        u32_at(package, 284)
    } else {
        0
    };
    let type_id = ((resource >> 16) & 0xff)
        .checked_sub(offset)
        .filter(|id| *id != 0)
        .ok_or(InvalidData)?;
    let mut contents = &package[header..];
    let mut index = None;
    while !contents.is_empty() {
        let (kind, header, ty) = chunk(&mut contents)?;
        if kind != 0x0201 {
            continue;
        }
        if header < 24 {
            return Err(InvalidData.into());
        }
        if ty[8] as u32 != type_id {
            continue;
        }
        if let Some(value) = file_value(ty, header, resource as u16)? {
            if index.replace(value).is_some() || ty[24..header].iter().any(|b| *b != 0) {
                return Err(InvalidData.into());
            }
        }
    }
    let path = pool
        .get(index.ok_or(InvalidData)?)
        .map_err(|_| InvalidData)?;
    if !path.starts_with("res/") || !path.ends_with(".xml") {
        return Err(InvalidData.into());
    }
    Ok(path)
}

// ResTable_type. Dense 32-bit offsets are bytes. Dense 16-bit and
// sparse offsets count four-byte words, relative to entriesStart.
fn file_value(ty: &[u8], header: usize, key: u16) -> io::Result<Option<u32>> {
    let count = u32_at(ty, 12) as usize;
    let start = u32_at(ty, 16) as usize;
    let flags = ty[9];
    let stride = if flags == 2 { 2 } else { 4 };
    let offsets = ty.get(header..start).ok_or(InvalidData)?;
    if count > 65536
        || count * stride > offsets.len()
        || start % 4 != 0
        || u32_at(ty, 20) as usize != header - 20
    {
        return Err(InvalidData.into());
    }
    let key_at = key as usize;
    let offset = match flags {
        1 => {
            let mut found = None;
            let mut previous = None;
            for pair in offsets[..count * 4].chunks_exact(4) {
                let id = u16_at(pair, 0);
                if previous.is_some_and(|p| p >= id) {
                    return Err(InvalidData.into());
                }
                previous = Some(id);
                if id == key {
                    found = Some(u16_at(pair, 2) as usize * 4);
                }
            }
            found
        }
        0 | 2 if key_at >= count => None,
        0 => {
            let value = u32_at(offsets, key_at * 4);
            (value != u32::MAX).then_some(value as usize)
        }
        2 => {
            let value = u16_at(offsets, key_at * 2);
            (value != u16::MAX).then_some(value as usize * 4)
        }
        _ => return Err(InvalidData.into()),
    };
    let Some(offset) = offset else {
        return Ok(None);
    };
    let entry = ty[start..]
        .get(offset..)
        .filter(|s| s.len() >= 8 && offset % 4 == 0)
        .ok_or(InvalidData)?;
    let flags = u16_at(entry, 2);
    if flags & 1 != 0 {
        return Err(InvalidData.into());
    }
    if flags & 8 != 0 {
        if flags >> 8 != 3 {
            return Err(InvalidData.into());
        }
        return Ok(Some(u32_at(entry, 4)));
    }
    if entry.len() < 16 || u16_at(entry, 0) != 8 || u16_at(entry, 8) != 8 || entry[11] != 3 {
        return Err(InvalidData.into());
    }
    Ok(Some(u32_at(entry, 12)))
}

#[cfg(test)]
#[test]
#[ignore = "requires AETHER_LIST_APK and AAPT2 locale oracle"]
fn against_installed_resource_table() {
    let apk = super::read_file(std::path::Path::new(
        &std::env::var_os("AETHER_LIST_APK").unwrap(),
    ))
    .unwrap();
    let manifest = super::inspect(&apk).unwrap().manifest;
    let application = manifest.declared.application.as_ref().unwrap();
    let id = application
        .iter()
        .find(|a| a.name == "localeConfig")
        .unwrap();
    let Value::Reference(id) = id.value else {
        panic!("not a resource")
    };
    let tags = languages(&apk, id as i32).unwrap();
    assert_eq!(
        tags.join(","),
        std::env::var("AETHER_LOCALE_ORACLE").unwrap()
    );
    assert!(languages(&apk, (id ^ 0x01000000) as i32).is_err());
    assert!(languages(&apk, (id ^ 0x0000ffff) as i32).is_err());
}

#[cfg(test)]
mod tests {
    use super::*;
    use axml::Attribute;

    fn start(name: &str, attr: manifest::AndroidAttr, tag: &str) -> Event {
        Event::Start {
            name: name.into(),
            attributes: vec![Attribute {
                namespace: None,
                name: attr.name.into(),
                resource_id: Some(attr.id),
                value: Value::Str(tag.into()),
            }],
        }
    }

    fn list(tags: &[&str]) -> Vec<Event> {
        let mut events = vec![start("locale-config", DEFAULT, "en-US")];
        for tag in tags {
            events.push(start("locale", manifest::NAME, tag));
            events.push(Event::End {
                name: "locale".into(),
            });
        }
        events.push(Event::End {
            name: "locale-config".into(),
        });
        events
    }

    #[test]
    fn tags_preserve_script_region_and_order_without_duplicates() {
        assert_eq!(
            parse(list(&["en-US", "pt-BR", "es-419", "zh-Hant-TW", "en-us"])).unwrap(),
            ["en-US", "pt-BR", "es-419", "zh-Hant-TW"]
        );
        assert!(parse(list(&["fr"])).is_err());
        for invalid in ["", "../", "1a", "de_DE", "en-", "en,fr", "en-US-US", "pt\n"] {
            assert!(parse(list(&["en-US", invalid])).is_err());
        }
        let mut incomplete = list(&["en-US"]);
        incomplete.pop();
        assert!(parse(incomplete).is_err());
    }

    fn ty(flags: u8) -> Vec<u8> {
        let mut t = vec![0; 24];
        t[9] = flags;
        t[12] = 1;
        t[16] = 28;
        t[20] = 4;
        t.extend([0, 0, 0, 0]);
        t.extend([8, 0, 0, 0, 0, 0, 0, 0, 8, 0, 0, 3, 42, 0, 0, 0]);
        t
    }

    #[test]
    fn dense_sparse_and_compact_indices_are_relative_to_entry_data() {
        for encoding in [0, 1, 2] {
            let mut bytes = ty(encoding);
            assert_eq!(file_value(&bytes, 24, 0).unwrap(), Some(42));
            assert_eq!(file_value(&bytes, 24, 1).unwrap(), None);
            bytes[28..36].copy_from_slice(&[4, 0, 8, 3, 17, 0, 0, 0]);
            assert_eq!(file_value(&bytes, 24, 0).unwrap(), Some(17));
            bytes[30] = 1;
            assert!(file_value(&bytes, 24, 0).is_err());
            bytes[24..28].fill(0x7f);
            assert!(file_value(&bytes, 24, if encoding == 1 { 0x7f7f } else { 0 }).is_err());
        }
    }

    #[test]
    fn resolves_only_the_requested_package_type_and_unambiguous_entry() {
        fn sized(mut data: Vec<u8>, kind: u16, header: u16) -> Vec<u8> {
            let size = data.len() as u32;
            data[..2].copy_from_slice(&kind.to_le_bytes());
            data[2..4].copy_from_slice(&header.to_le_bytes());
            data[4..8].copy_from_slice(&size.to_le_bytes());
            data
        }
        let mut pool = vec![0; 32];
        pool[8] = 1;
        pool[17] = 1;
        pool[20] = 32;
        pool.extend(b"\x09\x09res/x.xml\0");
        let mut ty = ty(0);
        ty[8] = 4;
        ty[40] = 0;
        let ty = sized(ty, 0x201, 24);
        let make = |copies| {
            let mut package = vec![0; 288];
            package[8] = 0x78;
            package[284] = 1;
            for _ in 0..copies {
                package.extend(&ty);
            }
            let mut table = vec![0; 12];
            table[8] = 1;
            table.extend(sized(pool.clone(), 1, 28));
            table.extend(sized(package, 0x200, 288));
            sized(table, 2, 12)
        };
        let table = make(1);
        let id = 0x7805_0000;
        assert_eq!(xml_path(&table, id).unwrap(), "res/x.xml");
        for wrong in [id + 1, id + (1 << 16), id + (1 << 24)] {
            assert!(xml_path(&table, wrong).is_err());
        }
        for end in 0..table.len() {
            assert!(xml_path(&table[..end], id).is_err());
        }
        assert!(xml_path(&make(2), id).is_err());
    }

    #[test]
    fn missing_or_truncated_resource_never_fabricates_a_language() {
        assert!(languages(&[], 0).unwrap().is_empty());
        assert!(languages(&[], 1).is_err());
        for end in 24..44 {
            assert!(file_value(&ty(0)[..end], 24, 0).is_err());
        }
    }
}
