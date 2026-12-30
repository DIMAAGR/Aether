//! r1 SettingsProvider in the pinned system image. The image supplies the
//! scan state. No manifest attribute can grant a caller the system UID.
use crate::core::constants::android::identity::SYSTEM_UID;
use crate::core::constants::android::identity::SYSTEM_SHARED_USER;
use super::super::{
    inspection, manifest,
    parcel_info::{ComponentInfo, ProviderInfo},
};
use super::*;

pub(crate) const SETTINGS_APK: &str = "/system/priv-app/SettingsProvider/SettingsProvider.apk";
use crate::core::constants::android::identity::SETTINGS_PACKAGE as PACKAGE;
const FLAG_SINGLE_USER: i32 = 1 << 30;
const FLAG_VISIBLE_TO_INSTANT_APP: i32 = 1 << 20;

const EXPORTED: AndroidAttr = attr("exported", 0x0101_0010);
const MULTIPROCESS: AndroidAttr = attr("multiprocess", 0x0101_0013);
const AUTHORITIES: AndroidAttr = attr("authorities", 0x0101_0018);
const INIT_ORDER: AndroidAttr = attr("initOrder", 0x0101_001a);
const SINGLE_USER: AndroidAttr = attr("singleUser", 0x0101_03bf);
const VISIBLE: AndroidAttr = attr("visibleToInstantApps", 0x0101_0531);

/// The Core supplies the pin from the product lock. Bind verification and
/// parsing to exactly the same immutable bytes, before granting scan state.
pub(crate) fn settings_provider(apk: &[u8], pin: &str, timestamp: i64) -> io::Result<ProviderInfo> {
    if crate::shared::algorithms::digest::sha256_hex(apk) != pin {
        return Err(invalid("SettingsProvider image mismatch"));
    }
    let xml = inspection::manifest_xml(apk).map_err(|e| invalid(e.to_string()))?;
    let (manifest, attributes) = manifest::with_provider(&xml).map_err(invalid)?;
    derive(&manifest, &attributes, timestamp)
}

fn derive(
    manifest: &Manifest,
    attributes: &[Attribute],
    timestamp: i64,
) -> io::Result<ProviderInfo> {
    if manifest.package != PACKAGE
        || manifest.shared_user_id.as_deref() != Some(SYSTEM_SHARED_USER)
    {
        return Err(invalid("unexpected settings package or shared user"));
    }
    let provider = Element {
        tag: "provider",
        attributes,
    };
    // Reject additions (including permissions) or duplicate declarations
    // when the product pin changes. The current provider has no children.
    let profile = [
        NAME,
        EXPORTED,
        MULTIPROCESS,
        AUTHORITIES,
        INIT_ORDER,
        SINGLE_USER,
        VISIBLE,
    ];
    if attributes.len() != profile.len()
        || profile.iter().any(|&attr| provider.value(attr).is_none())
    {
        return Err(unsupported("settings provider attributes"));
    }
    let name = class_name(PACKAGE, provider.string(NAME)?);
    let authority = provider.string(AUTHORITIES)?;
    let mut app = parse_declarations(manifest)?.info;
    if name.as_deref() != Some("com.android.providers.settings.SettingsProvider")
        || authority.as_deref() != Some("settings")
        || app.process_name.as_deref() != Some("system")
        || !app.enabled
        || app.permission.is_some()
        || !provider.bool(false, EXPORTED)?
        || provider.bool(false, MULTIPROCESS)?
        || !provider.bool(false, SINGLE_USER)?
        || !provider.bool(false, VISIBLE)?
    {
        return Err(unsupported("settings provider profile"));
    }
    let (code, _) = SETTINGS_APK.rsplit_once('/').unwrap();
    install(&mut app, code, SETTINGS_APK, SYSTEM_UID as i32, timestamp);
    app.flags |= FLAG_SYSTEM;
    app.private_flags |= PRIVATE_FLAG_PRIVILEGED | PRIVATE_FLAG_SIGNED_WITH_PLATFORM_KEY;
    app.se_info = Some(format!(
        "platform:privapp:targetSdkVersion={}:partition=system",
        app.target_sdk_version
    ));

    Ok(ProviderInfo {
        component: ComponentInfo {
            item: ItemInfo {
                name,
                package_name: app.item.package_name.clone(),
                show_user_icon: USER_NULL,
                ..Default::default()
            },
            process_name: app.process_name.clone(),
            attribution_tags: Some(Vec::new()),
            enabled: true,
            exported: true,
            direct_boot_aware: app.private_flags & PRIVATE_FLAG_DIRECT_BOOT_AWARE != 0,
            application: app,
            ..Default::default()
        },
        authority,
        uri_permission_patterns: Some(Vec::new()),
        path_permissions: Some(Vec::new()),
        init_order: provider.int(0, INIT_ORDER)?,
        flags: FLAG_SINGLE_USER | FLAG_VISIBLE_TO_INSTANT_APP,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::algorithms::digest::sha256_hex;

    #[test]
    fn a_user_package_cannot_supply_system_scan_state() {
        let apk = super::super::super::read_file(std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/visual-probes/build/counter-unsigned.apk"
        )))
        .unwrap();
        assert_eq!(
            settings_provider(&apk, &sha256_hex(b"other"), 0)
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidData
        );
        assert!(settings_provider(&apk, &sha256_hex(&apk), 0).is_err());
        let mut m = super::super::super::inspection_for_tests::counter();
        m.shared_user_id = Some("android.uid.system".into());
        assert_eq!(
            parse_with_libraries(&m, None).err().unwrap().kind(),
            ErrorKind::Unsupported
        );
        assert_eq!(
            derive(&m, &[], 0).unwrap_err().kind(),
            ErrorKind::InvalidData
        );
        m.package = PACKAGE.into();
        assert_eq!(
            derive(&m, &[], 0).unwrap_err().kind(),
            ErrorKind::Unsupported
        );
    }
}
