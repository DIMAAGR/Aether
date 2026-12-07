//! Diagnóstico estático, composto sobre a leitura do APK e os contratos ELF.

use std::path::Path;

use crate::platforms::memory;
use crate::subsystems::android::package::{self, ApkError};
use crate::subsystems::execution::elf::{self, ErrorKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Verified,
    Incompatible,
    Indeterminate,
}

#[derive(Debug)]
pub struct Check {
    pub state: State,
    pub phase: &'static str,
    pub evidence: String,
}

impl Check {
    fn new(state: State, phase: &'static str, evidence: impl Into<String>) -> Self {
        Self {
            state,
            phase,
            evidence: evidence.into(),
        }
    }
}

/// Verifica cada condição estática dentro do orçamento de inspeção do APK.
/// As informações de bibliotecas somente são publicadas após a validação
/// bem-sucedida do pacote inteiro.
pub fn check(path: &Path) -> Result<Vec<Check>, ApkError> {
    let bytes = package::read_file(path)?;
    let mut libraries = Vec::new();
    let inventory = package::inspect_with_native(&bytes, |library, elf| {
        if library.abi != "arm64-v8a" {
            return;
        }
        let path = &library.path;
        let check = match elf::check_library_headers(elf) {
            Ok(segments) => Check::new(
                State::Verified,
                "elf",
                format!("{path}: AArch64, {segments} PT_LOAD compatíveis com páginas de 16 KiB"),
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
