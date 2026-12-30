//! ABI selection and library copies inspect the base and admitted splits
//! together, without treating each split as a separate installation.
use crate::core::constants::android::apk::ARM64_ABI;
use super::*;

// An admitted app can bundle libraries for several ABIs. The guest
// supports exactly one of them. An app without native code has no ABI.
pub(super) fn guest_abi<'a>(abis: impl Iterator<Item = &'a str>) -> io::Result<Option<&'static str>> {
    let mut abis = abis.peekable();
    if abis.peek().is_none() {
        return Ok(None);
    }
    if abis.any(|abi| abi == ARM64_ABI) {
        Ok(Some(ARM64_ABI))
    } else {
        Err(io::ErrorKind::Unsupported.into())
    }
}

/// NativeLibrariesIterator only copies `lib*.so` of a release package.
pub(super) fn select_libraries<'a>(
    native: &'a [crate::android::package::NativeLibrary],
    abi: &str,
    extract: bool,
    mut copy: impl FnMut(&'a crate::android::package::NativeLibrary),
) -> io::Result<()> {
    for lib in native.iter().filter(|lib| lib.abi == abi) {
        if extract {
            let name = lib.path.rsplit('/').next().unwrap_or_default();
            if name.starts_with("lib") && name.ends_with(".so") {
                copy(lib);
            }
        } else {
            // Android 16 on 16 KiB pages still extracts 4 KiB aligned entries.
            if !lib.stored || lib.data_offset % 4096 != 0 {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "APK opts out of native library extraction with compressed or unaligned libraries",
                ));
            }
            if !lib.page_aligned() {
                copy(lib);
            }
        }
    }
    Ok(())
}

impl<'a> Application<'a> {
    /// Exactly the splits of the app that was admitted.
    pub(crate) fn with_splits(mut self, splits: &'a [SplitCode<'a>]) -> io::Result<Self> {
        let app = AdmittedApp::for_process_digest(&self.inventory.sha256)
            .ok_or(io::ErrorKind::InvalidData)?;
        if !splits.iter().map(|part| part.split).eq(app.splits()) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.splits = splits;
        Ok(self)
    }

    pub(crate) fn splits(&self) -> &'a [SplitCode<'a>] {
        self.splits
    }

    /// The ABI of the whole app, wherever its libraries are.
    pub(super) fn abi(&self) -> io::Result<Option<&'static str>> {
        let base = self.inventory.native.iter();
        let splits = self.splits.iter().flat_map(|part| part.native);
        guest_abi(base.chain(splits).map(|lib| lib.abi.as_str()))
    }

    pub(crate) fn inventory(&self) -> &'a crate::android::package::Inventory {
        self.inventory
    }

    pub(crate) fn apk(&self) -> &'a [u8] {
        self.apk
    }

    /// Libraries that NativeLibraryHelper copies into lib/<isa>, a directory
    /// it creates even for direct loads. None without code for the guest.
    /// A package that opts out of the copy must be loadable from the APK.
    pub(crate) fn extracted_libraries(
        &self,
    ) -> io::Result<Option<Vec<(&'a [u8], &'a crate::android::package::NativeLibrary)>>> {
        let Some(abi) = self.abi()? else {
            return Ok(None);
        };
        let info =
            app_info::scan_info_with_libraries(&self.inventory.manifest, self.libraries.as_ref())?;
        let extract = info.flags & app_info::FLAG_EXTRACT_NATIVE_LIBS != 0;
        let base = (self.apk, self.inventory.native.as_slice());
        let splits = self.splits.iter().map(|part| (part.bytes, part.native));
        let mut copies = Vec::new();
        for (apk, native) in std::iter::once(base).chain(splits) {
            // Stage only borrows here. A late error drops the entire selection.
            select_libraries(native, abi, extract, |lib| copies.push((apk, lib)))?;
        }
        Ok(Some(copies))
    }

    pub(crate) fn code_path(&self) -> &str {
        &self.code
    }
}
