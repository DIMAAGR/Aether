//! APK preview discovers candidates. Only full archive inspection checks the
//! complete directory and all requested code. Neither authenticates a signer.
mod file;
mod inventory;
mod native;

use super::{ApkError, ErrorKind, MAX_TOTAL_EXTRACTED};
use crate::shared::codecs::zip::{Entry, ZipArchive};

pub(super) use file::manifest_xml;
pub(crate) use file::{check_apk_size, read_apk_prefix, read_stream};
pub use file::{inspect_file, read_file};
#[cfg(feature = "keystore")]
pub(crate) use file::{
    platform_manifest, platform_manifest_from_file, provided_libraries_from_file,
    unverified_manifest, unverified_manifest_for_providers, unverified_manifest_light,
};
pub use inventory::inspect;
pub(crate) use inventory::inspect_with_arm64_native_compat_and_digest;
#[cfg(feature = "keystore")]
pub(crate) use inventory::{inspect_permissions, outline};
pub(crate) use native::DigestCheckedApk;
pub use native::{NativeCodeImage, extract_native_library, native_code_images};
#[cfg(feature = "keystore")]
pub(crate) use native::{built_for_4k, loadable_library};

use crate::core::constants::android::apk::MANIFEST_ENTRY as MANIFEST;

/// Orçamento total de extração da inspeção.
struct Budget(u64);

impl Budget {
    fn read<'a>(
        &mut self,
        archive: &ZipArchive<'a>,
        entry: &Entry,
        limit: u64,
    ) -> Result<std::borrow::Cow<'a, [u8]>, ApkError> {
        if entry.size > self.0 {
            return Err(ApkError::new(
                ErrorKind::Archive,
                format!(
                    "limite: extrair `{}` excederia o total de {MAX_TOTAL_EXTRACTED} bytes",
                    entry.name
                ),
            ));
        }
        let data = archive.read(entry, limit)?;
        self.0 -= data.len() as u64;
        Ok(data)
    }
}
