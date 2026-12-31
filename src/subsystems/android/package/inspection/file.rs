//! Bounded reads for package selection and inspection. Preview peeks at
//! one entry on a descriptor. Full admission still needs ZipArchive::parse.
use super::super::{ApkError, ErrorKind, Inventory, MAX_APK_SIZE, MAX_TOTAL_EXTRACTED};
#[cfg(feature = "keystore")]
use super::super::{MAX_ENTRY_SIZE, MAX_MANIFEST_SIZE, Manifest, manifest};
#[cfg(feature = "keystore")]
use super::MANIFEST;
use super::{
    Budget,
    inventory::{inspect, read_manifest},
};
#[cfg(feature = "keystore")]
use crate::core::constants::android::apk::RESOURCES_ENTRY;
use crate::shared::codecs::zip::ZipArchive;
use std::{fs::File, io::Read, path::Path};

/// Lê `path` com limite de tamanho e faz o inventário.
pub fn inspect_file(path: &Path) -> Result<Inventory, ApkError> {
    inspect(&read_file(path)?)
}

/// Lê um APK inteiro, até [`MAX_APK_SIZE`] bytes.
pub fn read_file(path: &Path) -> Result<Vec<u8>, ApkError> {
    read_stream(File::open(path).map_err(ApkError::read)?)
}

pub(crate) fn read_stream(input: impl Read) -> Result<Vec<u8>, ApkError> {
    let bytes = read_apk_prefix(input, 0).map_err(ApkError::read)?;
    check_apk_size(bytes.len() as u64)?;
    Ok(bytes)
}

/// Retém o byte de excesso para que cada consumidor valide o tamanho na sua etapa.
pub(crate) fn read_apk_prefix(input: impl Read, capacity: usize) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(capacity);
    input.take(MAX_APK_SIZE + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub(crate) fn check_apk_size(len: u64) -> Result<(), ApkError> {
    if len > MAX_APK_SIZE {
        return Err(ApkError::new(
            ErrorKind::Read,
            format!("arquivo maior que {MAX_APK_SIZE} bytes"),
        ));
    }
    Ok(())
}

/// The caller selects the platform grammar only for framework-res. A valid
/// preview says nothing about other entries, duplicates or APK signatures.
#[cfg(feature = "keystore")]
fn peek_manifest(
    file: &File,
    parse: fn(&[u8]) -> Result<Manifest, String>,
) -> std::io::Result<Manifest> {
    let invalid = |reason: String| std::io::Error::new(std::io::ErrorKind::InvalidData, reason);
    let bytes = ZipArchive::peek(file, MANIFEST, MAX_MANIFEST_SIZE)?
        .ok_or_else(|| invalid("AndroidManifest.xml ausente".into()))?;
    parse(&bytes).map_err(invalid)
}

/// The manifest of an APK that nobody verified yet, without reading
/// `resources.arsc`. Suitable for package visibility pre-checks.
#[cfg(feature = "keystore")]
pub(crate) fn unverified_manifest_light(file: &std::fs::File) -> std::io::Result<Manifest> {
    peek_manifest(file, manifest::parse)
}

#[cfg(feature = "keystore")]
fn with_peeked_entry(
    file: &std::fs::File,
    name: &str,
    limit: u64,
    visit: impl FnOnce(&[u8]),
) -> std::io::Result<()> {
    // Absence and DEFLATE both rule out a mapped visit, but only the
    // latter needs a read. Resolve the central directory once per visit.
    let Some(entry) = ZipArchive::preview(file, name, limit)? else {
        return Ok(());
    };
    if let Some((offset, size, expected_crc, length)) = entry.stored_span()? {
        let meta = file.metadata()?;
        if meta.len() != length {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "arquivo alterado durante a leitura",
            ));
        }
        if meta.is_file()
            && let (Ok(len_usize), Ok(start), Ok(size_usize)) = (
                usize::try_from(length),
                usize::try_from(offset),
                usize::try_from(size),
            )
            && let Some(end) = start.checked_add(size_usize)
            && end <= len_usize
            && len_usize > 0
        {
            let map =
                crate::platforms::memory::file::ReadOnlyMap::new(file.try_clone()?, len_usize)?;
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
    visit(&entry.read()?);
    Ok(())
}

/// The manifest of an APK that nobody verified yet, resolving `resources.arsc`
/// only when a `<provider>` carries resource references for its authority or
/// enabled flag. Neighbors uses this only to select candidates. Full
/// resource resolution belongs to the later read of the signed APK.
#[cfg(feature = "keystore")]
pub(crate) fn unverified_manifest_for_providers(file: &std::fs::File) -> std::io::Result<Manifest> {
    let mut manifest = unverified_manifest_light(file)?;
    if manifest.declared.has_provider_references() {
        with_peeked_entry(file, RESOURCES_ENTRY, MAX_ENTRY_SIZE, |table| {
            manifest.declared.resolve_components(table);
        })?;
    }
    Ok(manifest)
}

/// Resolves component resource references from `resources.arsc` when needed.
#[cfg(feature = "keystore")]
fn resolve_manifest_components(
    file: &std::fs::File,
    manifest: &mut Manifest,
) -> std::io::Result<()> {
    if manifest.declared.needs_resources() {
        with_peeked_entry(file, RESOURCES_ENTRY, MAX_ENTRY_SIZE, |table| {
            manifest.declared.resolve_components(table);
        })?;
    }
    Ok(())
}

/// The manifest of an APK that nobody verified yet, to tell which one to
/// verify.
#[cfg(feature = "keystore")]
pub(crate) fn unverified_manifest(file: &std::fs::File) -> std::io::Result<Manifest> {
    let mut manifest = unverified_manifest_light(file)?;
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
    let m = if platform {
        platform_manifest_from_file(file)?
    } else {
        unverified_manifest_light(file)?
    };
    if m.declared.auto_verify {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    m.provided_java_library_names()
}

/// Reads only `AndroidManifest.xml` from `file` and parses it as the platform
/// package manifest, without materializing the rest of the archive.
#[cfg(feature = "keystore")]
pub(crate) fn platform_manifest_from_file(file: &File) -> std::io::Result<Manifest> {
    peek_manifest(file, manifest::parse_platform)
}

/// The manifest of the platform package (`framework-res.apk`), which has
/// no code and the only name without a separator (AET-169 G7.1).
#[cfg(feature = "keystore")]
pub(crate) fn platform_manifest(bytes: &[u8]) -> Result<Manifest, ApkError> {
    manifest::parse_platform(&manifest_xml(bytes)?)
        .map_err(|e| ApkError::new(ErrorKind::Manifest, e))
}

pub(in super::super) fn manifest_xml(bytes: &[u8]) -> Result<std::borrow::Cow<'_, [u8]>, ApkError> {
    let archive = ZipArchive::parse(bytes)?;
    let mut budget = Budget(MAX_TOTAL_EXTRACTED);
    read_manifest(&archive, &mut budget)
}
