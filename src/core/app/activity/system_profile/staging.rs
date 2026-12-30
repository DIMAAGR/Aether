//! Project the managed session and assemble the ordered installation image.
use crate::core::constants::android::identity as package_names;
use crate::core::constants::profile as profile_paths;
use crate::core::constants::session as session_files;
use crate::core::constants::android::identity::{
    FUSED_LOCATION_PACKAGE, SETTINGS_PACKAGE, SHELL_PACKAGE,
};
use super::*;
use std::os::unix::fs::PermissionsExt;

pub(in super::super) fn geometry<'a>(text: &'a str, anchor: &str) -> io::Result<&'a str> {
    let prefix = format!("fs {anchor} ");
    let mut rows = text
        .lines()
        .filter_map(|row| row.strip_prefix(prefix.as_str()));
    let value = rows.next().ok_or(BAD)?;
    if rows.next().is_some() || value.len() != 240 || !value.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(BAD.into());
    }
    Ok(value)
}
/// Verify the projected file before its caller sets permissions or records
/// an entry. System and ART keep distinct ownership and geometry in the log.
fn clone_verified(
    file: &File,
    parent: &File,
    name: &str,
    out: &File,
    guest: &str,
    digest: &str,
) -> io::Result<File> {
    private_files::clone_file(file, parent, name.as_bytes())?;
    let copy = source(out, guest)?;
    verify(&copy, digest)?;
    Ok(copy)
}

pub(in super::super) fn stage(logs: &Path, defer_packages: bool) -> io::Result<Vec<u8>> {
    let system = system_image()?;
    let product = package_cache::image(package_cache::PRODUCT)?;
    let store = package_cache::store()?;
    let out = private_files::open_directory(&package_cache::directory(logs)?, b"session")?;
    let mut text = String::new();
    source(&out, session_files::MANIFEST_PATH)?.read_to_string(&mut text)?;
    let stat = geometry(&text, profile_paths::BASE_LIBRARY)?;
    // The ART payload's own file system, as for the files already projected.
    let art = geometry(&text, "/apex/com.android.art/lib64/libart.so")?;
    let art_etc = format!("/{}", ART_COMPAT.trim_end_matches("/compatconfig/"));
    if text
        .lines()
        .filter_map(|row| row.split_ascii_whitespace().nth(1))
        .any(|path| path.starts_with(&art_etc))
    {
        return Err(BAD.into());
    }
    for (path, digest) in GRANTS {
        verify(&source(&product, path)?, digest)?;
    }
    let mut deferred = Vec::new();
    let mut dirs = BTreeSet::new();
    let mut manifest =
        private_files::open_for_append(&out, session_files::MANIFEST_NAME.as_bytes(), false)?;
    writeln!(manifest, "dir /apex 0 0 0755")?;
    let mut publish = |guest: &str, digest: &str, stored: bool, defer: bool| -> io::Result<()> {
        let (parent, name) = relative(&out, guest, true)?;
        if !defer {
            let file = if stored {
                source(&store, &package_cache::blob(digest))?
            } else {
                source(&system, guest)?
            };
            let copy = clone_verified(&file, &parent, &name, &out, guest, digest)?;
            if stored {
                copy.set_permissions(fs::Permissions::from_mode(0o644))?;
            }
        }
        for (end, _) in guest.match_indices('/').skip(1) {
            let dir = &guest[..end];
            if !matches!(dir, "/system" | "/system/framework") && dirs.insert(dir.to_owned()) {
                writeln!(manifest, "dir {dir} 0 0 0755\nfs {dir} {stat}")?;
            }
        }
        // Early Binder workers open every advertised file. Keep both rows
        // private until all four verified copies are ready for SystemServer.
        let output: &mut dyn Write = if defer { &mut deferred } else { &mut manifest };
        writeln!(output, "file {guest} {digest} 0 0 0644\nfs {guest} {stat}")
    };
    for row in package_cache::PINS.lines() {
        let mut fields = row.split_ascii_whitespace();
        publish(
            &format!("/{}", fields.next().ok_or(BAD)?),
            fields.next().ok_or(BAD)?,
            false,
            defer_packages,
        )?;
    }
    publish(PRIVAPP.0, PRIVAPP.1, false, false)?;
    for (guest, digest) in STORE {
        publish(guest, digest, true, false)?;
    }
    let (system_rows, art_rows): (Vec<_>, Vec<_>) = compat_config()?
        .into_iter()
        .partition(|(guest, _)| guest[1..].starts_with(SYSTEM_COMPAT));
    for (guest, digest) in system_rows {
        publish(&guest, digest, true, false)?;
    }
    // Owners and modes of the r1 payload: etc and compatconfig 0:2000 0755,
    // each XML 1000:1000 0644, labelled system_file by the APEX contexts.
    for (index, (guest, digest)) in art_rows.into_iter().enumerate() {
        let (parent, name) = relative(&out, &guest, true)?;
        let file = source(&store, &package_cache::blob(digest))?;
        let copy = clone_verified(&file, &parent, &name, &out, &guest, digest)?;
        copy.set_permissions(fs::Permissions::from_mode(0o644))?;
        if index == 0 {
            for dir in [art_etc.clone(), format!("{art_etc}/compatconfig")] {
                writeln!(manifest, "dir {dir} 0 2000 0755\nfs {dir} {art}")?;
            }
        }
        writeln!(
            manifest,
            "file {guest} {digest} 1000 1000 0644\nfs {guest} {art}"
        )?;
    }
    for guest in [
        "/data/misc/apexdata/com.android.permission",
        "/data/misc_de/0/apexdata/com.android.permission",
        "/data/misc/critical-events",
        "/data/rollback",
        "/data/rollback-history",
        "/data/rollback-observer",
    ] {
        let (parent, name) = relative(&out, guest, true)?;
        private_files::make_directory(&parent, name.as_bytes())?;
    }
    Ok(deferred)
}

// Only the installer needs APK bodies. Installed applications retain
// the inexpensive pinned profile for queries and permission checks.
pub(super) fn visit_reviewed_packages(
    mut visit: impl FnMut(&str, Vec<u8>, i64) -> io::Result<()>,
) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    visit_pinned_files(|file, pin, guest| {
        let before = file.metadata()?;
        if !before.is_file() || before.len() > MAX {
            return Err(BAD.into());
        }
        let mut bytes = Vec::with_capacity(before.len() as usize);
        (&file).take(MAX + 1).read_to_end(&mut bytes)?;
        private_files::same_version(&before, &file.metadata()?)?;
        if bytes.len() as u64 != before.len() || sha256_hex(&bytes) != pin {
            return Err(BAD.into());
        }
        let modified = regime::clock_millis(before.mtime(), before.mtime_nsec())?;
        visit(guest, bytes, modified)
    })
}

// InitAppsHelper.scanSystemDirs on the reviewed immutable product. Parallel
// parsing must not change the order of app IDs or the first permission owner.
pub(in super::super) fn installation_image() -> io::Result<Vec<crate::android::package::settings::ImageApk>> {
    use crate::android::package::settings::ImageApk;
    const PACKAGES: [&str; 13] = [
        "android",
        SETTINGS_PACKAGE,
        FUSED_LOCATION_PACKAGE,
        package_names::PACKAGE_INSTALLER,
        SHELL_PACKAGE,
        package_names::EXT_SHARED,
        package_names::MODULE_METADATA,
        package_names::AD_SERVICES,
        package_names::SDK_SANDBOX,
        package_names::SAFETY_CENTER_RESOURCES,
        package_names::PERMISSION_CONTROLLER,
        package_names::CONNECTIVITY_RESOURCES,
        package_names::EXT_SERVICES,
    ];
    let mut system = std::collections::BTreeMap::new();
    visit_reviewed_packages(|path, bytes, modified| {
        let apk = ImageApk::parse(path, bytes, modified)?;
        if system.insert(apk.name().to_owned(), apk).is_some() {
            return Err(BAD.into());
        }
        Ok(())
    })?;
    if system.len() != PACKAGES.len() {
        return Err(BAD.into());
    }
    PACKAGES
        .into_iter()
        .map(|name| system.remove(name).ok_or(BAD.into()))
        .collect()
}
