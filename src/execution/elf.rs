//! Leitura e admissão de ELF Android ARM64 no recorte do primeiro marco.
//!
//! Todo o arquivo é validado aqui, em Rust seguro, antes de qualquer
//! mapeamento. O recorte admite somente bibliotecas ELF64 AArch64 `ET_DYN`
//! com `PT_LOAD` compatível com páginas de 16 KiB, sem dependências,
//! inicializadores, relocações nem TLS. O resto é rejeitado com um erro
//! que identifica a categoria do problema.

use std::fmt;

/// Granularidade de página do contrato Android adotado (ADR 006).
pub const PAGE_SIZE: u64 = 16 * 1024;

/// Maior extensão de memória que uma imagem pode ocupar neste recorte.
pub const MAX_IMAGE_SPAN: u64 = 64 * 1024 * 1024;

const EHDR_SIZE: usize = 64;
const PHDR_SIZE: usize = 56;
const DYN_SIZE: usize = 16;
const SYM_SIZE: usize = 24;
const MAX_PHDRS: u16 = 64;

const EM_AARCH64: u16 = 183;
const ET_DYN: u16 = 3;
const ELFOSABI_SYSV: u8 = 0;
const ELFOSABI_LINUX: u8 = 3;

const PT_NULL: u32 = 0;
const PT_LOAD: u32 = 1;
const PT_DYNAMIC: u32 = 2;
const PT_INTERP: u32 = 3;
const PT_NOTE: u32 = 4;
const PT_PHDR: u32 = 6;
const PT_TLS: u32 = 7;
const PT_GNU_EH_FRAME: u32 = 0x6474_e550;
const PT_GNU_STACK: u32 = 0x6474_e551;
const PT_GNU_RELRO: u32 = 0x6474_e552;
const PT_GNU_PROPERTY: u32 = 0x6474_e553;

const PF_X: u32 = 1;
const PF_W: u32 = 2;
const PF_R: u32 = 4;

const DT_NULL: u64 = 0;
const DT_NEEDED: u64 = 1;
const DT_PLTRELSZ: u64 = 2;
const DT_PLTGOT: u64 = 3;
const DT_HASH: u64 = 4;
const DT_STRTAB: u64 = 5;
const DT_SYMTAB: u64 = 6;
const DT_RELA: u64 = 7;
const DT_RELASZ: u64 = 8;
const DT_RELAENT: u64 = 9;
const DT_STRSZ: u64 = 10;
const DT_SYMENT: u64 = 11;
const DT_INIT: u64 = 12;
const DT_FINI: u64 = 13;
const DT_SONAME: u64 = 14;
const DT_RPATH: u64 = 15;
const DT_REL: u64 = 17;
const DT_RELSZ: u64 = 18;
const DT_RELENT: u64 = 19;
const DT_PLTREL: u64 = 20;
const DT_DEBUG: u64 = 21;
const DT_TEXTREL: u64 = 22;
const DT_JMPREL: u64 = 23;
const DT_BIND_NOW: u64 = 24;
const DT_INIT_ARRAY: u64 = 25;
const DT_FINI_ARRAY: u64 = 26;
const DT_INIT_ARRAYSZ: u64 = 27;
const DT_FINI_ARRAYSZ: u64 = 28;
const DT_RUNPATH: u64 = 29;
const DT_FLAGS: u64 = 30;
const DT_PREINIT_ARRAY: u64 = 32;
const DT_PREINIT_ARRAYSZ: u64 = 33;
const DT_RELRSZ: u64 = 35;
const DT_RELR: u64 = 36;
const DT_RELRENT: u64 = 37;
const DT_ANDROID_REL: u64 = 0x6000_000f;
const DT_ANDROID_RELSZ: u64 = 0x6000_0010;
const DT_ANDROID_RELA: u64 = 0x6000_0011;
const DT_ANDROID_RELASZ: u64 = 0x6000_0012;
const DT_ANDROID_RELR: u64 = 0x6fff_e000;
const DT_ANDROID_RELRSZ: u64 = 0x6fff_e001;
const DT_ANDROID_RELRENT: u64 = 0x6fff_e003;
const DT_GNU_HASH: u64 = 0x6fff_fef5;
const DT_VERSYM: u64 = 0x6fff_fff0;
const DT_RELACOUNT: u64 = 0x6fff_fff9;
const DT_RELCOUNT: u64 = 0x6fff_fffa;
const DT_FLAGS_1: u64 = 0x6fff_fffb;
const DT_VERDEF: u64 = 0x6fff_fffc;
const DT_VERDEFNUM: u64 = 0x6fff_fffd;
const DT_VERNEED: u64 = 0x6fff_fffe;
const DT_VERNEEDNUM: u64 = 0x6fff_ffff;

const DF_TEXTREL: u64 = 0x4;
const DF_STATIC_TLS: u64 = 0x10;

const STT_FUNC: u8 = 2;
const STB_GLOBAL: u8 = 1;
const STB_WEAK: u8 = 2;
const STV_DEFAULT: u8 = 0;
const STV_PROTECTED: u8 = 3;
const SHN_UNDEF: u16 = 0;
const SHN_LORESERVE: u16 = 0xff00;

/// Categoria do diagnóstico, estável para a CLI e para os testes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// O arquivo não é ELF ou está truncado ou inconsistente.
    Format,
    /// ELF válido de outra arquitetura, classe ou tipo.
    Abi,
    /// Segmentos fora da granularidade de 16 KiB.
    Alignment,
    /// Recurso ELF válido que o recorte atual ainda não cobre.
    Unsupported,
    /// Símbolo ausente ou inadequado para chamada.
    Symbol,
}

impl ErrorKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Format => "formato",
            Self::Abi => "abi",
            Self::Alignment => "alinhamento",
            Self::Unsupported => "fora do recorte",
            Self::Symbol => "símbolo",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElfError {
    pub kind: ErrorKind,
    pub message: String,
}

impl ElfError {
    fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl fmt::Display for ElfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind.label(), self.message)
    }
}

impl std::error::Error for ElfError {}

fn format_err(message: impl Into<String>) -> ElfError {
    ElfError::new(ErrorKind::Format, message)
}

fn unsupported(message: impl Into<String>) -> ElfError {
    ElfError::new(ErrorKind::Unsupported, message)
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

/// Função exportada encontrada na tabela dinâmica.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    pub value: u64,
    pub size: u64,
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
}

impl<'a> ElfImage<'a> {
    /// Valida o arquivo inteiro: cabeçalho, segmentos e seção dinâmica.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, ElfError> {
        let header = parse_header(bytes)?;
        let (segments, dynamic) = parse_program_headers(bytes, &header)?;
        let dynamic = dynamic.ok_or_else(|| unsupported("sem PT_DYNAMIC"))?;
        let mut image = ElfImage {
            bytes,
            segments,
            tables: DynamicTables {
                symtab: 0,
                strtab: 0,
                strsz: 0,
                gnu_hash: 0,
            },
            soname: None,
        };
        image.parse_dynamic(dynamic)?;
        Ok(image)
    }

    pub fn segments(&self) -> &[LoadSegment] {
        &self.segments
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

    /// Resolve uma função exportada pela tabela `DT_GNU_HASH`.
    ///
    /// O endereço precisa cair dentro dos bytes de arquivo de um segmento
    /// executável.
    pub fn find_function(&self, name: &str) -> Result<Symbol, ElfError> {
        let index = self
            .gnu_lookup(name)?
            .ok_or_else(|| ElfError::new(ErrorKind::Symbol, format!("`{name}` não é exportado")))?;
        let sym = self.read_symbol(index)?;
        let not_callable = |why: &str| ElfError::new(ErrorKind::Symbol, format!("`{name}` {why}"));

        if sym.shndx == SHN_UNDEF {
            return Err(not_callable("é importado, não definido"));
        }
        if sym.shndx >= SHN_LORESERVE {
            return Err(not_callable("tem índice de seção reservado"));
        }
        if sym.info & 0xf != STT_FUNC {
            return Err(not_callable("não é uma função (STT_FUNC)"));
        }
        if !matches!(sym.info >> 4, STB_GLOBAL | STB_WEAK) {
            return Err(not_callable("não tem ligação global"));
        }
        if !matches!(sym.other & 0x3, STV_DEFAULT | STV_PROTECTED) {
            return Err(not_callable("não é visível fora da biblioteca"));
        }
        let size = sym.size.max(1);
        let in_code = self
            .segments
            .iter()
            .any(|s| s.flags.execute && s.contains_file_range(sym.value, size));
        if !in_code {
            return Err(not_callable("aponta para fora de um segmento executável"));
        }
        Ok(Symbol {
            name: name.to_owned(),
            value: sym.value,
            size: sym.size,
        })
    }

    fn parse_dynamic(&mut self, dynamic: (u64, u64)) -> Result<(), ElfError> {
        let (vaddr, size) = dynamic;
        if size % DYN_SIZE as u64 != 0 {
            return Err(format_err("tamanho de PT_DYNAMIC não é múltiplo de 16"));
        }
        let data = self
            .read_vaddr(vaddr, size)
            .map_err(|_| format_err("PT_DYNAMIC fora dos bytes de arquivo de um PT_LOAD"))?;

        let mut symtab = None;
        let mut strtab = None;
        let mut strsz = None;
        let mut syment = None;
        let mut gnu_hash = None;
        let mut soname = None;
        let mut terminated = false;

        for entry in data.chunks_exact(DYN_SIZE) {
            let tag = u64_at(entry, 0);
            let value = u64_at(entry, 8);
            match tag {
                DT_NULL => {
                    terminated = true;
                    break;
                }
                DT_SYMTAB => symtab = Some(value),
                DT_STRTAB => strtab = Some(value),
                DT_STRSZ => strsz = Some(value),
                DT_SYMENT => syment = Some(value),
                DT_GNU_HASH => gnu_hash = Some(value),
                DT_SONAME => soname = Some(value),
                DT_FLAGS if value & DF_TEXTREL != 0 => {
                    return Err(unsupported("DT_FLAGS com DF_TEXTREL"));
                }
                DT_FLAGS if value & DF_STATIC_TLS != 0 => {
                    return Err(unsupported("DT_FLAGS com DF_STATIC_TLS"));
                }
                DT_FLAGS | DT_FLAGS_1 | DT_BIND_NOW | DT_DEBUG | DT_HASH | DT_RPATH
                | DT_RUNPATH | DT_PLTGOT | DT_VERSYM | DT_VERDEF | DT_VERDEFNUM => {}
                DT_NEEDED => return Err(unsupported("dependência DT_NEEDED")),
                DT_VERNEED | DT_VERNEEDNUM => {
                    return Err(unsupported("versões de símbolos importados (DT_VERNEED)"));
                }
                DT_INIT | DT_FINI | DT_INIT_ARRAY | DT_FINI_ARRAY | DT_PREINIT_ARRAY
                | DT_INIT_ARRAYSZ | DT_FINI_ARRAYSZ | DT_PREINIT_ARRAYSZ => {
                    return Err(unsupported("inicializadores ou finalizadores"));
                }
                DT_TEXTREL => return Err(unsupported("DT_TEXTREL")),
                DT_RELA | DT_RELASZ | DT_RELAENT | DT_REL | DT_RELSZ | DT_RELENT | DT_JMPREL
                | DT_PLTREL | DT_PLTRELSZ | DT_RELR | DT_RELRSZ | DT_RELRENT | DT_RELACOUNT
                | DT_RELCOUNT | DT_ANDROID_REL | DT_ANDROID_RELSZ | DT_ANDROID_RELA
                | DT_ANDROID_RELASZ | DT_ANDROID_RELR | DT_ANDROID_RELRSZ | DT_ANDROID_RELRENT => {
                    return Err(unsupported("relocações"));
                }
                other => return Err(unsupported(format!("entrada dinâmica {other:#x}"))),
            }
        }
        if !terminated {
            return Err(format_err("seção dinâmica sem DT_NULL"));
        }

        if syment.is_some_and(|s| s != SYM_SIZE as u64) {
            return Err(format_err("DT_SYMENT diferente de 24"));
        }
        let symtab = symtab.ok_or_else(|| format_err("sem DT_SYMTAB"))?;
        let strtab = strtab.ok_or_else(|| format_err("sem DT_STRTAB"))?;
        let strsz = strsz.ok_or_else(|| format_err("sem DT_STRSZ"))?;
        let gnu_hash = gnu_hash.ok_or_else(|| unsupported("sem DT_GNU_HASH"))?;
        self.read_vaddr(strtab, strsz)
            .map_err(|_| format_err("tabela de strings fora do arquivo"))?;

        self.tables = DynamicTables {
            symtab,
            strtab,
            strsz,
            gnu_hash,
        };
        self.soname = soname.map(|offset| self.read_string(offset)).transpose()?;
        Ok(())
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

    fn read_string(&self, offset: u64) -> Result<String, ElfError> {
        if offset >= self.tables.strsz {
            return Err(format_err("nome fora da tabela de strings"));
        }
        let table = self.read_vaddr(self.tables.strtab, self.tables.strsz)?;
        let rest = &table[offset as usize..];
        let end = rest
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| format_err("nome sem terminador na tabela de strings"))?;
        String::from_utf8(rest[..end].to_vec()).map_err(|_| format_err("nome não é UTF-8"))
    }

    fn read_symbol(&self, index: u64) -> Result<RawSymbol, ElfError> {
        let offset = index
            .checked_mul(SYM_SIZE as u64)
            .and_then(|o| o.checked_add(self.tables.symtab))
            .ok_or_else(|| format_err("índice de símbolo inválido"))?;
        let raw = self.read_vaddr(offset, SYM_SIZE as u64)?;
        Ok(RawSymbol {
            name: u32_at(raw, 0),
            info: raw[4],
            other: raw[5],
            shndx: u16_at(raw, 6),
            value: u64_at(raw, 8),
            size: u64_at(raw, 16),
        })
    }

    /// Busca pela tabela GNU hash, como o linker da Bionic. Retorna o índice
    /// do símbolo na `.dynsym`.
    fn gnu_lookup(&self, name: &str) -> Result<Option<u64>, ElfError> {
        let base = self.tables.gnu_hash;
        let header = self.read_vaddr(base, 16)?;
        let nbuckets = u32_at(header, 0) as u64;
        let symoffset = u32_at(header, 4) as u64;
        let bloom_size = u32_at(header, 8) as u64;
        if nbuckets == 0 {
            return Ok(None);
        }

        let buckets_at = bloom_size
            .checked_mul(8)
            .and_then(|b| b.checked_add(base + 16))
            .ok_or_else(|| format_err("DT_GNU_HASH inválido"))?;
        let chain_at = buckets_at
            .checked_add(nbuckets * 4)
            .ok_or_else(|| format_err("DT_GNU_HASH inválido"))?;

        let hash = gnu_hash(name.as_bytes());
        let bucket_entry = self.read_vaddr(buckets_at + (hash as u64 % nbuckets) * 4, 4)?;
        let mut index = u32_at(bucket_entry, 0) as u64;
        if index == 0 {
            return Ok(None);
        }
        if index < symoffset {
            return Err(format_err("DT_GNU_HASH aponta para antes de symoffset"));
        }

        // Cada passo avança o índice, e cada leitura é limitada aos bytes
        // do segmento, então o laço termina.
        loop {
            let chain_entry = self.read_vaddr(chain_at + (index - symoffset) * 4, 4)?;
            let chain_hash = u32_at(chain_entry, 0);
            if (chain_hash | 1) == (hash | 1) {
                let sym = self.read_symbol(index)?;
                if self.read_string(sym.name as u64)? == name {
                    return Ok(Some(index));
                }
            }
            if chain_hash & 1 != 0 {
                return Ok(None);
            }
            index += 1;
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct RawSymbol {
    name: u32,
    info: u8,
    other: u8,
    shndx: u16,
    value: u64,
    size: u64,
}

struct Header {
    phoff: u64,
    phnum: u16,
}

fn parse_header(bytes: &[u8]) -> Result<Header, ElfError> {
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
    if u16_at(bytes, 52) as usize != EHDR_SIZE || u16_at(bytes, 54) as usize != PHDR_SIZE {
        return Err(format_err("tamanho de cabeçalho ELF64 inesperado"));
    }
    let phoff = u64_at(bytes, 32);
    let phnum = u16_at(bytes, 56);
    if phnum == 0 {
        return Err(format_err("sem program headers"));
    }
    if phnum > MAX_PHDRS {
        return Err(unsupported(format!(
            "{phnum} program headers; máximo {MAX_PHDRS}"
        )));
    }
    let end = phoff
        .checked_add(phnum as u64 * PHDR_SIZE as u64)
        .filter(|&end| end <= bytes.len() as u64);
    if end.is_none() {
        return Err(format_err(format!(
            "arquivo truncado: program headers terminam após os {} bytes do arquivo",
            bytes.len()
        )));
    }
    Ok(Header { phoff, phnum })
}

type ProgramHeaders = (Vec<LoadSegment>, Option<(u64, u64)>);

fn parse_program_headers(bytes: &[u8], header: &Header) -> Result<ProgramHeaders, ElfError> {
    let mut segments: Vec<LoadSegment> = Vec::new();
    let mut dynamic = None;

    for i in 0..header.phnum as usize {
        let at = header.phoff as usize + i * PHDR_SIZE;
        let ph = &bytes[at..at + PHDR_SIZE];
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
                validate_load(bytes, &segment, segments.last())?;
                segments.push(segment);
            }
            PT_DYNAMIC => {
                if dynamic.replace((vaddr, filesz)).is_some() {
                    return Err(format_err("mais de um PT_DYNAMIC"));
                }
            }
            PT_GNU_STACK if flags & PF_X != 0 => {
                return Err(unsupported("pilha executável (PT_GNU_STACK com PF_X)"));
            }
            PT_NULL | PT_NOTE | PT_PHDR | PT_GNU_STACK | PT_GNU_EH_FRAME | PT_GNU_PROPERTY => {}
            PT_INTERP => return Err(unsupported("PT_INTERP (executável, não biblioteca)")),
            PT_TLS => return Err(unsupported("TLS (PT_TLS)")),
            PT_GNU_RELRO => return Err(unsupported("RELRO (PT_GNU_RELRO)")),
            other => return Err(unsupported(format!("program header {other:#x}"))),
        }
    }

    if segments.is_empty() {
        return Err(format_err("sem PT_LOAD"));
    }
    Ok((segments, dynamic))
}

fn validate_load(
    bytes: &[u8],
    segment: &LoadSegment,
    previous: Option<&LoadSegment>,
) -> Result<(), ElfError> {
    let at = |what: &str| format!("PT_LOAD em {:#x}: {what}", segment.vaddr);

    let file_end = segment.offset.checked_add(segment.filesz);
    if file_end.is_none_or(|end| end > bytes.len() as u64) {
        return Err(format_err(at(&format!(
            "arquivo truncado: o segmento termina após os {} bytes do arquivo",
            bytes.len()
        ))));
    }
    if segment.filesz > segment.memsz {
        return Err(format_err(at("p_filesz maior que p_memsz")));
    }
    if segment.memsz == 0 {
        return Err(unsupported(at("segmento vazio")));
    }
    if segment
        .vaddr
        .checked_add(segment.memsz)
        .is_none_or(|end| end > MAX_IMAGE_SPAN)
    {
        return Err(unsupported(at(&format!(
            "imagem ultrapassa {} MiB",
            MAX_IMAGE_SPAN / (1024 * 1024)
        ))));
    }

    let alignment = |what: String| ElfError::new(ErrorKind::Alignment, at(&what));
    if !segment.align.is_power_of_two() {
        return Err(format_err(at(&format!(
            "p_align {:#x} não é potência de 2",
            segment.align
        ))));
    }
    if segment.align < PAGE_SIZE {
        return Err(alignment(format!(
            "p_align {:#x} menor que 16 KiB; ELF exclusivo de páginas de {} KiB está fora do recorte",
            segment.align,
            segment.align / 1024
        )));
    }
    if segment.offset % PAGE_SIZE != segment.vaddr % PAGE_SIZE {
        return Err(alignment(format!(
            "p_offset {:#x} e p_vaddr {:#x} não são congruentes módulo 16 KiB",
            segment.offset, segment.vaddr
        )));
    }

    let flags = segment.flags;
    if !flags.read {
        return Err(unsupported(at("segmento sem leitura")));
    }
    if flags.write && flags.execute {
        return Err(unsupported(at("segmento gravável e executável viola W^X")));
    }

    if let Some(previous) = previous {
        if segment.vaddr < previous.vaddr {
            return Err(format_err(at("PT_LOAD fora de ordem crescente")));
        }
        if segment.page_range().0 < previous.page_range().1 {
            return Err(alignment(format!(
                "compartilha uma página de 16 KiB com o segmento em {:#x}",
                previous.vaddr
            )));
        }
    }
    Ok(())
}

/// Hash do `DT_GNU_HASH` (djb2 com multiplicador 33).
fn gnu_hash(name: &[u8]) -> u32 {
    name.iter()
        .fold(5381u32, |h, &c| h.wrapping_mul(33).wrapping_add(c as u32))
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

pub fn align_down(value: u64) -> u64 {
    value & !(PAGE_SIZE - 1)
}

pub fn align_up(value: u64) -> u64 {
    value.next_multiple_of(PAGE_SIZE)
}

// Os chamadores garantem `bytes.len() >= at + tamanho`.
fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes[at..at + 2].try_into().expect("2 bytes"))
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("4 bytes"))
}

fn u64_at(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(bytes[at..at + 8].try_into().expect("8 bytes"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gnu_hash_matches_reference_values() {
        // Valores de referência do formato GNU hash.
        assert_eq!(gnu_hash(b""), 0x0000_1505);
        assert_eq!(gnu_hash(b"printf"), 0x156b_2bb8);
        assert_eq!(gnu_hash(b"exit"), 0x7c96_7e3f);
    }

    #[test]
    fn rejects_non_elf_and_truncated_header() {
        assert_eq!(ElfImage::parse(b"").unwrap_err().kind, ErrorKind::Format);
        assert_eq!(
            ElfImage::parse(b"MZ\x90\x00").unwrap_err().kind,
            ErrorKind::Format
        );
        let err = ElfImage::parse(b"\x7fELF\x02\x01\x01").unwrap_err();
        assert_eq!(err.kind, ErrorKind::Format);
        assert!(err.message.contains("truncado"), "{err}");
    }

    fn header(class: u8, machine: u16, kind: u16) -> Vec<u8> {
        let mut h = vec![0u8; EHDR_SIZE];
        h[..4].copy_from_slice(b"\x7fELF");
        h[4] = class;
        h[5] = 1;
        h[6] = 1;
        h[16..18].copy_from_slice(&kind.to_le_bytes());
        h[18..20].copy_from_slice(&machine.to_le_bytes());
        h[20..24].copy_from_slice(&1u32.to_le_bytes());
        h[52..54].copy_from_slice(&(EHDR_SIZE as u16).to_le_bytes());
        h[54..56].copy_from_slice(&(PHDR_SIZE as u16).to_le_bytes());
        h
    }

    #[test]
    fn rejects_wrong_abi_before_reading_segments() {
        let x86_64 = header(2, 62, ET_DYN);
        let err = ElfImage::parse(&x86_64).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Abi);
        assert!(err.message.contains("x86-64"), "{err}");

        assert_eq!(
            ElfImage::parse(&header(1, EM_AARCH64, ET_DYN))
                .unwrap_err()
                .kind,
            ErrorKind::Abi
        );
        assert_eq!(
            ElfImage::parse(&header(2, EM_AARCH64, 2)).unwrap_err().kind,
            ErrorKind::Abi
        );
    }

    fn load(vaddr: u64, offset: u64, align: u64, flags: SegmentFlags) -> LoadSegment {
        LoadSegment {
            vaddr,
            memsz: 0x100,
            offset,
            filesz: 0x100,
            align,
            flags,
        }
    }

    const R: SegmentFlags = SegmentFlags {
        read: true,
        write: false,
        execute: false,
    };
    const RX: SegmentFlags = SegmentFlags {
        read: true,
        write: false,
        execute: true,
    };
    const RWX: SegmentFlags = SegmentFlags {
        read: true,
        write: true,
        execute: true,
    };

    #[test]
    fn load_admission_follows_16k_contract() {
        let file = vec![0u8; 0x1000];
        assert!(validate_load(&file, &load(0x4270, 0x270, 0x4000, RX), None).is_ok());

        let err = validate_load(&file, &load(0x1270, 0x270, 0x1000, RX), None).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Alignment);
        assert!(err.message.contains("4 KiB"), "{err}");

        let err = validate_load(&file, &load(0x4100, 0x200, 0x4000, RX), None).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Alignment);

        let err = validate_load(&file, &load(0x4000, 0, 0x4000, RWX), None).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Unsupported);

        let err = validate_load(&file, &load(0x4000, 0xf80, 0x4000, R), None).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Format);
        assert!(err.message.contains("truncado"), "{err}");
    }

    #[test]
    fn segments_must_not_share_a_host_page() {
        let file = vec![0u8; 0x1000];
        let first = load(0x0, 0x0, 0x4000, R);
        let second = load(0x200, 0x200, 0x4000, RX);
        let err = validate_load(&file, &second, Some(&first)).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Alignment);
    }
}
