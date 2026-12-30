//! Native Probe no processo filho: a partir de uma biblioteca ELF isolada
//! ou de um APK que a contenha (Native Probe, AET-065 e AET-066).
//!
//! A composição fica na aplicação porque liga dois subsistemas: o pacote
//! Android extrai a biblioteca e a execução a carrega e chama. O formato é
//! decidido pelo conteúdo, não pela extensão.

use std::fmt;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;

use crate::core::foundation::FailureClass;
use crate::subsystems::android::package::{self, ApkError};
use crate::subsystems::execution::abi::Invocation;
use crate::subsystems::execution::runner::{self, RunnerError};

/// Símbolo exportado pelas fixtures do Native Probe.
pub const PROBE_SYMBOL: &str = "aether_probe";
/// Biblioteca do Native Probe dentro do APK.
pub const PROBE_LIBRARY: &str = "lib/arm64-v8a/libprobe.so";

const ELF_MAGIC: &[u8; 4] = b"\x7fELF";
const ZIP_MAGIC: &[u8; 4] = b"PK\x03\x04";

#[derive(Debug)]
pub enum ProbeError {
    Read(io::Error),
    UnknownFormat,
    Apk(ApkError),
    Runner(RunnerError),
}

impl ProbeError {
    pub fn class(&self) -> FailureClass {
        match self {
            Self::Read(_) | Self::UnknownFormat | Self::Apk(_) => FailureClass::Rejected,
            Self::Runner(e) => e.class(),
        }
    }
}

impl fmt::Display for ProbeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(e) => write!(f, "leitura: {e}"),
            Self::UnknownFormat => write!(f, "formato: o arquivo não é ELF nem APK (ZIP)"),
            Self::Apk(e) => write!(f, "{e}"),
            Self::Runner(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ProbeError {}

/// Executa `int32_t aether_probe(void)` de `path`, que pode ser a
/// biblioteca ELF ou um APK com [`PROBE_LIBRARY`].
pub fn probe(path: &Path, out: &mut impl Write) -> Result<i64, ProbeError> {
    let mut magic = [0u8; 4];
    let mut file = File::open(path).map_err(ProbeError::Read)?;
    if let Err(error) = file.read_exact(&mut magic) {
        return Err(if error.kind() == io::ErrorKind::UnexpectedEof {
            ProbeError::UnknownFormat
        } else {
            ProbeError::Read(error)
        });
    }
    match &magic {
        m if m == ELF_MAGIC => {
            drop(file);
            runner::call(path, PROBE_SYMBOL, Invocation::Int32NoArgs, out)
                .map_err(ProbeError::Runner)
        }
        m if m == ZIP_MAGIC => probe_apk(path, file, out),
        _ => Err(ProbeError::UnknownFormat),
    }
}

fn probe_apk(path: &Path, file: File, out: &mut impl Write) -> Result<i64, ProbeError> {
    // Each line before the step that follows it: a refusal says how far it got.
    let library = super::apk_input::with_open_apk(file, ZIP_MAGIC, |bytes| {
        writeln!(out, "APK: {} ({} bytes)", path.display(), bytes.len()).ok();
        let inventory = package::inspect(bytes)?;
        writeln!(out, "sha256 do APK: {}", inventory.sha256).ok();
        writeln!(
            out,
            "APK analisado: pacote {}, {} entradas, ABIs {}",
            inventory.manifest.package,
            inventory.entries,
            match inventory.abis() {
                abis if abis.is_empty() => "nenhuma".to_owned(),
                abis => abis.join(", "),
            }
        )
        .ok();
        Ok(package::extract_native_library(bytes, PROBE_LIBRARY)?.into_owned())
    })
    .map_err(ProbeError::Apk)?;
    writeln!(
        out,
        "biblioteca extraída: {PROBE_LIBRARY} ({} bytes, CRC-32 conferido)",
        library.len()
    )
    .ok();

    let source = format!("{}!{PROBE_LIBRARY}", path.display());
    runner::call_image(
        &source,
        &library,
        PROBE_SYMBOL,
        Invocation::Int32NoArgs,
        out,
    )
    .map_err(ProbeError::Runner)
}
