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

mod binding;
mod segments;

use std::fmt;
use std::io;

use super::abi::{ArityError, Invocation, ProcessArguments};
use super::elf::{ElfImage, Symbol};
use crate::platforms::memory::{Region, Reservation};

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
        // A vinculação não muda a base e o rollback só usa as reservas.
        // As listas de ciclo de vida pertencem à imagem já vinculada.
        let (base, first_page) = (loaded.base(), loaded.first_page);
        let resolve = |vaddr: &u64| binding::relocated_value(base, first_page, *vaddr as i64);
        loaded.initializers = image.initializers().iter().map(resolve).collect();
        loaded.finalizers = image.finalizers().iter().map(resolve).collect();
        Ok(loaded)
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

    pub fn base(&self) -> usize {
        self.reservation.base()
    }

    pub fn len(&self) -> usize {
        self.reservation.len()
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

#[cfg(test)]
mod compat_4k_tests {
    use super::*;
    use crate::subsystems::execution::elf::ErrorKind;
    use std::path::PathBuf;

    fn fixture_path(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/elf-compat-4k/build")
            .join(name)
    }

    #[test]
    fn compat_4k_relro_fixture_executes_under_strict_wx_while_m00_parse_refuses_it() {
        crate::shared::testing::isolated(module_path!(), "compat_4k_relro_fixture_executes_under_strict_wx_while_m00_parse_refuses_it", || {
            let bytes = std::fs::read(fixture_path("libaether_compat_4k_relro.so")).expect(
                "fixture libaether_compat_4k_relro.so gerada por tests/fixtures/elf-compat-4k/build.sh",
            );

            // Contrato M00 estrito continua recusando qualquer ELF 4 KiB.
            assert_eq!(ElfImage::parse(&bytes).unwrap_err().kind, ErrorKind::Alignment);

            // Modo compatível AET-061 admite o layout 4 KiB separado por PT_GNU_RELRO.
            let image =
                ElfImage::parse_compat_4k(&bytes).expect("parse_compat_4k deve admitir layout W^X");
            assert!(image.is_compat_4k());
            assert!(image.relro().is_some(), "fixture deve declarar PT_GNU_RELRO");

            let loaded = LoadedImage::load(&image, None).expect("carga 4 KiB sob W^X");
            let regions = loaded.regions().expect("consulta mach_vm_region");
            assert!(!regions.is_empty());
            for region in &regions {
                assert!(
                    !(region.protection.write && region.protection.execute),
                    "violação W^X observada no kernel: {region:?}"
                );
            }
            assert!(
                regions
                    .iter()
                    .any(|r| r.protection.read && r.protection.execute && !r.protection.write),
                "esperada região r-x observada pelo kernel: {regions:?}"
            );
            assert!(
                regions
                    .iter()
                    .any(|r| r.protection.read && r.protection.write && !r.protection.execute),
                "esperada região rw- pós-RELRO observada pelo kernel: {regions:?}"
            );

            let sym = image
                .find_function("aether_compat4k_eval")
                .expect("símbolo exportado aether_compat4k_eval");
            // Primeira chamada: mutable_acc (10) += (3+4=7) -> 17; retorna 17 + (3*4=12) = 29.
            // Segunda chamada: mutable_acc (17) += (5+6=11) -> 28; retorna 28 + (5*6=30) = 58.
            let first = unsafe { loaded.call(&sym, Invocation::Int64(&[3, 4])) }
                .expect("primeira chamada");
            let second = unsafe { loaded.call(&sym, Invocation::Int64(&[5, 6])) }
                .expect("segunda chamada");
            assert_eq!(first, 29);
            assert_eq!(second, 58);

            let (freed, _) = loaded.release().expect("liberação confirmada pelo kernel");
            assert!(freed >= 32 * 1024);
        });
    }

    #[test]
    fn compat_4k_without_relro_is_rejected_for_wx_conflict() {
        let bytes = std::fs::read(fixture_path("libaether_compat_4k_conflict.so"))
            .expect("fixture libaether_compat_4k_conflict.so");
        assert_eq!(ElfImage::parse(&bytes).unwrap_err().kind, ErrorKind::Alignment);
        let err = ElfImage::parse_compat_4k(&bytes).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Alignment);
        assert!(err.message.contains("conflito W^X"), "{err}");
    }
}
