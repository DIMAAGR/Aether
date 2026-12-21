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
pub mod signature;
pub(crate) use inspection::inspect_with_native;
#[cfg(feature = "keystore")]
pub(crate) use inspection::platform_manifest;
pub use inspection::{
    extract_native_library, inspect, inspect_file, native_code_images, read_file,
};
/// `Build.VERSION.SDK_INT` and `RESOURCES_SDK_INT` of the reference.
pub(crate) const DEVICE_SDK: i32 = 35;

pub(crate) mod app_info;
pub(crate) mod authority;
mod manifest;
#[cfg(all(test, feature = "keystore"))]
pub(crate) use manifest::review_product_apk;
pub(crate) mod parcel_info;
pub(crate) mod permission_decl;
mod search;

/// The probe APK manifests the authority tests start from.
#[cfg(test)]
pub(crate) mod inspection_for_tests {
    pub(crate) fn counter() -> super::Manifest {
        let apk = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/visual-probes/build/counter-unsigned.apk"
        );
        super::inspection::inspect_file(std::path::Path::new(apk))
            .unwrap()
            .manifest
    }

    /// The components of the Calculator (org.fossify.math 1.4.0) that the
    /// retained captures and the package queries name. The attributes were
    /// read from the installed APK, sha256 7c5443c22d6d62c67dfe80df33ea9161
    /// ff0fa440f92590bcb45d7008b57613ed. With `AETHER_LIST_APK`, the same tests
    /// read that APK instead, which is how these attributes are checked.
    pub(crate) fn calculator() -> super::Manifest {
        use super::manifest::tests::{E, V, compile};
        if let Some(path) = std::env::var_os("AETHER_LIST_APK") {
            return super::inspection::inspect_file(std::path::Path::new(&path))
                .unwrap()
                .manifest;
        }
        const SPLASH: &str = "org.fossify.math.activities.SplashActivity";
        const MAIN: &str = "org.fossify.math.activities.MainActivity";
        let named = |tag, name| E(tag, vec![("name", V::S(name))], vec![]);
        let filter = |action, category| {
            E(
                "intent-filter",
                vec![],
                vec![named("action", action), named("category", category)],
            )
        };
        let child = |name, label, exported, filters| {
            E(
                "activity",
                vec![
                    ("label", V::R(label)),
                    ("name", V::S(name)),
                    ("exported", V::B(exported)),
                    ("configChanges", V::I(0x80)),
                    ("parentActivityName", V::S(MAIN)),
                ],
                filters,
            )
        };
        let private = |name| {
            E(
                "activity",
                vec![("name", V::S(name)), ("exported", V::B(false))],
                vec![],
            )
        };
        let startup = |name| {
            E(
                "meta-data",
                vec![("name", V::S(name)), ("value", V::S("androidx.startup"))],
                vec![],
            )
        };
        let application = E(
            "application",
            vec![
                ("theme", V::R(0x7f12_000d)),
                ("label", V::R(0x7f11_004c)),
                ("icon", V::R(0x7f0f_0000)),
                ("name", V::S("org.fossify.commons.FossifyApp")),
            ],
            vec![
                E(
                    "activity",
                    vec![
                        ("theme", V::R(0x7f12_02ac)),
                        ("name", V::S(SPLASH)),
                        ("exported", V::B(false)),
                    ],
                    vec![],
                ),
                E(
                    "activity-alias",
                    vec![
                        ("icon", V::R(0x7f0f_0000)),
                        (
                            "name",
                            V::S("org.fossify.math.activities.SplashActivity.Green"),
                        ),
                        ("enabled", V::B(true)),
                        ("exported", V::B(true)),
                        ("targetActivity", V::S(SPLASH)),
                    ],
                    vec![filter(super::ACTION_MAIN, super::CATEGORY_LAUNCHER)],
                ),
                private(MAIN),
                private("org.fossify.math.activities.UnitConverterPickerActivity"),
                child(
                    "org.fossify.math.activities.SettingsActivity",
                    0x7f11_03f8,
                    true,
                    vec![filter(
                        "android.intent.action.APPLICATION_PREFERENCES",
                        "android.intent.category.DEFAULT",
                    )],
                ),
                child(
                    "org.fossify.commons.activities.AboutActivity",
                    0x7f11_001c,
                    false,
                    vec![],
                ),
                E(
                    "provider",
                    vec![
                        ("name", V::S("androidx.startup.InitializationProvider")),
                        ("exported", V::B(false)),
                        ("authorities", V::S("org.fossify.math.androidx-startup")),
                    ],
                    vec![
                        startup("androidx.emoji2.text.EmojiCompatInitializer"),
                        startup("androidx.lifecycle.ProcessLifecycleInitializer"),
                        startup("androidx.profileinstaller.ProfileInstallerInitializer"),
                    ],
                ),
                E(
                    "service",
                    vec![
                        (
                            "name",
                            V::S("androidx.room.MultiInstanceInvalidationService"),
                        ),
                        ("exported", V::B(false)),
                        ("directBootAware", V::B(true)),
                    ],
                    vec![],
                ),
            ],
        );
        let sdk = E("uses-sdk", vec![("targetSdkVersion", V::I(36))], vec![]);
        let root = E(
            "manifest",
            vec![("versionCode", V::I(10))],
            vec![sdk, application],
        );
        super::manifest::parse(&compile(&root, "org.fossify.math")).unwrap()
    }
}
#[cfg(feature = "keystore")]
pub(crate) mod settings;
pub(crate) mod system_config;
pub use inventory::{DexFile, Inventory, NativeLibrary};

pub use dex::DexHeader;
pub(crate) use manifest::{ACTION_MAIN, CATEGORY_LAUNCHER};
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

    // One RX PT_LOAD over the whole 16 KiB file, as an ET_DYN for AArch64.
    fn library() -> Vec<u8> {
        let mut elf = vec![0; 0x4000];
        elf[..8].copy_from_slice(b"\x7fELF\x02\x01\x01\x00");
        elf[16..18].copy_from_slice(&3u16.to_le_bytes());
        elf[18..20].copy_from_slice(&183u16.to_le_bytes());
        elf[20..24].copy_from_slice(&1u32.to_le_bytes());
        elf[32..40].copy_from_slice(&64u64.to_le_bytes());
        elf[52..54].copy_from_slice(&64u16.to_le_bytes());
        elf[54..56].copy_from_slice(&56u16.to_le_bytes());
        elf[56..58].copy_from_slice(&1u16.to_le_bytes());
        let ph = &mut elf[64..120];
        ph[0..4].copy_from_slice(&1u32.to_le_bytes());
        ph[4..8].copy_from_slice(&5u32.to_le_bytes());
        ph[32..40].copy_from_slice(&0x4000u64.to_le_bytes());
        ph[40..48].copy_from_slice(&0x4000u64.to_le_bytes());
        ph[48..56].copy_from_slice(&0x4000u64.to_le_bytes());
        elf
    }

    #[test]
    fn native_code_images_cover_extracted_and_stored_aligned_libraries() {
        use crate::shared::algorithms::digest::sha256_hex;
        let elf = library();
        let name = "lib/arm64-v8a/libprobe.so";
        // A filler entry puts the library data at the 16 KiB boundary.
        let filler = vec![0; 0x4000 - 30 - 1 - 30 - name.len()];
        let aligned = build(&[("f", &filler, false), (name, &elf, false)]);
        let images = native_code_images(&aligned).unwrap();
        assert_eq!(
            images,
            [
                (sha256_hex(&elf), vec![(0, 0x4000)]),
                (sha256_hex(&aligned), vec![(0x4000, 0x4000)]),
            ]
        );
        // Unaligned or compressed: only the extracted copy may run.
        for apk in [
            build(&[(name, &elf, false)]),
            build(&[("f", &filler, false), (name, &elf, true)]),
        ] {
            assert_eq!(
                native_code_images(&apk).unwrap(),
                [(sha256_hex(&elf), vec![(0, 0x4000)])]
            );
        }
        // Other ABIs never enter the inventory, and a broken library fails it.
        let other = build(&[("lib/x86_64/libprobe.so", &elf, false)]);
        assert!(native_code_images(&other).unwrap().is_empty());
        let broken = build(&[(name, b"not an elf", false)]);
        assert_eq!(
            native_code_images(&broken).unwrap_err().kind,
            ErrorKind::Library
        );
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
