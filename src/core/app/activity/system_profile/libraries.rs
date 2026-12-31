//! Resolve requested Java libraries against the reviewed image and staged jars.
//! The installer brings its own image. A neighbor query can reuse the pinned
//! names and rules, but still has to check which jars are present on this call.
use crate::core::constants::profile as profile_paths;
use crate::core::constants::session as session_files;
use crate::core::constants::android::apk::FRAMEWORK_RES_APK;
use super::*;
use crate::core::constants::units::MIB;

/// Every additional configuration document would need its own reviewed
/// product inventory. The base snapshot contains no configuration trees.
pub(super) fn base_without_library_config(manifest: &str) -> io::Result<()> {
    fn config_path(path: &str) -> bool {
        let Some(relative) = path.strip_prefix('/') else {
            return true;
        };
        let mut etc = false;
        for segment in relative.split('/') {
            if matches!(segment, "" | "." | "..")
                || (etc && matches!(segment, "permissions" | "sysconfig"))
            {
                return true;
            }
            etc = segment == "etc";
        }
        false
    }
    if manifest.is_empty() {
        return Err(BAD.into());
    }
    for row in manifest.lines() {
        let mut fields = row.split_ascii_whitespace();
        let kind = fields.next().ok_or(BAD)?;
        let path = fields.next().ok_or(BAD)?;
        // Check the row shape before rejecting an unsupported path. Four
        // fields after the first path is the maximum (a file with mode).
        let third = fields.next();
        let remaining = usize::from(third.is_some()) + fields.take(4).count();
        let alias = match (kind, remaining) {
            ("dir", 0 | 2 | 3) | ("file", 1 | 3 | 4) | ("fs", 1) => None,
            ("alias", 1) => third,
            _ => return Err(BAD.into()),
        };
        if config_path(path) || alias.is_some_and(config_path) {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "configuração de bibliotecas fora do inventário fixado",
            ));
        }
    }
    Ok(())
}

pub(in super::super) fn check_library_config(snapshot: &File) -> io::Result<()> {
    let file = source(snapshot, session_files::MANIFEST_PATH)?;
    let before = file.metadata()?;
    let mut text = String::new();
    (&file).take(MIB + 1).read_to_string(&mut text)?;
    if text.len() > MIB as usize {
        return Err(BAD.into());
    }
    private_files::same_version(&before, &file.metadata()?)?;
    base_without_library_config(&text)
}

/// Verified platform shared Java libraries projected into every app session
/// snapshot for `LoadedApk` classloading.
pub(in super::super) fn shared_java_libraries() -> impl Iterator<Item = (&'static str, &'static str)> {
    // The optional blob can appear or disappear between launches. Its
    // availability belongs to this projection, outside the rules cache.
    let optional = has_stored_blob(LEGACY_HTTP.1).then_some(LEGACY_HTTP);
    STORE
        .into_iter()
        .filter(|(guest, _)| guest.starts_with(profile_paths::FRAMEWORK_DIR) && guest.ends_with(".jar"))
        .chain(optional)
}

pub(in super::super) fn resolve_optional_libraries(
    manifest: &crate::android::package::Manifest,
    image: &[crate::android::package::settings::ImageApk],
) -> io::Result<Option<crate::android::package::system_config::AbsentOptionalLibraries>> {
    if !manifest.has_requested_java_libraries() {
        return Ok(None);
    }
    let mut provided = Vec::new();
    for apk in image {
        provided.extend(apk.provided_java_library_names()?);
    }
    resolve_optional_libraries_with_names(manifest, &provided).map(Some)
}

/// Resolves `<uses-library>` entries against the immutable pinned system image,
/// verifying every image APK via streaming 64 KiB SHA-256 and peeking only
/// `AndroidManifest.xml` (no ~120 MiB APK materialization), cached once per process.
pub(in super::super) fn resolve_optional_libraries_cached(
    manifest: &crate::android::package::Manifest,
) -> io::Result<Option<crate::android::package::system_config::AbsentOptionalLibraries>> {
    use crate::android::package::system_config::Collector;
    static CACHE: ProfileCache<(Vec<String>, Collector)> = ProfileCache::new();
    if !manifest.has_requested_java_libraries() {
        return Ok(None);
    }
    let (provided, rules) = CACHE.get(|| {
        let mut names = Vec::new();
        visit_reviewed_manifests(|path, file| {
            let is_platform = path == FRAMEWORK_RES_APK;
            names.extend(crate::android::package::provided_libraries_from_file(
                file,
                is_platform,
            )?);
            Ok(())
        })?;
        Ok((names, library_rules()?))
    })?;
    resolve_staged(rules, manifest, provided).map(Some)
}

fn visit_reviewed_manifests(
    mut visit: impl FnMut(&str, &File) -> io::Result<()>,
) -> io::Result<()> {
    use std::io::{Seek, SeekFrom};
    visit_pinned_files(|file, pin, guest| {
        with_verified_apk(&file, pin, |mut handle| {
            handle.seek(SeekFrom::Start(0))?;
            visit(guest, handle)
        })
    })
}

fn resolve_optional_libraries_with_names(
    manifest: &crate::android::package::Manifest,
    provided: &[String],
) -> io::Result<crate::android::package::system_config::AbsentOptionalLibraries> {
    resolve_staged(&library_rules()?, manifest, provided)
}

fn library_rules() -> io::Result<crate::android::package::system_config::Collector> {
    use crate::android::package::system_config::Partition;
    let snapshot =
        private_files::open_directory_nofollow(&super::essentials().join("android/property-snapshot"))?;
    check_library_config(&snapshot)?;
    packages().ok_or(BAD)?;
    let mut rules = platform_rules(false)?;
    let store = crate::platforms::runtime::root().join(profile_paths::STORE);
    for xml in role_apex::library_documents(&store)? {
        rules.read(&xml, Partition::Device)?;
    }
    Ok(rules)
}

fn resolve_staged(
    rules: &crate::android::package::system_config::Collector,
    manifest: &crate::android::package::Manifest,
    provided: &[String],
) -> io::Result<crate::android::package::system_config::AbsentOptionalLibraries> {
    let staged: Vec<_> = shared_java_libraries().map(|(guest, _)| guest).collect();
    rules.resolve_java_libraries(manifest, provided, &staged)
}
