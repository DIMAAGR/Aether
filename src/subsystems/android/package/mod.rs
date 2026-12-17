//! Inventário estático de um APK: pacote, Activity inicial, DEX e
//! bibliotecas nativas por ABI.
//!
//! Nada do APK é executado nem gravado em disco. O ZIP é validado antes de
//! qualquer leitura de conteúdo, e cada extração em memória tem limite
//! próprio e um orçamento total.

use std::fmt;

use crate::core::constants::units::MIB;
use crate::shared::codecs::zip::{ZipError, ZipErrorKind};

mod axml;
mod dex;
mod inspection;
mod inventory;
pub(crate) use inspection::inspect_with_native;
pub use inspection::{extract_native_library, inspect, inspect_file, read_file};
mod manifest;
#[cfg(feature = "keystore")]
pub(crate) mod settings;
pub use inventory::{DexFile, Inventory, NativeLibrary};

pub use dex::DexHeader;
pub use manifest::{ActivityDeclaration, Manifest};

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

#[cfg(test)]
mod tests {
    use super::inventory::{dex_order, native_abi};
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
