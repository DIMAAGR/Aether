//! Cópia de memória virtual via Mach. O chamador verifica posse e proteção.
unsafe extern "C" {
    static mach_task_self_: libc::mach_port_t;
    fn mach_vm_read_overwrite(task: u32, at: u64, len: u64, dst: u64, copied: *mut u64) -> i32;
    fn mach_vm_write(task: u32, at: u64, src: u64, len: u32) -> i32;
}

pub(crate) fn read(at: usize, dst: &mut [u8]) -> bool {
    #[cfg(feature = "guest-memory-diagnostics")]
    let _observation = super::diagnostics::observe(super::diagnostics::Operation::Read, dst.len());
    let mut copied = 0;
    // SAFETY: o destino é um slice exclusivo. Mach valida o endereço de origem.
    let result = unsafe {
        mach_vm_read_overwrite(
            mach_task_self_,
            at as u64,
            dst.len() as u64,
            dst.as_mut_ptr() as u64,
            &mut copied,
        )
    };
    result == 0 && copied == dst.len() as u64
}

/// # Safety
/// O destino pertence ao convidado e não sobrepõe referências Rust vivas.
pub(crate) unsafe fn write(at: usize, src: &[u8]) -> bool {
    let Ok(len) = u32::try_from(src.len()) else {
        return false;
    };
    #[cfg(feature = "guest-memory-diagnostics")]
    let _observation = super::diagnostics::observe(super::diagnostics::Operation::Write, src.len());
    // SAFETY: o destino segue o contrato acima. O slice de origem permanece vivo.
    unsafe { mach_vm_write(mach_task_self_, at as u64, src.as_ptr() as u64, len) == 0 }
}
