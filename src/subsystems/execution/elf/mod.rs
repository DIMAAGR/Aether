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

mod dynamic;
mod error;
mod headers;
mod relocations;
mod symbols;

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
            needed: None,
            versioned_symbols: false,
            relocations: Vec::new(),
            relro,
            executable_stack_requested: headers.executable_stack_requested,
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

    pub fn versioned_symbols(&self) -> bool {
        self.versioned_symbols
    }

    /// Segmentos com os bytes do arquivo que pertencem a cada um.
    pub fn segments_with_data(&self) -> impl Iterator<Item = (&LoadSegment, &'a [u8])> {
        self.segments.iter().map(|segment| {
            // Limites conferidos em `validate_load`, para estes bytes.
            let start = segment.offset as usize;
            (segment, &self.bytes[start..start + segment.filesz as usize])
        })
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
