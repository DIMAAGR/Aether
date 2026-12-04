//! Inventário estático de um APK: pacote, Activity inicial, DEX e
//! bibliotecas nativas por ABI.
//!
//! Nada do APK é executado nem gravado em disco. O ZIP é validado antes de
//! qualquer leitura de conteúdo, e cada extração em memória tem limite
//! próprio e um orçamento total.

use std::fmt;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::core::constants::units::MIB;
use crate::shared::algorithms::digest::sha256_hex;
use crate::shared::codecs::zip::{Entry, Method, ZipArchive, ZipError, ZipErrorKind};

mod axml;
mod dex;
mod manifest;

pub use dex::DexHeader;
pub use manifest::Manifest;

/// Maior APK lido.
pub const MAX_APK_SIZE: u64 = 256 * MIB;
/// Maior `AndroidManifest.xml` extraído.
pub const MAX_MANIFEST_SIZE: u64 = 4 * MIB;
/// Maior DEX ou biblioteca nativa extraído.
pub const MAX_ENTRY_SIZE: u64 = 64 * MIB;
/// Soma máxima de bytes extraídos em uma inspeção.
pub const MAX_TOTAL_EXTRACTED: u64 = 256 * MIB;

/// Granularidade de alinhamento de bibliotecas no APK, igual à página do
/// contrato de 16 KiB.
pub const LIBRARY_ALIGNMENT: u64 = 16 * 1024;

const MANIFEST: &str = "AndroidManifest.xml";

/// ABIs do NDK. Outras pastas em `lib/` são relatadas como desconhecidas.
const KNOWN_ABIS: &[&str] = &[
    "arm64-v8a",
    "armeabi-v7a",
    "x86",
    "x86_64",
    "riscv64",
    "armeabi",
    "mips",
    "mips64",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    Read,
    Archive,
    Manifest,
    Dex,
    Library,
}

impl ErrorKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Read => "leitura",
            Self::Archive => "zip",
            Self::Manifest => "manifesto",
            Self::Dex => "dex",
            Self::Library => "biblioteca",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApkError {
    pub kind: ErrorKind,
    pub message: String,
}

impl ApkError {
    fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl fmt::Display for ApkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind.label(), self.message)
    }
}

impl std::error::Error for ApkError {}

impl From<ZipError> for ApkError {
    fn from(error: ZipError) -> Self {
        let detail = match error.kind {
            ZipErrorKind::Truncated => "truncado",
            ZipErrorKind::Malformed => "estrutura inválida",
            ZipErrorKind::Unsupported => "fora do recorte",
            ZipErrorKind::Duplicate => "entrada duplicada",
            ZipErrorKind::Path => "caminho inválido",
            ZipErrorKind::Limit => "limite",
            ZipErrorKind::Checksum => "integridade",
        };
        Self::new(ErrorKind::Archive, format!("{detail}: {}", error.message))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DexFile {
    pub name: String,
    pub header: DexHeader,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeLibrary {
    pub abi: String,
    pub known_abi: bool,
    pub path: String,
    pub size: u64,
    /// Sem compressão no APK.
    pub stored: bool,
    /// Offset dos dados no APK.
    pub data_offset: u64,
    pub sha256: String,
}

impl NativeLibrary {
    /// Pode ser mapeada diretamente do APK em páginas de 16 KiB.
    pub fn page_aligned(&self) -> bool {
        self.stored && self.data_offset % LIBRARY_ALIGNMENT == 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inventory {
    pub size: u64,
    pub sha256: String,
    pub entries: usize,
    pub manifest: Manifest,
    pub dex: Vec<DexFile>,
    pub native: Vec<NativeLibrary>,
}

impl Inventory {
    /// ABIs com bibliotecas, em ordem alfabética.
    pub fn abis(&self) -> Vec<&str> {
        let mut abis: Vec<&str> = self.native.iter().map(|l| l.abi.as_str()).collect();
        abis.sort_unstable();
        abis.dedup();
        abis
    }
}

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
    let manifest =
        manifest::parse(&manifest_bytes).map_err(|e| ApkError::new(ErrorKind::Manifest, e))?;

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

/// `lib/<abi>/<nome>.so`, exatamente três componentes.
fn native_abi(name: &str) -> Option<&str> {
    let mut parts = name.split('/');
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some("lib"), Some(abi), Some(file), None) if file.ends_with(".so") => Some(abi),
        _ => None,
    }
}

/// `classes.dex` primeiro, depois `classes2.dex`, `classes3.dex`...
fn dex_order(name: &str) -> u64 {
    name.trim_start_matches("classes")
        .trim_end_matches(".dex")
        .parse()
        .unwrap_or(1)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::codecs::zip::tests::build;

    #[test]
    fn classifies_native_library_paths() {
        assert_eq!(native_abi("lib/arm64-v8a/libprobe.so"), Some("arm64-v8a"));
        assert_eq!(native_abi("lib/arm64-v8a/sub/libx.so"), None);
        assert_eq!(native_abi("lib/arm64-v8a/readme.txt"), None);
        assert_eq!(native_abi("assets/lib/x86/liba.so"), None);
    }

    #[test]
    fn orders_multidex() {
        let mut names = vec!["classes3.dex", "classes.dex", "classes2.dex"];
        names.sort_by_key(|n| dex_order(n));
        assert_eq!(names, ["classes.dex", "classes2.dex", "classes3.dex"]);
    }

    #[test]
    fn requires_a_manifest() {
        let zip = build(&[("classes.dex", b"x", false)]);
        let err = inspect(&zip).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Manifest);
    }

    #[test]
    fn rejects_invalid_manifest_and_dex() {
        let zip = build(&[("AndroidManifest.xml", b"<manifest/>", false)]);
        assert_eq!(inspect(&zip).unwrap_err().kind, ErrorKind::Manifest);
    }
}
