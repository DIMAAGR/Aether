//! Mapeamentos de memória do host no macOS ARM64.
//!
//! Esta fronteira aplica proteções reais e preserva W^X: o tipo
//! [`Protection`] não tem variante gravável e executável. O conteúdo é
//! escrito com a página em `RW` e só depois passa a `RX`, seguido de
//! invalidação do cache de instruções.
//!
//! Com o recurso experimental `jit-publication` (AET-093), páginas
//! carregadas como RX são publicadas por `MAP_JIT` ([`jit`]). O kernel relata
//! essas regiões como `rwx`, com W^X aplicado por thread; [`Region`] as
//! identifica pela marca da publicação e informa a proteção efetiva `r-x`.

use std::io;
use std::ops::Range;
mod reservation;
pub use reservation::Reservation;

pub(crate) mod anonymous;
pub(crate) mod copy;
pub(crate) mod file;
#[cfg(feature = "jit-publication")]
mod jit;
mod regions;
pub(crate) mod residency;

/// Proteções que a plataforma aceita aplicar. Não existe `RWX`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    None,
    Read,
    ReadWrite,
    ReadExecute,
}

impl Protection {
    fn to_native(self) -> libc::c_int {
        match self {
            Self::None => libc::PROT_NONE,
            Self::Read => libc::PROT_READ,
            Self::ReadWrite => libc::PROT_READ | libc::PROT_WRITE,
            Self::ReadExecute => libc::PROT_READ | libc::PROT_EXEC,
        }
    }
}

/// Proteção observada pelo kernel em uma região.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservedProtection {
    pub read: bool,
    pub write: bool,
    pub execute: bool,
}

impl ObservedProtection {
    /// A proteção reportada é, ao mesmo tempo, gravável e executável. Aplica-se
    /// à proteção crua do kernel e à efetiva: o chamador escolhe qual compara.
    pub(crate) fn violates_wx(self) -> bool {
        self.write && self.execute
    }
}

impl std::fmt::Display for ObservedProtection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let r = if self.read { 'r' } else { '-' };
        let w = if self.write { 'w' } else { '-' };
        let x = if self.execute { 'x' } else { '-' };
        write!(f, "{r}{w}{x}")
    }
}

/// Região contígua com a mesma proteção, relativa à base da reserva.
///
/// Três conceitos ficam separados: [`protection`](Self::protection) é o que o
/// kernel reporta, sem interpretação; [`jit`](Self::jit) é o mecanismo de
/// publicação; e [`effective_protection`](Self::effective_protection) é a
/// proteção que uma thread em modo de execução observa. A marca `jit`, sozinha,
/// não prova W^X — a análise de segurança da AET-093 ficou inconclusiva.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    pub range: Range<usize>,
    /// Proteção crua reportada pelo kernel. Para código publicado por
    /// `MAP_JIT`, é `rwx`.
    pub protection: ObservedProtection,
    /// Código publicado por `MAP_JIT` (AET-093), identificado pela marca da
    /// região. Sempre `false` sem o recurso `jit-publication`. Indica apenas o
    /// mecanismo; não é prova de que a página não seja gravável.
    pub jit: bool,
}

impl Region {
    /// Proteção que uma thread em modo de execução observa. Para uma região
    /// `MAP_JIT`, o kernel reporta `rwx`, mas a thread que executa não grava: a
    /// janela de escrita é por thread e pertence ao publicador. Isso **não** é
    /// uma fronteira contra código nativo hostil, que pode abrir a própria
    /// janela (investigação de segurança inconclusiva da AET-093); é a proteção
    /// observável pelo convidado para o código que o Aether publicou.
    pub fn effective_protection(&self) -> ObservedProtection {
        if self.jit {
            ObservedProtection {
                write: false,
                ..self.protection
            }
        } else {
            self.protection
        }
    }
}

impl std::fmt::Display for Region {
    /// Mostra a proteção efetiva por thread, que é a observável pelo convidado.
    /// A proteção crua do kernel e o mecanismo `MAP_JIT` aparecem no resumo de
    /// W^X do runner, não aqui, para não contradizer o que o convidado vê.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "+{:#07x}..+{:#07x} {}",
            self.range.start,
            self.range.end,
            self.effective_protection()
        )
    }
}

/// Proteções efetivas no intervalo fornecido, relativas ao seu início.
pub(crate) fn protections(range: Range<usize>) -> io::Result<Vec<Region>> {
    regions::query(range.start, range.len())
}

/// Tamanho de página do host em bytes.
pub fn page_size() -> usize {
    // SAFETY: `sysconf` não acessa memória do chamador.
    let size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    usize::try_from(size).expect("tamanho de página positivo")
}

/// Proteção efetiva por thread da página do host que contém `address`, ou
/// `None` se ela não estiver mapeada. É a proteção observável pelo convidado:
/// para código publicado por `MAP_JIT`, `r-x`, embora o kernel relate `rwx`
/// (ver [`Region::effective_protection`]).
pub fn protection_at(address: usize) -> io::Result<Option<ObservedProtection>> {
    let page = page_size();
    let regions = regions::query(address & !(page - 1), page)?;
    Ok(regions
        .first()
        .filter(|r| r.range.start == 0)
        .map(Region::effective_protection))
}

unsafe extern "C" {
    // <libkern/OSCacheControl.h>
    fn sys_icache_invalidate(start: *mut libc::c_void, len: libc::size_t);
}

#[cfg(all(test, feature = "aet-103-benchmark"))]
mod publication_benchmark;
