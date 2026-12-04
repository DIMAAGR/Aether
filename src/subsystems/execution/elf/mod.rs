//! Leitura e admissão de ELF Android ARM64 no recorte do primeiro marco.
//!
//! Todo o arquivo é validado aqui, em Rust seguro, antes de qualquer
//! mapeamento. O recorte admite somente bibliotecas ELF64 AArch64 `ET_DYN`
//! com `PT_LOAD` compatível com páginas de 16 KiB, sem dependências,
//! inicializadores nem TLS. Relocações são admitidas apenas quando
//! relativas (`R_AARCH64_RELATIVE` em `DT_RELA`), com `PT_GNU_RELRO`
//! opcional (AET-007). O resto é rejeitado com um erro que identifica a
//! categoria do problema.

use std::fmt;

use crate::core::constants::units::{KIB, MIB};

mod dynamic;
mod error;
mod headers;
mod relocations;
mod symbols;

pub use error::{ElfError, ErrorKind};
use error::{format_err, unsupported};
pub use relocations::{Relocation, Relro};
pub use symbols::Symbol;

/// Granularidade de página do contrato Android adotado (ADR 006).
pub const PAGE_SIZE: u64 = 16 * KIB;

/// Maior extensão de memória que uma imagem pode ocupar neste recorte.
pub const MAX_IMAGE_SPAN: u64 = 64 * MIB;

/// Permissões pedidas por um `PT_LOAD`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SegmentFlags {
    pub read: bool,
    pub write: bool,
    pub execute: bool,
}

impl fmt::Display for SegmentFlags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let r = if self.read { 'r' } else { '-' };
        let w = if self.write { 'w' } else { '-' };
        let x = if self.execute { 'x' } else { '-' };
        write!(f, "{r}{w}{x}")
    }
}

/// Um `PT_LOAD` validado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadSegment {
    pub vaddr: u64,
    pub memsz: u64,
    pub offset: u64,
    pub filesz: u64,
    pub align: u64,
    pub flags: SegmentFlags,
}

impl LoadSegment {
    /// Intervalo de páginas de 16 KiB coberto pelo segmento.
    pub fn page_range(&self) -> (u64, u64) {
        // Sem overflow: `validate_load` limitou vaddr + memsz a MAX_IMAGE_SPAN.
        (align_down(self.vaddr), align_up(self.vaddr + self.memsz))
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

/// ELF admitido no recorte. Os segmentos estão em ordem crescente de
/// endereço e não compartilham páginas de 16 KiB.
#[derive(Debug)]
pub struct ElfImage<'a> {
    bytes: &'a [u8],
    segments: Vec<LoadSegment>,
    tables: DynamicTables,
    soname: Option<String>,
    relocations: Vec<Relocation>,
    relro: Option<Relro>,
}

impl<'a> ElfImage<'a> {
    /// Valida o arquivo inteiro: cabeçalho, segmentos, `PT_GNU_RELRO`,
    /// seção dinâmica e relocações.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, ElfError> {
        let headers = headers::parse(bytes)?;
        let dynamic = headers
            .dynamic
            .ok_or_else(|| unsupported("sem PT_DYNAMIC"))?;
        let relro = relocations::validate_relro(headers.relro, &headers.segments)?;
        let mut image = ElfImage {
            bytes,
            segments: headers.segments,
            tables: DynamicTables {
                symtab: 0,
                strtab: 0,
                strsz: 0,
                gnu_hash: 0,
            },
            soname: None,
            relocations: Vec::new(),
            relro,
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

    pub fn soname(&self) -> Option<&str> {
        self.soname.as_deref()
    }

    /// Bytes do arquivo que pertencem ao segmento.
    pub fn segment_data(&self, segment: &LoadSegment) -> &'a [u8] {
        // Limites conferidos em `validate_load`.
        &self.bytes[segment.offset as usize..(segment.offset + segment.filesz) as usize]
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
