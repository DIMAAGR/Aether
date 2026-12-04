//! Mapeamentos de memória do host no macOS ARM64.
//!
//! Esta fronteira aplica proteções reais e preserva W^X: o tipo
//! [`Protection`] não tem variante gravável e executável. O conteúdo é
//! escrito com a página em `RW` e só depois passa a `RX`, seguido de
//! invalidação do cache de instruções.

use std::io;
use std::ops::Range;
use std::ptr::NonNull;

mod regions;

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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    pub range: Range<usize>,
    pub protection: ObservedProtection,
}

/// Tamanho de página do host em bytes.
pub fn page_size() -> usize {
    // SAFETY: `sysconf` não acessa memória do chamador.
    let size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    usize::try_from(size).expect("tamanho de página positivo")
}

/// Reserva anônima e privada de endereços, inicialmente `PROT_NONE`.
///
/// A reserva é dona do intervalo `[base, base + len)`. [`Reservation::release`]
/// libera e confirma a liberação; o `Drop` libera sem relatar o resultado.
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
}

impl Reservation {
    pub fn new(len: usize) -> io::Result<Self> {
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
                std::ptr::null_mut(),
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
    pub fn release(self) -> io::Result<usize> {
        let (base, len) = (self.base(), self.len);
        // O intervalo é liberado aqui; o `Drop` não pode liberá-lo de novo.
        let this = std::mem::ManuallyDrop::new(self);
        this.unmap()?;
        let remaining = regions::query(base, len)?;
        if !remaining.is_empty() {
            return Err(io::Error::other(format!(
                "{} região(ões) continuam mapeadas após munmap",
                remaining.len()
            )));
        }
        Ok(len)
    }

    fn unmap(&self) -> io::Result<()> {
        // SAFETY: a reserva é dona exclusiva do intervalo e é liberada uma
        // única vez (por `release` ou pelo `Drop`). Nenhum ponteiro derivado
        // dela sobrevive: quem chama código convidado mantém a reserva viva
        // durante a chamada.
        let rc = unsafe { libc::munmap(self.base.as_ptr().cast(), self.len) };
        if rc != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        let result = self.unmap();
        debug_assert!(result.is_ok(), "munmap falhou: {result:?}");
    }
}

fn invalid(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, why.to_owned())
}

unsafe extern "C" {
    // <libkern/OSCacheControl.h>
    fn sys_icache_invalidate(start: *mut libc::c_void, len: libc::size_t);
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let at = |offset: usize| {
            regions
                .iter()
                .find(|r| r.range.contains(&offset))
                .unwrap()
                .protection
                .to_string()
        };
        assert_eq!(at(0), "r--");
        assert_eq!(at(page), "r-x");
        assert_eq!(at(2 * page), "---");
        assert!(
            regions
                .iter()
                .all(|r| !(r.protection.write && r.protection.execute))
        );
    }

    #[test]
    fn drop_releases_the_range_after_a_failed_load() {
        isolated::run("drop_releases_the_range_after_a_failed_load", || {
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
        });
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

        // Páginas do meio: o intervalo RW é dividido em RW, R e RW.
        reservation.make_read_only(2 * page..3 * page).unwrap();
        let protections: Vec<_> = reservation
            .regions()
            .unwrap()
            .iter()
            .map(|r| (r.range.clone(), r.protection.to_string()))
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
        isolated::run("drop_releases_the_range_after_a_failed_relocation", || {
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
        });
    }

    /// Execução de um teste em um processo de teste próprio.
    ///
    /// Verificações sobre um intervalo de endereços já liberado só são
    /// confiáveis se nenhuma outra thread puder mapear memória nesse
    /// intervalo. Os testes da biblioteca rodam em paralelo no mesmo
    /// processo, então o teste se reexecuta com `--exact` e
    /// `--test-threads=1`, e o corpo roda apenas no processo filho.
    mod isolated {
        use std::process::Command;

        const CHILD: &str = "AETHER_ISOLATED_TEST";

        pub(super) fn run(name: &str, body: impl FnOnce()) {
            if std::env::var_os(CHILD).is_some_and(|test| test == name) {
                body();
                return;
            }
            // O libtest nomeia os testes sem o nome do crate.
            let path = module_path!()
                .split_once("::")
                .map(|(_, path)| path)
                .and_then(|path| path.strip_suffix("::isolated"))
                .expect("caminho do módulo de testes");
            let test = format!("{path}::{name}");
            let output = Command::new(std::env::current_exe().unwrap())
                .args([test.as_str(), "--exact", "--test-threads=1"])
                .env(CHILD, name)
                .output()
                .unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(
                output.status.success(),
                "{test} falhou no processo isolado:\n{stdout}\n{stderr}"
            );
            // Um filtro que não encontra o teste também termina com sucesso.
            assert!(
                stdout.contains("test result: ok. 1 passed"),
                "{test} não executou no processo isolado:\n{stdout}"
            );
        }

        /// Confirma pelo kernel que nenhuma página de `[base, base + len)`
        /// está mapeada. Uma alocação Mach em endereço fixo, sem
        /// `VM_FLAGS_OVERWRITE`, falha com `KERN_NO_SPACE` se qualquer parte
        /// do intervalo estiver em uso. Se ela funcionar, o intervalo é
        /// devolvido logo em seguida.
        pub(super) fn range_is_unmapped(base: usize, len: usize) -> bool {
            let mut address = base as u64;
            // SAFETY: a alocação fixa não sobrescreve mapeamentos existentes
            // e só cria um intervalo novo, que é desalocado abaixo, antes de
            // qualquer acesso. `mach_task_self_` é a porta da própria
            // tarefa, inicializada pela libSystem antes de `main`.
            unsafe {
                let task = mach_task_self_;
                let kr = mach_vm_allocate(task, &mut address, len as u64, VM_FLAGS_FIXED);
                if kr != KERN_SUCCESS {
                    assert_eq!(kr, KERN_NO_SPACE, "mach_vm_allocate falhou: {kr}");
                    return false;
                }
                assert_eq!(address, base as u64);
                assert_eq!(mach_vm_deallocate(task, address, len as u64), KERN_SUCCESS);
            }
            true
        }

        // <mach/kern_return.h> e <mach/vm_statistics.h>
        const KERN_SUCCESS: libc::c_int = 0;
        const KERN_NO_SPACE: libc::c_int = 3;
        const VM_FLAGS_FIXED: libc::c_int = 0;

        unsafe extern "C" {
            // <mach/mach_init.h>
            static mach_task_self_: libc::mach_port_t;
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
