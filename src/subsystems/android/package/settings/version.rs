//! Settings.VersionInfo.forceCurrent and PackagePartitions.getFingerprint, r1.
#![cfg_attr(
    not(test),
    expect(dead_code, reason = "G6.7 initial packages.xml composition")
)]
use super::entry::Document;
use crate::{
    android::package::DEVICE_SDK, platforms::legacy_digest, shared::algorithms::digest::digest_hex,
};
use std::io;

const DATABASE_VERSION: i32 = 3; // DatabaseVersion.SIGNATURE_MALFORMED_RECOVER

/// SystemProperties.digestOf sorts names and includes empty values.
const FINGERPRINTS: [&str; 7] = [
    "ro.build.fingerprint",
    "ro.odm.build.fingerprint",
    "ro.oem.build.fingerprint",
    "ro.product.build.fingerprint",
    "ro.system.build.fingerprint",
    "ro.system_ext.build.fingerprint",
    "ro.vendor.build.fingerprint",
];

pub(super) fn start(
    mut read: impl FnMut(&str) -> io::Result<Option<String>>,
) -> io::Result<Document> {
    let mut properties = String::new();
    let mut build = String::new();
    for name in FINGERPRINTS {
        let value = read(name)?.unwrap_or_default();
        if value.contains(['\0', '\n', '\r']) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        properties.push_str(name);
        properties.push('=');
        properties.push_str(&value);
        properties.push('\n');
        if name == "ro.build.fingerprint" {
            build = value;
        }
    }
    if build.is_empty() {
        // Build.deriveFingerprint only runs when the raw property is empty.
        for (separator, key) in [
            ("", "ro.product.brand"),
            ("/", "ro.product.name"),
            ("/", "ro.product.device"),
            (":", "ro.build.version.release"),
            ("/", "ro.build.id"),
            ("/", "ro.build.version.incremental"),
            (":", "ro.build.type"),
            ("/", "ro.build.tags"),
        ] {
            let value = read(key)?.filter(|v| !v.is_empty());
            build.push_str(separator);
            build.push_str(value.as_deref().unwrap_or("unknown"));
        }
    }
    if !build.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let fingerprint = digest_hex(&legacy_digest::sha1(properties.as_bytes())?);
    let mut doc = Document::default();
    doc.bytes.extend(b"ABX\0\x10");
    doc.emit(0x32, b"packages", &[])?;
    for volume in [None, Some("primary_physical")] {
        doc.emit(0x32, b"version", &[])?;
        if let Some(id) = volume {
            doc.emit(0x2f, b"volumeUuid", id.as_bytes())?;
        }
        doc.emit(0x6f, b"sdkVersion", &DEVICE_SDK.to_be_bytes())?;
        doc.emit(0x6f, b"databaseVersion", &DATABASE_VERSION.to_be_bytes())?;
        doc.emit(0x2f, b"buildFingerprint", build.as_bytes())?;
        doc.emit(0x2f, b"fingerprint", fingerprint.as_bytes())?;
        doc.emit(0x33, b"version", &[])?;
    }
    Ok(doc)
}

#[cfg(test)]
pub(crate) fn compare_version(
    xml: &[u8],
    read: impl FnMut(&str) -> io::Result<Option<String>>,
) -> io::Result<()> {
    let doc = start(read)?;
    println!("version prefix {} bytes", doc.bytes.len());
    assert_eq!(doc.bytes.iter().zip(xml).position(|(a, b)| a != b), None);
    assert!(xml.starts_with(&doc.bytes));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partitions_and_raw_build_have_distinct_inputs() -> io::Result<()> {
        assert!(FINGERPRINTS.is_sorted());
        let mut count = 0;
        let raw = start(|key| {
            count += 1;
            Ok((key == "ro.build.fingerprint").then(|| "brand/name".to_owned()))
        })?;
        assert_eq!(count, FINGERPRINTS.len());
        let other = start(|key| {
            Ok(match key {
                "ro.build.fingerprint" => Some("brand/name".into()),
                "ro.vendor.build.fingerprint" => Some("vendor".into()),
                _ => None,
            })
        })?;
        assert_ne!(raw.bytes, other.bytes);
        let derived = start(|_| Ok(None))?;
        let expected = b"unknown/unknown/unknown:unknown/unknown/unknown:unknown/unknown";
        assert_eq!(
            derived
                .bytes
                .windows(expected.len())
                .filter(|w| *w == expected)
                .count(),
            2
        );
        assert!(start(|_| Err(io::ErrorKind::PermissionDenied.into())).is_err());
        assert!(start(|_| Ok(Some("bad\nvalue".into()))).is_err());
        Ok(())
    }
}
