use super::inventory::{KNOWN_ABIS, dex_order, native_abi};
use super::{
    ApkError, DexFile, ErrorKind, Inventory, LIBRARY_ALIGNMENT, MAX_APK_SIZE, MAX_ENTRY_SIZE,
    MAX_MANIFEST_SIZE, MAX_TOTAL_EXTRACTED, NativeLibrary, dex, manifest,
};
#[cfg(feature = "keystore")]
use super::Outline;
use crate::shared::algorithms::digest::sha256_hex;
use crate::shared::codecs::zip::{Entry, Method, ZipArchive};
use crate::subsystems::execution::elf::CodeRange;
use std::{fs::File, io::Read, path::Path};

const MANIFEST: &str = "AndroidManifest.xml";

/// Lê `path` com limite de tamanho e faz o inventário.
pub fn inspect_file(path: &Path) -> Result<Inventory, ApkError> {
    inspect(&read_file(path)?)
}

/// Lê um APK inteiro, até [`MAX_APK_SIZE`] bytes.
pub fn read_file(path: &Path) -> Result<Vec<u8>, ApkError> {
    let read_error = |e: std::io::Error| ApkError::new(ErrorKind::Read, e.to_string());
    let file = File::open(path).map_err(read_error)?;
    let mut bytes = Vec::new();
    file.take(MAX_APK_SIZE + 1)
        .read_to_end(&mut bytes)
        .map_err(read_error)?;
    if bytes.len() as u64 > MAX_APK_SIZE {
        return Err(ApkError::new(
            ErrorKind::Read,
            format!("arquivo maior que {MAX_APK_SIZE} bytes"),
        ));
    }
    Ok(bytes)
}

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
) -> (Vec<u8>, Option<crate::subsystems::execution::elf::CodeRange>) {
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
    use crate::subsystems::execution::elf;
    let archive = ZipArchive::parse(apk)?;
    let mut budget = Budget(MAX_TOTAL_EXTRACTED);
    let mut whole = Vec::new();
    let mut images = Vec::new();
    for entry in archive.entries() {
        if native_abi(&entry.name) != Some("arm64-v8a") {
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
            digest: sha256_hex(apk),
            len: apk.len() as u64,
            ranges: whole,
            late: None,
        });
    }
    Ok(images)
}

/// The manifest of an APK that nobody verified yet, without reading
/// `resources.arsc`. Suitable for package visibility pre-checks.
#[cfg(feature = "keystore")]
pub(crate) fn unverified_manifest_light(file: &std::fs::File) -> std::io::Result<super::Manifest> {
    let invalid = |reason: String| std::io::Error::new(std::io::ErrorKind::InvalidData, reason);
    let bytes = ZipArchive::peek(file, MANIFEST, MAX_MANIFEST_SIZE)?
        .ok_or_else(|| invalid("AndroidManifest.xml ausente".into()))?;
    manifest::parse(&bytes).map_err(invalid)
}

#[cfg(feature = "keystore")]
fn with_peeked_entry(
    file: &std::fs::File,
    name: &str,
    limit: u64,
    visit: impl FnOnce(&[u8]),
) -> std::io::Result<()> {
    if let Some((offset, size, expected_crc, length)) =
        ZipArchive::peek_stored_span(file, name, limit)?
    {
        let meta = file.metadata()?;
        if meta.is_file()
            && meta.len() == length
            && let (Ok(len_usize), Ok(start), Ok(size_usize)) = (
                usize::try_from(length),
                usize::try_from(offset),
                usize::try_from(size),
            )
            && let Some(end) = start.checked_add(size_usize)
            && end <= len_usize
            && len_usize > 0
        {
            let map = crate::platforms::memory::file::ReadOnlyMap::new(file.try_clone()?, len_usize)?;
            let slice = &map[start..end];
            if crate::shared::algorithms::checksum::crc32(slice) != expected_crc {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "entrada stored corrompida",
                ));
            }
            visit(slice);
            if map.metadata()?.len() != length {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "arquivo alterado durante a leitura",
                ));
            }
            return Ok(());
        }
    }
    if let Some(table) = ZipArchive::peek(file, name, limit)? {
        visit(&table);
    }
    Ok(())
}

/// The manifest of an APK that nobody verified yet, resolving `resources.arsc`
/// only when a `<provider>` carries resource references for its authority or
/// enabled flag. Returns `(manifest, components_resolved)`.
#[cfg(feature = "keystore")]
pub(crate) fn unverified_manifest_for_providers(
    file: &std::fs::File,
) -> std::io::Result<(super::Manifest, bool)> {
    let invalid = |reason: String| std::io::Error::new(std::io::ErrorKind::InvalidData, reason);
    let bytes = ZipArchive::peek(file, MANIFEST, MAX_MANIFEST_SIZE)?
        .ok_or_else(|| invalid("AndroidManifest.xml ausente".into()))?;
    let mut manifest = manifest::parse(&bytes).map_err(invalid)?;
    if manifest.declared.has_provider_references() {
        with_peeked_entry(file, "resources.arsc", MAX_ENTRY_SIZE, |table| {
            manifest.declared.resolve_components(table);
        })?;
        return Ok((manifest, true));
    }
    let resolved = !manifest.declared.has_component_references();
    Ok((manifest, resolved))
}

/// Resolves component resource references from `resources.arsc` when needed.
#[cfg(feature = "keystore")]
pub(crate) fn resolve_manifest_components(
    file: &std::fs::File,
    manifest: &mut super::Manifest,
) -> std::io::Result<()> {
    if manifest.declared.has_component_references() {
        with_peeked_entry(file, "resources.arsc", MAX_ENTRY_SIZE, |table| {
            manifest.declared.resolve_components(table);
        })?;
    }
    Ok(())
}

/// The manifest of an APK that nobody verified yet, to tell which one to
/// verify.
#[cfg(feature = "keystore")]
pub(crate) fn unverified_manifest(file: &std::fs::File) -> std::io::Result<super::Manifest> {
    let invalid = |reason: String| std::io::Error::new(std::io::ErrorKind::InvalidData, reason);
    let bytes = ZipArchive::peek(file, MANIFEST, MAX_MANIFEST_SIZE)?
        .ok_or_else(|| invalid("AndroidManifest.xml ausente".into()))?;
    let mut manifest = manifest::parse(&bytes).map_err(invalid)?;
    resolve_manifest_components(file, &mut manifest)?;
    Ok(manifest)
}

/// Reads only `AndroidManifest.xml` from `file`, rejects `auto_verify`, and
/// returns declared `<library>` names without materializing DEX/native entries.
#[cfg(feature = "keystore")]
pub(crate) fn provided_libraries_from_file(
    file: &File,
    platform: bool,
) -> std::io::Result<Vec<String>> {
    let invalid = |reason: String| std::io::Error::new(std::io::ErrorKind::InvalidData, reason);
    let xml = ZipArchive::peek(file, MANIFEST, MAX_MANIFEST_SIZE)?
        .ok_or_else(|| invalid("AndroidManifest.xml ausente".into()))?;
    let m = if platform {
        manifest::parse_platform(&xml).map_err(invalid)?
    } else {
        manifest::parse(&xml).map_err(invalid)?
    };
    if m.declared.auto_verify {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    m.provided_java_library_names()
}

/// Reads only `AndroidManifest.xml` from `file` and parses it as the platform
/// package manifest, without materializing the rest of the archive.
#[cfg(feature = "keystore")]
pub(crate) fn platform_manifest_from_file(file: &File) -> std::io::Result<super::Manifest> {
    let invalid = |reason: String| std::io::Error::new(std::io::ErrorKind::InvalidData, reason);
    let xml = ZipArchive::peek(file, MANIFEST, MAX_MANIFEST_SIZE)?
        .ok_or_else(|| invalid("AndroidManifest.xml ausente".into()))?;
    manifest::parse_platform(&xml).map_err(invalid)
}

/// The manifest of the platform package (`framework-res.apk`), which has
/// no code and the only name without a separator (AET-169 G7.1).
#[cfg(feature = "keystore")]
pub(crate) fn platform_manifest(bytes: &[u8]) -> Result<super::Manifest, ApkError> {
    manifest::parse_platform(&manifest_xml(bytes)?)
        .map_err(|e| ApkError::new(ErrorKind::Manifest, e))
}

pub(super) fn manifest_xml(bytes: &[u8]) -> Result<std::borrow::Cow<'_, [u8]>, ApkError> {
    let archive = ZipArchive::parse(bytes)?;
    let mut budget = Budget(MAX_TOTAL_EXTRACTED);
    let entry = archive
        .find(MANIFEST)
        .ok_or_else(|| ApkError::new(ErrorKind::Manifest, "AndroidManifest.xml ausente"))?;
    budget.read(&archive, entry, MAX_MANIFEST_SIZE)
}

/// The manifest, with the component references that the table resolves.
fn whole_manifest(archive: &ZipArchive<'_>, budget: &mut Budget) -> Result<super::Manifest, ApkError> {
    let entry = archive
        .find(MANIFEST)
        .ok_or_else(|| ApkError::new(ErrorKind::Manifest, "AndroidManifest.xml ausente"))?;
    let bytes = budget.read(archive, entry, MAX_MANIFEST_SIZE)?;
    let mut manifest =
        manifest::parse(&bytes).map_err(|e| ApkError::new(ErrorKind::Manifest, e))?;
    if manifest.declared.has_component_references()
        && let Some(entry) = archive.find("resources.arsc")
    {
        let table = budget.read(archive, entry, MAX_ENTRY_SIZE)?;
        manifest.declared.resolve_components(&table);
    }
    Ok(manifest)
}

/// Extrai apenas o `AndroidManifest.xml` (e `resources.arsc` quando houver
/// referências de componentes) de um APK já lido em memória.
#[cfg(all(test, feature = "keystore"))]
pub(crate) fn manifest_from_bytes(bytes: &[u8]) -> Result<super::Manifest, ApkError> {
    whole_manifest(&ZipArchive::parse(bytes)?, &mut Budget(MAX_TOTAL_EXTRACTED))
}

/// What names an app, without reading its code. `digest` is the SHA-256 that
/// the caller took from these same bytes. [`inspect`] also reads every DEX and
/// library, which only an admission needs.
#[cfg(feature = "keystore")]
pub(crate) fn outline(bytes: &[u8], digest: &str) -> Result<Outline, ApkError> {
    let archive = ZipArchive::parse(bytes)?;
    let manifest = whole_manifest(&archive, &mut Budget(MAX_TOTAL_EXTRACTED))?;
    let mut abis: Vec<String> = (archive.entries().iter())
        .filter_map(|entry| native_abi(&entry.name))
        .map(str::to_owned)
        .collect();
    abis.sort_unstable();
    abis.dedup();
    Ok(Outline {
        sha256: digest.to_owned(),
        manifest,
        abis,
    })
}

/// Inventário estático dos bytes de um APK. Streams DEX and non-ARM64 native
/// libraries using a fixed 64 KiB buffer without retaining their bytes.
pub fn inspect(bytes: &[u8]) -> Result<Inventory, ApkError> {
    inspect_internal(bytes, None, true, |_, _| {})
}

/// Like [`inspect`], streaming DEX entries and every native library with a
/// fixed 64 KiB buffer. For `arm64-v8a` libraries, feeds each uncompressed
/// chunk straight into [`crate::subsystems::execution::elf::LibraryCompatStream`]
/// so ShadowCallStack, W^X and 4/16 KiB checks stay exact in O(1) memory.
pub(crate) fn inspect_with_arm64_native_compat_and_digest(
    bytes: &[u8],
    precomputed_sha256: Option<&str>,
    inspect_compat: impl FnMut(
        &NativeLibrary,
        Result<
            crate::subsystems::execution::elf::LibraryCompatibility,
            crate::subsystems::execution::elf::ElfError,
        >,
    ),
) -> Result<Inventory, ApkError> {
    inspect_internal(bytes, precomputed_sha256, true, inspect_compat)
}

fn inspect_internal(
    bytes: &[u8],
    precomputed_sha256: Option<&str>,
    stream_other_abis: bool,
    mut inspect_compat: impl FnMut(
        &NativeLibrary,
        Result<
            crate::subsystems::execution::elf::LibraryCompatibility,
            crate::subsystems::execution::elf::ElfError,
        >,
    ),
) -> Result<Inventory, ApkError> {
    use sha2::{Digest, Sha256};
    let archive = ZipArchive::parse(bytes)?;
    let mut budget = Budget(MAX_TOTAL_EXTRACTED);
    let manifest = whole_manifest(&archive, &mut budget)?;

    let mut dex = Vec::new();
    let mut native = Vec::new();
    for entry in archive.entries() {
        if dex::is_dex_entry(&entry.name) {
            if entry.size > budget.0 {
                return Err(ApkError::new(
                    ErrorKind::Archive,
                    format!(
                        "limite: extrair `{}` excederia o total de {MAX_TOTAL_EXTRACTED} bytes",
                        entry.name
                    ),
                ));
            }
            let mut stream = dex::DexStream::new();
            archive.read_stream(entry, MAX_ENTRY_SIZE, |chunk| stream.push(chunk))?;
            budget.0 -= entry.size;
            let header = stream
                .finish()
                .map_err(|e| ApkError::new(ErrorKind::Dex, format!("`{}`: {e}", entry.name)))?;
            dex.push(DexFile {
                name: entry.name.clone(),
                header,
            });
        } else if let Some(abi) = native_abi(&entry.name) {
            if stream_other_abis && abi != "arm64-v8a" {
                if entry.size > budget.0 {
                    return Err(ApkError::new(
                        ErrorKind::Archive,
                        format!(
                            "limite: extrair `{}` excederia o total de {MAX_TOTAL_EXTRACTED} bytes",
                            entry.name
                        ),
                    ));
                }
                let mut hasher = Sha256::new();
                archive.read_stream(entry, MAX_ENTRY_SIZE, |chunk| hasher.update(chunk))?;
                budget.0 -= entry.size;
                let digest = crate::shared::algorithms::digest::digest_hex(&hasher.finalize());
                native.push(NativeLibrary {
                    abi: abi.to_owned(),
                    known_abi: KNOWN_ABIS.contains(&abi),
                    path: entry.name.clone(),
                    size: entry.size,
                    stored: entry.method == Method::Stored,
                    data_offset: entry.data_offset,
                    sha256: digest,
                });
            } else {
                if entry.size > budget.0 {
                    return Err(ApkError::new(
                        ErrorKind::Archive,
                        format!(
                            "limite: extrair `{}` excederia o total de {MAX_TOTAL_EXTRACTED} bytes",
                            entry.name
                        ),
                    ));
                }
                let mut hasher = Sha256::new();
                let mut compat =
                    crate::subsystems::execution::elf::LibraryCompatStream::new(entry.size);
                archive.read_stream(entry, MAX_ENTRY_SIZE, |chunk| {
                    hasher.update(chunk);
                    compat.push(chunk);
                })?;
                budget.0 -= entry.size;
                let library = NativeLibrary {
                    abi: abi.to_owned(),
                    known_abi: KNOWN_ABIS.contains(&abi),
                    path: entry.name.clone(),
                    size: entry.size,
                    stored: entry.method == Method::Stored,
                    data_offset: entry.data_offset,
                    sha256: crate::shared::algorithms::digest::digest_hex(&hasher.finalize()),
                };
                let result = if compat.needs_full {
                    let full = archive.read(entry, MAX_ENTRY_SIZE)?;
                    crate::subsystems::execution::elf::inspect_library_compatibility(&full)
                } else {
                    compat.finish()
                };
                inspect_compat(&library, result);
                native.push(library);
            }
        }
    }
    dex.sort_by_key(|d| dex_order(&d.name));
    native.sort_by(|a, b| a.path.cmp(&b.path));

    Ok(Inventory {
        size: bytes.len() as u64,
        sha256: match precomputed_sha256 {
            Some(digest) => digest.to_owned(),
            None => sha256_hex(bytes),
        },
        entries: archive.entries().len(),
        manifest,
        dex,
        native,
    })
}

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
