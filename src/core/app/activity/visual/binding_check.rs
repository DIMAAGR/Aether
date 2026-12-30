//! Pure QuickCore binding diagnostics. No Activity start, display access,
//! service publication or change to the effective permission authority.
use super::*;
use crate::android::{
    activity::configuration::{self, CompatibilityInfo},
    package::{
        Manifest, app_info,
        parcel_info::ApplicationInfo,
        permission_decl::{self, Requested},
        settings::initial::image_permissions,
    },
    permissions::Permissions,
};
use crate::core::constants::android::properties as property_keys;
use std::collections::BTreeSet;

fn launcher(
    manifest: &Manifest,
    app: &ApplicationInfo,
    low_ram: bool,
    expected: &str,
) -> io::Result<()> {
    let launcher = app_info::launcher_info(manifest, app, low_ram)?;
    crate::android::intent::Intent::launcher(&launcher)?;
    if launcher.component.item.name.as_deref() != Some(expected)
        || launcher.component.item.package_name.as_deref() != Some(manifest.package.as_str())
        || launcher.component.application.uid != app.uid
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

/// Compare requested definitions and the corresponding own-UID check.
/// An equally denied permission with another definition/owner still
/// represents distinct Android package state.
fn permission_differences(
    installed: &Permissions,
    runtime: &Permissions,
    installed_requests: &[Requested],
    runtime_requests: &[Requested],
    uid: u32,
) -> io::Result<Vec<String>> {
    let mut differences = Vec::new();
    // Only the names are shared. Both authorities must still be checked.
    let extra = if std::ptr::eq(installed_requests, runtime_requests)
        || installed_requests == runtime_requests
    {
        &[][..]
    } else {
        differences.push("filtros ou split de permissões".into());
        runtime_requests
    };
    let names: BTreeSet<_> = installed_requests
        .iter()
        .chain(extra)
        .map(|p| p.name.as_str())
        .collect();
    // Permissions::register keys both registries by the declared name.
    // Look it up in each authority independently, even for equal denials.
    for name in names {
        let expected = installed.definition(name);
        let observed = runtime.definition(name);
        let expected_check = installed.check(Some(name), uid, 0, uid)?;
        let observed_check = runtime.check(Some(name), uid, 0, uid)?;
        if expected != observed || expected_check != observed_check {
            differences.push(name.to_owned());
        }
    }
    Ok(differences)
}

fn permission_equivalence(
    manifest: &Manifest,
    app: &ApplicationInfo,
    low_ram: bool,
) -> io::Result<()> {
    let uid = u32::try_from(app.uid).map_err(|_| io::ErrorKind::InvalidData)?;
    // Fresh native installation always uses the pinned non-low-RAM product
    // rules. The direct runtime reads its actual low-RAM property.
    let installed_splits = system_profile::platform_splits(false)?;
    let runtime_splits = if low_ram {
        system_profile::platform_splits(true)?
    } else {
        installed_splits
    };
    let target = app.target_sdk_version;
    let installed_requests =
        permission_decl::requested(manifest, target, None, || Ok(installed_splits.to_vec()))?;
    // Both projections use the same immutable inputs on a normal device.
    // The permission registries below still resolve each name independently.
    let low_ram_requests = low_ram
        .then(|| permission_decl::requested(manifest, target, None, || Ok(runtime_splits.to_vec())))
        .transpose()?;
    let runtime_requests = low_ram_requests.as_deref().unwrap_or(&installed_requests);
    if installed_requests.is_empty() && runtime_requests.is_empty() {
        return Ok(());
    }
    // This is a cold diagnostic, using the same image scan and installation
    // Permission registry as the writer. It never supplies a runtime grant.
    let image = system_profile::installation_image()?;
    let installed = image_permissions(&image, manifest, uid, || Ok(installed_splits.to_vec()))?;
    drop(image);
    let mut runtime = system_profile::permission_source()?.registry()?;
    runtime.install(uid, manifest, None, || Ok(runtime_splits.to_vec()))?;
    let differences = permission_differences(
        &installed,
        &runtime,
        &installed_requests,
        runtime_requests,
        uid,
    )?;
    if !differences.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            format!(
                "definições ou respostas divergem da instalação: {}",
                differences.join(", ")
            ),
        ));
    }
    Ok(())
}

fn note<T>(failures: &mut Vec<String>, contract: &str, result: io::Result<T>) {
    if let Err(error) = result {
        failures.push(format!("{contract}: {error}"));
    }
}

pub(super) fn failures(manifest: &Manifest, app: &ApplicationInfo, expected: &str) -> Vec<String> {
    let mut result = Vec::new();
    note(
        &mut result,
        "provider",
        app_info::binding_providers(manifest, app),
    );
    let changes = system_profile::compat_changes(app.target_sdk_version);
    match system_profile::visual_properties() {
        Ok(reader) => {
            match configuration::low_ram(
                |key| reader.checked_value(key),
                || Ok(reader.get_int(property_keys::DEBUGGABLE)? == Some(1)),
            ) {
                Ok(low_ram) => {
                    note(
                        &mut result,
                        "launcher",
                        launcher(manifest, app, low_ram, expected),
                    );
                    note(
                        &mut result,
                        "permissões",
                        permission_equivalence(manifest, app, low_ram),
                    );
                }
                Err(e) => result.push(format!("low RAM (launcher e permissões): {e}")),
            }
            note(
                &mut result,
                "compatibilidade visual",
                changes.and_then(|changes| {
                    let density = CompatibilityInfo::device_density(|key| reader.get_int(key))?;
                    CompatibilityInfo::for_device(density, app, &changes)
                }),
            );
        }
        Err(e) => {
            result.push(format!(
                "propriedades do produto (launcher, permissões e compatibilidade visual): {e}"
            ));
            note(&mut result, "mudanças de compatibilidade SDK", changes);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::package::permission_decl::test_manifest;

    #[test]
    fn permission_comparison_preserves_denials_and_detects_missing_image_owner() -> io::Result<()> {
        let platform = test_manifest("android", 35, &[], &[("android.permission.NORMAL_TEST", 0)]);
        let image = test_manifest(
            "org.example.image",
            35,
            &[],
            &[("org.example.image.NORMAL", 0)],
        );
        let app = test_manifest(
            "org.example.external",
            35,
            &[
                "android.permission.NORMAL_TEST",
                "org.example.image.NORMAL",
                "unknown.permission",
            ],
            &[],
        );
        let uid = 10009;
        let mut installed = Permissions::new(&platform)?;
        installed.register_image(&image)?;
        installed.install(uid, &app, None, || Ok(vec![]))?;
        let mut runtime = Permissions::new(&platform)?;
        runtime.install(uid, &app, None, || Ok(vec![]))?;
        let requests = permission_decl::requested(&app, 35, None, || Ok(vec![]))?;
        assert_eq!(
            permission_differences(&installed, &runtime, &requests, &requests, uid)?,
            ["org.example.image.NORMAL"]
        );
        assert!(
            permission_differences(&installed, &installed, &requests, &requests, uid)?.is_empty()
        );
        assert_eq!(
            runtime.check(Some("unknown.permission"), uid, 0, uid)?,
            crate::android::permissions::PERMISSION_DENIED
        );
        Ok(())
    }

    #[test]
    fn launcher_and_provider_checks_use_the_existing_manifest_contract() -> io::Result<()> {
        let manifest = crate::android::package::inspection_for_tests::counter();
        let state = crate::android::package::app_info::PackageState {
            code_path: crate::android::package::app_info::code_path(
                &manifest.package,
                &[1; 16],
                &[2; 16],
            ),
            app_id: 10009,
            se_info: crate::android::package::app_info::default_se_info(35),
            primary_cpu_abi: None,
            first_install_time: 1,
            last_update_time: 1,
            stopped: true,
            splits: Vec::new(),
        };
        let info = app_info::application_info(&manifest, &state, 0, 0)?;
        let expected = manifest.launcher_activity.as_deref().unwrap();
        launcher(&manifest, &info, false, expected)?;
        assert!(launcher(&manifest, &info, false, "org.example.Other").is_err());
        app_info::binding_providers(&manifest, &info)?;
        let mut unsupported = manifest.clone();
        unsupported.providers = 2;
        assert!(app_info::binding_providers(&unsupported, &info).is_err());
        Ok(())
    }
}
