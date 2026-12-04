//! Leitura de PT_DYNAMIC e admissão de suas entradas.

use crate::shared::codecs::binary::little_endian::u64_at;

use super::error::{format_err, unsupported};
use super::symbols::SYM_SIZE;
use super::{DynamicTables, ElfError, ElfImage};

const DYN_SIZE: usize = 16;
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

impl ElfImage<'_> {
    pub(super) fn parse_dynamic(&mut self, dynamic: (u64, u64)) -> Result<(), ElfError> {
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
        let mut needed = None;
        let mut runpath = None;
        let mut rpath = false;
        let mut rela = None;
        let mut rela_size = None;
        let mut rela_entry = None;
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
                DT_FLAGS | DT_FLAGS_1 | DT_BIND_NOW | DT_DEBUG | DT_HASH | DT_PLTGOT => {}
                DT_VERSYM | DT_VERDEF | DT_VERDEFNUM => self.versioned_symbols = true,
                DT_RPATH => rpath = true,
                DT_RUNPATH if runpath.is_some() => {
                    return Err(format_err("DT_RUNPATH duplicado"));
                }
                DT_RUNPATH => runpath = Some(value),
                DT_NEEDED if needed.is_some() => {
                    return Err(unsupported("mais de um DT_NEEDED"));
                }
                DT_NEEDED => needed = Some(value),
                DT_VERNEED | DT_VERNEEDNUM => {
                    return Err(unsupported("versões de símbolos importados (DT_VERNEED)"));
                }
                DT_INIT | DT_FINI | DT_INIT_ARRAY | DT_FINI_ARRAY | DT_PREINIT_ARRAY
                | DT_INIT_ARRAYSZ | DT_FINI_ARRAYSZ | DT_PREINIT_ARRAYSZ => {
                    return Err(unsupported("inicializadores ou finalizadores"));
                }
                DT_TEXTREL => return Err(unsupported("DT_TEXTREL")),
                DT_RELA => rela = Some(value),
                DT_RELASZ => rela_size = Some(value),
                DT_RELAENT => rela_entry = Some(value),
                // Contagem informativa de relocações relativas; o linker do
                // Android também a ignora.
                DT_RELACOUNT => {}
                DT_REL | DT_RELSZ | DT_RELENT | DT_RELCOUNT => {
                    return Err(unsupported("relocações sem addend (DT_REL)"));
                }
                DT_JMPREL | DT_PLTREL | DT_PLTRELSZ => {
                    return Err(unsupported("relocações de PLT (DT_JMPREL)"));
                }
                DT_RELR | DT_RELRSZ | DT_RELRENT | DT_ANDROID_RELR | DT_ANDROID_RELRSZ
                | DT_ANDROID_RELRENT => {
                    return Err(unsupported("relocações compactadas (DT_RELR)"));
                }
                DT_ANDROID_REL | DT_ANDROID_RELSZ | DT_ANDROID_RELA | DT_ANDROID_RELASZ => {
                    return Err(unsupported(
                        "relocações empacotadas do Android (DT_ANDROID_RELA)",
                    ));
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
        if let Some(offset) = needed {
            let name = self.read_string(offset)?;
            if name != "libaether_provider.so" {
                return Err(unsupported(format!("DT_NEEDED fora da prova: {name}")));
            }
            if rpath
                || runpath.map(|v| self.read_string(v)).transpose()?.as_deref() != Some("$ORIGIN")
            {
                return Err(unsupported("DT_NEEDED requer DT_RUNPATH=$ORIGIN"));
            }
            self.needed = Some(name);
        }
        self.relocations = match (rela, rela_size) {
            (Some(table), Some(size)) => self.parse_rela(table, size, rela_entry)?,
            (None, None) if rela_entry.is_none() => Vec::new(),
            _ => return Err(format_err("DT_RELA, DT_RELASZ e DT_RELAENT incompletos")),
        };
        Ok(())
    }
}
