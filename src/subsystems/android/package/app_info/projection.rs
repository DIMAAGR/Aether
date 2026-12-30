use crate::core::constants::profile as profile_paths;
use super::*;

/// A fresh image has no previous package to migrate.
/// Library, process and application property declarations do not enter
/// these four PackageSetting fields. Never return this as ApplicationInfo.
#[cfg(feature = "keystore")]
pub(in super::super) fn image_info(manifest: &Manifest) -> io::Result<ImageFields> {
    let info = parse_base(manifest)?;
    Ok(ImageFields {
        flags: info.flags,
        private_flags: info.private,
        target_sdk_version: info.target_sdk,
        long_version_code: info.version(),
    })
}

/// PackageSetting flags precede user-specific installed and stopped flags.
#[cfg(all(test, feature = "keystore"))]
pub(in super::super) fn scan_info(manifest: &Manifest) -> io::Result<ApplicationInfo> {
    scan_info_with_libraries(manifest, None)
}

#[cfg(feature = "keystore")]
pub(in super::super) fn scan_info_with_libraries(
    manifest: &Manifest,
    libraries: Option<&AbsentOptionalLibraries>,
) -> io::Result<ApplicationInfo> {
    Ok(parse_with_libraries(manifest, libraries)?.info)
}

/// `android:debuggable` as the parser reads it.
#[cfg(feature = "keystore")]
pub(crate) fn debuggable(manifest: &Manifest) -> io::Result<bool> {
    let Some(attributes) = &manifest.declared.application else {
        return Ok(false);
    };
    let app = Element {
        tag: "application",
        attributes,
    };
    app.bool(false, DEBUGGABLE)
}

/// The effective `targetSdkVersion` of a manifest, as the parser reads it.
pub(crate) fn target_sdk(manifest: &Manifest) -> io::Result<i32> {
    let min_sdk = sdk_level(manifest.min_sdk.as_deref(), 1, "minSdkVersion")?;
    sdk_level(manifest.target_sdk.as_deref(), min_sdk, "targetSdkVersion")
}

pub(super) fn check_flags(flags: i64) -> io::Result<()> {
    if flags & !ANSWERED_FLAGS != 0 {
        return Err(unsupported(format!(
            "request flags {:#x}",
            flags & !ANSWERED_FLAGS
        )));
    }
    Ok(())
}

/// Attaches verified platform shared Java libraries (`sharedLibraryFiles` and
/// `sharedLibraryInfos`) to an `ApplicationInfo`, matching Android 15 r1
/// `PackageInfoUtils` and `ActivityManagerService.STOCK_PM_FLAGS`.
pub(crate) fn apply_shared_libraries(
    info: &mut ApplicationInfo,
    libraries: &[super::super::system_config::ResolvedJavaLibrary],
) {
    if libraries.is_empty() {
        return;
    }
    info.shared_library_files = Some(libraries.iter().map(|lib| lib.path.clone()).collect());
    info.shared_library_infos = Some(
        libraries
            .iter()
            .map(|lib| {
                crate::android::package::parcel_info::SharedLibraryInfo::builtin(
                    &lib.name, &lib.path,
                )
            })
            .collect(),
    );
}

/// `generateApplicationInfo` for user 0, with the state applied.
pub(super) fn application(
    parsed: &Parsed,
    state: &PackageState,
    flags: i64,
    create_timestamp: i64,
) -> io::Result<ApplicationInfo> {
    let code = state.code_path.as_str();
    // The platform stays where the image has it.
    let platform = parsed.info.item.package_name.as_deref() == Some("android")
        && code.starts_with(profile_paths::FRAMEWORK_DIR);
    if (!platform && !code.starts_with("/data/app/~~")) || code.ends_with('/') {
        return Err(invalid("code path outside /data/app"));
    }
    let mut info = parsed.info.clone();
    if flags & GET_META_DATA != 0 {
        info.item.metadata = app_metadata::bundle(&parsed.application_metadata)?;
    }
    if flags & GET_SHARED_LIBRARY_FILES != 0 {
        apply_shared_libraries(&mut info, &parsed.resolved_libraries);
    }
    // updateApplicationInfo with an installed, enabled user state.
    if state.stopped {
        info.flags |= FLAG_STOPPED;
    }
    install(
        &mut info,
        code,
        &format!("{code}/base.apk"),
        state.app_id,
        create_timestamp,
    );
    info.se_info = Some(state.se_info.clone());
    info.primary_cpu_abi = state.primary_cpu_abi.clone();
    if !state.splits.is_empty() {
        let paths: Vec<_> = (state.splits.iter())
            .map(|split| format!("{code}/{}", split.file()))
            .collect();
        info.split_names = Some(split_names(state));
        info.split_public_source_dirs = Some(paths.clone());
        info.split_source_dirs = Some(paths);
    }
    Ok(info)
}

pub(super) fn split_names(state: &PackageState) -> Vec<String> {
    state
        .splits
        .iter()
        .map(|split| split.name.clone())
        .collect()
}

pub(super) fn install(
    info: &mut ApplicationInfo,
    code: &str,
    apk: &str,
    uid: i32,
    create_timestamp: i64,
) {
    let package = info.item.package_name.as_deref().unwrap_or_default();
    info.flags |= FLAG_INSTALLED;
    info.se_info_user = Some(":complete".into());
    // initForUser for USER_SYSTEM.
    info.uid = uid;
    let credential = format!("/data/user/0/{package}");
    let device = format!("/data/user_de/0/{package}");
    info.data_dir = Some(
        if info.private_flags & PRIVATE_FLAG_DEFAULT_TO_DE_STORAGE != 0 {
            device.clone()
        } else {
            credential.clone()
        },
    );
    info.credential_protected_data_dir = Some(credential);
    info.device_protected_data_dir = Some(device);
    // The scan sets code and native library paths.
    info.scan_source_dir = Some(code.to_owned());
    info.scan_public_source_dir = Some(code.to_owned());
    info.source_dir = Some(apk.to_owned());
    info.public_source_dir = Some(apk.to_owned());
    info.native_library_root_dir = Some(format!("{code}/lib"));
    info.native_library_dir = Some(format!("{code}/lib/arm64"));
    info.create_timestamp = create_timestamp;
}
