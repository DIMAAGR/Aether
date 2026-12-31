//! Physical inputs shared by activity snapshots, installation and the system profile.
use crate::core::constants::profile as profile_paths;
use crate::platforms::private_files;
use std::{fs::File, io};

pub(super) const SYSTEM: &str = "1ce6380c7efeecfc6ae7c22be1634b994e7c54c814e341646bae3dcfe21dd662";
pub(super) const PRODUCT: &str = "5f2e4511fb96a7293c3745e8af633388fa78a381e6a4b6eeb6f049e9bed6be17";
pub(super) const PINS: &str = include_str!("package_cache.lock");

/// A partition of the reviewed platform image, by the digest of its product.
pub(super) fn image(name: &str) -> io::Result<File> {
    private_files::open_directory_nofollow(&image_path(crate::platforms::runtime::root(), name))
}

/// Compose the partition path without opening it or deciding admission.
pub(super) fn image_path(root: &std::path::Path, name: &str) -> std::path::PathBuf {
    root.join(profile_paths::AOSP_PROFILE).join(name)
}

/// The Store, where each object is named by its own SHA-256. The name proves
/// nothing: every reader still compares the bytes with its pin.
pub(super) fn store() -> io::Result<File> {
    private_files::open_directory_nofollow(
        &crate::platforms::runtime::root().join(profile_paths::SHA256_STORE),
    )
}

// Callers supply a pinned or already validated SHA-256 hex digest.
fn blob_parts(digest: &str) -> [&str; 2] {
    [&digest[..2], digest]
}

/// Host lookup for a pinned object. Existence does not verify its contents.
pub(super) fn stored_blob(digest: &str) -> std::path::PathBuf {
    let mut path = crate::platforms::runtime::root().join(profile_paths::SHA256_STORE);
    path.extend(blob_parts(digest));
    path
}

/// Where an object is in the Store, as a path from its root.
pub(super) fn blob(digest: &str) -> String {
    let [shard, name] = blob_parts(digest);
    format!("/{shard}/{name}")
}
