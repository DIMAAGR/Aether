//! Stage the APKs and clear code derived from the previous version.
use super::*;
use crate::core::constants::android::apk::BASE_APK;
use crate::core::constants::android::storage as storage_paths;

/// On a new lease only. No path supplied by the CLI contributes a component
/// of /data/app. The two random names are shared with the settings writer.
pub(in super::super) fn stage_code<'a>(
    lease: &volume::Lease,
    path: &Path,
    app: AdmittedApp,
    application: settings::initial::Application<'a>,
) -> io::Result<(settings::initial::Application<'a>, i64)> {
    check_code(app, &application)?;
    stage_application(lease, path, application)
}

fn check_code(app: AdmittedApp, code: &settings::initial::Application<'_>) -> io::Result<()> {
    catalog::admit(app, code.inventory()).map_err(io::Error::other)?;
    if sha256_hex(code.apk()) != app.digest() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

/// The code of the next version, beside the one that the records still name.
pub(in super::super) fn stage_update<'a>(
    lease: &volume::Lease,
    path: &Path,
    app: AdmittedApp,
    application: settings::initial::Application<'a>,
) -> io::Result<(settings::initial::Application<'a>, i64)> {
    check_code(app, &application)?;
    let version = write_code(&lease.data(path)?, &lease.root, &application)?;
    lease.binding.checked(path)?;
    let modified = crate::core::foundation::time::clock_millis(version.mtime(), version.mtime_nsec())?;
    Ok((application, modified))
}

/// `FLAG_CLEAR_CODE_CACHE_ONLY`: what the old code generated is not of the
/// new one. The directories themselves stay, with their labels.
pub(in super::super) fn clear_code_cache(volume: &File, package: &str) -> io::Result<()> {
    let data = private_files::open_directory(volume, b"data")?;
    let users = private_files::open_directory(&data, b"user_de")?;
    for parent in [
        private_files::open_directory(&data, b"data")?,
        private_files::open_directory(&users, b"0")?,
    ] {
        let home = private_files::open_directory(&parent, package.as_bytes())?;
        let cache = match private_files::open_directory(&home, b"code_cache") {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            other => other?,
        };
        for (name, directory) in private_files::entries(&cache)? {
            if directory {
                let inside = private_files::open_directory(&cache, &name)?;
                private_files::remove_tree(&cache, &name, &inside)?;
            } else {
                private_files::remove(&cache, &name)?;
            }
        }
    }
    Ok(())
}

pub(in super::super) fn stage_application<'a>(
    lease: &volume::Lease,
    path: &Path,
    application: settings::initial::Application<'a>,
) -> io::Result<(settings::initial::Application<'a>, i64)> {
    let data = lease.data(path)?;
    crate::android::installd::prepare_empty(data.try_clone()?)?;
    let written = write_code(&data, &lease.root, &application)?;
    let manifest = application.inventory();
    let (_, version) = visual_request::verified_package(
        &lease.binding.checked(path)?,
        &manifest.manifest.package,
        &manifest.sha256,
    )?;
    same_version(&version, &written)?;
    Ok((
        application,
        crate::core::foundation::time::clock_millis(version.mtime(), version.mtime_nsec())?,
    ))
}

/// Writes all the APKs of an app in its new code directory.
fn write_code(
    data: &File,
    root: &File,
    application: &settings::initial::Application<'_>,
) -> io::Result<fs::Metadata> {
    use crate::android::inode::Identity;
    let apk = application.apk();
    let native = application.extracted_libraries()?;
    let (bucket, leaf) = application
        .code_path()
        .strip_prefix(storage_paths::APP_DIR_PREFIX)
        .and_then(|s| s.split_once('/'))
        .ok_or(INVALID)?;
    let apps = private_files::open_directory(data, b"app")?;
    let identity = |mode| Identity {
        uid: 1000,
        gid: 1000,
        mode,
        label: storage_paths::APK_DATA.into(),
    };
    if Identity::of(&apps)? != identity(0o771) {
        return Err(INVALID.into());
    }
    let create = |parent: &File, name: &str, mode| -> io::Result<File> {
        private_files::make_directory(parent, name.as_bytes())?;
        let dir = private_files::open_directory(parent, name.as_bytes())?;
        identity(mode).record(&dir)?;
        Ok(dir)
    };
    let bucket = create(&apps, bucket, 0o771)?;
    let package = create(&bucket, leaf, 0o775)?;
    if let Some(copies) = native {
        let lib = create(&package, "lib", 0o755)?;
        let lib = create(&lib, "arm64", 0o755)?;
        for (apk, library) in copies {
            let bytes = crate::android::package::extract_native_library(apk, &library.path)
                .map_err(|error| io::Error::new(INVALID, error.message))?;
            let name = library.path.rsplit('/').next().ok_or(INVALID)?;
            if sha256_hex(&bytes) != library.sha256 {
                return Err(INVALID.into());
            }
            private_files::publish(&lib, name.as_bytes(), &bytes, false)?;
            // copyFileIfChanged leaves each copy as 0755.
            identity(0o755).record(&private_files::open(
                &lib,
                name.as_bytes(),
                true,
                false,
                false,
            )?)?;
        }
    }
    let inode = private_files::publish(&package, BASE_APK.as_bytes(), apk, false)?;
    let base = private_files::open(&package, BASE_APK.as_bytes(), true, false, false)?;
    let meta = base.metadata()?;
    if meta.ino() != inode || meta.nlink() != 1 || !meta.is_file() {
        return Err(INVALID.into());
    }
    identity(0o644).record(&base)?;
    for part in application.splits() {
        let name = part.split.file();
        private_files::publish(&package, name.as_bytes(), part.bytes, false)?;
        let file = private_files::open(&package, name.as_bytes(), true, false, false)?;
        identity(0o644).record(&file)?;
        visual_request::verify_apk(&file, root, &part.split.digest)?;
    }
    visual_request::verify_apk(&base, root, &application.inventory().sha256)
}
