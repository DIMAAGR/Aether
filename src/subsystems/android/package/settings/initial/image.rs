//! Read and allocate the reviewed system image for a fresh scan. The
//! caller owns publication and decides when to supply split permissions.
use crate::core::constants::profile as profile_paths;
use crate::core::constants::android::apk::{ARM64_ABI, FRAMEWORK_RES_APK};
use crate::core::constants::android::identity::{SHELL_UID, SYSTEM_UID};
use crate::core::constants::android::identity::{
    FUSED_LOCATION_PACKAGE, SETTINGS_PACKAGE, SHELL_PACKAGE,
    SHELL_SHARED_USER, SYSTEM_SHARED_USER,
};
use super::*;

impl ImageApk {
    pub(crate) fn parse(path: &str, bytes: Vec<u8>, modified_ms: i64) -> io::Result<Self> {
        let manifest = if path == FRAMEWORK_RES_APK {
            inspection::platform_manifest(&bytes).map_err(io::Error::other)?
        } else {
            let xml = inspection::manifest_xml(&bytes).map_err(io::Error::other)?;
            manifest::parse(&xml).map_err(io::Error::other)?
        };
        if manifest.declared.auto_verify {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Self {
            manifest,
            path: path.to_owned(),
            bytes,
            modified_ms,
        })
    }
    pub(crate) fn provided_java_library_names(&self) -> io::Result<Vec<String>> {
        self.manifest.provided_java_library_names()
    }

    pub(crate) fn name(&self) -> &str {
        &self.manifest.package
    }
}

fn image_entry<'a>(apk: &'a ImageApk, platform: Option<&[u8]>) -> io::Result<Scanned<'a>> {
    use crate::{android::package::app_info, shared::codecs::zip::ZipArchive};
    let bad = io::ErrorKind::InvalidData;
    if apk.modified_ms < 0 {
        return Err(bad.into());
    }
    let path = apk.path.as_str();
    let m = &apk.manifest;
    if !path.ends_with(".apk")
        || !path.is_ascii()
        || path
            .split('/')
            .skip(1)
            .any(|s| matches!(s, "" | "." | ".."))
    {
        return Err(bad.into());
    }
    let zip = ZipArchive::parse(&apk.bytes).map_err(|_| bad)?;
    let signing = super::signing::metadata(zip.trailing_data())?;
    let platform_signed =
        platform.map_or(m.package == "android", |cert| cert == signing.certificate);
    if m.shared_user_id.is_some() && !platform_signed {
        return Err(bad.into());
    }
    let mut info = app_info::image_info(m)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", m.package)))?;
    if info.target_sdk_version <= 0 || info.long_version_code < 0 {
        return Err(bad.into());
    }
    let (code, lib, privileged) = if m.package == "android" {
        if path != FRAMEWORK_RES_APK {
            return Err(bad.into());
        }
        (path, "/system/lib64/framework-res".to_owned(), true)
    } else {
        let (dir, _) = path.rsplit_once('/').ok_or(bad)?;
        let partition = dir
            .strip_prefix(profile_paths::SYSTEM_PREFIX)
            .or_else(|| dir.strip_prefix("/product/"))
            .or_else(|| dir.strip_prefix(profile_paths::APEX_PREFIX)?.split_once('/').map(|(_, p)| p))
            .ok_or(bad)?;
        let (kind, leaf) = partition.split_once('/').ok_or(bad)?;
        if !matches!(kind, "app" | "priv-app") || leaf.contains('/') {
            return Err(bad.into());
        }
        (dir, format!("{dir}/lib"), kind == "priv-app")
    };
    info.flags |= app_info::FLAG_SYSTEM;
    if privileged {
        info.private_flags |= app_info::PRIVATE_FLAG_PRIVILEGED;
    }
    if path.starts_with("/product/") {
        info.private_flags |= app_info::PRIVATE_FLAG_PRODUCT;
    }
    if platform_signed {
        info.private_flags |= app_info::PRIVATE_FLAG_SIGNED_WITH_PLATFORM_KEY;
    }
    use crate::android::package::inventory::native_abi;
    let mut abi = None;
    for name in zip.entries().iter().filter_map(|e| native_abi(&e.name)) {
        if name != ARM64_ABI {
            return Err(io::ErrorKind::Unsupported.into());
        }
        abi = Some(ARM64_ABI);
    }
    Ok(Scanned {
        code,
        lib,
        abi,
        info,
        signing,
    })
}

pub(super) fn allocate<'a>(
    system: impl IntoIterator<Item = &'a Manifest>,
    app: &Manifest,
) -> io::Result<Allocation> {
    let bad = io::ErrorKind::InvalidData;
    let mut system = system.into_iter().peekable();
    if system.peek().is_none_or(|m| m.package != "android")
        || app.shared_user_id.is_some()
        || !manifest::is_package_name(&app.package)
    {
        return Err(bad.into());
    }
    let mut names = BTreeSet::from([app.package.as_str()]);
    let mut ordinary = APPLICATION_UIDS;
    let mut ids = Vec::with_capacity(system.size_hint().0);
    for m in system {
        if !names.insert(m.package.as_str()) {
            return Err(bad.into());
        }
        let id = match (m.package.as_str(), m.shared_user_id.as_deref()) {
            (
                "android" | SETTINGS_PACKAGE | FUSED_LOCATION_PACKAGE,
                Some(SYSTEM_SHARED_USER),
            ) => SYSTEM_UID,
            (SHELL_PACKAGE, Some(SHELL_SHARED_USER)) => SHELL_UID,
            (
                "android"
                | SETTINGS_PACKAGE
                | FUSED_LOCATION_PACKAGE
                | SHELL_PACKAGE,
                _,
            ) => return Err(bad.into()),
            (name, None) if manifest::is_package_name(name) => ordinary.next().ok_or(bad)?,
            _ => return Err(bad.into()),
        };
        ids.push(id);
    }
    Ok(Allocation {
        system: ids,
        app: ordinary.next().ok_or(bad)?,
    })
}

/// Build the permission projection using the same ordered, pinned product
/// manifests as an installation. Diagnostics may compare it with a second
/// projection, without publishing grants or creating a package.
pub(crate) fn image_permissions(
    system: &[ImageApk],
    app: &Manifest,
    uid: u32,
    splits: impl FnOnce() -> io::Result<Vec<crate::android::package::system_config::SplitPermission>>,
) -> io::Result<Permissions> {
    let platform = system.first().ok_or(io::ErrorKind::InvalidData)?;
    let mut registry = Permissions::new(&platform.manifest)?;
    for apk in &system[1..] {
        registry.register_image(&apk.manifest)?;
    }
    registry.install(uid, app, None, splits)?;
    Ok(registry)
}

/// The caller authenticates the complete product inventory before scanning.
/// No use of the installed package database to allocate IDs or order owners.
pub(super) fn scan<'a>(
    system: &'a [ImageApk],
    app: &Manifest,
    splits: impl FnOnce() -> io::Result<Vec<crate::android::package::system_config::SplitPermission>>,
) -> io::Result<Scan<'a>> {
    let ids = allocate(system.iter().map(|apk| &apk.manifest), app)?;
    let registry = image_permissions(system, app, ids.app, splits)?;
    let mut entries = Vec::with_capacity(system.len());
    let mut platform = None;
    for apk in system {
        let entry = image_entry(apk, platform)?;
        platform.get_or_insert(entry.signing.certificate);
        entries.push(entry);
    }
    Ok(Scan {
        ids,
        registry,
        entries,
    })
}
