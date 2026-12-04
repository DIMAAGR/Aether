//! Mapeamentos de memória do host no macOS ARM64.
//!
//! Esta fronteira aplica proteções reais e preserva W^X: o tipo
//! [`Protection`] não tem variante gravável e executável. O conteúdo é
//! escrito com a página em `RW` e só depois passa a `RX`, seguido de
//! invalidação do cache de instruções.

use std::io;
use std::ops::Range;
use std::ptr::NonNull;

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
/// A reserva é dona do intervalo `[base, base + len)` e o libera com
/// `munmap` no `Drop`. Cada intervalo de páginas recebe conteúdo uma única
/// vez, por [`Reservation::load`].
#[derive(Debug)]
pub struct Reservation {
    base: NonNull<u8>,
    len: usize,
    loaded: Vec<Range<usize>>,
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
                libc::PROT_NONE,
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

    pub fn is_empty(&self) -> bool {
        self.len == 0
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
        let invalid = |why: &str| io::Error::new(io::ErrorKind::InvalidInput, why.to_owned());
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
            .any(|r| r.start < pages.end && pages.start < r.end)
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
        self.loaded.push(pages);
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
        let start = self.base() as u64;
        let end = start + self.len as u64;
        let mut regions = Vec::new();
        let mut address = start;

        while address < end {
            let mut region_address = address;
            let mut size: u64 = 0;
            let mut info = VmRegionBasicInfo64::default();
            let mut count = VM_REGION_BASIC_INFO_COUNT_64;
            let mut object_name: libc::mach_port_t = 0;
            // SAFETY: todos os ponteiros apontam para locais válidos e
            // alinhados; `count` informa o tamanho de `info` em palavras de
            // 32 bits, como a interface Mach exige. `mach_task_self_` é
            // inicializada pela libSystem antes de `main` e nunca muda.
            let kr = unsafe {
                mach_vm_region(
                    mach_task_self_,
                    &mut region_address,
                    &mut size,
                    VM_REGION_BASIC_INFO_64,
                    (&mut info as *mut VmRegionBasicInfo64).cast(),
                    &mut count,
                    &mut object_name,
                )
            };
            if kr != 0 {
                return Err(io::Error::other(format!("mach_vm_region falhou: {kr}")));
            }
            if region_address >= end {
                break;
            }
            let from = region_address.max(start);
            let to = (region_address + size).min(end);
            let protection = info.protection;
            regions.push(Region {
                range: (from - start) as usize..(to - start) as usize,
                protection: ObservedProtection {
                    read: protection & libc::PROT_READ != 0,
                    write: protection & libc::PROT_WRITE != 0,
                    execute: protection & libc::PROT_EXEC != 0,
                },
            });
            address = to;
        }
        Ok(regions)
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        // SAFETY: a reserva é dona exclusiva do intervalo e nenhum ponteiro
        // derivado dela sobrevive ao `Drop` (o chamador do código convidado
        // mantém a reserva viva durante a chamada).
        let rc = unsafe { libc::munmap(self.base.as_ptr().cast(), self.len) };
        debug_assert_eq!(rc, 0, "munmap falhou: {}", io::Error::last_os_error());
    }
}

// Interfaces Darwin sem binding no crate `libc`.
// <mach/vm_region.h>: as estruturas usam `#pragma pack(4)`.
const VM_REGION_BASIC_INFO_64: libc::c_int = 9;
const VM_REGION_BASIC_INFO_COUNT_64: u32 =
    (std::mem::size_of::<VmRegionBasicInfo64>() / std::mem::size_of::<u32>()) as u32;

#[repr(C, packed(4))]
#[derive(Default)]
struct VmRegionBasicInfo64 {
    protection: libc::c_int,
    max_protection: libc::c_int,
    inheritance: libc::c_uint,
    shared: libc::c_int,
    reserved: libc::c_int,
    offset: u64,
    behavior: libc::c_int,
    user_wired_count: libc::c_ushort,
}

const _: () = assert!(std::mem::size_of::<VmRegionBasicInfo64>() == 36);

unsafe extern "C" {
    // <mach/mach_init.h>: `mach_task_self()` é um macro que lê esta porta.
    static mach_task_self_: libc::mach_port_t;

    fn mach_vm_region(
        target_task: libc::mach_port_t,
        address: *mut u64,
        size: *mut u64,
        flavor: libc::c_int,
        info: *mut libc::c_int,
        info_count: *mut u32,
        object_name: *mut libc::mach_port_t,
    ) -> libc::c_int;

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
