//! The part of `/data` that init and vold prepare before installd starts, for
//! the only user of the session. Owner, mode and label as the pinned reference
//! lists them.
use super::storage::Directory;
use crate::core::constants::android::storage as storage_paths;
use crate::subsystems::android::inode::Identity;
use std::io;

const USER_DATA: &str = "u:object_r:system_data_file:s0:c512,c768";
use crate::core::constants::android::storage::SYSTEM_DATA;
const USER_PARENT: &str = "u:object_r:system_userdir_file:s0";
const PROFILE_ROOT: &str = "u:object_r:user_profile_root_file:s0";
const PROFILE_USER: &str = "u:object_r:user_profile_root_file:s0:c512,c768";
use crate::core::constants::android::storage::PROFILE_DATA;
const SANDBOX: &str = "u:object_r:sdk_sandbox_system_data_file:s0:c512,c768";

use crate::core::constants::android::identity::SYSTEM_UID as SYSTEM;
const MISC: u32 = 9998;

type Row = (&'static str, u32, u32, u32, &'static str);

// init.rc and plat_file_contexts, Android 15 r1. Pre-installation
// environments can still reopen without an APK staging directory.
const APP: Row = ("app", SYSTEM, SYSTEM, 0o771, "u:object_r:apk_data_file:s0");

/// Parents precede children.
#[rustfmt::skip]
const DIRECTORIES: [Row; 21] = [
    ("data", SYSTEM, SYSTEM, 0o771, USER_DATA),
    ("user_de", SYSTEM, SYSTEM, 0o511, USER_PARENT),
    (storage_paths::USER_DE, SYSTEM, SYSTEM, 0o771, USER_DATA),
    ("system", SYSTEM, SYSTEM, 0o775, SYSTEM_DATA),
    ("system/users", SYSTEM, SYSTEM, 0o775, SYSTEM_DATA),
    ("system/users/0", SYSTEM, SYSTEM, 0o700, SYSTEM_DATA),
    ("system_ce", SYSTEM, SYSTEM, 0o550, USER_PARENT),
    ("system_ce/0", SYSTEM, SYSTEM, 0o770, SYSTEM_DATA),
    ("system_de", SYSTEM, SYSTEM, 0o550, USER_PARENT),
    ("system_de/0", SYSTEM, SYSTEM, 0o770, SYSTEM_DATA),
    ("misc", SYSTEM, MISC, 0o1771, SYSTEM_DATA),
    ("misc/profiles", SYSTEM, SYSTEM, 0o771, SYSTEM_DATA),
    ("misc/profiles/cur", SYSTEM, SYSTEM, 0o771, PROFILE_ROOT),
    (storage_paths::CURRENT_PROFILES, SYSTEM, SYSTEM, 0o771, PROFILE_USER),
    (storage_paths::REFERENCE_PROFILES, SYSTEM, SYSTEM, 0o771, PROFILE_DATA),
    ("misc_ce", SYSTEM, MISC, 0o551, USER_PARENT),
    ("misc_ce/0", SYSTEM, MISC, 0o1771, SYSTEM_DATA),
    (storage_paths::CE_SDK_SANDBOX, SYSTEM, SYSTEM, 0o771, SANDBOX),
    ("misc_de", SYSTEM, MISC, 0o551, USER_PARENT),
    ("misc_de/0", SYSTEM, MISC, 0o1771, SYSTEM_DATA),
    (storage_paths::DE_SDK_SANDBOX, SYSTEM, SYSTEM, 0o771, SANDBOX),
];

// Android 15 r1 init.rc, FsCrypt.cpp and vold_prepare_subdirs.cpp.
// One internal user, no adoptable volume, only the projected permission
// APEX has a misc/apexdata entry. No media writers in this profile.
#[rustfmt::skip]
const CE: [Row; 14] = [
    ("vendor_ce", 0, 0, 0o551, "u:object_r:vendor_userdir_file:s0"),
    ("vendor_ce/0", 0, 0, 0o771, "u:object_r:vendor_data_file:s0"),
    ("vendor_ce/0/facedata", SYSTEM, SYSTEM, 0o700, "u:object_r:face_vendor_data_file:s0"),
    ("media", 1023, 1023, 0o550, "u:object_r:media_userdir_file:s0"),
    ("media/0", 1023, 1023, 0o2770, "u:object_r:media_rw_data_file:s0"),
    ("misc_ce/0/vold", 0, 0, 0o700, "u:object_r:vold_data_file:s0"),
    ("misc_ce/0/storaged", 0, 0, 0o700, "u:object_r:storaged_data_file:s0"),
    (storage_paths::CE_ROLLBACK, 0, 0, 0o700, "u:object_r:rollback_data_file:s0"),
    ("misc_ce/0/apexrollback", 0, 0, 0o700, "u:object_r:apex_rollback_data_file:s0"),
    ("misc_ce/0/apexdata", 0, 0, 0o711, "u:object_r:apex_module_data_file:s0"),
    ("misc_ce/0/apexdata/com.android.permission", 0, SYSTEM, 0o771, "u:object_r:apex_system_server_data_file:s0"),
    ("misc_ce/0/checkin", SYSTEM, 2001, 0o770, "u:object_r:checkin_data_file:s0:c512,c768"),
    ("system_ce/0/backup", SYSTEM, SYSTEM, 0o700, "u:object_r:backup_data_file:s0"),
    ("system_ce/0/backup_stage", SYSTEM, SYSTEM, 0o700, "u:object_r:backup_data_file:s0"),
];

/// Whether the store has the whole internal CE layout, with its parents.
pub(super) fn prepared_ce(root: &Directory) -> io::Result<bool> {
    internal_ce(root, &DIRECTORIES)
}

/// The same for the root that [`reopen`] just returned: it compared every
/// parent, and nothing ran in between. Any later question asks `prepared_ce`.
pub(super) fn reopened_ce(root: &Directory) -> io::Result<bool> {
    internal_ce(root, &[])
}

fn internal_ce(root: &Directory, parents: &[Row]) -> io::Result<bool> {
    // Old stores remain usable for inspection. Never upgrade them on reopen.
    match root.walk("vendor_ce") {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        result => result?,
    };
    for row in CE.iter().chain(parents) {
        if root.walk(row.0)?.identity()? != identity(*row) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    if !root.walk("media/0")?.entries()?.is_empty() {
        return Err(io::ErrorKind::Unsupported.into());
    }
    Ok(true)
}

fn identity((_, uid, gid, mode, label): Row) -> Identity {
    Identity {
        uid,
        gid,
        mode,
        label: label.into(),
    }
}

const ROOT: Row = (
    "",
    SYSTEM,
    SYSTEM,
    0o771,
    "u:object_r:system_data_root_file:s0",
);

/// A reopened volume must already have the provisioned layout. Never create,
/// repair or relabel directories on this path.
pub(super) fn reopen(storage: std::fs::File) -> io::Result<Directory> {
    let root = Directory::private(storage)?;
    if root.identity()? != identity(ROOT) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    for row in DIRECTORIES {
        if root.walk(row.0)?.identity()? != identity(row) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    match root.walk(APP.0) {
        Ok(app) if app.identity()? == identity(APP) => {}
        Ok(_) => return Err(io::ErrorKind::PermissionDenied.into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    Ok(root)
}

/// Prepare an empty session directory as `/data`.
pub(super) fn prepare(storage: std::fs::File) -> io::Result<Directory> {
    let root = Directory::root(storage, &identity(ROOT))?;
    // The identity write separates the two observations. Reject late
    // arrivals before creating children. A pinned FD alone is not a lock.
    root.require_empty()?;
    for row in DIRECTORIES.into_iter().chain([APP]).chain(CE) {
        match row.0.rsplit_once('/') {
            Some((parent, name)) => root.walk(parent)?.create(name, &identity(row))?,
            None => root.create(row.0, &identity(row))?,
        };
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subsystems::android::installd::storage::tests::Sandbox;

    #[test]
    fn apk_directory_requires_original_owner_mode_and_label() {
        let host = Sandbox::new();
        let root = prepare(host.open()).unwrap();
        let app = root.walk("app").unwrap();
        let expected = identity(APP);
        assert_eq!(app.identity().unwrap(), expected);
        assert_eq!(
            reopen(host.open())
                .unwrap()
                .walk("app")
                .unwrap()
                .inode()
                .unwrap(),
            app.inode().unwrap()
        );
        for other in [
            Identity {
                uid: 2000,
                ..identity(APP)
            },
            Identity {
                mode: 0o777,
                ..identity(APP)
            },
            Identity {
                label: SYSTEM_DATA.into(),
                ..identity(APP)
            },
        ] {
            app.set_identity(&other).unwrap();
            assert!(reopen(host.open()).is_err());
            assert_eq!(app.identity().unwrap(), other);
        }
    }

    #[test]
    fn reopen_requires_existing_layout_and_preserves_app_data() {
        let host = Sandbox::new();
        assert!(reopen(host.open()).is_err());
        let root = prepare(host.open()).unwrap();
        let app = root
            .walk("user_de/0")
            .unwrap()
            .create("app", &identity(DIRECTORIES[2]))
            .unwrap();
        let again = reopen(host.open()).unwrap();
        assert_eq!(
            app.inode().unwrap(),
            again.walk("user_de/0/app").unwrap().inode().unwrap()
        );
        let system = root.walk("system").unwrap();
        system.set_identity(&identity(ROOT)).unwrap();
        assert!(reopen(host.open()).is_err());
        assert_eq!(system.identity().unwrap(), identity(ROOT));
    }
}
