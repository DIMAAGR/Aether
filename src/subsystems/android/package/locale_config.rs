//! On-demand base APK LocaleConfig, Android 15 r1. This reader accepts one
//! XML file, and variants of it by SDK version only. It never guesses among configuration variants.
use crate::core::constants::units::KIB;
use crate::core::constants::android::apk::RESOURCES_ENTRY;
use super::{
    DEVICE_SDK, MAX_ENTRY_SIZE,
    axml::{self, Event, Value},
    manifest,
};
use crate::shared::codecs::{binary::little_endian::u32_at, zip::ZipArchive};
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
        let table = archive.find(RESOURCES_ENTRY).ok_or(InvalidData)?;
        let bytes = archive
            .read(table, MAX_ENTRY_SIZE)
            .map_err(|_| InvalidData)?;
        xml_path(&bytes, resource as u32)?
    };
    let entry = archive.find(&path).ok_or(InvalidData)?;
    // A flat language list must not exhaust the budget for an entire manifest.
    let xml = archive.read(entry, 64 * KIB).map_err(|_| InvalidData)?;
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
                if !matches!(events.next(), Some(Event::End { name }) if name == "locale") {
                    return Err(InvalidData.into());
                }
                // r1 reads `pt-rBR` as a language that no system offers. The
                // picker leaves that one out and keeps the others.
                if valid_tag(tag) && seen.insert(tag.to_ascii_lowercase()) {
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

/// The XML file of a resource, for this version of Android.
pub(super) fn xml_path(bytes: &[u8], resource: u32) -> io::Result<String> {
    // ResTable_config::isBetterThan, for sdkVersion alone.
    const SDK: std::ops::Range<usize> = 24..26;
    let mut best: Option<(u16, u32)> = None;
    let pool = super::resource_table::lookup(bytes, resource, |config, kind, value| {
        let sdk = config
            .get(SDK)
            .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
        let other = |(at, b): (usize, &u8)| at >= 4 && !SDK.contains(&at) && *b != 0;
        if kind != 3
            || config.iter().enumerate().any(other)
            || best.is_some_and(|(known, _)| known == sdk)
        {
            return Err(InvalidData.into());
        }
        if i32::from(sdk) <= DEVICE_SDK && best.is_none_or(|(known, _)| known < sdk) {
            best = Some((sdk, value));
        }
        Ok(())
    })?;
    let path = pool
        .get(best.ok_or(InvalidData)?.1)
        .map_err(|_| InvalidData)?;
    if !path.starts_with("res/") || !path.ends_with(".xml") {
        return Err(InvalidData.into());
    }
    Ok(path)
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
        for invalid in [
            "", "../", "1a", "de_DE", "en-", "en,fr", "en-US-US", "pt\n", "pt-rBR",
        ] {
            let tags = parse(list(&["en-US", invalid, "fr"])).unwrap();
            assert_eq!(tags, ["en-US", "fr"]);
        }
        let mut incomplete = list(&["en-US"]);
        incomplete.pop();
        assert!(parse(incomplete).is_err());
    }

    use super::super::resource_table::entry_value;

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
            assert_eq!(entry_value(&bytes, 24, 0).unwrap(), Some((3, 42)));
            assert_eq!(entry_value(&bytes, 24, 1).unwrap(), None);
            bytes[28..36].copy_from_slice(&[4, 0, 8, 3, 17, 0, 0, 0]);
            assert_eq!(entry_value(&bytes, 24, 0).unwrap(), Some((3, 17)));
            bytes[30] = 1;
            assert!(entry_value(&bytes, 24, 0).is_err());
            bytes[24..28].fill(0x7f);
            assert!(entry_value(&bytes, 24, if encoding == 1 { 0x7f7f } else { 0 }).is_err());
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
        // A type of the given SDK version, whose entry names a string.
        let variant = |sdk: u16, string: u8| {
            let mut ty = ty(0);
            ty[8] = 4;
            ty[16] = 52;
            ty[20] = 28;
            ty[40] = string;
            ty.splice(
                24..24,
                [[0; 20].as_slice(), &sdk.to_le_bytes(), &[0; 2]].concat(),
            );
            sized(ty, 0x201, 48)
        };
        let make = |types: &[(u16, u8)]| {
            let mut package = vec![0; 288];
            package[8] = 0x78;
            package[284] = 1;
            for &(sdk, string) in types {
                package.extend(variant(sdk, string));
            }
            let mut table = vec![0; 12];
            table[8] = 1;
            table.extend(sized(pool.clone(), 1, 28));
            table.extend(sized(package, 0x200, 288));
            sized(table, 2, 12)
        };
        let table = make(&[(0, 0)]);
        let id = 0x7805_0000;
        assert_eq!(xml_path(&table, id).unwrap(), "res/x.xml");
        for wrong in [id + 1, id + (1 << 16), id + (1 << 24)] {
            assert!(xml_path(&table, wrong).is_err());
        }
        for end in 0..table.len() {
            assert!(xml_path(&table[..end], id).is_err());
        }
        // Only string 0 exists. The newest version the system has wins.
        for types in [
            [(0, 9), (35, 0)],
            [(35, 0), (0, 9)],
            [(0, 0), (36, 9)],
            [(36, 9), (24, 0)],
        ] {
            assert_eq!(xml_path(&make(&types), id).unwrap(), "res/x.xml");
        }
        for types in [[(0, 0), (0, 0)], [(0, 0), (35, 9)], [(36, 0), (37, 0)]] {
            assert!(xml_path(&make(&types), id).is_err());
        }
        // Another qualifier is still refused: the last byte of the version.
        let mut qualified = table.clone();
        let at = qualified.len() - 24;
        assert_eq!(qualified[at..at + 4], [0; 4]);
        qualified[at + 2] = 1;
        assert!(xml_path(&qualified, id).is_err());
    }

    #[test]
    fn missing_or_truncated_resource_never_fabricates_a_language() {
        assert!(languages(&[], 0).unwrap().is_empty());
        assert!(languages(&[], 1).is_err());
        for end in 24..44 {
            assert!(entry_value(&ty(0)[..end], 24, 0).is_err());
        }
    }
}
