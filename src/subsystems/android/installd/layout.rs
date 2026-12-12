//! The part of `/data` that init and vold prepare before installd starts, for
//! the only user of the session. Owner, mode and label as the pinned reference
//! lists them.
use super::storage::Directory;
use crate::subsystems::android::inode::Identity;
use std::io;

const USER_DATA: &str = "u:object_r:system_data_file:s0:c512,c768";
const SYSTEM_DATA: &str = "u:object_r:system_data_file:s0";
const USER_PARENT: &str = "u:object_r:system_userdir_file:s0";
const PROFILE_ROOT: &str = "u:object_r:user_profile_root_file:s0";
const PROFILE_USER: &str = "u:object_r:user_profile_root_file:s0:c512,c768";
const PROFILE_DATA: &str = "u:object_r:user_profile_data_file:s0";
const SANDBOX: &str = "u:object_r:sdk_sandbox_system_data_file:s0:c512,c768";

const SYSTEM: u32 = 1000;
const MISC: u32 = 9998;

type Row = (&'static str, u32, u32, u32, &'static str);

/// Parents precede children.
#[rustfmt::skip]
const DIRECTORIES: [Row; 21] = [
    ("data", SYSTEM, SYSTEM, 0o771, USER_DATA),
    ("user_de", SYSTEM, SYSTEM, 0o511, USER_PARENT),
    ("user_de/0", SYSTEM, SYSTEM, 0o771, USER_DATA),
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
    ("misc/profiles/cur/0", SYSTEM, SYSTEM, 0o771, PROFILE_USER),
    ("misc/profiles/ref", SYSTEM, SYSTEM, 0o771, PROFILE_DATA),
    ("misc_ce", SYSTEM, MISC, 0o551, USER_PARENT),
    ("misc_ce/0", SYSTEM, MISC, 0o1771, SYSTEM_DATA),
    ("misc_ce/0/sdksandbox", SYSTEM, SYSTEM, 0o771, SANDBOX),
    ("misc_de", SYSTEM, MISC, 0o551, USER_PARENT),
    ("misc_de/0", SYSTEM, MISC, 0o1771, SYSTEM_DATA),
    ("misc_de/0/sdksandbox", SYSTEM, SYSTEM, 0o771, SANDBOX),
];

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
    Ok(root)
}

/// Prepare an empty session directory as `/data`.
pub(super) fn prepare(storage: std::fs::File) -> io::Result<Directory> {
    let root = Directory::root(storage, &identity(ROOT))?;
    if !root.entries()?.is_empty() {
        return Err(io::ErrorKind::DirectoryNotEmpty.into());
    }
    for row in DIRECTORIES {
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
