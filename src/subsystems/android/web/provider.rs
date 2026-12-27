//! The package that stands for the WebView of the device. It is installed as
//! any other, and trusted for its code: whoever signed it, a session runs
//! only the classes that `provider/build.sh` makes from this repository.
use crate::shared::{algorithms::digest::sha256_hex, codecs::zip::ZipArchive};
use std::{fs::File, io};

pub(crate) const PACKAGE: &str = "dev.aether.webview";
pub(crate) const FEATURE: &str = "android.software.webview";
const CODE: &str = "classes.dex";
const CODE_SHA256: &str = "44fbcf1b70e9c873ab25f971fbf3af2f33b7722dfad31b4dbb2583bb52e7603e";
const CODE_LIMIT: u64 = 1 << 20;

/// Whether this APK holds that code and no other.
pub(crate) fn trusted(file: &File) -> io::Result<bool> {
    let has = |name: &str| ZipArchive::peek(file, name, CODE_LIMIT).map_err(io::Error::other);
    Ok(has("classes2.dex")?.is_none()
        && has(CODE)?.is_some_and(|code| sha256_hex(&code) == CODE_SHA256))
}
