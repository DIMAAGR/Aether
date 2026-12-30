//! Diagnóstico estático, composto sobre a leitura do APK e os contratos ELF.

use super::apk_input::with_apk_bytes;
use crate::core::constants::android::apk::ARM64_ABI;
use std::path::Path;

use crate::platforms::memory;
use crate::subsystems::android::package::{self, ApkError};
use crate::subsystems::execution::elf::{self, ErrorKind};

pub use crate::core::domain::diagnosis::{Check, State};
pub(in crate::core) use crate::core::domain::diagnosis::Finding;

/// Verifica cada condição estática dentro do orçamento de inspeção do APK.
/// As informações de bibliotecas somente são publicadas após a validação
/// bem-sucedida do pacote inteiro.
pub fn check(path: &Path) -> Result<Vec<Check>, ApkError> {
    let (_, mut checks) = with_apk_bytes(path, check_bytes)?;
    checks.push(Check::new(
        State::Indeterminate,
        "assinatura",
        "a assinatura criptográfica fica fora da inspeção",
    ));
    checks.push(Check::new(
        State::Indeterminate,
        "execução",
        "resolução de símbolos, carregamento de classes e contratos de runtime exigem evidência em execução",
    ));
    Ok(checks)
}

/// Inventaria um APK regular via mapeamento somente leitura sem copiá-lo para a heap.
pub fn inspect_file(path: &Path) -> Result<package::Inventory, ApkError> {
    with_apk_bytes(path, package::inspect)
}

pub(crate) fn check_bytes(bytes: &[u8]) -> Result<(package::Inventory, Vec<Check>), ApkError> {
    let (inventory, findings) = check_bytes_with_digest(bytes, None)?;
    Ok((inventory, findings.into_iter().map(Finding::into_check).collect()))
}

pub(in crate::core) fn check_bytes_with_digest(
    bytes: &[u8],
    precomputed_sha256: Option<&str>,
) -> Result<(package::Inventory, Vec<Finding>), ApkError> {
    let mut libraries = Vec::new();
    let inventory = package::inspect_with_arm64_native_compat_and_digest(
        bytes,
        precomputed_sha256,
        |library, compat| {
            if library.abi != ARM64_ABI {
                return;
            }
            let path = &library.path;
            let check = match compat {
            Ok(elf::LibraryCompatibility::Native16k(segments)) => Finding::new(
                State::Verified,
                "elf",
                format!("{path}: AArch64, {segments} PT_LOAD compatíveis com páginas de 16 KiB"),
            ),
            Ok(elf::LibraryCompatibility::Compat4kWxSafe {
                strict_reason,
                segments,
                relro,
            }) => Finding::native_warning(
                format!(
                    "{path}: {strict_reason} (AET-061: {segments} PT_LOAD, layout 4 KiB compatível W^X via {})",
                    if relro.is_some() {
                        "PT_GNU_RELRO"
                    } else {
                        "segmentos disjuntos"
                    }
                ),
            ),
            Ok(elf::LibraryCompatibility::Compat4kWxConflict {
                strict_reason,
                conflict_reason,
            }) => Finding::native_warning(
                format!("{path}: {strict_reason} (AET-061: {conflict_reason})"),
            ),
            Err(error) => {
                let state = match error.kind {
                    ErrorKind::Format | ErrorKind::Abi | ErrorKind::Alignment => {
                        State::Incompatible
                    }
                    ErrorKind::Unsupported | ErrorKind::Symbol => State::Indeterminate,
                };
                Finding::new(state, "elf", format!("{path}: {error}"))
            }
        };
        libraries.push(check);
    })?;

    let host_page = memory::page_size();
    let host_state = if host_page as u64 == elf::PAGE_SIZE {
        State::Verified
    } else {
        State::Incompatible
    };
    let mut checks = vec![
        Finding::new(
            host_state,
            "host",
            format!(
                "página Darwin de {host_page} bytes; perfil de {} bytes",
                elf::PAGE_SIZE
            ),
        ),
        Finding::new(
            State::Verified,
            "apk",
            format!(
                "pacote {}, {} entradas ZIP, SHA-256 {}",
                inventory.manifest.package, inventory.entries, inventory.sha256
            ),
        ),
    ];
    if inventory.dex.is_empty() {
        checks.push(Finding::new(
            State::Verified,
            "dex",
            "nenhuma entrada DEX declarada no APK",
        ));
    }
    for dex in &inventory.dex {
        checks.push(Finding::new(
            State::Verified,
            "dex",
            format!(
                "{}: cabeçalho DEX {}, {} classe(s), Adler-32 conferido",
                dex.name, dex.header.version, dex.header.class_defs
            ),
        ));
    }

    if libraries.is_empty() {
        let check = if inventory.native.is_empty() {
            Finding::new(
                State::Verified,
                "abi",
                "nenhuma biblioteca nativa declarada no APK",
            )
        } else {
            Finding::new(
                State::Incompatible,
                "abi",
                format!(
                    "o perfil exige arm64-v8a; ABIs encontradas: {}",
                    inventory.abis().join(", ")
                ),
            )
        };
        checks.push(check);
    }
    checks.append(&mut libraries);
    Ok((inventory, checks))
}
