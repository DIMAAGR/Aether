//! Carregamento de um [`ElfImage`] validado e chamada de função exportada.
//!
//! O loader decide o layout e as permissões finais a partir dos `PT_LOAD`.
//! A plataforma cria, protege e libera a memória. Os bytes vêm do mesmo
//! buffer que foi validado, então mudanças no arquivo depois da leitura não
//! afetam o que é executado.

use std::fmt;
use std::io;

use super::elf::{ElfImage, LoadSegment, PAGE_SIZE, Symbol};
use crate::platform::macos::memory::{self, Protection, Region, Reservation};

/// Número máximo de argumentos inteiros aceitos por [`LoadedImage::call_i64`].
pub const MAX_ARGS: usize = 2;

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

        for segment in image.segments() {
            let (start, end) = segment.page_range();
            let pages = (start - first_page) as usize..(end - first_page) as usize;
            let data_at = (segment.vaddr - first_page) as usize;
            reservation
                .load(
                    pages,
                    data_at,
                    image.segment_data(segment),
                    protection_for(segment),
                )
                .map_err(|source| LoadError::Host {
                    step: "carga de segmento",
                    source,
                })?;
        }

        Ok(Self {
            reservation,
            first_page,
        })
    }

    pub fn base(&self) -> usize {
        self.reservation.base()
    }

    pub fn len(&self) -> usize {
        self.reservation.len()
    }

    pub fn is_empty(&self) -> bool {
        self.reservation.is_empty()
    }

    /// Endereço no host de um símbolo da imagem.
    pub fn address_of(&self, symbol: &Symbol) -> usize {
        self.base() + (symbol.value - self.first_page) as usize
    }

    /// Proteções efetivas consultadas ao kernel.
    pub fn regions(&self) -> io::Result<Vec<Region>> {
        self.reservation.regions()
    }

    /// Chama `symbol` com até [`MAX_ARGS`] argumentos `int64_t` e retorna o
    /// `int64_t` de `x0`.
    ///
    /// # Safety
    ///
    /// O chamador garante que o código em `symbol` segue a assinatura
    /// `int64_t f(int64_t, ...)` com exatamente `args.len()` argumentos, pela
    /// AAPCS64, e que não depende de nada além dos registradores e da pilha:
    /// sem TLS, syscalls, `x18`, sinais ou unwind. `symbol` precisa ter vindo
    /// de [`ElfImage::find_function`] para a mesma imagem carregada aqui.
    ///
    /// Para essa assinatura, a convenção Darwin arm64 coincide com a AAPCS64
    /// (argumentos em `x0`/`x1`, retorno em `x0`, mesmos registradores
    /// preservados). O alvo `aarch64-apple-darwin` não assina ponteiros de
    /// função (sem arm64e).
    pub unsafe fn call_i64(&self, symbol: &Symbol, args: &[i64]) -> Result<i64, ArityError> {
        let address = self.address_of(symbol);
        // SAFETY: nas conversões abaixo, `find_function` garantiu que o
        // símbolo cai nos bytes de arquivo de um segmento executável, que
        // `load` mapeou como `RX` e que permanece mapeado enquanto `self`
        // estiver vivo, isto é, durante toda a chamada. A assinatura e o
        // comportamento do código são responsabilidade do chamador.
        // `extern "C"` (sem unwind) aborta se algo tentar desenrolar a pilha.
        let result = unsafe {
            match *args {
                [] => {
                    let f: extern "C" fn() -> i64 = std::mem::transmute(address);
                    f()
                }
                [a] => {
                    let f: extern "C" fn(i64) -> i64 = std::mem::transmute(address);
                    f(a)
                }
                [a, b] => {
                    let f: extern "C" fn(i64, i64) -> i64 = std::mem::transmute(address);
                    f(a, b)
                }
                _ => return Err(ArityError(args.len())),
            }
        };
        Ok(result)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ArityError(pub usize);

impl fmt::Display for ArityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} argumentos; o recorte aceita de 0 a {MAX_ARGS}",
            self.0
        )
    }
}

impl std::error::Error for ArityError {}

fn protection_for(segment: &LoadSegment) -> Protection {
    // `validate_load` já rejeitou W+X e segmentos sem leitura.
    match (segment.flags.write, segment.flags.execute) {
        (true, _) => Protection::ReadWrite,
        (false, true) => Protection::ReadExecute,
        (false, false) => Protection::Read,
    }
}
