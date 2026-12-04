//! Consulta de proteções efetivas por Mach VM.

use std::io;

use super::{ObservedProtection, Region};

pub(super) fn query(base: usize, len: usize) -> io::Result<Vec<Region>> {
    let start = base as u64;
    let end = start + len as u64;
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
