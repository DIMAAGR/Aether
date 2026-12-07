//! Carregamento de um [`ElfImage`] validado e chamada de função exportada.
//!
//! O loader decide o layout e as permissões finais a partir dos `PT_LOAD`.
//! A plataforma cria, protege e libera a memória. Os bytes vêm do mesmo
//! buffer que foi validado, então mudanças no arquivo depois da leitura não
//! afetam o que é executado.
//!
//! A ordem segue o linker do Android: cada segmento é carregado com a
//! proteção pedida pelo ELF, as relocações RELA são escritas em
//! páginas `RW` e só então as páginas de `PT_GNU_RELRO` passam a somente
//! leitura. `RW` é a proteção temporária dessas páginas, e `R` a final.
//! Nenhuma página é gravável e executável em momento algum. Se uma etapa
//! falhar, o `Drop` da reserva libera tudo o que já foi mapeado.
//!
//! O loader só escreve onde a admissão permitiu: o destino de cada relocação
//! está num `PT_LOAD` gravável, e a plataforma recusa escrita fora de
//! páginas `RW` carregadas. O valor escrito é calculado módulo 2^64, como no
//! Android, e nunca é acessado pelo loader.

use std::fmt;
use std::io;

use super::abi::{ArityError, Invocation, ProcessArguments};
use super::elf::{ElfImage, LoadSegment, PAGE_SIZE, RelocationSource, Symbol};
use crate::platforms::memory::{self, Protection, Region, Reservation};

#[derive(Debug)]
pub enum LoadError {
    Binding(String),
    /// A página do host não é compatível com o contrato de 16 KiB.
    HostPage(usize),
    /// O host recusou uma operação de memória.
    Host {
        step: &'static str,
        source: io::Error,
    },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Binding(message) => write!(f, "vinculação: {message}"),
            Self::HostPage(size) => write!(
                f,
                "página do host de {size} bytes não divide a página de 16 KiB do contrato"
            ),
            Self::Host { step, source } => write!(f, "{step}: {source}"),
        }
    }
}

impl std::error::Error for LoadError {}

/// Imagem mapeada no processo atual. Os mapeamentos são liberados no `Drop`.
#[derive(Debug)]
pub struct LoadedImage {
    reservation: Reservation,
    /// Endereço virtual ELF que corresponde ao início da reserva.
    first_page: u64,
    dependency: Option<Box<LoadedImage>>,
    /// Endereços no host de `DT_INIT_ARRAY` e `DT_FINI_ARRAY`, validados no parse.
    initializers: Vec<usize>,
    finalizers: Vec<usize>,
}

impl LoadedImage {
    /// Uma dependência folha pertence à imagem consumidora até o fim da chamada.
    pub fn load(image: &ElfImage<'_>, provider: Option<&ElfImage<'_>>) -> Result<Self, LoadError> {
        let dependency = match (image.needed(), provider) {
            (None, None) => None,
            (Some(name), Some(elf))
                if elf.soname() == Some(name)
                    && elf.needed().is_none()
                    && !elf.versioned_symbols() =>
            {
                Some(Box::new(Self::load(elf, None)?))
            }
            _ => return Err(LoadError::Binding(
                "DT_NEEDED requer provedor folha com SONAME correspondente e símbolos sem versão"
                    .into(),
            )),
        };
        let mut loaded = Self::map(image)?;
        loaded.dependency = dependency;
        let (base, first_page) = (loaded.base(), loaded.first_page);
        let resolve = |vaddr: &u64| relocated_value(base, first_page, *vaddr as i64);
        loaded.initializers = image.initializers().iter().map(resolve).collect();
        loaded.finalizers = image.finalizers().iter().map(resolve).collect();
        if let Err(error) = loaded.bind(image, provider) {
            let (main, dependency) = loaded.release()?;
            return Err(match error {
                LoadError::Binding(message) => LoadError::Binding(format!(
                    "{message}; rollback confirmado pelo kernel (consumidor {main} bytes, provedor {} bytes)",
                    dependency.unwrap_or(0)
                )),
                other => other,
            });
        }
        Ok(loaded)
    }

    fn map(image: &ElfImage<'_>) -> Result<Self, LoadError> {
        Self::map_segments(image.segments(), image.bytes())
    }

    // Os dois chamadores fornecem os PT_LOAD já validados para estes bytes.
    pub(super) fn map_segments(segments: &[LoadSegment], bytes: &[u8]) -> Result<Self, LoadError> {
        Self::map_segments_with_code(segments, bytes, &[])
    }

    pub(super) fn map_segments_with_code(
        segments: &[LoadSegment],
        bytes: &[u8],
        extra: &[u8],
    ) -> Result<Self, LoadError> {
        let host_page = memory::page_size();
        if PAGE_SIZE as usize % host_page != 0 {
            return Err(LoadError::HostPage(host_page));
        }

        let first_page = segments[0].page_range().0;
        let last_page = segments.last().expect("PT_LOAD admitido").page_range().1;
        let span = (last_page - first_page) as usize;
        let len = span + extra.len().next_multiple_of(PAGE_SIZE as usize);
        let mut reservation = Reservation::new(len).map_err(|source| LoadError::Host {
            step: "reserva de endereços",
            source,
        })?;

        for segment in segments {
            let file = segment.offset() as usize;
            let data = &bytes[file..file + segment.filesz() as usize];
            let (start, end) = segment.page_range();
            let pages = (start - first_page) as usize..(end - first_page) as usize;
            let data_at = (segment.vaddr() - first_page) as usize;
            reservation
                .load(pages, data_at, data, protection_for(segment))
                .map_err(|source| LoadError::Host {
                    step: "carga de segmento",
                    source,
                })?;
        }

        if !extra.is_empty() {
            reservation
                .load(span..len, span, extra, Protection::ReadExecute)
                .map_err(|source| LoadError::Host {
                    step: "carga do código do backend",
                    source,
                })?;
        }
        Ok(Self {
            reservation,
            first_page,
            dependency: None,
            initializers: Vec::new(),
            finalizers: Vec::new(),
        })
    }

    fn bind(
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

    /// Executa os inicializadores como o linker do Android depois de
    /// relocar e selar RELRO: os da dependência antes, cada array na ordem.
    /// Retorna quantos rodaram nesta imagem e na dependência.
    ///
    /// # Safety
    ///
    /// Os mesmos requisitos de [`Self::call`]: o código convidado segue a
    /// AAPCS64 e o recorte da prova. Chamar uma única vez por carga.
    pub unsafe fn initialize(&self, arguments: ProcessArguments) -> (usize, usize) {
        // SAFETY: repassa o contrato deste método à dependência.
        let dependency = self
            .dependency
            .as_ref()
            .map_or(0, |d| unsafe { d.initialize(arguments).0 });
        for &address in &self.initializers {
            // SAFETY: endereço validado num PT_LOAD executável desta reserva viva.
            unsafe { super::abi::call_lifecycle(address, Some(arguments)) };
        }
        (self.initializers.len(), dependency)
    }

    /// Executa os finalizadores antes da liberação: os desta imagem em ordem
    /// inversa, depois os da dependência.
    ///
    /// # Safety
    ///
    /// Os de [`Self::initialize`], que precisa ter rodado antes.
    pub unsafe fn finalize(&self) -> (usize, usize) {
        for &address in self.finalizers.iter().rev() {
            // SAFETY: endereço validado num PT_LOAD executável desta reserva viva.
            unsafe { super::abi::call_lifecycle(address, None) };
        }
        // SAFETY: repassa o contrato deste método à dependência.
        let dependency = self
            .dependency
            .as_ref()
            .map_or(0, |d| unsafe { d.finalize().0 });
        (self.finalizers.len(), dependency)
    }

    pub fn dependency(&self) -> Option<&Self> {
        self.dependency.as_deref()
    }

    pub fn relative_value(&self, addend: i64) -> usize {
        relocated_value(self.base(), self.first_page, addend)
    }

    pub fn base(&self) -> usize {
        self.reservation.base()
    }

    pub fn len(&self) -> usize {
        self.reservation.len()
    }

    /// Endereço no host de um símbolo, se ele estiver dentro da reserva
    /// desta imagem.
    fn address_of(&self, symbol: &Symbol) -> Option<usize> {
        let offset = symbol.value().checked_sub(self.first_page)? as usize;
        (offset < self.len()).then(|| self.base() + offset)
    }

    /// Proteções efetivas consultadas ao kernel.
    pub fn regions(&self) -> io::Result<Vec<Region>> {
        self.reservation.regions()
    }

    /// Chama `symbol` com a assinatura descrita por `invocation` e retorna o
    /// valor de `x0` (ou de `w0`, estendido com sinal, para 32 bits).
    ///
    /// # Safety
    ///
    /// O chamador garante que o código em `symbol` segue a assinatura de
    /// `invocation`, pela AAPCS64, e só usa os recursos concedidos pela chamada.
    /// Na assinatura mista, o callback é síncrono, usa a assinatura inteira
    /// declarada e retorna antes da liberação da imagem. O convidado
    /// não usa TLS, syscalls, `x18`, sinais ou unwind.
    /// `symbol` precisa ter vindo de [`ElfImage::find_function`] para a mesma
    /// imagem carregada aqui.
    ///
    /// O alvo `aarch64-apple-darwin` não assina ponteiros de função (sem
    /// arm64e). A equivalência de convenção está descrita em [`super::abi`].
    pub unsafe fn call(
        &self,
        symbol: &Symbol,
        invocation: Invocation<'_>,
    ) -> Result<i64, ArityError> {
        // Um símbolo de outra imagem viola o contrato; fora da reserva, a
        // chamada nem chega a acontecer.
        let address = self
            .address_of(symbol)
            .expect("símbolo fora da imagem carregada");
        // SAFETY: pelo contrato deste método, o símbolo vem desta imagem e
        // aponta para código mapeado como RX que permanece vivo durante a chamada.
        // O chamador garante a assinatura e o comportamento do código.
        unsafe { super::abi::call(address, invocation) }
    }

    /// Libera os mapeamentos e confirma com o host que o intervalo ficou
    /// vazio. Retorna os bytes liberados.
    pub fn release(self) -> Result<(usize, Option<usize>), LoadError> {
        let main = self
            .reservation
            .release()
            .map_err(|source| LoadError::Host {
                step: "liberação dos mapeamentos",
                source,
            })?;
        let dependency = self
            .dependency
            .map(|d| d.release().map(|(size, _)| size))
            .transpose()?;
        Ok((main, dependency))
    }
}

/// `load_bias + r_addend`, módulo 2^64, como no Android. A base de carga é
/// `base - primeira página`; o addend é um endereço virtual ELF com sinal.
fn relocated_value(base: usize, first_page: u64, addend: i64) -> usize {
    let load_bias = (base as u64).wrapping_sub(first_page);
    load_bias.wrapping_add(addend as u64) as usize
}

fn protection_for(segment: &LoadSegment) -> Protection {
    // `validate_load` já rejeitou W+X e segmentos sem leitura.
    let flags = segment.flags();
    match (flags.write, flags.execute) {
        (true, _) => Protection::ReadWrite,
        (false, true) => Protection::ReadExecute,
        (false, false) => Protection::Read,
    }
}

#[cfg(test)]
mod tests {
    use super::relocated_value;
    #[test]
    fn nonzero_first_page_and_wrapping_signed_addends() {
        assert_eq!(relocated_value(0x8000, 0x4000, 0x4008), 0x8008);
        assert_eq!(relocated_value(0x4000, 0x8000, -1), usize::MAX - 0x4000);
        assert_eq!(relocated_value(usize::MAX, 0, 2), 1);
    }
}
