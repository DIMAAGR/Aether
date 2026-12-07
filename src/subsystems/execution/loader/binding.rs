use super::{LoadError, LoadedImage};
use crate::subsystems::execution::elf::{ElfImage, RelocationSource, Symbol};

/// Endereço virtual da imagem antes da aplicação da base de carga.
#[repr(transparent)]
struct ElfVaddr(u64);

/// Deslocamento que já passou pelos limites da reserva desta imagem.
#[derive(Debug, PartialEq, Eq)]
#[repr(transparent)]
struct ImageOffset(usize);

impl ElfVaddr {
    fn offset_in(self, first_page: Self, len: usize) -> Option<ImageOffset> {
        let offset = self.0.checked_sub(first_page.0)? as usize;
        (offset < len).then_some(ImageOffset(offset))
    }
}

impl LoadedImage {
    pub(super) fn bind(
        &mut self,
        image: &ElfImage<'_>,
        provider: Option<&ElfImage<'_>>,
    ) -> Result<(), LoadError> {
        let first_page = self.first_page;
        for relocation in image.relocations() {
            let symbol_base = match relocation.source() {
                RelocationSource::Relative(_) => self.base().wrapping_sub(first_page as usize),
                RelocationSource::Defined(symbol) => {
                    self.address_of(symbol).expect("definição admitida")
                }
                RelocationSource::Imported(name) => {
                    let diagnostic = |reason: &str| {
                        LoadError::Binding(format!(
                            "{}: ABS64 em {:#x}, provedor {}: {reason}",
                            image.soname().unwrap_or("(sem SONAME)"),
                            relocation.offset(),
                            image.needed().unwrap_or("(sem DT_NEEDED)")
                        ))
                    };
                    let (elf, loaded) =
                        provider.zip(self.dependency.as_ref()).ok_or_else(|| {
                            diagnostic(&format!("importação de `{name}` sem provedor"))
                        })?;
                    let symbol = elf
                        .find_function(name)
                        .map_err(|e| diagnostic(&e.to_string()))?;
                    loaded
                        .address_of(&symbol)
                        .expect("definição admitida no provedor")
                }
            };
            let value = symbol_base.wrapping_add_signed(relocation.addend() as isize);
            // Sem underflow: o destino está num PT_LOAD desta imagem.
            let at = (relocation.offset() - first_page) as usize;
            self.reservation
                .write(at, &(value as u64).to_le_bytes())
                .map_err(|source| LoadError::Host {
                    step: "relocação",
                    source,
                })?;
        }

        if let Some(relro) = image.relro() {
            let (start, end) = relro.page_range();
            self.reservation
                .make_read_only((start - first_page) as usize..(end - first_page) as usize)
                .map_err(|source| LoadError::Host {
                    step: "proteção RELRO",
                    source,
                })?;
        }

        Ok(())
    }

    pub fn relative_value(&self, addend: i64) -> usize {
        relocated_value(self.base(), self.first_page, addend)
    }

    /// Endereço no host de um símbolo, se ele estiver dentro da reserva
    /// desta imagem.
    pub(super) fn address_of(&self, symbol: &Symbol) -> Option<usize> {
        let offset = ElfVaddr(symbol.value()).offset_in(ElfVaddr(self.first_page), self.len())?;
        Some(self.base() + offset.0)
    }
}

/// `load_bias + r_addend`, módulo 2^64, como no Android. A base de carga é
/// `base - primeira página`; o addend é um endereço virtual ELF com sinal.
pub(super) fn relocated_value(base: usize, first_page: u64, addend: i64) -> usize {
    let load_bias = (base as u64).wrapping_sub(first_page);
    load_bias.wrapping_add(addend as u64) as usize
}

#[cfg(test)]
mod tests {
    use super::{ElfVaddr, ImageOffset, relocated_value};

    #[test]
    fn symbol_offset_excludes_addresses_before_the_image_and_at_its_end() {
        let offset = |value| ElfVaddr(value).offset_in(ElfVaddr(0x4000), 0x1000);
        assert_eq!(offset(0x3fff), None);
        assert_eq!(offset(0x4000), Some(ImageOffset(0)));
        assert_eq!(offset(0x4fff), Some(ImageOffset(0xfff)));
        assert_eq!(offset(0x5000), None);
    }

    #[test]
    fn nonzero_first_page_and_wrapping_signed_addends() {
        assert_eq!(relocated_value(0x8000, 0x4000, 0x4008), 0x8008);
        assert_eq!(relocated_value(0x4000, 0x8000, -1), usize::MAX - 0x4000);
        assert_eq!(relocated_value(usize::MAX, 0, 2), 1);
    }
}
