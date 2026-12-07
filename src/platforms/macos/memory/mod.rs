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

mod protection;
pub(crate) use protection::protections;
pub use protection::{ObservedProtection, Protection, Region, page_size, protection_at};
mod reservation;
pub use reservation::Reservation;

pub(crate) mod anonymous;
pub(crate) mod copy;
#[cfg(feature = "guest-memory-diagnostics")]
pub(crate) mod diagnostics;
pub(crate) mod file;
#[cfg(feature = "jit-publication")]
mod jit;
mod regions;
pub(crate) mod residency;

unsafe extern "C" {
    // <libkern/OSCacheControl.h>
    fn sys_icache_invalidate(start: *mut libc::c_void, len: libc::size_t);
}

#[cfg(all(test, feature = "aet-103-benchmark"))]
mod publication_benchmark;
