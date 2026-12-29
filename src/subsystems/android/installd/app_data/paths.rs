//! Path and identity derivation shared by creation and migration. These
//! helpers do not grant access to the directory they describe.
use super::*;

/// The rule upstream takes from PackageParser.java.
pub(in super::super) fn valid_package(name: &str) -> bool {
    let (package, suffix) = match name.find('-') {
        Some(at) => name.split_at(at),
        None => (name, ""),
    };
    package.split('.').all(|segment| {
        segment.starts_with(|c: char| c.is_ascii_alphabetic())
            && segment
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
    }) && suffix
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '='))
}

pub(super) fn check_package(name: &str) -> Result<(), Failure> {
    if valid_package(name) {
        return Ok(());
    }
    Err(Failure::argument(format!(
        "Package name {name} is malformed"
    )))
}

pub(in super::super) fn check_user(user: i32) -> Result<u32, Failure> {
    match user as u32 {
        id if id < u32::MAX / USER_RANGE => Ok(id),
        _ => Err(Failure::service(
            super::EINVAL,
            format!("userId invalid: {user}"),
        )),
    }
}

/// The session has no adopted storage: only the internal volume exists.
pub(super) fn check_volume(uuid: &Option<String>) -> Result<(), Failure> {
    match uuid.as_deref() {
        None => Ok(()),
        Some(uuid) if uuid.is_empty() || matches!(uuid, "." | "..") || uuid.contains('/') => {
            Err(Failure::argument(format!("UUID {uuid} is malformed")))
        }
        Some(uuid) => Err(Failure::service(
            super::ENOENT,
            format!("volume {uuid} is not in the session"),
        )),
    }
}

pub(super) fn uid(user: u32, app: u32) -> u32 {
    user * USER_RANGE + app % USER_RANGE
}

/// Group of an app's cache. Without one of its own it is the app's UID.
pub(super) fn cache_gid(uid: u32) -> u32 {
    match uid % USER_RANGE {
        app @ FIRST_APP..=LAST_APP => uid - app + (app - FIRST_APP + FIRST_CACHE_GID),
        _ => uid,
    }
}

/// Group dex2oat and profman run under.
pub(super) fn shared_gid(app: u32) -> Option<u32> {
    match app {
        FIRST_APP..=LAST_APP => Some(app - FIRST_APP + FIRST_SHARED_GID),
        0..FIRST_APP => Some(app),
        _ => None,
    }
}

pub(super) fn home_mode(target_sdk: i32) -> u32 {
    if target_sdk >= MIN_RESTRICTED_HOME_SDK {
        0o700
    } else {
        0o751
    }
}

pub(super) fn ce_path(user: u32) -> String {
    match user {
        0 => "data".into(),
        user => format!("user/{user}"),
    }
}

pub(super) fn de_path(user: u32) -> String {
    format!("user_de/{user}")
}

/// SDK sandbox data of device-encrypted or credential-encrypted storage.
pub(super) fn sandbox_paths(user: u32, flags: i32) -> impl Iterator<Item = String> {
    [(STORAGE_CE, "misc_ce"), (STORAGE_DE, "misc_de")]
        .into_iter()
        .filter(move |(flag, _)| flags & flag != 0)
        .map(move |(_, storage)| format!("{storage}/{user}/sdksandbox"))
}

pub(super) fn open_optional(directory: &Directory, name: &str) -> io::Result<Option<Directory>> {
    match directory.open(name) {
        Ok(found) => Ok(Some(found)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Subdirectories. Only installd writes here until an app process receives its
/// own storage, so anything else is refused instead of guessed.
pub(super) fn subdirectories(directory: &Directory) -> io::Result<Vec<String>> {
    directory
        .entries()?
        .into_iter()
        .map(|(name, is_directory)| match is_directory {
            true => Ok(name),
            false => Err(io::ErrorKind::Unsupported.into()),
        })
        .collect()
}
