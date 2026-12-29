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
#[cfg(feature = "keystore")]
mod icon;
#[cfg(feature = "keystore")]
pub(crate) use icon::launcher_metadata;
mod dex;
mod inspection;
mod inventory;
mod resource_table;
mod theme;
pub mod signature;
#[cfg(feature = "keystore")]
pub(crate) mod contents;
#[cfg(feature = "keystore")]
pub(crate) use inspection::{inspect_permissions, outline};
pub(crate) use inspection::inspect_with_arm64_native_compat_and_digest;
#[cfg(feature = "keystore")]
pub(crate) use inspection::{built_for_4k, loadable_library};
#[cfg(feature = "keystore")]
pub(crate) use inspection::{platform_manifest_from_file, provided_libraries_from_file};
pub(crate) use inspection::DigestCheckedApk;
pub use inspection::{
    extract_native_library, inspect, inspect_file, native_code_images, read_file,
};
#[cfg(feature = "keystore")]
pub(crate) use inspection::{
    platform_manifest, unverified_manifest, unverified_manifest_for_providers,
    unverified_manifest_light,
};
/// `Build.VERSION.SDK_INT` and `RESOURCES_SDK_INT` of the reference.
pub(crate) const DEVICE_SDK: i32 = 35;

pub(crate) mod app_info;
pub(crate) mod authority;
#[cfg_attr(not(feature = "keystore"), allow(dead_code))]
pub(crate) mod dynamic_colors;
mod intent_filter;
#[cfg_attr(not(feature = "keystore"), allow(dead_code))]
pub(crate) mod authenticator;
#[cfg_attr(not(feature = "keystore"), allow(dead_code))]
pub(crate) mod locale_config;
#[cfg(feature = "keystore")]
pub mod gapps;
pub mod microg;
mod manifest;
#[cfg(all(test, feature = "keystore"))]
pub(crate) use manifest::review_product_apk;
pub(crate) mod parcel_info;
pub(crate) mod permission_decl;
mod search;
#[allow(
    dead_code,
    reason = "AET-200 part 1: no app sees another before the bridge that lets it call the other"
)]
mod visibility;
pub(crate) use visibility::{in_sight, seen_by_all, sees};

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
                E(
                    "activity",
                    vec![
                        ("theme", V::R(0x7f12_0221)),
                        (
                            "name",
                            V::S("org.fossify.math.activities.WidgetConfigureActivity"),
                        ),
                        ("exported", V::B(true)),
                        ("screenOrientation", V::I(1)),
                    ],
                    vec![],
                ),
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
pub use inventory::{Declares, DexFile, Inventory, NativeLibrary, Outline};

pub use dex::DexHeader;
pub(crate) use manifest::{ACTION_MAIN, CATEGORY_INFO, CATEGORY_LAUNCHER};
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
    pub(crate) fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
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
        use crate::subsystems::execution::elf::CodeRange;
        use inspection::NativeCodeImage;
        let elf = library();
        let name = "lib/arm64-v8a/libprobe.so";
        // A filler entry puts the library data at the 16 KiB boundary.
        let filler = vec![0; 0x4000 - 30 - 1 - 30 - name.len()];
        let aligned = build(&[("f", &filler, false), (name, &elf, false)]);
        let image = |bytes: &[u8], offset| NativeCodeImage {
            entry: (offset == 0).then(|| name.to_owned()),
            digest: sha256_hex(bytes),
            len: bytes.len() as u64,
            ranges: vec![CodeRange {
                offset,
                size: 0x4000,
                data: 0,
            }],
            late: None,
        };
        let images = native_code_images(&aligned).unwrap();
        assert_eq!(images, [image(&elf, 0), image(&aligned, 0x4000)]);
        // Unaligned or compressed: only the extracted copy may run.
        for apk in [
            build(&[(name, &elf, false)]),
            build(&[("f", &filler, false), (name, &elf, true)]),
        ] {
            assert_eq!(native_code_images(&apk).unwrap(), [image(&elf, 0)]);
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

    // The same library with its last page as the only executable section.
    fn merged_library(first_code: u64) -> Vec<u8> {
        let mut elf = library();
        elf.resize(0xc000, 0);
        for field in [96, 104] {
            elf[field..field + 8].copy_from_slice(&0xc000u64.to_le_bytes());
        }
        let table = 0x100u64;
        elf[40..48].copy_from_slice(&table.to_le_bytes());
        elf[58..60].copy_from_slice(&64u16.to_le_bytes());
        elf[60..62].copy_from_slice(&2u16.to_le_bytes());
        for (row, flags, start) in [(0, 2u64, 0x200u64), (1, 6, first_code)] {
            let at = table as usize + row * 64;
            elf[at + 4..at + 8].copy_from_slice(&1u32.to_le_bytes());
            elf[at + 8..at + 16].copy_from_slice(&flags.to_le_bytes());
            elf[at + 24..at + 32].copy_from_slice(&start.to_le_bytes());
            elf[at + 32..at + 40].copy_from_slice(&0x40u64.to_le_bytes());
        }
        elf
    }

    #[test]
    fn only_whole_pages_before_the_first_code_section_are_data() {
        use crate::subsystems::execution::elf::executable_ranges;
        let data = |elf: &[u8]| executable_ranges(elf).unwrap()[0].data;
        assert_eq!(data(&merged_library(0x8000)), 0x8000);
        assert_eq!(data(&merged_library(0x8010)), 0x8000);
        assert_eq!(data(&merged_library(0x7ff0)), 0x4000);
        assert_eq!(data(&merged_library(0x3000)), 0);
        // No usable table: the whole segment stays under the code rules.
        assert_eq!(data(&merged_library(0xc000)), 0);
        let mut truncated = merged_library(0x8000);
        truncated[40..48].copy_from_slice(&0xbff0u64.to_le_bytes());
        assert_eq!(data(&truncated), 0);
        assert_eq!(data(&library()), 0);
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
