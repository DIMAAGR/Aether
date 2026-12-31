//! Installed APK proofs shared by direct and managed launches.
//! Keep the pinned descriptors alive across waits and recheck their names
//! before handoff. A prior verification cannot authorize a later projection.
use super::*;
use crate::core::constants::android::apk::BASE_APK;
use crate::core::constants::environment as env_keys;

/// The caller supplies an already bounded APK descriptor and its version.
/// Keep the post-read version check outside the worker's I/O measurement.
pub(in super::super) fn read_apk_snapshot(
    file: &File,
    version: &fs::Metadata,
    stage: Option<&'static str>,
) -> io::Result<Vec<u8>> {
    use std::os::unix::fs::FileExt;
    let read = || {
        let mut bytes = vec![0; version.len() as usize];
        file.read_exact_at(&mut bytes, 0).map(|()| bytes)
    };
    let bytes = match stage {
        Some(name) => crate::platforms::stages::timed_result(name, version.len(), read),
        None => read(),
    }?;
    private_files::same_version(version, &file.metadata()?)?;
    Ok(bytes)
}

#[cfg(test)]
mod reconstrucao {
    use super::*;

    #[test]
    fn apk_snapshot_preserves_offset_and_checks_version() -> io::Result<()> {
        use std::io::{Seek, Write};
        use std::os::unix::fs::OpenOptionsExt;

        let path = std::env::temp_dir().join(format!("aether-apk-snapshot-{}", std::process::id()));
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .read(true)
            .write(true)
            .mode(0o600)
            .open(&path)?;
        fs::remove_file(path)?;
        file.write_all(b"content")?;
        let version = file.metadata()?;
        for stage in [None, Some("bind.read")] {
            assert_eq!(read_apk_snapshot(&file, &version, stage)?, b"content");
            assert_eq!(file.stream_position()?, 7);
        }
        file.write_all(b"!")?;
        assert!(read_apk_snapshot(&file, &version, None).is_err());
        file.set_len(3)?;
        let error = read_apk_snapshot(&file, &version, Some("bind.read")).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
        Ok(())
    }
}

fn installed_directory(volume: &File, package: &str) -> io::Result<File> {
    let data = private_files::open_directory(volume, b"data")?;
    let apps = private_files::open_directory(&data, b"app")?;
    let prefix = format!("{package}-");
    let mut found = None;
    for (name, directory) in private_files::entries(&apps)? {
        if !name.starts_with(b"~~") {
            continue;
        }
        if !directory {
            return Err(DENIED.into());
        }
        let bucket = private_files::open_directory(&apps, &name)?;
        for (name, directory) in private_files::entries(&bucket)? {
            if !name.starts_with(prefix.as_bytes()) {
                continue;
            }
            if !directory || found.is_some() {
                return Err(DENIED.into());
            }
            found = Some(private_files::open_directory(&bucket, &name)?);
        }
    }
    found.ok_or_else(|| DENIED.into())
}

pub(in super::super) fn installed_file(volume: &File, package: &str) -> io::Result<File> {
    let directory = installed_directory(volume, package)?;
    private_files::open(&directory, BASE_APK.as_bytes(), true, false, false)
}

/// Copies made by the installer. The worker compares each one with the entry
/// of the admitted APK before it becomes visible to the guest.
pub(in super::super) fn installed_libraries(
    volume: &File,
    package: &str,
) -> io::Result<Vec<(Vec<u8>, File)>> {
    let mut directory = installed_directory(volume, package)?;
    for name in [b"lib".as_slice(), b"arm64"] {
        directory = match private_files::open_directory(&directory, name) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            other => other?,
        };
    }
    let owner = volume.metadata()?;
    private_files::entries(&directory)?
        .into_iter()
        .map(|(name, folder)| {
            let file = private_files::open(&directory, &name, true, false, false)?;
            let meta = file.metadata()?;
            if folder
                || !meta.is_file()
                || meta.nlink() != 1
                || meta.dev() != owner.dev()
                || meta.uid() != owner.uid()
                || private_files::attribute(&file, INODE)?.as_deref()
                    != Some(b"1000 1000 755 u:object_r:apk_data_file:s0")
            {
                return Err(DENIED.into());
            }
            Ok((name, file))
        })
        .collect()
}

pub(in super::super) fn verify_apk(
    file: &File,
    volume: &File,
    digest: &str,
) -> io::Result<fs::Metadata> {
    use crate::core::constants::android::apk::MAX_APK_SIZE as MAX;
    let meta = file.metadata()?;
    let owner = volume.metadata()?;
    if !meta.is_file()
        || meta.len() > MAX
        || meta.nlink() != 1
        || meta.dev() != owner.dev()
        || meta.uid() != owner.uid()
        || meta.mode() & 0o7777 != 0o600
        || private_files::attribute(file, INODE)?.as_deref()
            != Some(b"1000 1000 644 u:object_r:apk_data_file:s0")
    {
        return Err(DENIED.into());
    }
    if !sha256_matches(file, meta.len()..=meta.len(), digest)? {
        return Err(DENIED.into());
    }
    private_files::same_version(&meta, &file.metadata()?)?;
    Ok(meta)
}

pub(in super::super) fn verified_code(
    volume: &File,
    app: AdmittedApp,
) -> io::Result<(File, fs::Metadata)> {
    // Setup and locale inspection need only the base. Close each verified
    // split immediately, then resolve the base again by name.
    verified_splits(volume, app, drop)?;
    verified_package(volume, app.package(), app.digest())
}

/// Check each split like the base (ADR 119). Only InstalledCode retains
/// the descriptors and versions for dispatch, in catalog order.
fn verified_splits(
    volume: &File,
    app: AdmittedApp,
    mut accept: impl FnMut((File, fs::Metadata)),
) -> io::Result<()> {
    let splits = app.splits();
    if splits.is_empty() {
        return Ok(());
    }
    let directory = installed_directory(volume, app.package())?;
    for split in splits {
        let name = split.file();
        let file = private_files::open(&directory, name.as_bytes(), true, false, false)?;
        let version = verify_apk(&file, volume, &split.digest)?;
        accept((file, version));
    }
    Ok(())
}

/// Check code on disk without conferring the authority of InstalledCode.
pub(in super::super) fn verified_package(
    volume: &File,
    package: &str,
    digest: &str,
) -> io::Result<(File, fs::Metadata)> {
    let installed = installed_file(volume, package)?;
    let version = verify_apk(&installed, volume, digest)?;
    Ok((installed, version))
}

impl VerifiedPackage {
    pub(in super::super) fn acquire(
        volume: &File,
        package: &str,
        digest: &str,
    ) -> io::Result<Self> {
        let (installed, version) = verified_package(volume, package, digest)?;
        Ok(Self { installed, version })
    }

    pub(in super::super) fn check_path(&self, volume: &File, code_path: &str) -> io::Result<()> {
        checked_package_path(volume, code_path, &self.installed, &self.version)
    }

    pub(in super::super) fn data_inodes(
        &self,
        volume: &File,
        package: &str,
    ) -> io::Result<(u64, u64)> {
        package_data_inodes(volume, package, &self.version)
    }

    /// Compare with another authenticated acquisition, checking both retained
    /// descriptors. The caller has already checked the named code path and
    /// stopped package state for the current acquisition.
    pub(in super::super) fn check_current(&self, current: &Self) -> io::Result<()> {
        private_files::same_version(&self.version, &current.version)?;
        private_files::same_version(&self.version, &self.installed.metadata()?)?;
        private_files::same_version(&current.version, &current.installed.metadata()?)
    }
}

fn checked_package_path(
    volume: &File,
    code_path: &str,
    installed: &File,
    version: &fs::Metadata,
) -> io::Result<()> {
    let named = app_snapshot::source(volume, &format!("{code_path}/base.apk"))?;
    private_files::same_version(version, &named.metadata()?)?;
    private_files::same_version(version, &installed.metadata()?)
}

fn package_data_inodes(
    volume: &File,
    package: &str,
    pinned: &fs::Metadata,
) -> io::Result<(u64, u64)> {
    let data = private_files::open_directory(volume, b"data")?;
    let users = private_files::open_directory(&data, b"user_de")?;
    let inode = |parent: &File| -> io::Result<u64> {
        let dir = private_files::open_directory(parent, package.as_bytes())?;
        let meta = dir.metadata()?;
        if meta.dev() != pinned.dev()
            || meta.uid() != pinned.uid()
            || private_files::attribute(&dir, INODE)?.as_deref() != Some(DATA_LABEL)
        {
            return Err(DENIED.into());
        }
        Ok(meta.ino())
    };
    let ce = inode(&private_files::open_directory(&data, b"data")?)?;
    let de = inode(&private_files::open_directory(&users, b"0")?)?;
    if ce == de || ce == 0 || de == 0 {
        return Err(DENIED.into());
    }
    Ok((ce, de))
}

// A setup pass grants no worker. Discard any stale status time only after
// re-hashing the pinned file and checking the Android label again. Require
// the named APK to still be that exact version, including ctime.
pub(in super::super) fn revalidate_setup(
    volume: &File,
    app: AdmittedApp,
    pinned: &File,
    before: &fs::Metadata,
) -> io::Result<fs::Metadata> {
    revalidate_code(volume, app, pinned, before, app.digest())
}

pub(super) fn revalidate_code(
    volume: &File,
    app: AdmittedApp,
    pinned: &File,
    before: &fs::Metadata,
    digest: &str,
) -> io::Result<fs::Metadata> {
    // The first hash consumed the pinned descriptor's cursor. Use an
    // independent reader for this pass, matched before and after the read.
    let named = installed_file(volume, app.package())?;
    private_files::same_version(&pinned.metadata()?, &named.metadata()?)?;
    let current = verify_apk(&named, volume, digest)?;
    if before.modified()? != current.modified()?
        || before.len() != current.len()
        || before.gid() != current.gid()
    {
        return Err(DENIED.into());
    }
    private_files::same_version(&current, &pinned.metadata()?)?;
    private_files::same_version(
        &current,
        &installed_file(volume, app.package())?.metadata()?,
    )?;
    Ok(current)
}

impl InstalledCode {
    pub(in super::super) fn acquire(volume: &File, app: AdmittedApp) -> io::Result<Self> {
        let mut splits = Vec::new();
        verified_splits(volume, app, |split| splits.push(split))?;
        let (installed, version) = verified_package(volume, app.package(), app.digest())?;
        Ok(Self {
            app,
            installed,
            version,
            splits,
        })
    }

    pub(in super::super) fn check_path(&self, volume: &File, code_path: &str) -> io::Result<()> {
        checked_package_path(volume, code_path, &self.installed, &self.version)
    }

    pub(in super::super) fn inherit_external_code(&self, command: &mut Command) -> io::Result<()> {
        if self.app.external() {
            let fd = process::inherit_private_fd(command, self.installed.try_clone()?.into());
            command.env(env_keys::HOST_INSTALLED_CODE_FD, fd.to_string());
        }
        Ok(())
    }

    pub(in super::super) fn app(&self) -> AdmittedApp {
        self.app
    }

    pub(in super::super) fn verify_dispatch_target(
        &self,
        root: &Path,
        volume: &File,
        owner: &[u8; 16],
    ) -> io::Result<()> {
        verify_owner(root, volume, owner)?;
        let current = installed_file(volume, self.app.package())?.metadata()?;
        let pinned = self.installed.metadata()?;
        private_files::same_version(&self.version, &current)?;
        if pinned.nlink() != 1 || (current.dev(), current.ino()) != (pinned.dev(), pinned.ino()) {
            return Err(DENIED.into());
        }
        if !self.splits.is_empty() {
            let directory = installed_directory(volume, self.app.package())?;
            for (split, (file, version)) in self.app.splits().iter().zip(&self.splits) {
                let name = split.file();
                let named = private_files::open(&directory, name.as_bytes(), true, false, false)?;
                private_files::same_version(version, &named.metadata()?)?;
                private_files::same_version(version, &file.metadata()?)?;
            }
        }
        Ok(())
    }

    pub(in super::super) fn installed(&self) -> &File {
        &self.installed
    }

    /// The other APKs, by the name that each has beside the base.
    pub(in super::super) fn splits(&self) -> impl Iterator<Item = (String, &File)> {
        (self.app.splits().iter().zip(&self.splits)).map(|(split, (file, _))| (split.file(), file))
    }

    #[cfg(test)]
    pub(in super::super) fn direct_roots(&self, volume: &File) -> io::Result<(u64, u64)> {
        self.data_inodes(volume, &self.version)
    }

    pub(super) fn data_inodes(
        &self,
        volume: &File,
        pinned: &fs::Metadata,
    ) -> io::Result<(u64, u64)> {
        package_data_inodes(volume, self.app.package(), pinned)
    }

    /// Compare fresh CE and DE identities with the pair sealed by this launch.
    /// Never reuse an earlier observation across a wait or projection.
    pub(super) fn require_data_inodes(
        &self,
        volume: &File,
        pinned: &fs::Metadata,
        expected: (u64, u64),
    ) -> io::Result<()> {
        if self.data_inodes(volume, pinned)? != expected {
            return Err(DENIED.into());
        }
        Ok(())
    }

    /// The direct worker has no adapter proof. Require the separate
    /// installd witness and recheck both names after waiting for EOF.
    pub(in super::super) fn admit_direct<T>(
        self,
        root: &Path,
        volume: &File,
        owner: &[u8; 16],
        sealed: [u64; 2],
        witness: install_receipt::Registered,
        prepare: impl FnOnce(&Self) -> io::Result<T>,
    ) -> io::Result<T> {
        let [ce, de] = sealed;
        let check = || {
            self.verify_dispatch_target(root, volume, owner)?;
            self.require_data_inodes(volume, &self.version, (ce, de))
        };
        check()?;
        crate::platforms::stages::timed_result("open.installd_receipt", 0, || {
            witness.open(volume, self.app, ce, de)
        })?;
        check()?;
        // Projection can take time. Reject replacement during preparation
        // and drop the command, including its inherited descriptors.
        let prepared = prepare(&self)?;
        check()?;
        Ok(prepared)
    }
}
