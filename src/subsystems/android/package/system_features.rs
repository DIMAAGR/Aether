//! Android 15 r1 system features as `SystemConfig` collects them (AET-169
//! G6.4): `<feature>` and `<unavailable-feature>` from the `etc/sysconfig`
//! and `etc/permissions` XML of every partition and APEX, plus the features
//! `readAllPermissions` adds from device state. Every partition r1 reads
//! there allows features, so the caller passes all those files.
//!
//! The XML reader accepts only what those files use: a declaration,
//! comments, elements and attributes with the predefined entities. A
//! document type, CDATA or another entity is refused, never skipped.
#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "composed by the QuickCore regime (AET-169 G12); remove when it lands"
    )
)]
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, ErrorKind},
};

const MAX_DOCUMENT: usize = 1 << 20;
const MAX_DEPTH: usize = 32;

fn invalid(what: impl Into<String>) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, what.into())
}

#[derive(Debug, PartialEq, Eq)]
enum Token {
    Start {
        name: String,
        attributes: Vec<(String, String)>,
        empty: bool,
    },
    End(String),
}

fn unescape(value: &str) -> io::Result<String> {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let end = rest[at..]
            .find(';')
            .ok_or_else(|| invalid("unterminated entity"))?;
        let entity = &rest[at + 1..at + end];
        let decoded = match entity {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            _ => {
                let code = if let Some(hex) = entity.strip_prefix("#x") {
                    u32::from_str_radix(hex, 16)
                } else if let Some(decimal) = entity.strip_prefix('#') {
                    decimal.parse()
                } else {
                    return Err(invalid(format!("entity &{entity};")));
                };
                code.ok()
                    .and_then(char::from_u32)
                    .ok_or_else(|| invalid(format!("entity &{entity};")))?
            }
        };
        out.push(decoded);
        rest = &rest[at + end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
}

fn tag(body: &str) -> io::Result<Token> {
    if let Some(name) = body.strip_prefix('/') {
        let name = name.trim_end();
        return if is_name(name) {
            Ok(Token::End(name.to_owned()))
        } else {
            Err(invalid("bad end tag"))
        };
    }
    let (body, empty) = match body.strip_suffix('/') {
        Some(body) => (body, true),
        None => (body, false),
    };
    let split = body
        .find(|c: char| c.is_ascii_whitespace())
        .unwrap_or(body.len());
    let name = &body[..split];
    if !is_name(name) {
        return Err(invalid("bad element name"));
    }
    let mut rest = body[split..].trim_start();
    let mut attributes = Vec::new();
    while !rest.is_empty() {
        let eq = rest
            .find('=')
            .ok_or_else(|| invalid("attribute without value"))?;
        let key = rest[..eq].trim_end();
        if !is_name(key) {
            return Err(invalid("bad attribute name"));
        }
        let value = rest[eq + 1..].trim_start();
        let quote = value
            .chars()
            .next()
            .filter(|c| matches!(c, '"' | '\''))
            .ok_or_else(|| invalid("unquoted attribute"))?;
        let close = value[1..]
            .find(quote)
            .ok_or_else(|| invalid("unterminated attribute"))?;
        let raw = &value[1..1 + close];
        if raw.contains('<') {
            return Err(invalid("'<' in attribute"));
        }
        if attributes.iter().any(|(k, _): &(String, String)| k == key) {
            return Err(invalid("duplicate attribute"));
        }
        attributes.push((key.to_owned(), unescape(raw)?));
        let after = &value[close + 2..];
        if !after.is_empty() && !after.starts_with(|c: char| c.is_ascii_whitespace()) {
            return Err(invalid("attributes must be separated"));
        }
        rest = after.trim_start();
    }
    Ok(Token::Start {
        name: name.to_owned(),
        attributes,
        empty,
    })
}

fn tokens(text: &str) -> io::Result<Vec<Token>> {
    if text.len() > MAX_DOCUMENT {
        return Err(invalid("oversized configuration"));
    }
    let mut out = Vec::new();
    let mut rest = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut first = true;
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        if let Some(body) = rest.strip_prefix("<!--") {
            let end = body
                .find("-->")
                .ok_or_else(|| invalid("unterminated comment"))?;
            rest = &body[end + 3..];
        } else if let Some(body) = rest.strip_prefix("<?") {
            if !first || !body.starts_with("xml") {
                return Err(invalid("processing instruction"));
            }
            let end = body
                .find("?>")
                .ok_or_else(|| invalid("unterminated declaration"))?;
            rest = &body[end + 2..];
        } else if rest.starts_with("<!") {
            return Err(io::Error::new(
                ErrorKind::Unsupported,
                "document type or CDATA in a configuration",
            ));
        } else {
            let end = rest.find('>').ok_or_else(|| invalid("unterminated tag"))?;
            out.push(tag(rest[1..end].trim())?);
            rest = &rest[end + 1..];
        }
        first = false;
    }
    Ok(out)
}

/// The device state `SystemConfig.readAllPermissions` turns into features.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DeviceState {
    /// `ro.crypto.type` is `file`.
    pub(crate) file_encrypted: bool,
    /// `StorageManager.hasAdoptable()`.
    pub(crate) adoptable: bool,
    /// `ro.config.low_ram`.
    pub(crate) low_ram: bool,
    /// `IncrementalManager.getVersion()`.
    pub(crate) incremental_version: i32,
    /// `Build.VERSION.DEVICE_INITIAL_SDK_INT` (`ro.product.first_api_level`).
    pub(crate) initial_sdk: i32,
    /// `ro.vendor.api_level`, defaulting to the initial SDK.
    pub(crate) vendor_api_level: Option<i32>,
    /// `/sys/fs/erofs` exists, with the kernel version.
    pub(crate) erofs_kernel: Option<(u32, u32)>,
}

/// `SystemConfig.mAvailableFeatures` once every file has been read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SystemFeatures {
    available: BTreeMap<String, i32>,
}

/// Collects the files, then [`Collector::finish`] applies the device state
/// and the unavailable features last, as r1 does.
#[derive(Default)]
pub(crate) struct Collector {
    available: BTreeMap<String, i32>,
    unavailable: BTreeSet<String>,
    low_ram: bool,
}

impl Collector {
    pub(crate) fn new(low_ram: bool) -> Self {
        Self {
            low_ram,
            ..Self::default()
        }
    }

    fn add(&mut self, name: &str, version: i32) {
        self.available
            .entry(name.to_owned())
            .and_modify(|current| *current = (*current).max(version))
            .or_insert(version);
    }

    /// One `etc/sysconfig` or `etc/permissions` XML file.
    pub(crate) fn read(&mut self, text: &str) -> io::Result<()> {
        let mut depth = 0usize;
        let mut root = false;
        for token in tokens(text)? {
            match token {
                Token::Start {
                    name,
                    attributes,
                    empty,
                } => {
                    if depth == 0 {
                        if root || !matches!(name.as_str(), "permissions" | "config") {
                            return Err(invalid(format!("configuration root <{name}>")));
                        }
                        root = true;
                    } else if depth == 1 {
                        let get = |key: &str| {
                            attributes
                                .iter()
                                .find(|(k, _)| k == key)
                                .map(|(_, v)| v.as_str())
                        };
                        match (name.as_str(), get("name")) {
                            ("feature", Some(feature)) => {
                                // XmlUtils.readIntAttribute: absent or bad is 0.
                                let version =
                                    get("version").and_then(|v| v.parse().ok()).unwrap_or(0);
                                if !self.low_ram || get("notLowRam") != Some("true") {
                                    self.add(feature, version);
                                }
                            }
                            ("unavailable-feature", Some(feature)) => {
                                self.unavailable.insert(feature.to_owned());
                            }
                            _ => {}
                        }
                    }
                    if !empty {
                        depth += 1;
                        if depth > MAX_DEPTH {
                            return Err(invalid("configuration nested too deep"));
                        }
                    }
                }
                Token::End(_) => {
                    depth = depth
                        .checked_sub(1)
                        .ok_or_else(|| invalid("unbalanced configuration"))?;
                }
            }
        }
        if depth != 0 || !root {
            return Err(invalid("incomplete configuration"));
        }
        Ok(())
    }

    pub(crate) fn finish(mut self, device: &DeviceState) -> SystemFeatures {
        if device.file_encrypted {
            self.add("android.software.file_based_encryption", 0);
            self.add("android.software.securely_removes_users", 0);
        }
        if device.adoptable {
            self.add("android.software.adoptable_storage", 0);
        }
        if device.low_ram {
            self.add("android.hardware.ram.low", 0);
        } else {
            self.add("android.hardware.ram.normal", 0);
        }
        if device.incremental_version > 0 {
            self.add(
                "android.software.incremental_delivery",
                device.incremental_version,
            );
        }
        // PackageManager.APP_ENUMERATION_ENABLED_BY_DEFAULT.
        self.add("android.software.app_enumeration", 0);
        if device.initial_sdk >= 29 {
            self.add("android.software.ipsec_tunnels", 0);
        }
        if device.vendor_api_level.unwrap_or(device.initial_sdk) > 33 {
            self.add("android.software.ipsec_tunnel_migration", 0);
        }
        match device.erofs_kernel {
            Some(version) if version >= (5, 10) => self.add("android.software.erofs", 0),
            Some(version) if version >= (4, 19) => self.add("android.software.erofs_legacy", 0),
            _ => {}
        }
        for name in &self.unavailable {
            self.available.remove(name);
        }
        SystemFeatures {
            available: self.available,
        }
    }
}

impl SystemFeatures {
    /// `PackageManagerService.hasSystemFeature`.
    pub(crate) fn has(&self, name: &str, version: i32) -> bool {
        self.available
            .get(name)
            .is_some_and(|available| *available >= version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HANDHELD: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<!-- Copyright -->
<permissions>
    <feature name="android.hardware.vulkan.version" version="4206592" />
    <feature name="android.hardware.vulkan.version" version="4202496" />
    <feature name="android.software.picture_in_picture" notLowRam="true" />
    <feature name="android.software.backup" version="x" />
    <library name="a" file="/system/framework/a.jar" />
    <privapp-permissions package="p"><permission name="android.permission.X"/></privapp-permissions>
</permissions>
"#;

    #[test]
    fn features_follow_the_r1_rules() {
        let mut collector = Collector::new(false);
        collector.read(HANDHELD).unwrap();
        collector
            .read("<config><unavailable-feature name=\"android.software.backup\"/></config>")
            .unwrap();
        let features = collector.finish(&DeviceState {
            initial_sdk: 35,
            ..DeviceState::default()
        });
        // The highest version wins; the Counter asks for 0x403000..0x400000.
        assert!(features.has("android.hardware.vulkan.version", 0x40_3000));
        assert!(!features.has("android.hardware.vulkan.version", 0x40_3001));
        assert!(features.has("android.software.picture_in_picture", 0));
        assert!(!features.has("android.software.backup", 0));
        assert!(!features.has("android.hardware.type.watch", 0));
        for added in [
            "android.hardware.ram.normal",
            "android.software.app_enumeration",
            "android.software.ipsec_tunnels",
            "android.software.ipsec_tunnel_migration",
        ] {
            assert!(features.has(added, 0), "{added}");
        }
        assert!(!features.has("android.software.incremental_delivery", 0));
    }

    #[test]
    fn low_ram_devices_drop_not_low_ram_features() {
        let mut collector = Collector::new(true);
        collector.read(HANDHELD).unwrap();
        let features = collector.finish(&DeviceState {
            low_ram: true,
            ..DeviceState::default()
        });
        assert!(!features.has("android.software.picture_in_picture", 0));
        assert!(features.has("android.hardware.ram.low", 0));
        assert!(!features.has("android.hardware.ram.normal", 0));
        assert!(!features.has("android.software.ipsec_tunnels", 0));
    }

    /// The reference profile carries no feature XML, so the three features
    /// the Counter asked about answered false (G5 capture).
    #[test]
    fn the_reference_profile_files_declare_no_feature() {
        let mut collector = Collector::new(false);
        collector
            .read("<permissions><privapp-permissions package=\"p\"/></permissions>")
            .unwrap();
        let features = collector.finish(&DeviceState::default());
        assert!(!features.has("android.hardware.vulkan.version", 0x40_0000));
        assert!(!features.has("android.software.picture_in_picture", 0));
        assert!(!features.has("android.hardware.type.watch", 0));
    }

    #[test]
    fn unsupported_xml_is_refused() {
        for text in [
            "<!DOCTYPE x><permissions/>",
            "<permissions><![CDATA[x]]></permissions>",
            "<permissions a=\"&ext;\"/>",
            "<permissions>",
            "<other/>",
            "<permissions/><permissions/>",
            "<permissions a='1'a='2'/>",
        ] {
            assert!(Collector::new(false).read(text).is_err(), "{text}");
        }
        assert_eq!(unescape("a&amp;b&#x41;&#66;").unwrap(), "a&bAB");
    }
}
