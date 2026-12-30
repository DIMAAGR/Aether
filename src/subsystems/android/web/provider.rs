//! The package that stands for the WebView of the device. It is installed as
//! any other, and trusted for its code: whoever signed or named it, a session runs
//! only the classes that `provider/build.sh` makes from this repository.

use crate::core::constants::units::MIB;

use crate::shared::{algorithms::digest::sha256_hex, codecs::zip::ZipArchive};
use std::{fs::File, io};

pub(crate) const PACKAGE: &str = "org.aether.webview";
pub(crate) const FEATURE: &str = "android.software.webview";
const CODE: &str = "classes.dex";
const CODE_SHA256: &str = "b406e0f5295f2c1b56a9745bc25d092a4f6f729c5446a50c708262b82a18de22";

const CODE_LIMIT: u64 = MIB;

/// Whether this APK holds that code and no other.
pub(crate) fn trusted(file: &File) -> io::Result<bool> {
    let has = |name: &str| ZipArchive::peek(file, name, CODE_LIMIT).map_err(io::Error::other);
    Ok(has("classes2.dex")?.is_none()
        && has(CODE)?.is_some_and(|code| sha256_hex(&code) == CODE_SHA256))
}
