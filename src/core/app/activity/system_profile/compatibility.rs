//! Rules shared by permission binding and per-target compatibility queries.
//! Split permissions refer to immutable platform rules. Feature discovery
//! adds device state to an owned collector and must not mutate those rules.
use super::*;

pub(super) fn compat_config() -> io::Result<Vec<(String, &'static str)>> {
    COMPAT_CONFIG
        .lines()
        .map(|row| {
            let (path, digest) = row.split_once(' ').ok_or(BAD)?;
            let name = path
                .strip_prefix(SYSTEM_COMPAT)
                .or_else(|| path.strip_prefix(ART_COMPAT))
                .filter(|name| name.ends_with(".xml") && !name.contains('/'))
                .ok_or(BAD)?;
            if name.len() <= 4
                || digest.len() != 64
                || !digest
                    .bytes()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            {
                return Err(BAD.into());
            }
            Ok((format!("/{path}"), digest))
        })
        .collect()
}

pub(in super::super) fn verified_xml(root: &File, path: &str, digest: &str) -> io::Result<String> {
    const LIMIT: u64 = 1 << 20;
    let mut xml = String::new();
    source(root, path)?
        .take(LIMIT + 1)
        .read_to_string(&mut xml)?;
    if xml.len() as u64 > LIMIT || sha256_hex(xml.as_bytes()) != digest {
        return Err(BAD.into());
    }
    Ok(xml)
}

/// The app snapshot clones this product. Only the service-manager
/// readiness and serial are replaced for the app (snapshot::create).
pub(in super::super) fn visual_properties() -> io::Result<crate::android::properties::PropertyReader> {
    let root = crate::platforms::runtime::root()
        .join("essentials/android/property-snapshot/dev/__properties__");
    crate::android::properties::PropertyReader::open(root)
}

pub(in super::super) fn compat_changes(
    target_sdk: i32,
) -> io::Result<crate::android::package::system_config::CompatChanges> {
    let base = crate::platforms::runtime::root().join("target/store");
    let store = package_cache::directory(&base.join("sha256"))?;
    let mut docs = role_apex::documents(&base, "/etc/compatconfig/")?;
    for (_, digest) in compat_config()? {
        docs.push(verified_xml(
            &store,
            &format!("/{}/{digest}", &digest[..2]),
            digest,
        )?);
    }
    crate::android::package::system_config::CompatChanges::for_target(
        target_sdk,
        docs.iter().map(String::as_str),
    )
}

/// Only platform partitions may supply split permissions. This product
/// publishes one system XML from the image and the rest from the Store.
/// Feature discovery is a separate operation and needs the device state.
pub(in super::super) fn platform_rules(
    low_ram: bool,
) -> io::Result<crate::android::package::system_config::Collector> {
    platform_profile(low_ram).cloned()
}

/// Permission-only queries need no mutable feature tables. Keep the
/// immutable product in one place and copy just the splits when an
/// installation callback actually requests them.
pub(in super::super) fn platform_splits(
    low_ram: bool,
) -> io::Result<&'static [crate::android::package::system_config::SplitPermission]> {
    Ok(platform_profile(low_ram)?.splits())
}

fn platform_profile(
    low_ram: bool,
) -> io::Result<&'static crate::android::package::system_config::Collector> {
    use crate::android::package::system_config::Collector;
    static NORMAL: ProfileCache<Collector> = ProfileCache::new();
    static LOW_RAM: ProfileCache<Collector> = ProfileCache::new();
    let cache = if low_ram { &LOW_RAM } else { &NORMAL };
    cache.get(|| load_platform_rules(low_ram))
}

fn load_platform_rules(
    low_ram: bool,
) -> io::Result<crate::android::package::system_config::Collector> {
    use crate::android::package::system_config::{Collector, Partition};
    let base = crate::platforms::runtime::root().join("target");
    let system = system_image()?;
    let store = package_cache::directory(&base.join("store/sha256"))?;
    let mut collector = Collector::new(low_ram);
    collector.read(
        &verified_xml(&system, PRIVAPP.0, PRIVAPP.1)?,
        Partition::Platform,
    )?;
    for (guest, digest) in STORE {
        if guest.starts_with("/system/etc/permissions/")
            || guest.starts_with("/system/etc/sysconfig/")
        {
            let path = format!("/{}/{digest}", &digest[..2]);
            collector.read(&verified_xml(&store, &path, digest)?, Partition::Platform)?;
        }
    }
    if has_stored_blob(LEGACY_HTTP.1) {
        collector.read(
            r#"<permissions><library name="org.apache.http.legacy" file="/system/framework/org.apache.http.legacy.jar" /></permissions>"#,
            Partition::Platform,
        )?;
    }
    Ok(collector)
}

/// What a vendor partition would declare. The window delivers the pointer as
/// `SOURCE_TOUCHSCREEN`, one finger at a time, so this is the content of
/// `android.hardware.touchscreen.xml` of r1 and not of its multitouch ones.
/// Toolbars read it to keep the keyboard focus out of them.
/// `WifiManager` only exists on a device that declares the radio. The Mac has
/// one, and the app sees it turned off, as in `facades/absent.rs`.
const DEVICE_FEATURES: &str = r#"<permissions>
    <feature name="android.hardware.touchscreen" />
    <feature name="android.hardware.faketouch" />
    <feature name="android.hardware.wifi" />
</permissions>"#;

// Only the first hasSystemFeature needs the device state and APEX XML.
// Reuse the platform rules if permission installation already needed them.
pub(in super::super) fn features(
    rules: Option<crate::android::package::system_config::Collector>,
    low_ram: bool,
) -> io::Result<crate::android::package::system_config::SystemFeatures> {
    use crate::android::package::system_config::{DeviceState, Partition};
    let mut collector = match rules {
        Some(rules) => rules,
        None => platform_rules(low_ram)?,
    };
    let base = crate::platforms::runtime::root().join("target/store");
    for doc in role_apex::documents(&base, "/etc/permissions/")? {
        collector.read(&doc, Partition::Device)?;
    }
    collector.read(DEVICE_FEATURES, Partition::Device)?;
    let props = visual_properties()?;
    let adoptable = match props.checked_value("persist.sys.adoptable")?.as_deref() {
        Some("force_on") => true,
        Some("force_off") => false,
        _ => props
            .checked_value("vold.has_adoptable")?
            .as_deref()
            .and_then(crate::android::properties::parse_bool)
            .unwrap_or(false),
    };
    Ok(collector
        .finish(&DeviceState {
            low_ram,
            adoptable,
            initial_sdk: props.get_int("ro.product.first_api_level")?.unwrap_or(0),
            vendor_api_level: props.get_int("ro.vendor.api_level")?,
            file_encrypted: props.checked_value("ro.crypto.type")?.as_deref() == Some("file"),
            // The directory profile exposes neither IncFS nor /sys/fs/erofs.
            incremental_version: 0,
            erofs_kernel: None,
        })
        .features)
}
