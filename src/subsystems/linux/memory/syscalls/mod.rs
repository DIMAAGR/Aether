//! Contrato Linux das chamadas de memória. O despacho e as provas do
//! convidado compartilham os números e as regras de arredondamento. Os
//! efeitos sobre mapeamentos, permissões e conteúdo têm caminhos próprios.
mod advice;
mod map;
mod protection;

use super::PAGE_SIZE;
use crate::platforms::memory::Protection;
use crate::subsystems::linux::errno::EACCES;

pub(in crate::subsystems::linux) const MUNMAP: u64 = 215;
pub(in crate::subsystems::linux) const MREMAP: u64 = 216;
pub(in crate::subsystems::linux) const MMAP: u64 = 222;
pub(in crate::subsystems::linux) const MPROTECT: u64 = 226;
pub(in crate::subsystems::linux) const PRCTL: u64 = 167;

pub(super) const ENOMEM: i64 = 12;
pub(super) const EINVAL: i64 = 22;

pub(super) const PROT_READ: u64 = 0x1;
pub(super) const PROT_WRITE: u64 = 0x2;
pub(super) const PROT_EXEC: u64 = 0x4;
// PROT_SEM, PROT_BTI e PROT_MTE: válidos no arm64, fora do recorte.
const PROT_ARM64: u64 = 0x8 | 0x10 | 0x20;
const PROT_GROWSDOWN: u64 = 0x0100_0000;
const PROT_GROWSUP: u64 = 0x0200_0000;

const MAP_TYPE: u64 = 0x0f;
const MAP_SHARED: u64 = 0x01;
pub(super) const MAP_PRIVATE: u64 = 0x02;
const MAP_SHARED_VALIDATE: u64 = 0x03;
pub(super) const MAP_FIXED: u64 = 0x10;
pub(super) const MAP_ANONYMOUS: u64 = 0x20;
const MAP_NORESERVE: u64 = 0x4000;
const MAP_POPULATE: u64 = 0x8000;

pub(super) const MREMAP_MAYMOVE: u64 = 0x1;
pub(super) const MREMAP_FIXED: u64 = 0x2;
const MREMAP_DONTUNMAP: u64 = 0x4;

pub(super) const PR_SET_VMA: u64 = 0x5356_4d41;
const PR_SET_VMA_ANON_NAME: u64 = 0;
const MADV_WIPEONFORK: i32 = 18;

fn page_align(len: u64) -> Option<usize> {
    usize::try_from(len)
        .ok()?
        .checked_next_multiple_of(PAGE_SIZE)
}

/// Conversão para páginas de dados em map e mprotect. O bit de execução
/// exige um caminho próprio de validação antes da publicação de código.
fn data_protection(prot: u64) -> Result<Protection, i64> {
    if prot & PROT_EXEC != 0 {
        return Err(-EACCES);
    }
    Ok(match prot & (PROT_READ | PROT_WRITE) {
        0 => Protection::None,
        PROT_READ => Protection::Read,
        // Como no arm64, escrita implica leitura.
        _ => Protection::ReadWrite,
    })
}

#[cfg(test)]
mod reconstrucao_protection {
    use super::super::{AddressSpace, mapping::Backing};
    use super::{EACCES, PAGE_SIZE, PROT_READ};

    #[test]
    fn refused_prefix_does_not_touch_later_code() {
        // Only metadata is needed. The executable prefix must refuse the
        // transition before any access to host memory. A missing file on the
        // following page acts as a tripwire for an attempted late seal.
        let mut space = AddressSpace::new();
        let first = PAGE_SIZE;
        let second = first + PAGE_SIZE;
        space.insert(first..second, Backing::ExecutableFile, None, None);
        space.insert(
            second..second + PAGE_SIZE,
            Backing::LateCode { code: 4, data: 0 },
            None,
            None,
        );
        let result = space.mprotect([first as u64, (2 * PAGE_SIZE) as u64, PROT_READ, 0, 0, 0]);
        assert!(
            matches!(result, Ok(errno) if errno == -EACCES),
            "{result:?}"
        );
        // The tripwire is effective if the second page is requested directly.
        assert!(
            space
                .mprotect([second as u64, PAGE_SIZE as u64, PROT_READ, 0, 0, 0])
                .is_err()
        );
    }
}
