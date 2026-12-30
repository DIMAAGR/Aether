//! Nomes e limites compartilhados pela inspeção e instalação de APKs.

use crate::core::constants::units::{KIB, MIB};

pub(crate) const ARM64_ABI: &str = "arm64-v8a";
pub(crate) const BASE_APK: &str = "base.apk";
pub(crate) const FRAMEWORK_RES_APK: &str = "/system/framework/framework-res.apk";
pub(crate) const MANIFEST_ENTRY: &str = "AndroidManifest.xml";
pub(crate) const RESOURCES_ENTRY: &str = "resources.arsc";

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
pub const LIBRARY_ALIGNMENT: u64 = 16 * KIB;
pub(crate) const STAGED_APK: &str = "package.apk";

/// Tetos distintos para o PNG principal e as camadas de um ícone adaptativo.
#[cfg(feature = "keystore")]
pub(crate) const MAX_ICON_PNG: u64 = 4 * MIB;
#[cfg(feature = "keystore")]
pub(crate) const MAX_ICON_LAYER: u64 = MIB;
#[cfg(feature = "keystore")]
pub(crate) const MAX_DRAWABLE_XML: u64 = 128 * KIB;
#[cfg(feature = "keystore")]
pub(crate) const MAX_VECTOR_SVG: usize = 256 * KIB as usize;
