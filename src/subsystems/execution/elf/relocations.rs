//! Relocações relativas (`R_AARCH64_RELATIVE` em `DT_RELA`) e `PT_GNU_RELRO`.
//!
//! O recorte da AET-007 admite apenas relocações que não dependem de
//! símbolos. O valor escrito é a base de carga mais o addend, como no linker
//! do Android (`load_bias + r_addend`). `r_addend` é um `Elf64_Sxword`, com
//! sinal, e a soma é feita módulo 2^64, como na conversão para `ElfW(Addr)`
//! do Bionic.
//!
//! Tudo é validado aqui, antes do mapeamento. O destino, onde o loader
//! escreve, precisa caber num `PT_LOAD` gravável e estar alinhado a 8 bytes.
//! O Android não confere o destino, e o Aether recusa por segurança. O valor
//! escrito é um dado que só o código convidado usa: o loader nunca o acessa.
//! Por isso o addend é aceito com qualquer valor, como no Android, e
//! [`AddressPlace`] registra onde ele cai na imagem. Um ponteiro para o fim
//! de um objeto, uma lacuna entre segmentos ou um endereço fora da imagem são
//! valores válidos para o ELF.

use crate::shared::codecs::binary::little_endian::u64_at;

use super::error::{format_err, unsupported};
use super::{ElfError, ElfImage, LoadSegment, align_down, align_up};

const RELA_SIZE: u64 = 24;
const WORD: u64 = 8;
/// Limite de entradas neste recorte, para limitar o trabalho de admissão.
const MAX_RELOCATIONS: u64 = 1 << 16;

const R_AARCH64_ABS64: u32 = 257;
const R_AARCH64_COPY: u32 = 1024;
const R_AARCH64_GLOB_DAT: u32 = 1025;
const R_AARCH64_JUMP_SLOT: u32 = 1026;
const R_AARCH64_RELATIVE: u32 = 1027;
const R_AARCH64_TLS_DTPMOD: u32 = 1028;
const R_AARCH64_TLS_DTPREL: u32 = 1029;
const R_AARCH64_TLS_TPREL: u32 = 1030;
const R_AARCH64_TLSDESC: u32 = 1031;
const R_AARCH64_IRELATIVE: u32 = 1032;

/// Uma relocação relativa admitida: grava `base de carga + addend` em
/// `offset`. O destino está alinhado e cabe num `PT_LOAD` gravável.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Relocation {
    offset: u64,
    addend: i64,
    place: AddressPlace,
}

impl Relocation {
    /// Endereço virtual ELF da palavra de 64 bits a escrever.
    pub fn offset(&self) -> u64 {
        self.offset
    }

    /// `r_addend` original, com sinal: o endereço virtual ELF para o qual a
    /// palavra passa a apontar, módulo 2^64.
    pub fn addend(&self) -> i64 {
        self.addend
    }

    /// Onde o endereço virtual do addend cai na imagem.
    pub fn place(&self) -> AddressPlace {
        self.place
    }
}

/// Posição de um endereço virtual ELF em relação à imagem carregada.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressPlace {
    /// Dentro dos bytes de memória de um `PT_LOAD`.
    Segment,
    /// Fim exclusivo de um segmento, que pode representar um ponteiro one-past.
    SegmentEnd,
    /// Dentro das páginas reservadas para a imagem, fora de todo `PT_LOAD`:
    /// preenchimento de página ou lacuna entre segmentos. O fim exclusivo da
    /// reserva é classificado separadamente.
    Reservation,
    ReservationEnd,
    /// Fora das páginas da imagem, incluindo addends negativos.
    Outside,
}

/// Região `PT_GNU_RELRO` admitida, dentro de um único `PT_LOAD` gravável.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Relro {
    vaddr: u64,
    memsz: u64,
}

impl Relro {
    pub fn vaddr(&self) -> u64 {
        self.vaddr
    }

    /// Fim exclusivo da região.
    pub fn end(&self) -> u64 {
        // Sem overflow: a região está dentro de um PT_LOAD validado.
        self.vaddr + self.memsz
    }

    /// Páginas de 16 KiB que ficam somente leitura depois da relocação.
    /// Como no Android, toda página tocada pela região é protegida.
    pub fn page_range(&self) -> (u64, u64) {
        (align_down(self.vaddr), align_up(self.end()))
    }
}

/// Valida `PT_GNU_RELRO` contra os `PT_LOAD` admitidos.
pub(super) fn validate_relro(
    relro: Option<(u64, u64)>,
    segments: &[LoadSegment],
) -> Result<Option<Relro>, ElfError> {
    let Some((vaddr, memsz)) = relro else {
        return Ok(None);
    };
    if memsz == 0 {
        return Err(format_err("PT_GNU_RELRO vazio"));
    }
    let end = vaddr
        .checked_add(memsz)
        .ok_or_else(|| format_err("PT_GNU_RELRO com tamanho inválido"))?;
    let inside_writable = segments
        .iter()
        .any(|s| s.flags.write && s.vaddr <= vaddr && end <= s.end());
    if !inside_writable {
        return Err(format_err(format!(
            "PT_GNU_RELRO {vaddr:#x}..{end:#x} fora de um PT_LOAD gravável"
        )));
    }
    Ok(Some(Relro { vaddr, memsz }))
}

impl ElfImage<'_> {
    /// Lê e valida a tabela `DT_RELA` de `size` bytes em `table`.
    pub(super) fn parse_rela(
        &self,
        table: u64,
        size: u64,
        entry_size: Option<u64>,
    ) -> Result<Vec<Relocation>, ElfError> {
        if entry_size.is_some_and(|e| e != RELA_SIZE) {
            return Err(format_err("DT_RELAENT diferente de 24"));
        }
        if size % RELA_SIZE != 0 {
            return Err(format_err("DT_RELASZ não é múltiplo de 24"));
        }
        if size / RELA_SIZE > MAX_RELOCATIONS {
            return Err(unsupported(format!(
                "{} relocações; máximo {MAX_RELOCATIONS}",
                size / RELA_SIZE
            )));
        }
        let data = self
            .read_vaddr(table, size)
            .map_err(|_| format_err("tabela DT_RELA fora dos bytes de arquivo de um PT_LOAD"))?;
        let (first_page, last_page) = self.page_span();

        data.chunks_exact(RELA_SIZE as usize)
            .map(|entry| {
                let offset = u64_at(entry, 0);
                let info = u64_at(entry, 8);
                // `Elf64_Sxword`: os mesmos 64 bits, lidos com sinal.
                let addend = u64_at(entry, 16) as i64;
                let kind = info as u32;
                let symbol = info >> 32;
                if kind != R_AARCH64_RELATIVE {
                    return Err(unsupported(format!(
                        "relocação {} (tipo {kind}) em {offset:#x}",
                        relocation_name(kind)
                    )));
                }
                if symbol != 0 {
                    return Err(unsupported(format!(
                        "R_AARCH64_RELATIVE em {offset:#x} referencia o símbolo {symbol}"
                    )));
                }
                self.validate_target(offset)?;
                Ok(Relocation {
                    offset,
                    addend,
                    place: self.place_of(addend, first_page, last_page),
                })
            })
            .collect()
    }

    /// O destino precisa ser uma palavra alinhada inteira num `PT_LOAD`
    /// gravável.
    fn validate_target(&self, offset: u64) -> Result<(), ElfError> {
        if offset % WORD != 0 {
            return Err(format_err(format!(
                "destino de relocação {offset:#x} não alinhado a 8 bytes"
            )));
        }
        let end = offset
            .checked_add(WORD)
            .ok_or_else(|| format_err(format!("destino de relocação {offset:#x} inválido")))?;
        let segment = self
            .segments
            .iter()
            .find(|s| s.vaddr <= offset && end <= s.end())
            .ok_or_else(|| {
                format_err(format!("destino de relocação {offset:#x} fora dos PT_LOAD"))
            })?;
        if !segment.flags.write {
            return Err(format_err(format!(
                "destino de relocação {offset:#x} em PT_LOAD sem escrita ({})",
                segment.flags
            )));
        }
        Ok(())
    }

    fn place_of(&self, addend: i64, first_page: u64, last_page: u64) -> AddressPlace {
        let Ok(vaddr) = u64::try_from(addend) else {
            return AddressPlace::Outside;
        };
        if self
            .segments
            .iter()
            .any(|s| s.vaddr <= vaddr && vaddr < s.end())
        {
            AddressPlace::Segment
        } else if self.segments.iter().any(|s| vaddr == s.end()) {
            AddressPlace::SegmentEnd
        } else if vaddr == last_page {
            AddressPlace::ReservationEnd
        } else if (first_page..last_page).contains(&vaddr) {
            AddressPlace::Reservation
        } else {
            AddressPlace::Outside
        }
    }
}

fn relocation_name(kind: u32) -> &'static str {
    match kind {
        0 => "R_AARCH64_NONE",
        R_AARCH64_ABS64 => "R_AARCH64_ABS64",
        R_AARCH64_COPY => "R_AARCH64_COPY",
        R_AARCH64_GLOB_DAT => "R_AARCH64_GLOB_DAT",
        R_AARCH64_JUMP_SLOT => "R_AARCH64_JUMP_SLOT",
        R_AARCH64_TLS_DTPMOD => "R_AARCH64_TLS_DTPMOD",
        R_AARCH64_TLS_DTPREL => "R_AARCH64_TLS_DTPREL",
        R_AARCH64_TLS_TPREL => "R_AARCH64_TLS_TPREL",
        R_AARCH64_TLSDESC => "R_AARCH64_TLSDESC",
        R_AARCH64_IRELATIVE => "R_AARCH64_IRELATIVE",
        _ => "desconhecida",
    }
}

#[cfg(test)]
mod tests {
    use super::super::SegmentFlags;
    use super::*;

    fn segment(vaddr: u64, memsz: u64, write: bool) -> LoadSegment {
        LoadSegment {
            vaddr,
            memsz,
            offset: vaddr,
            filesz: memsz,
            align: 0x4000,
            flags: SegmentFlags {
                read: true,
                write,
                execute: !write,
            },
        }
    }

    #[test]
    fn relro_must_lie_inside_one_writable_segment() {
        let segments = [segment(0x4000, 0x100, false), segment(0x8000, 0x200, true)];
        assert_eq!(
            validate_relro(Some((0x8000, 0x200)), &segments).unwrap(),
            Some(Relro {
                vaddr: 0x8000,
                memsz: 0x200
            })
        );
        assert_eq!(
            Relro {
                vaddr: 0x8540,
                memsz: 0xac0
            }
            .page_range(),
            (0x8000, 0xc000)
        );
        for (vaddr, memsz) in [
            (0x4000, 0x10),          // segmento sem escrita
            (0x8100, 0x200),         // passa do fim do segmento
            (0x7ff0, 0x20),          // começa antes do segmento
            (0x8000, 0),             // vazio
            (u64::MAX - 0x10, 0x20), // overflow
        ] {
            let err = validate_relro(Some((vaddr, memsz)), &segments).unwrap_err();
            assert_eq!(
                err.kind,
                super::super::ErrorKind::Format,
                "{vaddr:#x}: {err}"
            );
        }
    }
}
