use super::inventory::{KNOWN_ABIS, dex_order, native_abi};
use super::{
    ApkError, DexFile, ErrorKind, Inventory, LIBRARY_ALIGNMENT, MAX_APK_SIZE, MAX_ENTRY_SIZE,
    MAX_MANIFEST_SIZE, MAX_TOTAL_EXTRACTED, NativeLibrary, dex, manifest,
};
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

/// Arquivo mapeável do pacote, pelo SHA-256 e tamanho inteiros, e as faixas
/// dos seus `PT_LOAD` executáveis.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeCodeImage {
    /// ZIP entry, or none for the package file itself.
    pub entry: Option<String>,
    pub digest: String,
    pub len: u64,
    pub ranges: Vec<CodeRange>,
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
        });
    }
    if !whole.is_empty() {
        images.push(NativeCodeImage {
            entry: None,
            digest: sha256_hex(apk),
            len: apk.len() as u64,
            ranges: whole,
        });
    }
    Ok(images)
}

/// The manifest of an APK that nobody verified yet, to tell which one to
/// verify.
#[cfg(feature = "keystore")]
pub(crate) fn unverified_manifest(file: &std::fs::File) -> std::io::Result<super::Manifest> {
    let invalid = |reason: String| std::io::Error::new(std::io::ErrorKind::InvalidData, reason);
    let bytes = ZipArchive::peek(file, MANIFEST, MAX_MANIFEST_SIZE)?
        .ok_or_else(|| invalid("AndroidManifest.xml ausente".into()))?;
    let mut manifest = manifest::parse(&bytes).map_err(invalid)?;
    if manifest.declared.has_component_references()
        && let Some(table) = ZipArchive::peek(file, "resources.arsc", MAX_ENTRY_SIZE)?
    {
        manifest.declared.resolve_components(&table);
    }
    Ok(manifest)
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

/// Inventário estático dos bytes de um APK.
pub fn inspect(bytes: &[u8]) -> Result<Inventory, ApkError> {
    inspect_with_native(bytes, |_, _| {})
}

/// Permite verificar o conteúdo ELF no mesmo passo em que ele é extraído
/// para o inventário, respeitando o mesmo orçamento de leitura.
pub(crate) fn inspect_with_native(
    bytes: &[u8],
    mut inspect_native: impl FnMut(&NativeLibrary, &[u8]),
) -> Result<Inventory, ApkError> {
    let archive = ZipArchive::parse(bytes)?;
    let mut budget = Budget(MAX_TOTAL_EXTRACTED);

    let manifest_entry = archive
        .find(MANIFEST)
        .ok_or_else(|| ApkError::new(ErrorKind::Manifest, "AndroidManifest.xml ausente"))?;
    let manifest_bytes = budget.read(&archive, manifest_entry, MAX_MANIFEST_SIZE)?;
    let mut manifest =
        manifest::parse(&manifest_bytes).map_err(|e| ApkError::new(ErrorKind::Manifest, e))?;
    if manifest.declared.has_component_references()
        && let Some(entry) = archive.find("resources.arsc")
    {
        let table = budget.read(&archive, entry, MAX_ENTRY_SIZE)?;
        manifest.declared.resolve_components(&table);
    }

    let mut dex = Vec::new();
    let mut native = Vec::new();
    for entry in archive.entries() {
        if dex::is_dex_entry(&entry.name) {
            let data = budget.read(&archive, entry, MAX_ENTRY_SIZE)?;
            let header = dex::parse(&data)
                .map_err(|e| ApkError::new(ErrorKind::Dex, format!("`{}`: {e}", entry.name)))?;
            dex.push(DexFile {
                name: entry.name.clone(),
                header,
            });
        } else if let Some(abi) = native_abi(&entry.name) {
            let data = budget.read(&archive, entry, MAX_ENTRY_SIZE)?;
            let library = NativeLibrary {
                abi: abi.to_owned(),
                known_abi: KNOWN_ABIS.contains(&abi),
                path: entry.name.clone(),
                size: entry.size,
                stored: entry.method == Method::Stored,
                data_offset: entry.data_offset,
                sha256: sha256_hex(&data),
            };
            inspect_native(&library, &data);
            native.push(library);
        }
    }
    dex.sort_by_key(|d| dex_order(&d.name));
    native.sort_by(|a, b| a.path.cmp(&b.path));

    Ok(Inventory {
        size: bytes.len() as u64,
        sha256: sha256_hex(bytes),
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
