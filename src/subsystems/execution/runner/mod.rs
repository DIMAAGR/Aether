//! Papel do processo filho: validar, carregar, chamar e relatar.
//!
//! O relatório vai para `stdout`, uma linha por etapa, para que o pai
//! preserve o que aconteceu antes de uma eventual falha do código convidado.

mod input;
mod report;

use std::fmt;
use std::io::{self, Write};
use std::path::Path;

use super::abi::{ArityError, Invocation, ProcessArguments};
use super::elf::{ElfError, ElfImage, MAX_FILE_SIZE};
use super::loader::{LoadError, LoadedImage};
use crate::core::foundation::FailureClass;
use crate::platforms::memory;
use crate::shared::algorithms::digest::sha256_hex;

#[derive(Debug)]
pub enum RunnerError {
    Read(io::Error),
    Dependency(String),
    TooLarge(u64),
    Elf(ElfError),
    Arity(ArityError),
    Load(LoadError),
    Regions(io::Error),
    WriteExecute,
    ExecutableStack,
}

impl RunnerError {
    pub fn class(&self) -> FailureClass {
        match self {
            Self::Dependency(_)
            | Self::Load(LoadError::Binding(_))
            | Self::Read(_)
            | Self::TooLarge(_)
            | Self::Elf(_)
            | Self::Arity(_) => FailureClass::Rejected,
            Self::Load(_) | Self::Regions(_) | Self::WriteExecute | Self::ExecutableStack => {
                FailureClass::Host
            }
        }
    }
}

impl fmt::Display for RunnerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Dependency(msg) => write!(f, "dependência: {msg}"),
            Self::Load(e @ LoadError::Binding(_)) => write!(f, "{e}"),
            Self::Read(e) => write!(f, "leitura: {e}"),
            Self::TooLarge(size) => {
                write!(
                    f,
                    "leitura: arquivo de {size} bytes excede {MAX_FILE_SIZE} bytes"
                )
            }
            Self::Elf(e) => write!(f, "{e}"),
            Self::Arity(e) => write!(f, "chamada: {e}"),
            Self::Load(e) => write!(f, "host: {e}"),
            Self::Regions(e) => write!(f, "host: consulta de proteções: {e}"),
            Self::WriteExecute => write!(f, "host: região gravável e executável observada"),
            Self::ExecutableStack => write!(f, "host: pilha executável observada"),
        }
    }
}

/// Lê `path` e executa [`call_image`] sobre seus bytes.
pub fn call(
    path: &Path,
    symbol: &str,
    invocation: Invocation<'_>,
    out: &mut impl Write,
) -> Result<i64, RunnerError> {
    invocation.check().map_err(RunnerError::Arity)?;
    let bytes = input::read_limited(path)?;
    execute_checked(
        &path.display().to_string(),
        path.parent(),
        &bytes,
        symbol,
        invocation,
        out,
    )
}

/// Valida a imagem ELF em `bytes`, carrega, chama `symbol` com a assinatura
/// de `invocation`, libera os mapeamentos e relata cada etapa. `source`
/// identifica a origem dos bytes no relatório.
///
/// O SHA-256 relatado é o de `bytes`, que são os mesmos validados e
/// copiados para os mapeamentos.
pub fn call_image(
    source: &str,
    bytes: &[u8],
    symbol: &str,
    invocation: Invocation<'_>,
    out: &mut impl Write,
) -> Result<i64, RunnerError> {
    invocation.check().map_err(RunnerError::Arity)?;
    if bytes.len() as u64 > MAX_FILE_SIZE {
        return Err(RunnerError::TooLarge(bytes.len() as u64));
    }
    execute_checked(source, None, bytes, symbol, invocation, out)
}

// Both public entries check arity first. The file entry also bounds the
// actual read, while call_image checks the supplied slice. The separate
// guard at the FFI boundary still applies to every caller of LoadedImage.
fn execute_checked(
    source: &str,
    directory: Option<&Path>,
    bytes: &[u8],
    symbol: &str,
    invocation: Invocation<'_>,
    out: &mut impl Write,
) -> Result<i64, RunnerError> {
    writeln!(out, "arquivo: {source} ({} bytes)", bytes.len()).ok();
    writeln!(out, "sha256: {}", sha256_hex(bytes)).ok();

    let image = ElfImage::parse(bytes).map_err(RunnerError::Elf)?;
    report::image(out, &image);

    let function = image.find_function(symbol).map_err(RunnerError::Elf)?;
    writeln!(
        out,
        "símbolo: {} em {:#x} ({} bytes)",
        function.name(),
        function.value(),
        function.size()
    )
    .ok();
    writeln!(out, "assinatura: {}", invocation.declaration(symbol)).ok();

    let provider_bytes = image
        .needed()
        .map(|name| input::read_provider(directory, name, out))
        .transpose()?;
    let provider = provider_bytes
        .as_deref()
        .map(ElfImage::parse)
        .transpose()
        .map_err(|e| {
            RunnerError::Dependency(format!("{}: {e}", image.needed().unwrap_or_default()))
        })?;
    let loaded = LoadedImage::load(&image, provider.as_ref()).map_err(RunnerError::Load)?;
    // Regiões de código publicadas por MAP_JIT (AET-093), no provedor e na imagem.
    let mut jit = 0;
    if let Some(dep) = loaded.dependency() {
        writeln!(out, "provedor | mapeamento: {} bytes", dep.len()).ok();
        for region in dep.regions().map_err(RunnerError::Regions)? {
            jit += usize::from(region.jit);
            // A proteção efetiva por thread é a observável pelo convidado. Uma
            // região `rwx` sem mecanismo reconhecido viola W^X e é recusada.
            if region.effective_protection().violates_wx() {
                return Err(RunnerError::WriteExecute);
            }
            writeln!(out, "provedor |   {region}").ok();
        }
    }
    report::relocations(out, &image, &loaded);
    let regions = loaded.regions().map_err(RunnerError::Regions)?;
    report::regions(out, &regions);
    // A verificação é sobre a proteção efetiva por thread, que é a observável
    // pelo convidado. Nenhuma região é gravável e executável nesse nível.
    if regions
        .iter()
        .any(|r| r.effective_protection().violates_wx())
    {
        return Err(RunnerError::WriteExecute);
    }
    writeln!(out, "W^X: nenhuma região gravável e executável").ok();
    jit += regions.iter().filter(|r| r.jit).count();
    report::jit_regions(out, jit);

    // A chamada roda nesta thread, nesta pilha.
    let marker = 0u8;
    let stack =
        memory::protection_at(std::ptr::addr_of!(marker) as usize).map_err(RunnerError::Regions)?;
    let protection = stack
        .ok_or_else(|| RunnerError::Regions(io::Error::other("proteção da pilha indisponível")))?;
    writeln!(out, "pilha: {protection}").ok();
    if protection.execute {
        return Err(RunnerError::ExecutableStack);
    }

    let (argc, argv, envp) = crate::platforms::process::arguments();
    // SAFETY: os inicializadores vêm de arrays validados no parse e rodam
    // sob o mesmo contrato da chamada abaixo, depois da relocação e de RELRO.
    let (own, dependency) = unsafe { loaded.initialize(ProcessArguments { argc, argv, envp }) };
    if dependency > 0 {
        writeln!(out, "provedor | inicializadores: {dependency}").ok();
    }
    if own > 0 {
        writeln!(out, "inicializadores: {own}").ok();
    }

    writeln!(out, "chamada: {}", invocation.render(symbol)).ok();
    out.flush().ok();
    // SAFETY: a CLI documenta a assinatura de cada comando (`call` usa
    // `int64_t f(int64_t...)`; `probe` usa `int32_t aether_probe(void)`);
    // na prova de ABI o chamador fornece a assinatura mista e um callback
    // inteiro válido durante toda a invocação. Quem escolhe o símbolo e a
    // biblioteca assume o contrato da assinatura. As fixtures
    // do primeiro marco o cumprem e não usam TLS, syscalls nem `x18`. O
    // processo filho contém falhas como sinais fatais. Seu código mantém os
    // acessos do host.
    let result = unsafe { loaded.call(&function, invocation) }.map_err(RunnerError::Arity)?;
    writeln!(out, "retorno: {result}").ok();
    out.flush().ok();

    // SAFETY: mesmo contrato dos inicializadores, que já rodaram.
    let (own, dependency) = unsafe { loaded.finalize() };
    if own > 0 {
        writeln!(out, "finalizadores: {own}").ok();
    }
    if dependency > 0 {
        writeln!(out, "provedor | finalizadores: {dependency}").ok();
    }

    let (released, provider_size) = loaded.release().map_err(RunnerError::Load)?;
    report::released(out, released, provider_size);
    Ok(result)
}
