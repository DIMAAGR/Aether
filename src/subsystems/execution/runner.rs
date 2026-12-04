//! Papel do processo filho: validar, carregar, chamar e relatar.
//!
//! O relatório vai para `stdout`, uma linha por etapa, para que o pai
//! preserve o que aconteceu antes de uma eventual falha do código convidado.

use std::fmt;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;

use super::abi::{ArityError, Invocation};
use super::elf::{AddressPlace, ElfError, ElfImage, MAX_FILE_SIZE};
use super::loader::{LoadError, LoadedImage};
use crate::core::foundation::FailureClass;
use crate::platform::memory;
use crate::shared::algorithms::digest::sha256_hex;

/// Relocações listadas uma a uma no relatório; as demais são contadas.
const MAX_LISTED_RELOCATIONS: usize = 16;

#[derive(Debug)]
pub enum RunnerError {
    Read(io::Error),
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
            Self::Read(_) | Self::TooLarge(_) | Self::Elf(_) | Self::Arity(_) => {
                FailureClass::Rejected
            }
            Self::Load(_) | Self::Regions(_) | Self::WriteExecute | Self::ExecutableStack => {
                FailureClass::Host
            }
        }
    }
}

impl fmt::Display for RunnerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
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
    let bytes = read_limited(path)?;
    call_image(&path.display().to_string(), &bytes, symbol, invocation, out)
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
    writeln!(out, "arquivo: {source} ({} bytes)", bytes.len()).ok();
    writeln!(out, "sha256: {}", sha256_hex(bytes)).ok();

    let image = ElfImage::parse(bytes).map_err(RunnerError::Elf)?;
    writeln!(
        out,
        "ELF: ELF64 AArch64 ET_DYN, SONAME {}",
        image.soname().unwrap_or("(ausente)")
    )
    .ok();
    for s in image.segments() {
        // A parte além de `p_filesz` (BSS) é zerada pelo loader.
        let zeroed = match s.memsz() - s.filesz() {
            0 => String::new(),
            bss => format!(", arquivo {:#x}, zerados {bss:#x}", s.filesz()),
        };
        writeln!(
            out,
            "PT_LOAD {:#07x}..{:#07x} {} offset {:#x} align {:#x}{zeroed}",
            s.vaddr(),
            s.end(),
            s.flags(),
            s.offset(),
            s.align()
        )
        .ok();
    }

    if let Some(relro) = image.relro() {
        let (start, end) = relro.page_range();
        writeln!(
            out,
            "PT_GNU_RELRO {:#07x}..{:#07x}, páginas {start:#07x}..{end:#07x}",
            relro.vaddr(),
            relro.end()
        )
        .ok();
    }
    if image.executable_stack_requested() {
        writeln!(
            out,
            "PT_GNU_STACK: pilha executável pedida; ignorada, como no linker do Android"
        )
        .ok();
    }
    if !image.relocations().is_empty() {
        writeln!(
            out,
            "relocações: {} R_AARCH64_RELATIVE",
            image.relocations().len()
        )
        .ok();
    }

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

    let loaded = LoadedImage::load(&image).map_err(RunnerError::Load)?;
    writeln!(
        out,
        "mapeamento: {} bytes em {:#x}",
        loaded.len(),
        loaded.base()
    )
    .ok();
    let (first_page, _) = image.page_span();
    for relocation in image.relocations().iter().take(MAX_LISTED_RELOCATIONS) {
        // Distância do addend à base, com sinal: cabe em i128 sem overflow.
        let delta = relocation.addend() as i128 - first_page as i128;
        let sign = if delta < 0 { '-' } else { '+' };
        let place = match relocation.place() {
            AddressPlace::Segment => "",
            AddressPlace::SegmentEnd => " (fim exclusivo de segmento)",
            AddressPlace::ReservationEnd => " (fim exclusivo da reserva)",
            AddressPlace::Reservation => " (fora dos segmentos, dentro da imagem)",
            AddressPlace::Outside => " (fora da imagem)",
        };
        writeln!(
            out,
            "  +{:#07x} = base {sign} {:#x} = {:#x}{place}",
            relocation.offset() - first_page,
            delta.unsigned_abs(),
            loaded.relocated_value(relocation)
        )
        .ok();
    }
    if let Some(hidden) = image
        .relocations()
        .len()
        .checked_sub(MAX_LISTED_RELOCATIONS)
        .filter(|&n| n > 0)
    {
        writeln!(out, "  … e mais {hidden} relocações").ok();
    }
    if let Some(relro) = image.relro() {
        let (start, end) = relro.page_range();
        writeln!(
            out,
            "RELRO: +{:#07x}..+{:#07x} rw- durante a relocação, r-- depois",
            start - first_page,
            end - first_page
        )
        .ok();
    }
    let regions = loaded.regions().map_err(RunnerError::Regions)?;
    for region in &regions {
        writeln!(
            out,
            "  +{:#07x}..+{:#07x} {}",
            region.range.start, region.range.end, region.protection
        )
        .ok();
    }
    if regions.iter().any(|r| r.protection.violates_wx()) {
        return Err(RunnerError::WriteExecute);
    }
    writeln!(out, "W^X: nenhuma região gravável e executável").ok();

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

    writeln!(out, "chamada: {}", invocation.render(symbol)).ok();
    out.flush().ok();
    // SAFETY: a CLI documenta a assinatura de cada comando (`call` usa
    // `int64_t f(int64_t...)`; `probe` usa `int32_t aether_probe(void)`);
    // quem escolhe a biblioteca e o símbolo assume esse contrato. As fixtures
    // do primeiro marco o cumprem e não usam TLS, syscalls nem `x18`. O
    // processo filho contém falhas como sinais fatais. Seu código mantém os
    // acessos do host.
    let result = unsafe { loaded.call(&function, invocation) }.map_err(RunnerError::Arity)?;
    writeln!(out, "retorno: {result}").ok();

    let released = loaded.release().map_err(RunnerError::Load)?;
    writeln!(
        out,
        "mapeamentos liberados: {released} bytes, nenhuma região restante no intervalo"
    )
    .ok();
    Ok(result)
}

fn read_limited(path: &Path) -> Result<Vec<u8>, RunnerError> {
    let file = File::open(path).map_err(RunnerError::Read)?;
    let size = file.metadata().map_err(RunnerError::Read)?.len();
    if size > MAX_FILE_SIZE {
        return Err(RunnerError::TooLarge(size));
    }
    let mut bytes = Vec::with_capacity(size as usize);
    file.take(MAX_FILE_SIZE + 1)
        .read_to_end(&mut bytes)
        .map_err(RunnerError::Read)?;
    if bytes.len() as u64 > MAX_FILE_SIZE {
        return Err(RunnerError::TooLarge(bytes.len() as u64));
    }
    Ok(bytes)
}
