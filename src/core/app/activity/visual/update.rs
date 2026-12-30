//! The next version of an app, around the data that the previous one left.
//!
//! As in Android, the new code goes to a directory of its own, the package
//! record starts to name it in one step, and only then the old code goes away.
//! A stop between two steps leaves both directories and one record, which
//! says which of them is the app.
use super::*;
use crate::android::package::settings;
use crate::core::app::admission_check;
use crate::core::constants::android::apk::BASE_APK;
use crate::core::constants::android::storage as storage_paths;

/// Leaves only the code that the package record names.
pub(super) fn settle(volume: &File, owner: [u8; 16], package: &str) -> io::Result<()> {
    let records = package_cache::package_records(volume, owner)?;
    let current = settings::recorded(&records, package)?.code_path;
    let data = private_files::open_directory(volume, b"data")?;
    let apps = private_files::open_directory(&data, b"app")?;
    leave_only(&apps, &current, package)
}

fn leave_only(apps: &File, current: &str, package: &str) -> io::Result<()> {
    let mut old = Vec::new();
    let mut kept = None;
    let target = current
        .strip_prefix(storage_paths::APP_DIR_PREFIX)
        .and_then(|s| s.split_once('/'));
    let prefix = format!("{package}-");
    let buckets = private_files::entries_matching(apps, |name, directory| {
        directory && name.starts_with(b"~~")
    })?;
    for (bucket, _) in buckets {
        let inside = private_files::open_directory(apps, &bucket)?;
        let names = private_files::entries(&inside)?;
        if let Some((parent, leaf)) = target
            && bucket == parent.as_bytes()
            && names.iter().any(|(name, _)| name == leaf.as_bytes())
        {
            kept = Some((bucket, inside, leaf.as_bytes()));
        } else if names
            .iter()
            .all(|(name, _)| name.starts_with(prefix.as_bytes()))
        {
            // Also an empty one, whose code was never published.
            old.push((bucket, inside));
        }
    }
    let Some((bucket, inside, leaf)) = kept.filter(|_| !old.is_empty()) else {
        return Ok(());
    };
    // A matching directory entry alone could be a link or an empty tree.
    // Before deleting any alternative, pin both levels and confirm the same
    // regular base through the volume. Admission still verifies its content.
    let live = private_files::open_directory(&inside, leaf)?;
    let base = private_files::entry(&live, BASE_APK.as_bytes())?.metadata;
    if !base.is_file() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let named = private_files::open_directory(apps, &bucket)?;
    let current = private_files::open_directory(&named, leaf)?;
    if !private_files::same_directory(&inside.metadata()?, &named.metadata()?)
        || !private_files::same_directory(&live.metadata()?, &current.metadata()?)
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    private_files::same_version(
        &base,
        &private_files::entry(&current, BASE_APK.as_bytes())?.metadata,
    )?;
    for (bucket, inside) in old {
        private_files::remove_tree(apps, &bucket, &inside)?;
    }
    Ok(())
}

/// Who signed the code of the volume, and which version it is.
fn installed(volume: &File, package: &str) -> io::Result<(i64, signature::VerifiedSignature)> {
    let file = visual_request::installed_file(volume, package)?;
    let mut bytes = Vec::new();
    io::Read::read_to_end(
        &mut io::Read::take(file, package::MAX_APK_SIZE + 1),
        &mut bytes,
    )?;
    let digest = crate::shared::algorithms::digest::sha256_hex(&bytes);
    visual_request::verified_package(volume, package, &digest)?;
    let (apk, signed) = admission_check::split_profile(&bytes, &digest)?;
    let version = apk
        .manifest
        .version_code
        .ok_or(io::ErrorKind::InvalidData)?;
    Ok((version, signed))
}

/// Puts `app` in the place of the version that the volume has. The data, the
/// uid, the first installation time and the stopped state stay.
pub(super) fn replace_code(
    app: AdmittedApp,
    bytes: &[u8],
    lease: &volume::Lease,
    store: &Path,
    owner: [u8; 16],
    logs: LaunchLogs,
) -> io::Result<()> {
    let refused = |text: &str| io::Error::new(io::ErrorKind::PermissionDenied, text.to_owned());
    let before = package_cache::package_records(&lease.root, owner)?;
    let old = settings::recorded(&before, app.package())?;
    let (version, was) = installed(&lease.root, app.package())?;
    let (_, now) = admission_check::split_profile(bytes, app.digest())?;
    if version != old.version {
        return Err(refused("o código guardado não é o do registro do pacote"));
    }
    if !now.who().may_update(was.who()) {
        return Err(refused(
            "os dados guardados são de um app com outra assinatura",
        ));
    }
    if app.version() < old.version {
        return Err(refused("os dados guardados são de uma versão mais nova"));
    }
    with_code(app, bytes, |application, system| {
        let manifest = &application.inventory().manifest;
        let (application, modified) = package_cache::stage_update(lease, store, app, application)?;
        with_product(&workspace()?, manifest, logs, system, |ready| {
            let packages = ready.product.updated(
                &application,
                modified,
                ready.now_ms,
                role_apex::active_names(),
                |name| ready.properties.checked_value(name),
                &before,
            )?;
            package_cache::commit_update(&lease.root, owner, app, &old, &packages)
        })
    })?;
    settle(&lease.root, owner, app.package())?;
    package_cache::clear_code_cache(&lease.root, app.package())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stop after the record changed and one before it, by which of the
    /// two directories the record names.
    #[test]
    fn a_stopped_update_leaves_the_code_that_the_record_names() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("aether-settle-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let code = |bucket: &str, leaf: &str| root.join(format!("~~{bucket}==/{leaf}"));
        let put = |bucket: &str, leaf: &str| -> io::Result<()> {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(code(bucket, leaf))?;
            fs::write(code(bucket, leaf).join("base.apk"), bucket)
        };
        let settle = |current: &str| leave_only(&File::open(&root)?, current, "org.example");
        for (current, other) in [("A", "B"), ("B", "A")] {
            put("A", "org.example-a")?;
            put("B", "org.example-b")?;
            put("C", "org.example.more-c")?;
            let leaf = format!("org.example-{}", current.to_lowercase());
            settle(&format!("/data/app/~~{current}==/{leaf}"))?;
            assert!(code(current, &leaf).join("base.apk").is_file());
            assert!(!root.join(format!("~~{other}==")).exists());
            assert!(code("C", "org.example.more-c").is_dir());
        }
        // A record that names nothing here never costs the only code.
        put("A", "org.example-a")?;
        settle("/data/app/~~X==/org.example-x")?;
        assert!(code("A", "org.example-a").is_dir());
        fs::remove_dir_all(&root)
    }
}
