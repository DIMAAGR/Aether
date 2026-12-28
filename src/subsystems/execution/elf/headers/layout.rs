//! Decode ELF64 once per pass for both the streaming scanner and admission.
//! Keep prefix sizing independent of ABI checks and of the bytes still in flight.
use super::{admission::validate_load_impl, verify_16k_wx_separation};
use crate::core::constants::units::{KIB, MIB};
use crate::shared::codecs::binary::little_endian::{u16_at, u32_at, u64_at};

use super::super::error::{format_err, unsupported};
use super::super::{ElfError, ErrorKind, LoadSegment, MAX_IMAGE_SPAN, PAGE_SIZE, SegmentFlags};

pub(super) const EHDR_SIZE: usize = 64;
pub(super) const PHDR_SIZE: usize = 56;
const MAX_PHDRS: u16 = 64;

pub(super) const EM_AARCH64: u16 = 183;
pub(super) const ET_DYN: u16 = 3;
const ELFOSABI_SYSV: u8 = 0;
const ELFOSABI_LINUX: u8 = 3;

pub(in super::super) const PT_NULL: u32 = 0;
pub(in super::super) const PT_LOAD: u32 = 1;
const PT_DYNAMIC: u32 = 2;
pub(super) const PT_INTERP: u32 = 3;
const PT_NOTE: u32 = 4;
const PT_PHDR: u32 = 6;
const PT_TLS: u32 = 7;
const PT_GNU_EH_FRAME: u32 = 0x6474_e550;
const PT_GNU_STACK: u32 = 0x6474_e551;
pub(in super::super) const PT_GNU_RELRO: u32 = 0x6474_e552;
const PT_GNU_PROPERTY: u32 = 0x6474_e553;

pub(super) const PF_X: u32 = 1;
const PF_W: u32 = 2;
pub(super) const PF_R: u32 = 4;

struct TableShape {
    phoff: u64,
    phnum: u16,
}

impl TableShape {
    fn expected_sizes(bytes: &[u8]) -> bool {
        u16_at(bytes, 52) as usize == EHDR_SIZE && u16_at(bytes, 54) as usize == PHDR_SIZE
    }

    // Both callers already checked EHDR_SIZE. They intentionally report
    // out-of-profile counts differently (None versus a precise diagnostic).
    fn read(bytes: &[u8]) -> Self {
        Self {
            phoff: u64_at(bytes, 32),
            phnum: u16_at(bytes, 56),
        }
    }

    fn end(&self) -> Option<usize> {
        let size = u64::from(self.phnum) * PHDR_SIZE as u64;
        usize::try_from(self.phoff.checked_add(size)?).ok()
    }
}

struct Header<'a> {
    shape: TableShape,
    table: &'a [u8],
}

impl Header<'_> {
    fn rows(&self) -> impl Iterator<Item = &[u8]> {
        self.table.chunks_exact(PHDR_SIZE)
    }
}

fn parse_header(bytes: &[u8]) -> Result<Header<'_>, ElfError> {
    if bytes.len() < 4 || &bytes[..4] != b"\x7fELF" {
        return Err(format_err("assinatura ELF ausente"));
    }
    if bytes.len() < EHDR_SIZE {
        return Err(format_err(format!(
            "arquivo truncado: {} bytes, cabeçalho ELF64 exige {EHDR_SIZE}",
            bytes.len()
        )));
    }
    let abi = |message: String| ElfError::new(ErrorKind::Abi, message);
    match bytes[4] {
        2 => {}
        1 => return Err(abi("ELF32; o recorte exige ELF64".into())),
        other => return Err(format_err(format!("classe ELF inválida {other}"))),
    }
    match bytes[5] {
        1 => {}
        2 => return Err(abi("big endian; o recorte exige little endian".into())),
        other => return Err(format_err(format!("codificação de dados inválida {other}"))),
    }
    if bytes[6] != 1 || u32_at(bytes, 20) != 1 {
        return Err(format_err("versão ELF diferente de 1"));
    }
    if !matches!(bytes[7], ELFOSABI_SYSV | ELFOSABI_LINUX) {
        return Err(abi(format!("OS/ABI {} fora do recorte", bytes[7])));
    }
    let machine = u16_at(bytes, 18);
    if machine != EM_AARCH64 {
        return Err(abi(format!(
            "e_machine {machine} ({}); o recorte exige AArch64",
            machine_name(machine)
        )));
    }
    let kind = u16_at(bytes, 16);
    if kind != ET_DYN {
        return Err(abi(format!(
            "e_type {kind}; o recorte exige ET_DYN (biblioteca compartilhada)"
        )));
    }
    if !TableShape::expected_sizes(bytes) {
        return Err(format_err("tamanho de cabeçalho ELF64 inesperado"));
    }
    let shape = TableShape::read(bytes);
    let phnum = shape.phnum;
    if phnum == 0 {
        return Err(format_err("sem program headers"));
    }
    if phnum > MAX_PHDRS {
        return Err(unsupported(format!(
            "{phnum} program headers; máximo {MAX_PHDRS}"
        )));
    }
    let Some(end) = shape.end().filter(|&end| end <= bytes.len()) else {
        return Err(format_err(format!(
            "arquivo truncado: program headers terminam após os {} bytes do arquivo",
            bytes.len()
        )));
    };
    // A nonempty table ends after its start, so the checked end also
    // bounds the offset and its conversion to a slice index.
    let table = &bytes[shape.phoff as usize..end];
    Ok(Header { shape, table })
}

/// Faixas de arquivo das seções marcadas como executáveis. A tabela é opcional
/// em tempo de carga: ausente, truncada ou incoerente, não há seções.
pub(in super::super) fn executable_sections(bytes: &[u8]) -> Vec<std::ops::Range<u64>> {
    const SHDR_SIZE: usize = 64;
    const SHT_NOBITS: u32 = 8;
    const SHF_EXECINSTR: u64 = 4;
    if bytes.len() < EHDR_SIZE || u16_at(bytes, 58) as usize != SHDR_SIZE {
        return Vec::new();
    }
    let count = u16_at(bytes, 60) as usize;
    let Some(table) = usize::try_from(u64_at(bytes, 40))
        .ok()
        .and_then(|start| bytes.get(start..)?.get(..count * SHDR_SIZE))
    else {
        return Vec::new();
    };
    table
        .chunks_exact(SHDR_SIZE)
        .filter(|row| u32_at(row, 4) != SHT_NOBITS && u64_at(row, 8) & SHF_EXECINSTR != 0)
        .filter_map(|row| {
            let (start, size) = (u64_at(row, 24), u64_at(row, 32));
            let end = start.checked_add(size)?;
            (size != 0 && end <= bytes.len() as u64).then_some(start..end)
        })
        .collect()
}

/// Segmentos admitidos, `PT_DYNAMIC` e `PT_GNU_RELRO` (endereço e tamanho)
/// e o pedido de pilha executável de `PT_GNU_STACK`.
pub(in super::super) struct ProgramHeaders {
    pub segments: Vec<LoadSegment>,
    pub dynamic: Option<(u64, u64)>,
    pub relro: Option<(u64, u64)>,
    pub executable_stack_requested: bool,
    pub interpreter: Option<std::ops::Range<usize>>,
    pub entry: u64,
    pub phoff: u64,
    pub phnum: u16,
}

/// LibraryCompatStream needs a byte count even for a foreign machine or
/// incomplete table. Only parse_header may admit the table for iteration.
pub(in super::super) fn header_table_end(bytes: &[u8]) -> Option<usize> {
    if bytes.len() < EHDR_SIZE
        || &bytes[..4] != b"\x7fELF"
        || bytes[4] != 2
        || bytes[5] != 1
        || !TableShape::expected_sizes(bytes)
    {
        return None;
    }
    let shape = TableShape::read(bytes);
    if !(1..=MAX_PHDRS).contains(&shape.phnum) {
        return None;
    }
    shape.end()
}

/// Streaming detector for the NDK ShadowCallStack push/pop instruction pair
/// inside one executable `PT_LOAD`. Carries at most 3 trailing bytes across
/// chunk boundaries and records the exact first matching virtual address.
pub(crate) struct ScsScanner {
    offset: u64,
    end: u64,
    padding: u64,
    vaddr: u64,
    carry: [u8; 4],
    carry_len: usize,
    word_off: u64,
    pub(crate) found: Option<u64>,
}

impl ScsScanner {
    fn new(vaddr: u64, offset: u64, filesz: u64) -> Self {
        let padding = (4 - vaddr % 4) % 4;
        Self {
            offset,
            end: offset.saturating_add(filesz),
            padding,
            vaddr,
            carry: [0; 4],
            carry_len: 0,
            word_off: 0,
            found: None,
        }
    }

    pub(crate) fn push(&mut self, stream_off: u64, chunk: &[u8]) {
        if self.found.is_some() {
            return;
        }
        let code_start = self.offset.saturating_add(self.padding);
        let chunk_end = stream_off.saturating_add(chunk.len() as u64);
        let lo = stream_off.max(code_start);
        let hi = chunk_end.min(self.end);
        if lo >= hi {
            return;
        }
        let mut slice = &chunk[(lo - stream_off) as usize..(hi - stream_off) as usize];
        if self.carry_len > 0 {
            let need = (4 - self.carry_len).min(slice.len());
            self.carry[self.carry_len..self.carry_len + need].copy_from_slice(&slice[..need]);
            self.carry_len += need;
            slice = &slice[need..];
            if self.carry_len == 4 {
                let opcode = u32::from_le_bytes(self.carry);
                if matches!(opcode, 0xf800_865e | 0xf85f_8e5e) {
                    self.found = Some(self.vaddr + self.padding + self.word_off);
                    return;
                }
                self.carry_len = 0;
                self.word_off += 4;
            }
        }
        let mut chunks = slice.chunks_exact(4);
        for word in &mut chunks {
            let opcode = u32::from_le_bytes(word.try_into().expect("palavra de 4 bytes"));
            if matches!(opcode, 0xf800_865e | 0xf85f_8e5e) {
                self.found = Some(self.vaddr + self.padding + self.word_off);
                return;
            }
            self.word_off += 4;
        }
        let rem = chunks.remainder();
        if !rem.is_empty() {
            self.carry[..rem.len()].copy_from_slice(rem);
            self.carry_len = rem.len();
        }
    }
}

/// Builds streaming ShadowCallStack scanners for every executable `PT_LOAD`
/// whose file range fits within `total_len`, once `prefix` holds the full
/// program header table.
pub(in super::super) fn exec_scanners(prefix: &[u8], total_len: u64) -> Vec<ScsScanner> {
    let Ok(header) = parse_header(prefix) else {
        return Vec::new();
    };
    let mut scanners = Vec::new();
    for ph in header.rows() {
        let kind = u32_at(ph, 0);
        let flags = u32_at(ph, 4);
        if kind != PT_LOAD || flags & PF_X == 0 || flags & PF_R == 0 || flags & PF_W != 0 {
            continue;
        }
        let offset = u64_at(ph, 8);
        let vaddr = u64_at(ph, 16);
        let filesz = u64_at(ph, 32);
        if offset
            .checked_add(filesz)
            .is_some_and(|end| end <= total_len)
        {
            scanners.push(ScsScanner::new(vaddr, offset, filesz));
        }
    }
    scanners
}

pub(in super::super) fn parse(bytes: &[u8], process: bool) -> Result<ProgramHeaders, ElfError> {
    parse_with_granularity(bytes, bytes.len() as u64, process, PAGE_SIZE, None)
}

pub(in super::super) fn parse_with_scs(
    prefix: &[u8],
    total_len: u64,
    scs_hits: &[Option<u64>],
) -> Result<ProgramHeaders, ElfError> {
    parse_with_granularity(prefix, total_len, false, PAGE_SIZE, Some(scs_hits))
}

/// Admissão de compatibilidade para bibliotecas ELF64 AArch64 `ET_DYN` com
/// alinhamento de 4 KiB em host de 16 KiB (AET-061 / ADR 109).
///
/// Preserva W^X estrito: valida alinhamento de 4 KiB, ausência de `RWX` e de
/// `ShadowCallStack`, e exige que nenhuma página física de 16 KiB contenha ao
/// mesmo tempo código executável (`PF_X`) e dados graváveis mutáveis fora de
/// `PT_GNU_RELRO`.
pub(in super::super) fn parse_compat_4k(bytes: &[u8]) -> Result<ProgramHeaders, ElfError> {
    compat_4k(bytes, bytes.len() as u64, None)
}

pub(in super::super) fn parse_compat_4k_with_scs(
    prefix: &[u8],
    total_len: u64,
    scs_hits: &[Option<u64>],
) -> Result<ProgramHeaders, ElfError> {
    compat_4k(prefix, total_len, Some(scs_hits))
}

// Both entry points must enforce the same host-page W^X check after
// accepting smaller guest alignment, even with precomputed scanner hits.
fn compat_4k(
    prefix: &[u8],
    total_len: u64,
    scs_hits: Option<&[Option<u64>]>,
) -> Result<ProgramHeaders, ElfError> {
    let headers = parse_with_granularity(prefix, total_len, false, 4 * KIB, scs_hits)?;
    verify_16k_wx_separation(&headers.segments, headers.relro)?;
    Ok(headers)
}

fn parse_with_granularity(
    bytes: &[u8],
    total_len: u64,
    process: bool,
    granularity: u64,
    scs_hits: Option<&[Option<u64>]>,
) -> Result<ProgramHeaders, ElfError> {
    let header = parse_header(bytes)?;
    let mut segments: Vec<LoadSegment> = Vec::new();
    let mut dynamic = None;
    let mut interpreter = None;
    let mut relro = None;
    let mut executable_stack_requested = false;
    let mut empty_tls = false;
    let mut exec_idx = 0usize;

    for ph in header.rows() {
        let kind = u32_at(ph, 0);
        let flags = u32_at(ph, 4);
        let offset = u64_at(ph, 8);
        let vaddr = u64_at(ph, 16);
        let filesz = u64_at(ph, 32);
        let memsz = u64_at(ph, 40);
        let align = u64_at(ph, 48);

        match kind {
            PT_LOAD => {
                let segment = LoadSegment {
                    vaddr,
                    memsz,
                    offset,
                    filesz,
                    align,
                    flags: SegmentFlags {
                        read: flags & PF_R != 0,
                        write: flags & PF_W != 0,
                        execute: flags & PF_X != 0,
                    },
                };
                let hit = if segment.flags.execute && segment.flags.read && !segment.flags.write {
                    let h = scs_hits.map(|hits| hits.get(exec_idx).copied().flatten());
                    exec_idx += 1;
                    h
                } else {
                    None
                };
                validate_load_impl(
                    bytes,
                    total_len,
                    &segment,
                    segments.last(),
                    granularity,
                    hit,
                )?;
                segments.push(segment);
            }
            PT_DYNAMIC => {
                if dynamic.replace((vaddr, filesz)).is_some() {
                    return Err(format_err("mais de um PT_DYNAMIC"));
                }
            }
            // O linker do Android ignora `PT_GNU_STACK` em bibliotecas; o
            // Aether registra o pedido e também mantém a pilha sem execução.
            PT_GNU_STACK => executable_stack_requested = flags & PF_X != 0,
            PT_NULL | PT_NOTE | PT_PHDR | PT_GNU_EH_FRAME | PT_GNU_PROPERTY => {}
            PT_INTERP if process => {
                let end = offset
                    .checked_add(filesz)
                    .filter(|&n| n <= total_len)
                    .ok_or_else(|| format_err("PT_INTERP fora do arquivo"))?;
                if !(2..=256).contains(&filesz)
                    || interpreter.replace(offset as usize..end as usize).is_some()
                {
                    return Err(format_err(
                        "tamanho ou multiplicidade de PT_INTERP inválidos",
                    ));
                }
            }
            // An APK may carry a program among its libraries. The Android linker
            // ignores this header in `dlopen`, and no app starts a program here.
            PT_INTERP => {}
            // dalvikvm64 tem um cabeçalho TLS vazio que preserva o alinhamento
            // do PIE. O Bionic lê os program headers originais do AT_PHDR.
            PT_TLS if process && filesz == 0 && memsz == 0 && align.is_power_of_two() => {
                if empty_tls || offset > total_len {
                    return Err(format_err("PT_TLS vazio duplicado ou fora do arquivo"));
                }
                empty_tls = true;
            }
            PT_TLS => return Err(unsupported("TLS (PT_TLS)")),
            PT_GNU_RELRO => {
                if relro.replace((vaddr, memsz)).is_some() {
                    return Err(unsupported("mais de um PT_GNU_RELRO"));
                }
            }
            other => return Err(unsupported(format!("program header {other:#x}"))),
        }
    }

    let (Some(first), Some(last)) = (segments.first(), segments.last()) else {
        return Err(format_err("sem PT_LOAD"));
    };
    // Os segmentos estão em ordem e terminam até MAX_VADDR_END; a extensão
    // é conferida à parte porque é o tamanho da reserva.
    let span = last.page_range().1 - first.page_range().0;
    if span > MAX_IMAGE_SPAN {
        return Err(unsupported(format!(
            "imagem de {span:#x} bytes ultrapassa {} MiB",
            MAX_IMAGE_SPAN / MIB
        )));
    }
    Ok(ProgramHeaders {
        segments,
        dynamic,
        relro,
        executable_stack_requested,
        interpreter,
        entry: u64_at(bytes, 24),
        phoff: header.shape.phoff,
        phnum: header.shape.phnum,
    })
}

fn machine_name(machine: u16) -> &'static str {
    match machine {
        3 => "x86",
        40 => "ARM 32 bits",
        62 => "x86-64",
        183 => "AArch64",
        243 => "RISC-V",
        _ => "outra",
    }
}
