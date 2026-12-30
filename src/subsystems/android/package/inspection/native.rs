//! Keep extraction and executable ranges separate from eligibility decisions.
use crate::core::constants::android::apk::ARM64_ABI;
use super::super::inventory::native_abi;
use super::super::{ApkError, ErrorKind, LIBRARY_ALIGNMENT, MAX_ENTRY_SIZE, MAX_TOTAL_EXTRACTED};
use super::Budget;
use crate::shared::algorithms::digest::sha256_hex;
use crate::shared::codecs::zip::{Method, ZipArchive};
use crate::subsystems::execution::elf::CodeRange;

/// Extrai em memória a biblioteca nativa `path` (`lib/<abi>/<nome>.so`),
/// com o ZIP validado e o limite de [`MAX_ENTRY_SIZE`].
pub fn extract_native_library<'a>(
    bytes: &'a [u8],
    path: &str,
) -> Result<std::borrow::Cow<'a, [u8]>, ApkError> {
    let abi = native_abi(path).ok_or_else(|| {
        ApkError::new(
            ErrorKind::Library,
            format!("`{path}` não é lib/<abi>/<nome>.so"),
        )
    })?;
    let archive = ZipArchive::parse(bytes)?;
    let entry = archive.find(path).ok_or_else(|| {
        let mut abis: Vec<&str> = archive
            .entries()
            .iter()
            .filter_map(|e| native_abi(&e.name))
            .collect();
        abis.sort_unstable();
        abis.dedup();
        let present = if abis.is_empty() {
            "nenhuma".to_owned()
        } else {
            abis.join(", ")
        };
        ApkError::new(
            ErrorKind::Library,
            format!("`{path}` ausente no APK (ABI {abi}); ABIs presentes: {present}"),
        )
    })?;
    Ok(archive.read(entry, MAX_ENTRY_SIZE)?)
}

#[cfg(feature = "keystore")]
/// The library as the guest gets it, and its late page: for one built for
/// 4 KiB the copy for the pages of the host (ADR 109), when it can have one.
pub(crate) fn loadable_library(
    library: Vec<u8>,
) -> (
    Vec<u8>,
    Option<crate::subsystems::execution::elf::CodeRange>,
) {
    use crate::subsystems::execution::elf;
    if elf::built_for_4k(&library)
        && let Ok(copy) = elf::aligned_copy(&library)
    {
        return (copy.bytes, copy.late);
    }
    (library, None)
}

#[cfg(feature = "keystore")]
/// Whether [`loadable_library`] may change this file, from its start alone.
pub(crate) fn built_for_4k(file: &std::fs::File) -> std::io::Result<bool> {
    let mut start = vec![0; 4096.min(file.metadata()?.len() as usize)];
    std::os::unix::fs::FileExt::read_exact_at(file, &mut start, 0)?;
    Ok(crate::subsystems::execution::elf::built_for_4k(&start))
}

/// Arquivo mapeável do pacote, pelo SHA-256 e tamanho inteiros, e as faixas
/// dos seus `PT_LOAD` executáveis.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeCodeImage {
    /// ZIP entry, or none for the package file itself.
    pub entry: Option<String>,
    pub digest: String,
    pub len: u64,
    pub ranges: Vec<CodeRange>,
    /// Only of a library built for 4 KiB, whose file here is the aligned copy:
    /// the page that becomes code once the linker seals it (ADR 109).
    pub late: Option<CodeRange>,
}

/// Imagens executáveis de um APK já admitido por digest, por SHA-256 do
/// arquivo mapeado: cada `lib/arm64-v8a/*.so` com faixas relativas (cópia
/// extraída pelo NativeLibraryHelper) e, se armazenada e alinhada a 16 KiB,
/// o próprio APK com faixas absolutas (carga direta pelo linker).
pub fn native_code_images(apk: &[u8]) -> Result<Vec<NativeCodeImage>, ApkError> {
    collect_images(apk, None)
}

/// APK bytes that match the caller's expected digest. This is not a signer
/// check. The session still owns the decision to trust the expected digest.
pub(crate) struct DigestCheckedApk<'a> {
    bytes: &'a [u8],
    digest: String,
}

impl<'a> DigestCheckedApk<'a> {
    pub(crate) fn check(bytes: &'a [u8], expected: &str) -> Option<Self> {
        let digest = sha256_hex(bytes);
        (digest == expected).then_some(Self { bytes, digest })
    }

    pub(crate) fn images(self) -> Result<Vec<NativeCodeImage>, ApkError> {
        collect_images(self.bytes, Some(self.digest))
    }
}

// Only the direct-load image covers the original archive. Extracted and
// realigned libraries must keep their own digests, even for the same APK.
fn collect_images(apk: &[u8], checked: Option<String>) -> Result<Vec<NativeCodeImage>, ApkError> {
    use crate::subsystems::execution::elf;
    let archive = ZipArchive::parse(apk)?;
    let mut budget = Budget(MAX_TOTAL_EXTRACTED);
    let mut whole = Vec::new();
    let mut images = Vec::new();
    for entry in archive.entries() {
        if native_abi(&entry.name) != Some(ARM64_ABI) {
            continue;
        }
        let library = budget.read(&archive, entry, MAX_ENTRY_SIZE)?;
        let ranges = match elf::executable_ranges(&library) {
            Ok(ranges) => ranges,
            Err(e) if e.kind == elf::ErrorKind::Alignment => {
                // Its copy for the pages of the host runs in its place.
                if let Ok(copy) = elf::aligned_copy(&library) {
                    images.push(NativeCodeImage {
                        entry: Some(entry.name.clone()),
                        digest: sha256_hex(&copy.bytes),
                        len: copy.bytes.len() as u64,
                        ranges: copy.ranges,
                        late: copy.late,
                    });
                    continue;
                }
                // ADR 109 / AET-061: keep the entry digest so verified
                // installed-lib copies match the admitted APK, while admitting
                // zero executable ranges under strict 16 KiB W^X.
                eprintln!(
                    "native-code: skipped 4 KiB library `{}` ({})",
                    entry.name, e.message
                );
                images.push(NativeCodeImage {
                    entry: Some(entry.name.clone()),
                    digest: sha256_hex(&library),
                    len: library.len() as u64,
                    ranges: Vec::new(),
                    late: None,
                });
                continue;
            }
            Err(e) => {
                return Err(ApkError::new(
                    ErrorKind::Library,
                    format!("`{}`: {e}", entry.name),
                ));
            }
        };
        if matches!(entry.method, Method::Stored) && entry.data_offset % LIBRARY_ALIGNMENT == 0 {
            whole.extend(ranges.iter().map(|range| CodeRange {
                offset: entry.data_offset + range.offset,
                ..*range
            }));
        }
        images.push(NativeCodeImage {
            entry: Some(entry.name.clone()),
            digest: sha256_hex(&library),
            len: library.len() as u64,
            ranges,
            late: None,
        });
    }
    if !whole.is_empty() {
        images.push(NativeCodeImage {
            entry: None,
            digest: checked.unwrap_or_else(|| sha256_hex(apk)),
            len: apk.len() as u64,
            ranges: whole,
            late: None,
        });
    }
    Ok(images)
}
