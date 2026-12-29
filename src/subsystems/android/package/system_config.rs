//! The parts of the Android 15 r1 `SystemConfig` the QuickCore authorities
//! read (AET-169 G6.4, G7.2), from the `etc/sysconfig` and
//! `etc/permissions` XML of every partition and APEX:
//!
//! - `<feature>` and `<unavailable-feature>`, plus the features
//!   `readAllPermissions` adds from device state. Every partition r1 reads
//!   allows features.
//! - `<split-permission>`, allowed only where r1 sets `ALLOW_PERMISSIONS`:
//!   system, system_ext and product, not vendor, odm, oem or an APEX.
//!
//! The XML reader accepts only what those files use: a declaration,
//! comments, elements and attributes with the predefined entities. A
//! document type, CDATA or another entity is refused, never skipped.
#![cfg_attr(
    not(any(test, feature = "keystore")),
    expect(
        dead_code,
        reason = "composed by the QuickCore regime (AET-169 G12); remove when it lands"
    )
)]
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, ErrorKind},
};

#[path = "compat_changes.rs"]
mod compat_changes;
pub(crate) use compat_changes::CompatChanges;

const MAX_DOCUMENT: usize = 1 << 20;
/// Optional libraries of the image that this product leaves out, as a product
/// without them does: an app that calls one optional has to do without it.
/// `android.ext.adservices` only talks to AdServices, which no session has.
#[cfg(any(test, feature = "keystore"))]
const NOT_CARRIED: [&str; 1] = ["android.ext.adservices"];
const MAX_DEPTH: usize = 32;

fn invalid(what: impl Into<String>) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, what.into())
}

#[cfg(any(test, feature = "keystore"))]
fn unsupported(what: impl Into<String>) -> io::Error {
    io::Error::new(ErrorKind::Unsupported, what.into())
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
    // Keep short tags allocation-free beyond the token itself. Large tags
    // index only their tail, borrowing keys from the XML, not the growing Vec.
    const INLINE: usize = 8;
    let mut extra = BTreeSet::new();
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
        if attributes
            .iter()
            .take(INLINE)
            .any(|(k, _): &(String, String)| k == key)
            || (attributes.len() >= INLINE && !extra.insert(key))
        {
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

/// `PermissionManager.SplitPermissionInfo`: apps targeting below
/// `target_sdk` that request `split` also get `new` as implicit
/// permissions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SplitPermission {
    pub(crate) split: String,
    pub(crate) new: Vec<String>,
    pub(crate) target_sdk: i32,
}

/// What the authorities read from the configuration.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SystemConfig {
    pub(crate) features: SystemFeatures,
    pub(crate) split_permissions: Vec<SplitPermission>,
}

/// `Build.VERSION_CODES.CUR_DEVELOPMENT`.
const CUR_DEVELOPMENT: i32 = 10000;

/// Where a configuration file lives decides what it may declare.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Partition {
    /// system, system_ext and product: everything read here.
    Platform,
    /// vendor, odm, oem and APEX modules: features only.
    Device,
}

/// A verified platform shared Java library resolved from pinned system XML
/// and backed by a SHA-256-verified JAR staged in the guest filesystem.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResolvedJavaLibrary {
    pub(crate) name: String,
    pub(crate) path: String,
}

/// Proves the resolved Java shared-library result for the exact `<uses-library>`
/// declarations of a manifest: either absent optional entries or verified
/// platform JARs staged in the guest filesystem.
pub(crate) struct AbsentOptionalLibraries {
    requests: Vec<super::manifest::UsesJavaLibrary>,
    resolved: Vec<ResolvedJavaLibrary>,
}

impl AbsentOptionalLibraries {
    pub(super) fn check(&self, manifest: &super::Manifest) -> io::Result<()> {
        if manifest.requested_java_libraries()? != self.requests {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }

    pub(crate) fn resolved(&self) -> &[ResolvedJavaLibrary] {
        &self.resolved
    }
}

/// Collects the files, then [`Collector::finish`] applies the device state
/// and the unavailable features last, as r1 does.
#[derive(Clone, Default)]
pub(crate) struct Collector {
    available: BTreeMap<String, i32>,
    unavailable: BTreeSet<String>,
    splits: Vec<SplitPermission>,
    has_permission_groups: bool,
    #[cfg(any(test, feature = "keystore"))]
    libraries: BTreeMap<String, String>,
    #[cfg(any(test, feature = "keystore"))]
    incomplete_library_config: bool,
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
    pub(crate) fn read(&mut self, text: &str, partition: Partition) -> io::Result<()> {
        let mut depth = 0usize;
        let mut root = false;
        // The <split-permission> being read, and whether it is allowed.
        let mut split: Option<SplitPermission> = None;
        let mut permission = false;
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
                        permission = name == "permission";
                        let get = |key: &str| {
                            attributes
                                .iter()
                                .find(|(k, _)| k == key)
                                .map(|(_, v)| v.as_str())
                        };
                        // Only the reviewed system partition supplies
                        // platform rules. APEX permissions do not set GIDs.
                        match name.as_str() {
                            #[cfg(any(test, feature = "keystore"))]
                            "library" | "apex-library" => {
                                // Record every potentially available Java
                                // library and its declared guest file path.
                                match (get("name"), get("file")) {
                                    (Some(name), Some(file))
                                        if !name.is_empty() && !file.is_empty() =>
                                    {
                                        self.libraries.insert(name.to_owned(), file.to_owned());
                                    }
                                    _ => self.incomplete_library_config = true,
                                }
                            }
                            "group" if partition == Partition::Platform => {
                                self.has_permission_groups = true;
                            }
                            "feature" => {
                                if let Some(feature) = get("name") {
                                    // XmlUtils.readIntAttribute: absent or bad is 0.
                                    let version =
                                        get("version").and_then(|v| v.parse().ok()).unwrap_or(0);
                                    if !self.low_ram || get("notLowRam") != Some("true") {
                                        self.add(feature, version);
                                    }
                                }
                            }
                            "unavailable-feature" => {
                                if let Some(feature) = get("name") {
                                    self.unavailable.insert(feature.to_owned());
                                }
                            }
                            "split-permission" if partition == Partition::Platform && !empty => {
                                if let Some(permission) = get("name") {
                                    // A bad targetSdk skips the element.
                                    let target_sdk = match get("targetSdk") {
                                        None | Some("") => Some(CUR_DEVELOPMENT + 1),
                                        Some(value) => value.parse().ok(),
                                    };
                                    split = target_sdk.map(|target_sdk| SplitPermission {
                                        split: permission.to_owned(),
                                        new: Vec::new(),
                                        target_sdk,
                                    });
                                }
                            }
                            _ => {}
                        }
                    } else if depth == 2
                        && permission
                        && name == "group"
                        && partition == Partition::Platform
                    {
                        self.has_permission_groups = true;
                    } else if depth == 2 && name == "new-permission" {
                        let new = attributes
                            .iter()
                            .find(|(k, _)| k == "name")
                            .map(|(_, v)| v.as_str())
                            .filter(|v| !v.is_empty());
                        if let (Some(split), Some(new)) = (split.as_mut(), new) {
                            split.new.push(new.to_owned());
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
                    if depth == 1 {
                        if let Some(split) = split.take().filter(|s| !s.new.is_empty()) {
                            self.splits.push(split);
                        }
                    }
                }
            }
        }
        if depth != 0 || !root {
            return Err(invalid("incomplete configuration"));
        }
        Ok(())
    }

    /// Only the compositor of the pinned product supplies the complete set
    /// of its verified config XMLs and library declarations from system APKs.
    /// A library that might be present still requires its own classpath
    /// contract. Missing required libraries are never admitted here.
    #[cfg(any(test, feature = "keystore"))]
    pub(crate) fn resolve_absent_optional_libraries(
        &self,
        manifest: &super::Manifest,
        provided_by_image: &[String],
    ) -> io::Result<AbsentOptionalLibraries> {
        self.resolve_java_libraries(manifest, provided_by_image, &[])
    }

    /// Resolves `<uses-library>` requests against verified platform XML
    /// declarations and the exact guest JAR paths staged by the Core.
    /// Libraries declared in verified XML whose JAR is staged enter
    /// `resolved` (feeding `ApplicationInfo.sharedLibraryFiles` and
    /// `sharedLibraryInfos`); absent optional libraries are skipped; missing
    /// required or unstaged declared libraries are strictly refused.
    #[cfg(any(test, feature = "keystore"))]
    pub(crate) fn resolve_java_libraries(
        &self,
        manifest: &super::Manifest,
        provided_by_image: &[String],
        staged_system_jars: &[&str],
    ) -> io::Result<AbsentOptionalLibraries> {
        let requests = manifest.requested_java_libraries()?;
        if self.incomplete_library_config {
            return Err(unsupported("inventário de bibliotecas Java incompleto"));
        }
        let mut resolved = Vec::new();
        for request in &requests {
            // An unstaged declaration still matters for optional libraries.
            let declared = self.libraries.get(&request.name);
            if let Some(path) = declared
                && staged_system_jars.contains(&path.as_str())
            {
                resolved.push(ResolvedJavaLibrary {
                    name: request.name.clone(),
                    path: path.clone(),
                });
                continue;
            }
            if request.required {
                return Err(unsupported(format!(
                    "biblioteca Java obrigatória fora do perfil: {}",
                    request.name
                )));
            }
            if NOT_CARRIED.contains(&request.name.as_str()) {
                continue;
            }
            if declared.is_some() || provided_by_image.contains(&request.name) {
                return Err(unsupported(format!(
                    "biblioteca Java opcional declarada pela imagem sem contrato de classloader: {}",
                    request.name
                )));
            }
        }
        Ok(AbsentOptionalLibraries { requests, resolved })
    }

    /// Borrow the pinned rules when no device features are being added.
    #[cfg(feature = "keystore")]
    pub(crate) fn splits(&self) -> &[SplitPermission] {
        &self.splits
    }

    /// Split rules do not depend on device features or the RAM class.
    pub(crate) fn take_splits(&mut self) -> Vec<SplitPermission> {
        std::mem::take(&mut self.splits)
    }

    /// PermissionService.getGidsForUid starts from global groups, then
    /// adds groups of granted permissions. The reviewed product has neither
    /// source. Only the list writer requires this restricted profile.
    pub(crate) fn package_list_gids(&self) -> io::Result<&[u32]> {
        if self.has_permission_groups {
            return Err(io::ErrorKind::Unsupported.into());
        }
        Ok(&[])
    }

    pub(crate) fn finish(mut self, device: &DeviceState) -> SystemConfig {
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
        SystemConfig {
            features: SystemFeatures {
                available: self.available,
            },
            split_permissions: self.splits,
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

    /// Ordered `(feature_name, version)` pairs for `getSystemAvailableFeatures`.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&str, i32)> {
        self.available
            .iter()
            .map(|(name, version)| (name.as_str(), *version))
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
        collector.read(HANDHELD, Partition::Platform).unwrap();
        collector
            .read(
                "<config><unavailable-feature name=\"android.software.backup\"/></config>",
                Partition::Device,
            )
            .unwrap();
        let features = collector
            .finish(&DeviceState {
                initial_sdk: 35,
                ..DeviceState::default()
            })
            .features;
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
        collector.read(HANDHELD, Partition::Platform).unwrap();
        let features = collector
            .finish(&DeviceState {
                low_ram: true,
                ..DeviceState::default()
            })
            .features;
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
            .read(
                "<permissions><privapp-permissions package=\"p\"/></permissions>",
                Partition::Platform,
            )
            .unwrap();
        let features = collector.finish(&DeviceState::default()).features;
        assert!(!features.has("android.hardware.vulkan.version", 0x40_0000));
        assert!(!features.has("android.software.picture_in_picture", 0));
        assert!(!features.has("android.hardware.type.watch", 0));
    }

    #[test]
    fn package_list_groups_are_checked_only_by_the_consumer() {
        for rules in [
            r#"<group gid="inet"/>"#,
            r#"<permission name="p"><group gid="audio"/></permission>"#,
        ] {
            let xml = format!(r#"<permissions>{rules}<feature name="f"/></permissions>"#);
            let mut collector = Collector::default();
            collector.read(&xml, Partition::Device).unwrap();
            assert!(collector.package_list_gids().unwrap().is_empty());
            collector.read(&xml, Partition::Platform).unwrap();
            assert_eq!(
                collector.package_list_gids().unwrap_err().kind(),
                ErrorKind::Unsupported
            );
            assert!(
                collector
                    .finish(&DeviceState::default())
                    .features
                    .has("f", 0)
            );
        }
        let mut collector = Collector::default();
        collector.read(r#"<permissions><permission name="p"/><privapp-permissions package="s"><permission name="p"/></privapp-permissions></permissions>"#, Partition::Platform).unwrap();
        assert!(collector.package_list_gids().unwrap().is_empty());
    }

    #[test]
    fn split_permissions_come_only_from_platform_partitions() {
        const SPLITS: &str = r#"<permissions>
    <split-permission name="android.permission.ACCESS_FINE_LOCATION" targetSdk="29">
        <new-permission name="android.permission.ACCESS_BACKGROUND_LOCATION" />
    </split-permission>
    <split-permission name="android.permission.WRITE_EXTERNAL_STORAGE">
        <new-permission name="android.permission.READ_EXTERNAL_STORAGE" />
    </split-permission>
    <split-permission name="a.B" targetSdk="x"><new-permission name="a.C"/></split-permission>
    <split-permission name="a.D"><new-permission name=""/></split-permission>
</permissions>"#;
        let mut collector = Collector::new(false);
        collector.read(SPLITS, Partition::Platform).unwrap();
        collector.read(SPLITS, Partition::Device).unwrap();
        let config = collector.finish(&DeviceState::default());
        let mut rules = Collector::new(true);
        rules.read(SPLITS, Partition::Platform).unwrap();
        rules.read(SPLITS, Partition::Device).unwrap();
        assert_eq!(rules.take_splits(), config.split_permissions);
        assert_eq!(
            config.split_permissions,
            [
                SplitPermission {
                    split: "android.permission.ACCESS_FINE_LOCATION".into(),
                    new: vec!["android.permission.ACCESS_BACKGROUND_LOCATION".into()],
                    target_sdk: 29,
                },
                SplitPermission {
                    split: "android.permission.WRITE_EXTERNAL_STORAGE".into(),
                    new: vec!["android.permission.READ_EXTERNAL_STORAGE".into()],
                    target_sdk: CUR_DEVELOPMENT + 1,
                },
            ]
        );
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
            assert!(
                Collector::new(false)
                    .read(text, Partition::Platform)
                    .is_err(),
                "{text}"
            );
        }
        assert_eq!(unescape("a&amp;b&#x41;&#66;").unwrap(), "a&bAB");
    }
}
