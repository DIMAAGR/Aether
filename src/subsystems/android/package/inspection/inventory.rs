//! A full ZIP parse precedes both the outline and streamed inspection.
//! An outline alone is insufficient to admit DEX or native code.
#[cfg(feature = "keystore")]
use super::super::Outline;
use super::super::inventory::{KNOWN_ABIS, dex_order, native_abi};
use super::super::{
    ApkError, DexFile, ErrorKind, Inventory, MAX_ENTRY_SIZE, MAX_MANIFEST_SIZE,
    MAX_TOTAL_EXTRACTED, Manifest, NativeLibrary, dex, manifest,
};
use super::{Budget, MANIFEST};
use crate::core::constants::android::apk::{ARM64_ABI, RESOURCES_ENTRY};
use crate::shared::algorithms::digest::sha256_hex;
use crate::shared::codecs::zip::{Method, ZipArchive};

/// Share the existing extraction budget. Full inspection must never restart
/// it after resolving component resources or take bytes from a preview.
pub(super) fn read_manifest<'a>(
    archive: &ZipArchive<'a>,
    budget: &mut Budget,
) -> Result<std::borrow::Cow<'a, [u8]>, ApkError> {
    let entry = archive
        .find(MANIFEST)
        .ok_or_else(|| ApkError::new(ErrorKind::Manifest, "AndroidManifest.xml ausente"))?;
    budget.read(archive, entry, MAX_MANIFEST_SIZE)
}

/// The manifest, with the component references that the table resolves.
fn whole_manifest(archive: &ZipArchive<'_>, budget: &mut Budget) -> Result<Manifest, ApkError> {
    let bytes = read_manifest(archive, budget)?;
    let mut manifest =
        manifest::parse(&bytes).map_err(|e| ApkError::new(ErrorKind::Manifest, e))?;
    if manifest.declared.needs_resources()
        && let Some(entry) = archive.find(RESOURCES_ENTRY)
    {
        let table = budget.read(archive, entry, MAX_ENTRY_SIZE)?;
        manifest.declared.resolve_components(&table);
    }
    Ok(manifest)
}

/// Extrai apenas o `AndroidManifest.xml` (e `resources.arsc` quando houver
/// referências de componentes) de um APK já lido em memória.
#[cfg(all(test, feature = "keystore"))]
pub(crate) fn manifest_from_bytes(bytes: &[u8]) -> Result<Manifest, ApkError> {
    whole_manifest(&ZipArchive::parse(bytes)?, &mut Budget(MAX_TOTAL_EXTRACTED))
}

/// What names an app, without reading its code. `digest` is the SHA-256 that
/// the caller took from these same bytes. [`inspect`] also reads every DEX and
/// library, which only an admission needs.
#[cfg(feature = "keystore")]
pub(crate) fn outline(bytes: &[u8], digest: &str) -> Result<Outline, ApkError> {
    let archive = ZipArchive::parse(bytes)?;
    let manifest = whole_manifest(&archive, &mut Budget(MAX_TOTAL_EXTRACTED))?;
    let mut abis: Vec<&str> = (archive.entries().iter())
        .filter_map(|entry| native_abi(&entry.name))
        .collect();
    abis.sort_unstable();
    abis.dedup();
    Ok(Outline {
        sha256: digest.to_owned(),
        manifest,
        abis: abis.into_iter().map(str::to_owned).collect(),
    })
}

/// Inventário estático dos bytes de um APK. Streams DEX and non-ARM64 native
/// libraries using a fixed 64 KiB buffer without retaining their bytes.
pub fn inspect(bytes: &[u8]) -> Result<Inventory, ApkError> {
    inspect_with_arm64_native_compat_and_digest(bytes, None, |_, _| {})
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
    inspect_internal(bytes, precomputed_sha256, inspect_compat).map(|(inventory, _)| inventory)
}

/// The caller checked the receipt against these exact immutable bytes.
/// Reuse the central directory and manifest only inside this query. No
/// decision or icon is retained across installs or permission changes.
#[cfg(feature = "keystore")]
pub(crate) fn inspect_permissions(
    bytes: &[u8],
    digest: &str,
    icons: bool,
) -> Result<(Inventory, Option<String>, Option<Vec<u8>>), ApkError> {
    let (inventory, archive) = inspect_internal(bytes, Some(digest), |_, _| {})?;
    let (label, icon) = super::super::icon::launcher_fields(&archive, &inventory.manifest, icons)
        .unwrap_or_default();
    Ok((inventory, label, icon.and_then(Result::ok)))
}

fn inspect_internal<'a>(
    bytes: &'a [u8],
    precomputed_sha256: Option<&str>,
    mut inspect_compat: impl FnMut(
        &NativeLibrary,
        Result<
            crate::subsystems::execution::elf::LibraryCompatibility,
            crate::subsystems::execution::elf::ElfError,
        >,
    ),
) -> Result<(Inventory, ZipArchive<'a>), ApkError> {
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
            if abi != ARM64_ABI {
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

    let inventory = Inventory {
        size: bytes.len() as u64,
        sha256: match precomputed_sha256 {
            Some(digest) => digest.to_owned(),
            None => sha256_hex(bytes),
        },
        entries: archive.entries().len(),
        manifest,
        dex,
        native,
    };
    Ok((inventory, archive))
}

#[cfg(all(test, feature = "keystore"))]
mod reconstrucao_permissions {
    use super::*;
    use crate::shared::codecs::zip::tests::build;
    use crate::subsystems::android::package::manifest::tests::{E, V, compile};

    fn check(apk: &[u8], label: &str) {
        let expected = inspect(apk).unwrap();
        for icons in [false, true] {
            let (actual, name, icon) = inspect_permissions(apk, &expected.sha256, icons).unwrap();
            assert_eq!(actual, expected);
            assert_eq!(name.as_deref(), Some(label));
            assert!(icon.is_none());
        }
    }

    #[test]
    fn verified_bytes_keep_full_checks_and_labels() {
        let app = E("application", vec![("label", V::S("Probe"))], vec![]);
        let root = E("manifest", vec![("versionCode", V::I(1))], vec![app]);
        let xml = compile(&root, "dev.aether.permissions");
        let apk = build(&[(MANIFEST, &xml, false)]);
        check(&apk, "Probe");
        let damaged = build(&[(MANIFEST, &xml, false), ("classes.dex", b"bad", false)]);
        assert!(inspect_permissions(&damaged, &sha256_hex(&damaged), false).is_err());

        // The normal suite needs no prior Android build. The optional
        // fixture covers a compiled resource reference in a pinned APK.
        if std::env::var_os("AETHER_RECONSTRUCTION_ACTIVITY_PROBE").is_some() {
            let path = "tests/fixtures/activity-probe/build/activity-probe-unsigned.apk";
            let bytes = std::fs::read(path).unwrap();
            let lock = include_str!("../../../../../tests/fixtures/activity-probe/sha256.lock");
            assert_eq!(sha256_hex(&bytes), lock.split_whitespace().next().unwrap());
            check(&bytes, "Aether Activity Probe");
            eprintln!(
                "activity-probe: checked {} bytes with and without icons",
                bytes.len()
            );
        }
    }
}
