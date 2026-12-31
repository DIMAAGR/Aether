//! Authenticated platform metadata for QuickCore, package queries and Settings.
//! Permission binding only needs the manifest. A package query also verifies
//! signing information, so it retains the full platform APK for that operation.
use super::*;

/// Only the platform definitions are process-wide. Each caller receives
/// its own empty app table before installing an APK or applying user choices.
/// Keeping the two stages separate preserves QuickCore's manifest timing
/// and distinguishes a bad image from a rejected permission declaration.
pub(in super::super) struct PermissionSource {
    manifest: crate::android::package::Manifest,
    base: ProfileCache<crate::android::permissions::Permissions>,
}

impl PermissionSource {
    pub(in super::super) fn registry(&self) -> io::Result<crate::android::permissions::Permissions> {
        self.base
            .get(|| crate::android::permissions::Permissions::new(&self.manifest))
            .cloned()
    }
}

pub(in super::super) fn permission_source() -> io::Result<&'static PermissionSource> {
    static SOURCE: ProfileCache<PermissionSource> = ProfileCache::new();
    SOURCE.get(|| {
        Ok(PermissionSource {
            manifest: platform_manifest()?,
            base: ProfileCache::new(),
        })
    })
}

/// QuickCore has no staged SystemServer tree. Authenticate the exact
/// framework manifest once per process via streaming 64 KiB SHA-256 and
/// peeking only `AndroidManifest.xml` (no 34 MiB APK heap allocation).
pub(super) fn platform_manifest() -> io::Result<crate::android::package::Manifest> {
    let (guest, digest) = GRANTS[0];
    let file = source(&profile_inputs::image(profile_inputs::PRODUCT)?, guest)?;
    with_verified_apk(&file, digest, crate::android::package::platform_manifest_from_file)
}

/// The package `android`, which an app asks about to know who signed the
/// system. It is in no catalog of installed apps.
pub(in super::super) fn platform_package() -> io::Result<crate::android::package::authority::Other> {
    use crate::android::package::{app_info::PackageState, authority, settings};
    let apk = platform_apk()?;
    let manifest = crate::android::package::platform_manifest(&apk)
        .map_err(|error| io::Error::new(BAD, error.message))?;
    Ok(authority::Other {
        installed: authority::Installed {
            manifest,
            state: PackageState {
                code_path: GRANTS[0].0.into(),
                app_id: 1000,
                se_info: "platform:privapp:targetSdkVersion=35".into(),
                primary_cpu_abi: None,
                first_install_time: IMAGE_TIME,
                last_update_time: IMAGE_TIME,
                stopped: false,
                splits: Vec::new(),
            },
            libraries: None,
            signing: Some(settings::platform_signing_info(&apk)?),
            install_source: Default::default(),
        },
        requested: Vec::new(),
    })
}

/// 2009-01-01, the time the build gives every file of the image.
const IMAGE_TIME: i64 = 1_230_768_000_000;

fn platform_apk() -> io::Result<Vec<u8>> {
    let (guest, digest) = GRANTS[0];
    let file = source(&profile_inputs::image(profile_inputs::PRODUCT)?, guest)?;
    let len = file.metadata()?.len();
    if len > MAX {
        return Err(BAD.into());
    }
    let mut apk = Vec::with_capacity(len as usize);
    file.take(MAX + 1).read_to_end(&mut apk)?;
    if apk.len() as u64 > MAX || sha256_hex(&apk) != digest {
        return Err(BAD.into());
    }
    Ok(apk)
}

/// The resource integer belongs to GRANTS[0], authenticated with the
/// platform manifest. The eight generated flags belong to this framework.jar.
/// Their extraction is recorded in AET-169 G12.4b and G10.3f.
pub(in super::super) fn core_defaults() -> io::Result<crate::android::settings::core_settings::Defaults> {
    const FRAMEWORK: &str = "f3a7bca4fadf18b9454d004f7aec9dea9a44cb197e61df80ed545a97e87b107c";
    let jar = source(&profile_inputs::store()?, &profile_inputs::blob(FRAMEWORK))?;
    verify(&jar, FRAMEWORK)?;
    Ok(crate::android::settings::core_settings::image_defaults())
}

/// Read only when composing the settings authority, from the owned image.
pub(in super::super) fn settings_provider(
    timestamp: i64,
) -> io::Result<crate::android::package::parcel_info::ProviderInfo> {
    use crate::android::package::app_info::{self, SETTINGS_APK};
    let mut pins = profile_inputs::PINS.lines().filter_map(|row| {
        let mut fields = row.split_ascii_whitespace();
        (fields.next()? == SETTINGS_APK.trim_start_matches('/')).then(|| fields.next())
    });
    let (Some(Some(pin)), None) = (pins.next(), pins.next()) else {
        return Err(BAD.into());
    };
    let file = source(&system_image()?, SETTINGS_APK)?;
    let meta = file.metadata()?;
    let len = meta.len();
    if !meta.is_file() || len == 0 || len > MAX {
        return Err(BAD.into());
    }
    let len_usize = usize::try_from(len).map_err(|_| io::Error::from(BAD))?;
    let map = crate::platforms::memory::file::ReadOnlyMap::new(file, len_usize)?;
    let info = app_info::settings_provider(&map, pin, timestamp)?;
    if map.metadata()?.len() != len {
        return Err(BAD.into());
    }
    Ok(info)
}

/// Run one sample per process so the profile cache starts cold.
#[cfg(test)]
mod image_overlap {
    use super::*;
    use std::time::Instant;

    fn measure(parallel: bool) -> io::Result<()> {
        let start = Instant::now();
        let defaults = || {
            let at = Instant::now();
            core_defaults()?;
            Ok::<_, io::Error>(at.elapsed())
        };
        let manifest = || {
            let at = Instant::now();
            permission_source()?;
            Ok::<_, io::Error>(at.elapsed())
        };
        let (platform, settings) = if parallel {
            std::thread::scope(|scope| {
                let helper = scope.spawn(defaults);
                Ok::<_, io::Error>((manifest()?, helper.join().unwrap()?))
            })?
        } else {
            (manifest()?, defaults()?)
        };
        println!(
            "elapsed_us={} manifest_us={} defaults_us={}",
            start.elapsed().as_micros(),
            platform.as_micros(),
            settings.as_micros()
        );
        Ok(())
    }

    #[test]
    #[ignore = "requires installed pinned QuickCore image, run alone"]
    fn serial() -> io::Result<()> {
        measure(false)
    }

    #[test]
    #[ignore = "requires installed pinned QuickCore image, run alone"]
    fn parallel() -> io::Result<()> {
        measure(true)
    }
}
