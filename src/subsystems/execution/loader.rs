//! Carregamento de um [`ElfImage`] validado e chamada de função exportada.
//!
//! O loader decide o layout e as permissões finais a partir dos `PT_LOAD`.
//! A plataforma cria, protege e libera a memória. Os bytes vêm do mesmo
//! buffer que foi validado, então mudanças no arquivo depois da leitura não
//! afetam o que é executado.
//!
//! A ordem segue o linker do Android: cada segmento é carregado com a
//! proteção pedida pelo ELF, as relocações relativas são escritas em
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

use super::abi::{ArityError, Invocation};
use super::elf::{ElfImage, LoadSegment, PAGE_SIZE, Relocation, Symbol};
use crate::platform::memory::{self, Protection, Region, Reservation};

#[derive(Debug)]
pub enum LoadError {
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
}

impl LoadedImage {
    /// Mapeia os segmentos com as proteções finais pedidas pelo ELF.
    pub fn load(image: &ElfImage<'_>) -> Result<Self, LoadError> {
        let host_page = memory::page_size();
        if PAGE_SIZE as usize % host_page != 0 {
            return Err(LoadError::HostPage(host_page));
        }

        let (first_page, last_page) = image.page_span();
        let span = (last_page - first_page) as usize;
        let mut reservation = Reservation::new(span).map_err(|source| LoadError::Host {
            step: "reserva de endereços",
            source,
        })?;

        for (segment, data) in image.segments_with_data() {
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

        let base = reservation.base();
        for relocation in image.relocations() {
            let value = relocated_value(base, first_page, relocation.addend());
            // Sem underflow: o destino está num PT_LOAD desta imagem.
            let at = (relocation.offset() - first_page) as usize;
            reservation
                .write(at, &(value as u64).to_le_bytes())
                .map_err(|source| LoadError::Host {
                    step: "relocação",
                    source,
                })?;
        }

        if let Some(relro) = image.relro() {
            let (start, end) = relro.page_range();
            reservation
                .make_read_only((start - first_page) as usize..(end - first_page) as usize)
                .map_err(|source| LoadError::Host {
                    step: "proteção RELRO",
                    source,
                })?;
        }

        Ok(Self {
            reservation,
            first_page,
        })
    }

    /// Valor que a relocação escreveu nesta imagem: o endereço no host
    /// correspondente ao addend.
    pub fn relocated_value(&self, relocation: &Relocation) -> usize {
        relocated_value(self.base(), self.first_page, relocation.addend())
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
    /// `invocation`, pela AAPCS64, e que não depende de nada além dos
    /// registradores e da pilha: sem TLS, syscalls, `x18`, sinais ou unwind.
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
    pub fn release(self) -> Result<usize, LoadError> {
        self.reservation
            .release()
            .map_err(|source| LoadError::Host {
                step: "liberação dos mapeamentos",
                source,
            })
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
