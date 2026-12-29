//! Consulta de proteções efetivas por Mach VM.

use std::io;

use super::{ObservedProtection, Region};

pub(super) fn query(base: usize, len: usize) -> io::Result<Vec<Region>> {
    let mut regions = Vec::new();
    visit(base, len, |region| regions.push(region))?;
    Ok(regions)
}

/// O consumidor deve descartar o resultado parcial se a consulta falhar.
pub(super) fn visit(base: usize, len: usize, mut emit: impl FnMut(Region)) -> io::Result<()> {
    let start = base as u64;
    let end = base.checked_add(len).ok_or(io::ErrorKind::InvalidInput)? as u64;
    let mut address = start;

    while address < end {
        let mut region_address = address;
        let mut size: u64 = 0;
        let mut info = VmRegionBasicInfo64::default();
        let mut count = VM_REGION_BASIC_INFO_COUNT_64;
        let mut object_name: libc::mach_port_t = 0;
        #[cfg(feature = "guest-memory-diagnostics")]
        let observation = super::diagnostics::observe(super::diagnostics::Operation::Region, 0);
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
        #[cfg(feature = "guest-memory-diagnostics")]
        drop(observation);
        if kr == KERN_INVALID_ADDRESS {
            // Nenhuma região no endereço consultado nem depois dele.
            break;
        }
        if kr != 0 {
            return Err(io::Error::other(format!("mach_vm_region falhou: {kr}")));
        }
        if region_address >= end {
            break;
        }
        let from = region_address.max(start);
        let to = region_address
            .checked_add(size)
            .ok_or(io::ErrorKind::InvalidData)?
            .min(end);
        // O início pode anteceder o endereço pedido, mas o fim precisa avançar.
        if size == 0 || to <= address {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let protection = info.protection;
        let rwx = libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC;
        // `protection` é o que o kernel reporta, sem interpretação. A marca
        // `jit` só registra o mecanismo de publicação (MAP_JIT); sozinha, não
        // prova W^X. A proteção efetiva por thread é derivada em
        // [`Region::effective_protection`].
        let jit = protection == rwx && published_jit(region_address)?;
        emit(Region {
            range: (from - start) as usize..(to - start) as usize,
            protection: ObservedProtection {
                read: protection & libc::PROT_READ != 0,
                write: protection & libc::PROT_WRITE != 0,
                execute: protection & libc::PROT_EXEC != 0,
            },
            jit,
        });
        address = to;
    }
    Ok(())
}

/// Indica se a região em `address` carrega a marca da publicação por
/// [`super::jit`]. A marca identifica o mecanismo, não uma garantia: o kernel
/// reporta a região como `rwx` e o W^X vale por thread. Nenhuma outra parte do
/// Aether cria regiões `rwx`.
#[cfg(feature = "jit-publication")]
fn published_jit(address: u64) -> io::Result<bool> {
    let mut region_address = address;
    let mut size: u64 = 0;
    let mut info = VmRegionExtendedInfo::default();
    let mut count = VM_REGION_EXTENDED_INFO_COUNT;
    let mut object_name: libc::mach_port_t = 0;
    #[cfg(feature = "guest-memory-diagnostics")]
    let observation = super::diagnostics::observe(super::diagnostics::Operation::Region, 0);
    // SAFETY: os mesmos requisitos da consulta básica, com `count` igual ao
    // tamanho de `info` em palavras de 32 bits.
    let kr = unsafe {
        mach_vm_region(
            mach_task_self_,
            &mut region_address,
            &mut size,
            VM_REGION_EXTENDED_INFO,
            (&mut info as *mut VmRegionExtendedInfo).cast(),
            &mut count,
            &mut object_name,
        )
    };
    #[cfg(feature = "guest-memory-diagnostics")]
    drop(observation);
    if kr != 0 {
        return Err(io::Error::other(format!("mach_vm_region falhou: {kr}")));
    }
    Ok(region_address == address && info.user_tag == super::jit::TAG)
}

/// Sem o recurso experimental, toda região `rwx` é uma violação de W^X.
#[cfg(not(feature = "jit-publication"))]
fn published_jit(_: u64) -> io::Result<bool> {
    Ok(false)
}

// Interfaces Darwin sem binding no crate `libc`.
// <mach/vm_region.h>: as estruturas usam `#pragma pack(4)`.
const VM_REGION_BASIC_INFO_64: libc::c_int = 9;
// <mach/kern_return.h>
const KERN_INVALID_ADDRESS: libc::c_int = 1;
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

#[cfg(feature = "jit-publication")]
const VM_REGION_EXTENDED_INFO: libc::c_int = 13;
#[cfg(feature = "jit-publication")]
const VM_REGION_EXTENDED_INFO_COUNT: u32 =
    (std::mem::size_of::<VmRegionExtendedInfo>() / std::mem::size_of::<u32>()) as u32;

/// `struct vm_region_extended_info` de <mach/vm_region.h>.
#[cfg(feature = "jit-publication")]
#[repr(C, packed(4))]
#[derive(Default)]
struct VmRegionExtendedInfo {
    protection: libc::c_int,
    user_tag: libc::c_uint,
    pages_resident: libc::c_uint,
    pages_shared_now_private: libc::c_uint,
    pages_swapped_out: libc::c_uint,
    pages_dirtied: libc::c_uint,
    ref_count: libc::c_uint,
    shadow_depth: libc::c_ushort,
    external_pager: libc::c_uchar,
    share_mode: libc::c_uchar,
    pages_reusable: libc::c_uint,
}

#[cfg(feature = "jit-publication")]
const _: () = assert!(std::mem::size_of::<VmRegionExtendedInfo>() == 36);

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
}
