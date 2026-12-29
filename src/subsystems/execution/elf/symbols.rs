//! Resolução de funções exportadas pela tabela GNU hash.

use crate::shared::codecs::binary::little_endian::{u16_at, u32_at, u64_at};

use super::RelocationSource;
use super::error::{format_err, unsupported};
use super::{ElfError, ElfImage, ErrorKind};

pub(super) const SYM_SIZE: usize = 24;

const STT_FUNC: u8 = 2;
const STB_GLOBAL: u8 = 1;
const STB_WEAK: u8 = 2;
const STV_DEFAULT: u8 = 0;
const STV_PROTECTED: u8 = 3;
const SHN_UNDEF: u16 = 0;
const SHN_LORESERVE: u16 = 0xff00;

/// Função exportada encontrada na tabela dinâmica. O endereço cai nos
/// bytes de arquivo de um segmento executável da imagem que a resolveu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Symbol {
    name: String,
    value: u64,
    size: u64,
}

impl Symbol {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Endereço virtual ELF da função.
    pub fn value(&self) -> u64 {
        self.value
    }

    pub fn size(&self) -> u64 {
        self.size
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

impl ElfImage<'_> {
    /// Resolve uma função exportada pela tabela `DT_GNU_HASH`.
    ///
    /// O endereço precisa cair dentro dos bytes de arquivo de um segmento
    /// executável.
    pub fn find_function(&self, name: &str) -> Result<Symbol, ElfError> {
        let (_, sym) = self
            .gnu_lookup(name, None)?
            .ok_or_else(|| ElfError::new(ErrorKind::Symbol, format!("`{name}` não é exportado")))?;
        self.callable(name, sym)
    }

    /// A chamada direta e a definição ABS64 exigem as mesmas verificações
    /// depois de conferir o nome e o índice na imagem emprestada.
    fn callable(&self, name: &str, sym: RawSymbol) -> Result<Symbol, ElfError> {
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

    pub(super) fn absolute_symbol(&self, index: u64) -> Result<RelocationSource, ElfError> {
        let sym = self.read_symbol(index)?;
        if sym.info != (STB_GLOBAL << 4 | STT_FUNC) || sym.other != STV_DEFAULT {
            return Err(unsupported("ABS64 requer função GLOBAL DEFAULT"));
        }
        let name = self.string_at(sym.name.into())?;
        if name.is_empty() || name.len() > 255 {
            return Err(unsupported(
                "nome de função ABS64 fora do limite de 1..255 bytes",
            ));
        }
        if sym.shndx == SHN_UNDEF {
            return Ok(RelocationSource::Imported(name.to_owned()));
        }
        let resolved = self.gnu_lookup(name, Some((index, sym)))?;
        if resolved.map(|(i, _)| i) != Some(index) {
            return Err(format_err("definição ABS64 inconsistente com DT_GNU_HASH"));
        }
        Ok(RelocationSource::Defined(self.callable(name, sym)?))
    }

    pub(super) fn read_string(&self, offset: u64) -> Result<String, ElfError> {
        Ok(self.string_at(offset)?.to_owned())
    }

    fn string_at(&self, offset: u64) -> Result<&str, ElfError> {
        if offset >= self.tables.strsz {
            return Err(format_err("nome fora da tabela de strings"));
        }
        let table = self.read_vaddr(self.tables.strtab, self.tables.strsz)?;
        let rest = &table[offset as usize..];
        let end = rest
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| format_err("nome sem terminador na tabela de strings"))?;
        std::str::from_utf8(&rest[..end]).map_err(|_| format_err("nome não é UTF-8"))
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

    /// Devolve índice e linha da `.dynsym` juntos. ABS64 já leu uma linha
    /// desta imagem. Só seu índice pode reutilizá-la, e colisões do hash
    /// ainda exigem comparar o nome completo de cada candidato.
    fn gnu_lookup(
        &self,
        name: &str,
        known: Option<(u64, RawSymbol)>,
    ) -> Result<Option<(u64, RawSymbol)>, ElfError> {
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
                let sym = match known {
                    Some((i, sym)) if i == index => sym,
                    _ => self.read_symbol(index)?,
                };
                if self.string_at(sym.name as u64)? == name {
                    return Ok(Some((index, sym)));
                }
            }
            if chain_hash & 1 != 0 {
                return Ok(None);
            }
            index += 1;
        }
    }
}

/// Hash do `DT_GNU_HASH` (djb2 com multiplicador 33).
fn gnu_hash(name: &[u8]) -> u32 {
    name.iter()
        .fold(5381u32, |h, &c| h.wrapping_mul(33).wrapping_add(c as u32))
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
}
