//! Leitura e admissão de ELF Android ARM64 no recorte do primeiro marco.
//!
//! Todo o arquivo é validado aqui, em Rust seguro, antes de qualquer
//! mapeamento. O recorte admite somente bibliotecas ELF64 AArch64 `ET_DYN`
//! com páginas de 16 KiB, RELRO, RELATIVE e ABS64 para funções globais.
//! A primeira importação admite um provedor folha ao lado do consumidor.
//!
//! Os tipos validados ([`LoadSegment`], [`Relocation`], [`Relro`] e
//! [`Symbol`]) só são construídos aqui e não têm campos públicos: quem os
//! recebe pode lê-los, mas não criar nem alterar valores fora das invariantes
//! conferidas na admissão.

use std::fmt;

use crate::core::constants::units::{KIB, MIB};

mod aligned;
mod dynamic;
mod error;
mod headers;
mod relocations;
mod symbols;

pub(crate) use aligned::{aligned_copy, built_for_4k};
pub use error::{ElfError, ErrorKind};
use error::{format_err, unsupported};
pub use relocations::{AddressPlace, Relocation, RelocationSource, Relro};
pub use symbols::Symbol;

/// Granularidade de página do contrato Android adotado (ADR 006).
pub const PAGE_SIZE: u64 = 16 * KIB;

/// Maior arquivo ELF lido. Limita a memória gasta antes da validação.
pub const MAX_FILE_SIZE: u64 = 64 * MIB;

/// Endereços virtuais admitidos: todo `PT_LOAD` termina até este limite
/// (exclusivo), o que também evita overflow nas contas de endereço.
pub const MAX_VADDR_END: u64 = 64 * MIB;

/// Maior extensão mapeada, da primeira à última página da imagem: o
/// tamanho da reserva de endereços.
pub const MAX_IMAGE_SPAN: u64 = 64 * MIB;

/// Classificação de compatibilidade de uma biblioteca ELF64 AArch64 em host de
/// 16 KiB (AET-061 / ADR 109).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LibraryCompatibility {
    /// Alinhada nativamente a 16 KiB (perfil M00).
    Native16k(usize),
    /// Alinhada a 4 KiB mas sem conflito W^X em páginas de 16 KiB (ex.: `PT_GNU_RELRO`
    /// separa `PF_X` dos dados graváveis mutáveis).
    Compat4kWxSafe {
        strict_reason: String,
        segments: usize,
        relro: Option<(u64, u64)>,
    },
    /// Alinhada a 4 KiB com conflito W^X na mesma página de 16 KiB; recusada para
    /// preservar W^X.
    Compat4kWxConflict {
        strict_reason: String,
        conflict_reason: String,
    },
}

/// Classifica uma biblioteca nativa `arm64-v8a` distinguindo 16 KiB nativo,
/// 4 KiB compatível com W^X via `PT_GNU_RELRO` e 4 KiB com conflito W^X.
pub(crate) fn inspect_library_compatibility(
    bytes: &[u8],
) -> Result<LibraryCompatibility, ElfError> {
    let scanners = headers::exec_scanners(bytes, bytes.len() as u64);
    let mut active = scanners;
    for s in &mut active {
        s.push(0, bytes);
    }
    let hits: Vec<Option<u64>> = active.into_iter().map(|s| s.found).collect();
    inspect_library_compatibility_streamed(bytes, bytes.len() as u64, &hits)
}

/// Byte offset immediately past the ELF64 program header table, when `prefix`
/// holds a valid ELF64 little-endian header shape.
pub(crate) fn header_table_end(prefix: &[u8]) -> Option<usize> {
    headers::header_table_end(prefix)
}

/// Streaming validator for one `arm64-v8a` ELF64 library: accepts chunks from
/// offset 0 while keeping at most 64 KiB of prefix for headers and scanning
/// every executable `PT_LOAD` for ShadowCallStack in O(1) memory (AET-206).
pub(crate) struct LibraryCompatStream {
    total_len: u64,
    stream_off: u64,
    prefix: Vec<u8>,
    prefix_limit: usize,
    scanners: Option<Vec<headers::ScsScanner>>,
    pub(crate) needs_full: bool,
}

impl LibraryCompatStream {
    pub(crate) fn new(total_len: u64) -> Self {
        const PREFIX_LIMIT: usize = 64 * KIB as usize;
        Self {
            total_len,
            stream_off: 0,
            prefix: Vec::with_capacity(usize::try_from(total_len).unwrap_or(PREFIX_LIMIT).min(PREFIX_LIMIT)),
            prefix_limit: PREFIX_LIMIT,
            scanners: None,
            needs_full: false,
        }
    }

    pub(crate) fn push(&mut self, chunk: &[u8]) {
        if self.needs_full {
            self.stream_off += chunk.len() as u64;
            return;
        }
        if self.scanners.is_none() && self.prefix.len() < self.prefix_limit {
            let take = (self.prefix_limit - self.prefix.len()).min(chunk.len());
            self.prefix.extend_from_slice(&chunk[..take]);
            if let Some(end) = headers::header_table_end(&self.prefix) {
                if end > self.prefix_limit && (end as u64) <= self.total_len {
                    self.needs_full = true;
                    self.stream_off += chunk.len() as u64;
                    return;
                }
                if end <= self.prefix.len() {
                    let mut scanners = headers::exec_scanners(&self.prefix, self.total_len);
                    for s in &mut scanners {
                        s.push(0, &self.prefix);
                        if chunk.len() > take {
                            s.push(self.stream_off + take as u64, &chunk[take..]);
                        }
                    }
                    self.scanners = Some(scanners);
                    self.stream_off += chunk.len() as u64;
                    return;
                }
            }
        }
        if let Some(scanners) = &mut self.scanners {
            for s in scanners {
                s.push(self.stream_off, chunk);
            }
        }
        self.stream_off += chunk.len() as u64;
    }

    pub(crate) fn finish(self) -> Result<LibraryCompatibility, ElfError> {
        let hits: Vec<Option<u64>> = self
            .scanners
            .unwrap_or_default()
            .into_iter()
            .map(|s| s.found)
            .collect();
        inspect_library_compatibility_streamed(&self.prefix, self.total_len, &hits)
    }
}

fn inspect_library_compatibility_streamed(
    prefix: &[u8],
    total_len: u64,
    scs_hits: &[Option<u64>],
) -> Result<LibraryCompatibility, ElfError> {
    match headers::parse_with_scs(prefix, total_len, scs_hits) {
        Ok(h) => Ok(LibraryCompatibility::Native16k(h.segments.len())),
        Err(err) if err.kind == ErrorKind::Alignment => {
            match headers::parse_compat_4k_with_scs(prefix, total_len, scs_hits) {
                Ok(h) => Ok(LibraryCompatibility::Compat4kWxSafe {
                    strict_reason: err.to_string(),
                    segments: h.segments.len(),
                    relro: h.relro,
                }),
                Err(conflict) if conflict.kind == ErrorKind::Alignment => {
                    Ok(LibraryCompatibility::Compat4kWxConflict {
                        strict_reason: err.to_string(),
                        conflict_reason: conflict.message,
                    })
                }
                Err(other) => Err(other),
            }
        }
        Err(other) => Err(other),
    }
}

/// Faixa de arquivo de um `PT_LOAD` executável. Um linker pode juntar tabelas
/// e `.rodata` ao código no mesmo segmento. `data` são os bytes iniciais, em
/// páginas inteiras, sem nenhuma seção executável. O host só os publica para
/// leitura: um cabeçalho de seção errado retira execução e nunca acrescenta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodeRange {
    pub offset: u64,
    pub size: u64,
    pub data: u64,
}

/// `PT_LOAD` executáveis de uma biblioteca, com os cabeçalhos validados como
/// em [`check_library_headers`]: 16 KiB e W^X. O código continua sujeito à
/// reescrita do host ao mapear.
pub(crate) fn executable_ranges(bytes: &[u8]) -> Result<Vec<CodeRange>, ElfError> {
    let headers = headers::parse(bytes, false)?;
    let sections = headers::executable_sections(bytes);
    Ok(headers
        .segments
        .iter()
        .filter(|segment| segment.flags.execute)
        .map(|segment| {
            let (offset, size) = (segment.offset, segment.filesz);
            // Without a usable section inside the segment, all of it is code.
            let data = sections
                .iter()
                .filter(|section| section.start >= offset && section.start < offset + size)
                .map(|section| section.start)
                .min()
                .map_or(0, |first| {
                    (first / PAGE_SIZE * PAGE_SIZE).saturating_sub(offset)
                });
            CodeRange { offset, size, data }
        })
        .collect())
}

/// Permissões pedidas por um `PT_LOAD`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SegmentFlags {
    pub read: bool,
    pub write: bool,
    pub execute: bool,
}

impl fmt::Display for SegmentFlags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(crate::shared::protection_display::text(
            self.read,
            self.write,
            self.execute,
        ))
    }
}

/// Um `PT_LOAD` validado: bytes de arquivo dentro do arquivo, `filesz <=
/// memsz`, fim até [`MAX_VADDR_END`], alinhamento de 16 KiB e W^X.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadSegment {
    vaddr: u64,
    memsz: u64,
    offset: u64,
    filesz: u64,
    align: u64,
    flags: SegmentFlags,
}

/// Visita páginas em ordem crescente após a admissão dos PT_LOAD.
/// Tanto aligned_copy como o loader compatível recebem de parse_compat_4k
/// segmentos não vazios e sem sobreposição, em ordem crescente, conforme
/// headers::admission::validate_load_impl. O limite MAX_VADDR_END garante
/// que a página seguinte é representável.
/// Segmentos disjuntos estão em ordem de início e fim. Um segmento que
/// atravessa a página continua no cursor até a próxima chamada.
pub(super) fn page_segments<'a>(remaining: &mut &'a [LoadSegment], at: u64) -> &'a [LoadSegment] {
    while remaining.first().is_some_and(|s| s.end() <= at) {
        *remaining = &remaining[1..];
    }
    let end = at + PAGE_SIZE;
    let count = remaining.iter().take_while(|s| s.vaddr < end).count();
    &remaining[..count]
}

impl LoadSegment {
    pub fn vaddr(&self) -> u64 {
        self.vaddr
    }

    /// Fim exclusivo do segmento na memória.
    pub fn end(&self) -> u64 {
        // Sem overflow: `validate_load` limitou o fim a MAX_VADDR_END.
        self.vaddr + self.memsz
    }

    pub fn memsz(&self) -> u64 {
        self.memsz
    }

    pub fn offset(&self) -> u64 {
        self.offset
    }

    pub fn filesz(&self) -> u64 {
        self.filesz
    }

    pub fn align(&self) -> u64 {
        self.align
    }

    pub fn flags(&self) -> SegmentFlags {
        self.flags
    }

    /// Intervalo de páginas de 16 KiB coberto pelo segmento.
    pub fn page_range(&self) -> (u64, u64) {
        (align_down(self.vaddr), align_up(self.end()))
    }

    fn contains_file_range(&self, vaddr: u64, len: u64) -> bool {
        vaddr >= self.vaddr
            && vaddr
                .checked_add(len)
                .is_some_and(|end| end <= self.vaddr + self.filesz)
    }
}

#[derive(Clone, Copy, Debug)]
struct DynamicTables {
    symtab: u64,
    strtab: u64,
    strsz: u64,
    gnu_hash: u64,
}

/// Layout inicial de um PIE da prova, antes da atuação do linker convidado.
pub(crate) struct ProcessImage<'a> {
    pub bytes: &'a [u8],
    pub segments: Vec<LoadSegment>,
    pub interpreter: Option<&'a str>,
    pub entry: usize,
    pub phdr: usize,
    pub phnum: u16,
    pub relro: Option<Relro>,
}

impl<'a> ProcessImage<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, ElfError> {
        let h = headers::parse(bytes, true)?;
        if h.segments[0].vaddr != 0
            || h.segments[0].offset != 0
            || !h.segments[0].contains_file_range(0, 64)
        {
            return Err(unsupported("PIE requer cabeçalho na base de carga"));
        }
        if h.entry % 4 != 0
            || !h
                .segments
                .iter()
                .any(|s| s.flags.execute && s.contains_file_range(h.entry, 4))
        {
            return Err(format_err("e_entry fora de código ARM64 alinhado"));
        }
        let end = h.phoff + u64::from(h.phnum) * 56;
        let segment = h
            .segments
            .iter()
            .find(|s| s.flags.read && s.offset <= h.phoff && end <= s.offset + s.filesz)
            .ok_or_else(|| format_err("tabela de program headers fora dos segmentos carregados"))?;
        let phdr = (segment.vaddr + (h.phoff - segment.offset)) as usize;
        let interpreter = h
            .interpreter
            .map(|r| {
                std::ffi::CStr::from_bytes_with_nul(&bytes[r])
                    .ok()
                    .and_then(|c| c.to_str().ok())
                    .filter(|s| s.starts_with('/'))
                    .ok_or_else(|| format_err("caminho PT_INTERP inválido"))
            })
            .transpose()?;
        let relro = relocations::validate_relro(h.relro, &h.segments)?;
        Ok(Self {
            relro,
            bytes,
            segments: h.segments,
            interpreter,
            entry: h.entry as usize,
            phdr,
            phnum: h.phnum,
        })
    }
}

/// ELF admitido no recorte. Os segmentos estão em ordem crescente de
/// endereço e não compartilham páginas de 16 KiB.
#[derive(Debug)]
pub struct ElfImage<'a> {
    bytes: &'a [u8],
    segments: Vec<LoadSegment>,
    tables: DynamicTables,
    soname: Option<String>,
    needed: Option<String>,
    versioned_symbols: bool,
    relocations: Vec<Relocation>,
    relro: Option<Relro>,
    executable_stack_requested: bool,
    initializers: Vec<u64>,
    finalizers: Vec<u64>,
    compat_4k: bool,
}

impl<'a> ElfImage<'a> {
    /// Valida o arquivo inteiro: cabeçalho, segmentos, `PT_GNU_RELRO`,
    /// seção dinâmica e relocações (recorte estrito de 16 KiB — baseline M00).
    pub fn parse(bytes: &'a [u8]) -> Result<Self, ElfError> {
        let headers = headers::parse(bytes, false)?;
        Self::from_headers(bytes, headers, false)
    }

    /// Valida uma biblioteca ELF64 AArch64 em modo compatível de 4 KiB sob W^X
    /// estrito (AET-061 / ADR 109). Aceita tanto 16 KiB nativo quanto 4 KiB cujo
    /// layout não mistura `PF_X` e `PF_W` mutável fora de `PT_GNU_RELRO` na
    /// mesma página de 16 KiB.
    #[allow(dead_code)]
    pub fn parse_compat_4k(bytes: &'a [u8]) -> Result<Self, ElfError> {
        match headers::parse(bytes, false) {
            Ok(h) => Self::from_headers(bytes, h, false),
            Err(err) if err.kind == ErrorKind::Alignment => {
                let h = headers::parse_compat_4k(bytes)?;
                Self::from_headers(bytes, h, true)
            }
            Err(err) => Err(err),
        }
    }

    pub fn is_compat_4k(&self) -> bool {
        self.compat_4k
    }

    fn from_headers(
        bytes: &'a [u8],
        headers: headers::ProgramHeaders,
        compat_4k: bool,
    ) -> Result<Self, ElfError> {
        let dynamic = headers
            .dynamic
            .ok_or_else(|| unsupported("sem PT_DYNAMIC"))?;
        let relro = relocations::validate_relro(headers.relro, &headers.segments)?;
        let mut image = ElfImage {
            bytes,
            compat_4k,
            segments: headers.segments,
            tables: DynamicTables {
                symtab: 0,
                strtab: 0,
                strsz: 0,
                gnu_hash: 0,
            },
            soname: None,
            needed: None,
            versioned_symbols: false,
            relocations: Vec::new(),
            relro,
            executable_stack_requested: headers.executable_stack_requested,
            initializers: Vec::new(),
            finalizers: Vec::new(),
        };
        image.parse_dynamic(dynamic)?;
        Ok(image)
    }

    pub fn segments(&self) -> &[LoadSegment] {
        &self.segments
    }

    /// Relocações relativas validadas, na ordem da tabela.
    pub fn relocations(&self) -> &[Relocation] {
        &self.relocations
    }

    /// Região RELRO validada, se houver.
    pub fn relro(&self) -> Option<&Relro> {
        self.relro.as_ref()
    }

    /// `PT_GNU_STACK` pediu pilha executável. O pedido é aceito e ignorado,
    /// como no linker do Android, que não consulta `PT_GNU_STACK` ao
    /// carregar bibliotecas: a pilha continua sem execução.
    pub fn executable_stack_requested(&self) -> bool {
        self.executable_stack_requested
    }

    pub fn soname(&self) -> Option<&str> {
        self.soname.as_deref()
    }

    pub fn needed(&self) -> Option<&str> {
        self.needed.as_deref()
    }

    /// Endereços ELF das funções de `DT_INIT_ARRAY`, na ordem do array.
    pub fn initializers(&self) -> &[u64] {
        &self.initializers
    }

    /// Endereços ELF das funções de `DT_FINI_ARRAY`, na ordem do array. O
    /// encerramento as chama na ordem inversa.
    pub fn finalizers(&self) -> &[u64] {
        &self.finalizers
    }

    pub fn versioned_symbols(&self) -> bool {
        self.versioned_symbols
    }

    pub(super) fn bytes(&self) -> &[u8] {
        self.bytes
    }

    /// Primeira e última página ocupadas pela imagem.
    pub fn page_span(&self) -> (u64, u64) {
        let first = self.segments.first().map_or(0, |s| s.page_range().0);
        let last = self.segments.last().map_or(0, |s| s.page_range().1);
        (first, last)
    }

    /// Lê `len` bytes do endereço virtual `vaddr`, que precisam estar
    /// inteiros nos bytes de arquivo de um único `PT_LOAD`.
    fn read_vaddr(&self, vaddr: u64, len: u64) -> Result<&'a [u8], ElfError> {
        let segment = self
            .segments
            .iter()
            .find(|s| s.contains_file_range(vaddr, len))
            .ok_or_else(|| format_err(format!("endereço {vaddr:#x}+{len:#x} fora do arquivo")))?;
        let start = (segment.offset + (vaddr - segment.vaddr)) as usize;
        Ok(&self.bytes[start..start + len as usize])
    }
}

pub fn align_down(value: u64) -> u64 {
    value & !(PAGE_SIZE - 1)
}

pub fn align_up(value: u64) -> u64 {
    value.next_multiple_of(PAGE_SIZE)
}

#[cfg(test)]
mod prefix_tests {
    use super::*;

    fn minimal_elf(total_len: usize, align: u64, filesz: u64) -> Vec<u8> {
        let mut buf = vec![0u8; total_len];
        buf[0..4].copy_from_slice(b"\x7fELF");
        buf[4] = 2; // ELF64
        buf[5] = 1; // little endian
        buf[6] = 1; // EV_CURRENT
        buf[16..18].copy_from_slice(&3u16.to_le_bytes()); // ET_DYN
        buf[18..20].copy_from_slice(&183u16.to_le_bytes()); // EM_AARCH64
        buf[20..24].copy_from_slice(&1u32.to_le_bytes()); // EV_CURRENT
        buf[32..40].copy_from_slice(&64u64.to_le_bytes()); // e_phoff
        buf[52..54].copy_from_slice(&64u16.to_le_bytes()); // e_ehsize
        buf[54..56].copy_from_slice(&56u16.to_le_bytes()); // e_phentsize
        buf[56..58].copy_from_slice(&1u16.to_le_bytes()); // e_phnum
        // Single PT_LOAD (PF_R | PF_X)
        let ph = &mut buf[64..120];
        ph[0..4].copy_from_slice(&1u32.to_le_bytes()); // PT_LOAD
        ph[4..8].copy_from_slice(&5u32.to_le_bytes()); // PF_R | PF_X
        ph[8..16].copy_from_slice(&0u64.to_le_bytes()); // p_offset
        ph[16..24].copy_from_slice(&0u64.to_le_bytes()); // p_vaddr
        ph[32..40].copy_from_slice(&filesz.to_le_bytes()); // p_filesz
        ph[40..48].copy_from_slice(&filesz.to_le_bytes()); // p_memsz
        ph[48..56].copy_from_slice(&align.to_le_bytes()); // p_align
        buf
    }

    #[test]
    fn streaming_compatibility_matches_full_and_catches_cross_chunk_scs() {
        let mut full = minimal_elf(32768, 16384, 32768);
        let mut stream = LibraryCompatStream::new(full.len() as u64);
        for chunk in full.chunks(100) {
            stream.push(chunk);
        }
        assert_eq!(header_table_end(&full[..120]), Some(120));
        assert_eq!(
            stream.finish().unwrap(),
            inspect_library_compatibility(&full).unwrap()
        );
        // Truncated total_len must fail.
        let mut bad = LibraryCompatStream::new(16384);
        bad.push(&full[..120]);
        assert!(bad.finish().is_err());
        // ShadowCallStack opcode split across a chunk boundary must still be refused!
        full[200..204].copy_from_slice(&0xf800_865eu32.to_le_bytes());
        let mut scs = LibraryCompatStream::new(full.len() as u64);
        scs.push(&full[..202]);
        scs.push(&full[202..]);
        assert!(scs.finish().unwrap_err().message.contains("ShadowCallStack"));
        assert!(inspect_library_compatibility(&full)
            .unwrap_err()
            .message
            .contains("ShadowCallStack"));
    }
}
