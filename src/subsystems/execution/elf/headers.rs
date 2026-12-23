//! Validação do cabeçalho ELF64 e admissão dos segmentos do primeiro marco.

use crate::core::constants::units::{KIB, MIB};
use crate::shared::codecs::binary::little_endian::{u16_at, u32_at, u64_at};

use super::error::{format_err, unsupported};
use super::{
    ElfError, ErrorKind, LoadSegment, MAX_IMAGE_SPAN, MAX_VADDR_END, PAGE_SIZE, SegmentFlags,
};

const EHDR_SIZE: usize = 64;
const PHDR_SIZE: usize = 56;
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

/// Faixas de arquivo das seções marcadas como executáveis. A tabela é opcional
/// em tempo de carga: ausente, truncada ou incoerente, não há seções.
pub(super) fn executable_sections(bytes: &[u8]) -> Vec<std::ops::Range<u64>> {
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
pub(super) struct ProgramHeaders {
    pub segments: Vec<LoadSegment>,
    pub dynamic: Option<(u64, u64)>,
    pub relro: Option<(u64, u64)>,
    pub executable_stack_requested: bool,
    pub interpreter: Option<std::ops::Range<usize>>,
    pub entry: u64,
    pub phoff: u64,
    pub phnum: u16,
}

pub(super) fn parse(bytes: &[u8], process: bool) -> Result<ProgramHeaders, ElfError> {
    let header = parse_header(bytes)?;
    let mut segments: Vec<LoadSegment> = Vec::new();
    let mut dynamic = None;
    let mut interpreter = None;
    let mut relro = None;
    let mut executable_stack_requested = false;
    let mut empty_tls = false;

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
            // O linker do Android ignora `PT_GNU_STACK` em bibliotecas; o
            // Aether registra o pedido e também mantém a pilha sem execução.
            PT_GNU_STACK => executable_stack_requested = flags & PF_X != 0,
            PT_NULL | PT_NOTE | PT_PHDR | PT_GNU_EH_FRAME | PT_GNU_PROPERTY => {}
            PT_INTERP if process => {
                let end = offset
                    .checked_add(filesz)
                    .filter(|&n| n <= bytes.len() as u64)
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
                if empty_tls || offset > bytes.len() as u64 {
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
        phoff: header.phoff,
        phnum: header.phnum,
    })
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
        .is_none_or(|end| end > MAX_VADDR_END)
    {
        return Err(unsupported(at(&format!(
            "segmento termina após o endereço virtual de {} MiB",
            MAX_VADDR_END / MIB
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
            segment.align / KIB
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

    if flags.execute {
        let start = segment.offset as usize;
        let padding = ((4 - segment.vaddr % 4) % 4) as usize;
        let segment_bytes = &bytes[start..start + segment.filesz as usize];
        let code = segment_bytes.get(padding..).unwrap_or_default();
        for (i, word) in code.chunks_exact(4).enumerate() {
            // Par gerado pelo NDK para guardar/restaurar LR na pilha x18.
            // A busca identifica esta forma. Outros usos do registrador
            // ainda dependem de auditoria da imagem e prova de execução.
            let opcode = u32::from_le_bytes(word.try_into().expect("palavra de 4 bytes"));
            if matches!(opcode, 0xf800_865e | 0xf85f_8e5e) {
                return Err(unsupported(at(&format!(
                    "ShadowCallStack em {:#x} requer gate x18",
                    segment.vaddr + (padding + i * 4) as u64
                ))));
            }
        }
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

#[cfg(test)]
mod tests {
    use super::super::ElfImage;
    use super::*;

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

    // PIE mínimo em memória com um PT_LOAD e um PT_INTERP.
    #[test]
    fn process_admission_validates_entry_and_interpreter_before_mapping() {
        let mut pie = header(2, EM_AARCH64, ET_DYN);
        pie.resize(256, 0);
        pie[24..32].copy_from_slice(&192u64.to_le_bytes());
        pie[32..40].copy_from_slice(&64u64.to_le_bytes());
        pie[56..58].copy_from_slice(&2u16.to_le_bytes());
        pie[64..68].copy_from_slice(&PT_LOAD.to_le_bytes());
        pie[68..72].copy_from_slice(&(PF_R | PF_X).to_le_bytes());
        pie[96..104].copy_from_slice(&256u64.to_le_bytes());
        pie[104..112].copy_from_slice(&256u64.to_le_bytes());
        pie[112..120].copy_from_slice(&PAGE_SIZE.to_le_bytes());
        pie[120..124].copy_from_slice(&PT_INTERP.to_le_bytes());
        pie[128..136].copy_from_slice(&200u64.to_le_bytes());
        pie[152..160].copy_from_slice(&4u64.to_le_bytes());
        pie[200..204].copy_from_slice(b"/ld\0");
        use super::super::ProcessImage;
        let image = ProcessImage::parse(&pie).unwrap();
        assert_eq!(
            (image.interpreter, image.entry, image.phdr),
            (Some("/ld"), 192, 64)
        );
        assert!(
            !ElfImage::parse(&pie)
                .unwrap_err()
                .message
                .contains("PT_INTERP")
        );
        for entry in [193u64, 256] {
            let mut broken = pie.clone();
            broken[24..32].copy_from_slice(&entry.to_le_bytes());
            assert!(ProcessImage::parse(&broken).is_err());
        }
        for name in [b"rel\0", b"/abc", b"/\0d\0"] {
            pie[200..204].copy_from_slice(name);
            assert!(ProcessImage::parse(&pie).is_err());
        }
        pie[128..136].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(ProcessImage::parse(&pie).is_err());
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
