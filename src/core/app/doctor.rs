//! Diagnóstico estático, composto sobre a leitura do APK e os contratos ELF.

use crate::core::constants::android::apk::ARM64_ABI;
use std::path::Path;

use crate::platforms::memory;
use crate::subsystems::android::package::{self, ApkError};
use crate::subsystems::execution::elf::{self, ErrorKind};

pub use crate::core::domain::diagnosis::{Check, State};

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

/// Executa `f` sobre os bytes de `path`, mapeando arquivos regulares em modo
/// somente leitura até [`package::MAX_APK_SIZE`] e confirmando que o tamanho
/// não mudou durante a leitura.
pub(crate) fn with_apk_bytes<T>(
    path: &Path,
    f: impl FnOnce(&[u8]) -> Result<T, ApkError>,
) -> Result<T, ApkError> {
    let read_error = |e: std::io::Error| ApkError::new(package::ErrorKind::Read, e.to_string());
    let file = std::fs::File::open(path).map_err(read_error)?;
    let metadata = file.metadata().map_err(read_error)?;
    if metadata.is_file() {
        let len = metadata.len();
        if len > package::MAX_APK_SIZE {
            return Err(ApkError::new(
                package::ErrorKind::Read,
                format!("arquivo maior que {} bytes", package::MAX_APK_SIZE),
            ));
        }
        if len == 0 {
            f(&[])
        } else {
            let len_usize = usize::try_from(len).map_err(|_| {
                ApkError::new(package::ErrorKind::Read, "tamanho de APK fora do intervalo")
            })?;
            let map = memory::file::ReadOnlyMap::new(file, len_usize).map_err(read_error)?;
            let result = f(&map)?;
            let after = map.metadata().map_err(read_error)?;
            if after.len() != len {
                return Err(ApkError::new(
                    package::ErrorKind::Read,
                    "arquivo alterado durante a inspeção",
                ));
            }
            Ok(result)
        }
    } else {
        drop(file);
        let bytes = package::read_file(path)?;
        f(&bytes)
    }
}

pub(crate) fn check_bytes(bytes: &[u8]) -> Result<(package::Inventory, Vec<Check>), ApkError> {
    check_bytes_with_digest(bytes, None)
}

pub(crate) fn check_bytes_with_digest(
    bytes: &[u8],
    precomputed_sha256: Option<&str>,
) -> Result<(package::Inventory, Vec<Check>), ApkError> {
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
            Ok(elf::LibraryCompatibility::Native16k(segments)) => Check::new(
                State::Verified,
                "elf",
                format!("{path}: AArch64, {segments} PT_LOAD compatíveis com páginas de 16 KiB"),
            ),
            Ok(elf::LibraryCompatibility::Compat4kWxSafe {
                strict_reason,
                segments,
                relro,
            }) => Check::new(
                State::Incompatible,
                "elf",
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
            }) => Check::new(
                State::Incompatible,
                "elf",
                format!("{path}: {strict_reason} (AET-061: {conflict_reason})"),
            ),
            Err(error) => {
                let state = match error.kind {
                    ErrorKind::Format | ErrorKind::Abi | ErrorKind::Alignment => {
                        State::Incompatible
                    }
                    ErrorKind::Unsupported | ErrorKind::Symbol => State::Indeterminate,
                };
                Check::new(state, "elf", format!("{path}: {error}"))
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
        Check::new(
            host_state,
            "host",
            format!(
                "página Darwin de {host_page} bytes; perfil de {} bytes",
                elf::PAGE_SIZE
            ),
        ),
        Check::new(
            State::Verified,
            "apk",
            format!(
                "pacote {}, {} entradas ZIP, SHA-256 {}",
                inventory.manifest.package, inventory.entries, inventory.sha256
            ),
        ),
    ];
    if inventory.dex.is_empty() {
        checks.push(Check::new(
            State::Verified,
            "dex",
            "nenhuma entrada DEX declarada no APK",
        ));
    }
    for dex in &inventory.dex {
        checks.push(Check::new(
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
            Check::new(
                State::Verified,
                "abi",
                "nenhuma biblioteca nativa declarada no APK",
            )
        } else {
            Check::new(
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
