//! What the Core writes into the snapshot of an installed app and its worker
//! checks, in every build.

/// The NDK list nativeloader reads in the process of an installed app. The
/// worker accepts only these bytes.
pub const PUBLIC_LIBRARIES: &str = include_str!("public_libraries.txt");

/// The other APKs of an app that comes in several, next to `installed.apk`.
pub const INSTALLED_SPLITS: &str = "installed-splits";
/// Copies of the installer, next to `installed.apk` in the snapshot.
pub const INSTALLED_LIBRARIES: &str = "installed-lib";
