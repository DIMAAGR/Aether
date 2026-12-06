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
use std::ptr::NonNull;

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

/// Reserva anônima e privada de endereços, inicialmente `PROT_NONE`.
///
/// A reserva é dona do intervalo `[base, base + len)` e o devolve ao kernel
/// no máximo uma vez: por [`Reservation::release`], que confirma a liberação,
/// ou pelo `Drop`, que libera sem relatar o resultado. Os metadados são
/// destruídos nos dois caminhos.
/// Cada intervalo de páginas recebe conteúdo uma única vez, por
/// [`Reservation::load`]. Depois disso, só páginas `RW` aceitam escrita
/// ([`Reservation::write`]), e a única mudança de proteção possível é de
/// `RW` para somente leitura ([`Reservation::make_read_only`]): nenhuma
/// operação acrescenta escrita ou execução a uma página carregada.
#[derive(Debug)]
pub struct Reservation {
    base: NonNull<u8>,
    len: usize,
    /// Intervalos carregados, sem sobreposição, com a proteção atual.
    loaded: Vec<(Range<usize>, Protection)>,
    /// `true` até o kernel confirmar o sucesso de `munmap`.
    mapped: bool,
}

// SAFETY: mover a reserva transfere sua propriedade exclusiva. A
// escrita, publicação e liberação continuam a exigir acesso exclusivo.
unsafe impl Send for Reservation {}
// SAFETY: referências compartilhadas só consultam endereços e proteções.
unsafe impl Sync for Reservation {}

impl Reservation {
    pub fn new(len: usize) -> io::Result<Self> {
        Self::with_hint(len, 0)
    }

    pub(super) fn with_hint(len: usize, hint: usize) -> io::Result<Self> {
        let page = page_size();
        if len == 0 || len % page != 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "tamanho da reserva inválido",
            ));
        }
        // SAFETY: mapeamento anônimo novo, sem endereço fixo; não toca
        // memória existente. O resultado é conferido abaixo.
        let ptr = unsafe {
            libc::mmap(
                hint as *mut libc::c_void,
                len,
                Protection::None.to_native(),
                libc::MAP_PRIVATE | libc::MAP_ANON,
                -1,
                0,
            )
        };
        if ptr == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        let base = NonNull::new(ptr.cast::<u8>()).expect("mmap não retorna nulo em sucesso");
        Ok(Self {
            base,
            len,
            loaded: Vec::new(),
            mapped: true,
        })
    }

    pub fn base(&self) -> usize {
        self.base.as_ptr() as usize
    }

    pub fn len(&self) -> usize {
        self.len
    }

    /// Preenche as páginas `pages` com `data` a partir de `data_at` e aplica
    /// a proteção final. Bytes não cobertos por `data` ficam zerados.
    ///
    /// `pages` precisa ser alinhado à página do host, estar dentro da
    /// reserva e não ter sido carregado antes; `data_at..data_at+len`
    /// precisa caber em `pages`.
    pub fn load(
        &mut self,
        pages: Range<usize>,
        data_at: usize,
        data: &[u8],
        protection: Protection,
    ) -> io::Result<()> {
        let page = page_size();
        if pages.start % page != 0 || pages.end % page != 0 || pages.start >= pages.end {
            return Err(invalid("intervalo não alinhado à página"));
        }
        if pages.end > self.len {
            return Err(invalid("intervalo fora da reserva"));
        }
        let data_end = data_at
            .checked_add(data.len())
            .ok_or_else(|| invalid("dados inválidos"))?;
        if data_at < pages.start || data_end > pages.end {
            return Err(invalid("dados fora do intervalo"));
        }
        if self
            .loaded
            .iter()
            .any(|(r, _)| r.start < pages.end && pages.start < r.end)
        {
            return Err(invalid("intervalo já carregado"));
        }

        #[cfg(feature = "jit-publication")]
        if protection == Protection::ReadExecute {
            // SAFETY: as páginas pertencem à reserva, ainda não foram
            // carregadas e nenhuma referência Rust aponta para elas.
            unsafe {
                jit::publish(
                    self.base() + pages.start,
                    pages.len(),
                    data_at - pages.start,
                    data,
                )?;
            }
            self.loaded.push((pages, protection));
            return Ok(());
        }
        self.protect(&pages, Protection::ReadWrite)?;
        // SAFETY: `data_at..data_end` está dentro da reserva (conferido
        // acima) e as páginas acabaram de receber `PROT_READ|PROT_WRITE`.
        // A origem é um slice Rust e não se sobrepõe à reserva anônima.
        unsafe {
            std::ptr::copy_nonoverlapping(
                data.as_ptr(),
                self.base.as_ptr().add(data_at),
                data.len(),
            );
        }
        self.protect(&pages, protection)?;
        if protection == Protection::ReadExecute {
            // SAFETY: intervalo mapeado e pertencente à reserva. A função
            // só faz manutenção de cache pelo endereço virtual.
            unsafe {
                sys_icache_invalidate(self.base.as_ptr().add(pages.start).cast(), pages.len());
            }
        }
        self.loaded.push((pages, protection));
        Ok(())
    }

    /// Escreve `data` a partir de `at`. O intervalo inteiro precisa estar
    /// num único intervalo carregado com proteção `RW`; a proteção não muda.
    pub fn write(&mut self, at: usize, data: &[u8]) -> io::Result<()> {
        let end = at
            .checked_add(data.len())
            .ok_or_else(|| invalid("escrita fora da reserva"))?;
        let writable = self.loaded.iter().any(|(r, protection)| {
            *protection == Protection::ReadWrite && r.start <= at && end <= r.end
        });
        if !writable {
            return Err(invalid("escrita fora de páginas RW carregadas"));
        }
        // SAFETY: `at..end` está dentro de um intervalo carregado da reserva
        // cuja proteção atual é `PROT_READ|PROT_WRITE`, registrada quando a
        // proteção foi aplicada. A origem é um slice Rust e não se sobrepõe
        // à reserva anônima. Nenhuma referência Rust aponta para o destino.
        unsafe {
            std::ptr::copy_nonoverlapping(data.as_ptr(), self.base.as_ptr().add(at), data.len());
        }
        Ok(())
    }

    /// Torna somente leitura as páginas `pages`, que precisam estar
    /// alinhadas à página do host e dentro de um único intervalo carregado
    /// com proteção `RW`. É a proteção final dessas páginas.
    pub fn make_read_only(&mut self, pages: Range<usize>) -> io::Result<()> {
        let page = page_size();
        if pages.start % page != 0 || pages.end % page != 0 || pages.start >= pages.end {
            return Err(invalid("intervalo não alinhado à página"));
        }
        let index = self
            .loaded
            .iter()
            .position(|(r, protection)| {
                *protection == Protection::ReadWrite && r.start <= pages.start && pages.end <= r.end
            })
            .ok_or_else(|| invalid("intervalo fora de páginas RW carregadas"))?;
        self.protect(&pages, Protection::Read)?;
        let (range, _) = self.loaded.remove(index);
        let parts = [
            (range.start..pages.start, Protection::ReadWrite),
            (pages.clone(), Protection::Read),
            (pages.end..range.end, Protection::ReadWrite),
        ];
        self.loaded
            .extend(parts.into_iter().filter(|(r, _)| !r.is_empty()));
        Ok(())
    }

    fn protect(&self, pages: &Range<usize>, protection: Protection) -> io::Result<()> {
        // SAFETY: `pages` está alinhado e dentro da reserva, que pertence a
        // `self`. Nenhuma referência Rust aponta para essas páginas.
        let rc = unsafe {
            libc::mprotect(
                self.base.as_ptr().add(pages.start).cast(),
                pages.len(),
                protection.to_native(),
            )
        };
        if rc != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// Consulta ao kernel as proteções efetivas de toda a reserva.
    pub fn regions(&self) -> io::Result<Vec<Region>> {
        regions::query(self.base(), self.len)
    }

    /// Libera a reserva e confirma com o kernel que nenhuma região
    /// permanece no intervalo. Retorna o número de bytes liberados.
    ///
    /// Em caso de erro de munmap, Drop ainda possui a reserva. Uma falha
    /// na consulta posterior ao sucesso nunca autoriza nova liberação.
    pub fn release(mut self) -> io::Result<usize> {
        let (base, len) = (self.base(), self.len);
        self.unmap()?;
        let remaining = regions::query(base, len)?;
        if !remaining.is_empty() {
            return Err(io::Error::other(format!(
                "{} região(ões) continuam mapeadas após munmap",
                remaining.len()
            )));
        }
        Ok(len)
    }

    /// Devolve o intervalo ao kernel. Uma liberação confirmada é definitiva.
    fn unmap(&mut self) -> io::Result<()> {
        if !self.mapped {
            return Ok(());
        }
        // SAFETY: a reserva é dona exclusiva do intervalo, e `mapped` garante
        // uma única liberação bem-sucedida. Nenhum ponteiro derivado dela
        // sobrevive: quem chama código convidado mantém a reserva viva
        // durante a chamada.
        let rc = unsafe { libc::munmap(self.base.as_ptr().cast(), self.len) };
        if rc != 0 {
            return Err(io::Error::last_os_error());
        }
        self.mapped = false;
        Ok(())
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        if let Err(error) = self.unmap() {
            // Não há chamador a quem devolver a propriedade no destrutor.
            // O término do runner devolve a reserva ao kernel.
            drop(std::mem::take(&mut self.loaded));
            eprintln!("erro fatal: munmap da reserva falhou no Drop: {error}");
            std::process::abort();
        }
    }
}

fn invalid(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, why.to_owned())
}

unsafe extern "C" {
    // <libkern/OSCacheControl.h>
    fn sys_icache_invalidate(start: *mut libc::c_void, len: libc::size_t);
}

#[cfg(all(test, feature = "aet-103-benchmark"))]
mod publication_benchmark;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protection_at_reports_the_current_stack_page() {
        let marker = 0u8;
        let stack = protection_at(std::ptr::addr_of!(marker) as usize)
            .unwrap()
            .unwrap();
        assert_eq!(stack.to_string(), "rw-");

        let page = page_size();
        let reservation = Reservation::new(page).unwrap();
        assert_eq!(
            protection_at(reservation.base())
                .unwrap()
                .unwrap()
                .to_string(),
            "---"
        );
    }

    #[test]
    fn load_applies_final_protection_without_wx() {
        let page = page_size();
        let mut reservation = Reservation::new(3 * page).unwrap();
        reservation
            .load(0..page, 16, b"dados", Protection::Read)
            .unwrap();
        reservation
            .load(page..2 * page, page, &[0; 4], Protection::ReadExecute)
            .unwrap();

        let regions = reservation.regions().unwrap();
        // Proteção efetiva por thread: com o recurso `jit-publication`, a
        // página RX é publicada por MAP_JIT (kernel `rwx`), mas a efetiva é
        // `r-x`; sem o recurso, a efetiva coincide com a crua.
        let at = |offset: usize| {
            regions
                .iter()
                .find(|r| r.range.contains(&offset))
                .unwrap()
                .effective_protection()
                .to_string()
        };
        assert_eq!(at(0), "r--");
        assert_eq!(at(page), "r-x");
        assert_eq!(at(2 * page), "---");
        assert!(
            regions
                .iter()
                .all(|r| !r.effective_protection().violates_wx())
        );
    }

    #[test]
    fn drop_releases_the_range_after_a_failed_load() {
        crate::shared::testing::isolated(
            module_path!(),
            "drop_releases_the_range_after_a_failed_load",
            || {
                let page = page_size();
                let mut reservation = Reservation::new(4 * page).unwrap();
                reservation
                    .load(0..2 * page, 0, b"dados", Protection::ReadWrite)
                    .unwrap();
                // Segunda carga sobre páginas já carregadas: o erro ocorre com a
                // reserva parcialmente preenchida, como numa falha no meio do load.
                assert!(
                    reservation
                        .load(page..3 * page, page, &[], Protection::Read)
                        .is_err()
                );
                let (base, len) = (reservation.base(), reservation.len());
                assert!(!regions::query(base, len).unwrap().is_empty());
                // Controle: com a reserva viva, a verificação detecta o uso.
                assert!(!isolated::range_is_unmapped(base, len));

                drop(reservation);
                // Neste processo só a thread do teste executa, e nada entre o
                // `Drop` e as verificações aloca memória: a consulta com o
                // resultado vazio não cresce o `Vec`. O intervalo não pode ter
                // sido reaproveitado por outro código.
                assert_eq!(regions::query(base, len).unwrap(), []);
                assert!(isolated::range_is_unmapped(base, len));
            },
        );
    }

    #[test]
    fn write_only_reaches_loaded_read_write_pages() {
        let page = page_size();
        let mut reservation = Reservation::new(3 * page).unwrap();
        reservation.load(0..page, 0, &[], Protection::Read).unwrap();
        reservation
            .load(page..2 * page, page, &[], Protection::ReadWrite)
            .unwrap();

        reservation.write(page + 8, &42u64.to_le_bytes()).unwrap();
        reservation.write(2 * page - 8, &[1; 8]).unwrap();
        for (at, len) in [
            (0, 8),              // página somente leitura
            (2 * page - 4, 8),   // atravessa o fim do intervalo RW
            (2 * page, 8),       // página não carregada
            (usize::MAX - 3, 8), // overflow
        ] {
            assert!(reservation.write(at, &vec![0; len]).is_err(), "{at:#x}");
        }
    }

    #[test]
    fn make_read_only_only_reduces_read_write_pages() {
        let page = page_size();
        let mut reservation = Reservation::new(4 * page).unwrap();
        reservation
            .load(0..page, 0, &[0; 4], Protection::ReadExecute)
            .unwrap();
        reservation
            .load(page..4 * page, page, &[], Protection::ReadWrite)
            .unwrap();

        // Páginas do meio: o intervalo RW é dividido em RW, R e RW. A primeira
        // página é RX; com `jit-publication`, o kernel a reporta `rwx`, então a
        // comparação usa a proteção efetiva por thread (`r-x`).
        reservation.make_read_only(2 * page..3 * page).unwrap();
        let protections: Vec<_> = reservation
            .regions()
            .unwrap()
            .iter()
            .map(|r| (r.range.clone(), r.effective_protection().to_string()))
            .collect();
        assert_eq!(
            protections,
            [
                (0..page, "r-x".to_owned()),
                (page..2 * page, "rw-".to_owned()),
                (2 * page..3 * page, "r--".to_owned()),
                (3 * page..4 * page, "rw-".to_owned()),
            ]
        );
        assert!(reservation.write(2 * page, &[0; 8]).is_err());
        reservation.write(3 * page, &[0; 8]).unwrap();

        for pages in [
            0..page,            // RX não vira R por este caminho
            2 * page..3 * page, // já somente leitura
            page..3 * page,     // atravessa RW e R
            page + 1..2 * page, // desalinhado
            3 * page..5 * page, // fora da reserva
        ] {
            assert!(
                reservation.make_read_only(pages.clone()).is_err(),
                "{pages:?}"
            );
        }
    }

    #[test]
    fn drop_releases_the_range_after_a_failed_relocation() {
        crate::shared::testing::isolated(
            module_path!(),
            "drop_releases_the_range_after_a_failed_relocation",
            || {
                let page = page_size();
                let mut reservation = Reservation::new(2 * page).unwrap();
                reservation.load(0..page, 0, &[], Protection::Read).unwrap();
                reservation
                    .load(page..2 * page, page, &[], Protection::ReadWrite)
                    .unwrap();
                reservation.write(page, &7u64.to_le_bytes()).unwrap();
                // Relocação com destino somente leitura: falha com a imagem
                // carregada e parcialmente relocada.
                assert!(reservation.write(0, &7u64.to_le_bytes()).is_err());
                let (base, len) = (reservation.base(), reservation.len());
                assert!(!isolated::range_is_unmapped(base, len));

                drop(reservation);
                assert_eq!(regions::query(base, len).unwrap(), []);
                assert!(isolated::range_is_unmapped(base, len));
            },
        );
    }

    #[test]
    fn repeated_load_and_release_free_mappings_and_metadata() {
        crate::shared::testing::isolated(
            module_path!(),
            "repeated_load_and_release_free_mappings_and_metadata",
            || {
                let page = page_size();
                let cycle = || {
                    let mut reservation = Reservation::new(4 * page).unwrap();
                    reservation
                        .load(0..page, 0, &[1], Protection::Read)
                        .unwrap();
                    reservation
                        .load(page..2 * page, page, &[0; 8], Protection::ReadExecute)
                        .unwrap();
                    reservation
                        .load(2 * page..4 * page, 2 * page, &[2], Protection::ReadWrite)
                        .unwrap();
                    reservation.make_read_only(2 * page..3 * page).unwrap();
                    let (base, len) = (reservation.base(), reservation.len());
                    assert_eq!(reservation.release().unwrap(), len);
                    (base, len)
                };
                // Aquecimento: alocações preguiçosas do runtime e da libSystem
                // ficam fora da medição.
                cycle();
                const CYCLES: u32 = 1024;
                let before = isolated::heap_blocks_in_use();
                for _ in 0..CYCLES {
                    let (base, len) = cycle();
                    assert!(isolated::range_is_unmapped(base, len));
                }
                let after = isolated::heap_blocks_in_use();
                // Cada reserva guarda os intervalos carregados num `Vec`. Se
                // a liberação deixasse os metadados vivos, sobraria pelo menos
                // um bloco por ciclo. A folga cobre só os blocos que o
                // `malloc` do macOS guarda em caches por CPU depois de um
                // `free` e ainda conta como em uso.
                assert!(
                    after <= before + CYCLES / 64,
                    "{} blocos a mais no heap após {CYCLES} ciclos",
                    after.saturating_sub(before)
                );
            },
        );
    }

    #[test]
    fn failed_unmap_keeps_ownership_until_drop() {
        crate::shared::testing::isolated(
            module_path!(),
            "failed_unmap_keeps_ownership_until_drop",
            || {
                let mut reservation = Reservation::new(page_size()).unwrap();
                let (base, len) = (reservation.base, reservation.len);
                // Um endereço desalinhado é rejeitado pelo kernel antes de tocar
                // o intervalo. Restaure o endereço real antes de executar Drop.
                reservation.base = NonNull::new(base.as_ptr().wrapping_add(1)).unwrap();
                let result = reservation.unmap();
                reservation.base = base;
                assert!(result.is_err());
                assert!(reservation.mapped);
                assert!(!isolated::range_is_unmapped(base.as_ptr() as usize, len));
                drop(reservation);
                assert!(isolated::range_is_unmapped(base.as_ptr() as usize, len));
            },
        );
    }

    #[test]
    fn the_range_is_unmapped_at_most_once() {
        crate::shared::testing::isolated(
            module_path!(),
            "the_range_is_unmapped_at_most_once",
            || {
                let page = page_size();
                let mut reservation = Reservation::new(2 * page).unwrap();
                reservation
                    .load(0..page, 0, b"dados", Protection::ReadWrite)
                    .unwrap();
                let (base, len) = (reservation.base(), reservation.len());
                // Primeira tentativa, como em `release` antes de um erro na
                // confirmação.
                reservation.unmap().unwrap();
                assert!(isolated::range_is_unmapped(base, len));

                // Outro código passa a ocupar o mesmo intervalo.
                assert!(isolated::allocate_at(base, len));
                reservation.unmap().unwrap();
                drop(reservation);
                // Nem a segunda chamada nem o `Drop` liberaram o mapeamento alheio.
                assert!(!isolated::range_is_unmapped(base, len));
                isolated::deallocate(base, len);
                assert!(isolated::range_is_unmapped(base, len));
            },
        );
    }

    /// Execução de um teste em um processo de teste próprio.
    ///
    /// Verificações sobre um intervalo de endereços já liberado só são
    /// confiáveis se nenhuma outra thread puder mapear memória nesse
    /// intervalo. Os testes da biblioteca rodam em paralelo no mesmo
    /// processo, então o teste se reexecuta com `--exact` e
    /// `--test-threads=1`, e o corpo roda apenas no processo filho.
    mod isolated {
        /// Confirma pelo kernel que nenhuma página de `[base, base + len)`
        /// está mapeada: se a alocação em endereço fixo funcionar, o
        /// intervalo estava livre e é devolvido logo em seguida.
        pub(super) fn range_is_unmapped(base: usize, len: usize) -> bool {
            if !allocate_at(base, len) {
                return false;
            }
            deallocate(base, len);
            true
        }

        /// Aloca exatamente `[base, base + len)`. Uma alocação Mach em
        /// endereço fixo, sem `VM_FLAGS_OVERWRITE`, falha com
        /// `KERN_NO_SPACE` se qualquer parte do intervalo estiver em uso.
        pub(super) fn allocate_at(base: usize, len: usize) -> bool {
            let mut address = base as u64;
            // SAFETY: a alocação fixa não sobrescreve mapeamentos existentes
            // e só cria um intervalo novo, que o teste não acessa.
            // `mach_task_self_` é a porta da própria tarefa, inicializada
            // pela libSystem antes de `main`.
            let kr = unsafe {
                mach_vm_allocate(mach_task_self_, &mut address, len as u64, VM_FLAGS_FIXED)
            };
            if kr != KERN_SUCCESS {
                assert_eq!(kr, KERN_NO_SPACE, "mach_vm_allocate falhou: {kr}");
                return false;
            }
            assert_eq!(address, base as u64);
            true
        }

        /// Libera um intervalo criado por [`allocate_at`].
        pub(super) fn deallocate(base: usize, len: usize) {
            // SAFETY: o intervalo foi alocado por `allocate_at` neste teste
            // e não é acessado.
            let kr = unsafe { mach_vm_deallocate(mach_task_self_, base as u64, len as u64) };
            assert_eq!(kr, KERN_SUCCESS);
        }

        /// Blocos vivos em todas as zonas do `malloc`, que é o alocador
        /// global do Rust no macOS. A contagem é exata, ao contrário dos bytes,
        /// que dependem do arredondamento de cada zona.
        pub(super) fn heap_blocks_in_use() -> u32 {
            let mut stats = MallocStatistics::default();
            // SAFETY: zona nula agrega todas as zonas; a função só escreve
            // na estrutura passada, que tem o layout de
            // `malloc_statistics_t` em <malloc/malloc.h>.
            unsafe { malloc_zone_statistics(std::ptr::null_mut(), &mut stats) };
            stats.blocks_in_use
        }

        #[repr(C)]
        #[derive(Default)]
        struct MallocStatistics {
            blocks_in_use: libc::c_uint,
            size_in_use: libc::size_t,
            max_size_in_use: libc::size_t,
            size_allocated: libc::size_t,
        }

        // <mach/kern_return.h> e <mach/vm_statistics.h>
        const KERN_SUCCESS: libc::c_int = 0;
        const KERN_NO_SPACE: libc::c_int = 3;
        const VM_FLAGS_FIXED: libc::c_int = 0;

        unsafe extern "C" {
            // <mach/mach_init.h>
            static mach_task_self_: libc::mach_port_t;
            // <malloc/malloc.h>
            fn malloc_zone_statistics(zone: *mut libc::c_void, stats: *mut MallocStatistics);
            // <mach/mach_vm.h>
            fn mach_vm_allocate(
                target: libc::mach_port_t,
                address: *mut u64,
                size: u64,
                flags: libc::c_int,
            ) -> libc::c_int;
            fn mach_vm_deallocate(
                target: libc::mach_port_t,
                address: u64,
                size: u64,
            ) -> libc::c_int;
        }
    }

    #[test]
    fn load_rejects_overlap_and_misaligned_ranges() {
        let page = page_size();
        let mut reservation = Reservation::new(2 * page).unwrap();
        reservation.load(0..page, 0, &[], Protection::Read).unwrap();
        assert!(reservation.load(0..page, 0, &[], Protection::Read).is_err());
        assert!(reservation.load(1..page, 1, &[], Protection::Read).is_err());
        assert!(
            reservation
                .load(page..2 * page, 0, &[1], Protection::Read)
                .is_err()
        );
        assert!(
            reservation
                .load(page..3 * page, page, &[], Protection::Read)
                .is_err()
        );
    }
}
