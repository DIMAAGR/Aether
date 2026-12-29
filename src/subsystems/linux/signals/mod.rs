//! Sinais e contexto do convidado Linux AArch64.
mod alt_stack;
mod code_ranges;
use crate::platforms::memory::copy;
use crate::subsystems::linux::{Pending, SPACE, errno::EFAULT};
pub(super) use alt_stack::{detach, sigaltstack};
use code_ranges::code_range;
pub(super) use code_ranges::{add_codes, map_code, unmap_code};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

mod actions;
mod frame;
use actions::{ACTIONS, SA_ONSTACK, UNCATCHABLE, host_signal};
pub(super) use actions::{kill, sigaction, sigtimedwait, tgkill};
use frame::{FpContext, GuestContext};
thread_local! {
    static MASK: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

pub(super) fn inherited_mask() -> u64 {
    MASK.get()
}

pub(super) fn initialize_inherited_mask(mask: u64) {
    // pthread cria a thread com a mesma máscara Darwin. A célula guarda os
    // bits Linux, incluindo os que não têm correspondência no host.
    MASK.set(mask);
}

fn host_mask(mask: u64) -> libc::sigset_t {
    (1..=31)
        .filter(|n| mask & (1 << (n - 1)) != 0)
        .filter_map(host_signal)
        .fold(0, |bits, n| bits | (1 << (n - 1)))
}

fn guest_mask(mask: libc::sigset_t) -> u64 {
    (1..=31)
        .filter(|n| host_signal(*n).is_some_and(|s| mask & (1 << (s - 1)) != 0))
        .fold(0, |bits, n| bits | (1 << (n - 1)))
}

// Preserve unmapped bits on each side of delivery. Derive both masks at
// compile time so the signal path only translates the two live masks.
const REPRESENTED: (u64, libc::sigset_t) = {
    let mut guest = 0;
    let mut host = 0;
    let mut n = 1;
    while n <= 31 {
        if let Some(signal) = host_signal(n) {
            guest |= 1 << (n - 1);
            host |= 1 << (signal - 1);
        }
        n += 1;
    }
    (guest, host)
};
const GUEST_BITS: u64 = REPRESENTED.0;
const HOST_BITS: libc::sigset_t = REPRESENTED.1;

pub(super) fn sigprocmask(args: [u64; 6]) -> Result<i64, Pending> {
    let [how, new, old, size, ..] = args;
    if size != 8 {
        return Ok(-22);
    }
    if !SIGNAL_WORKER.load(Relaxed) {
        return Err(Pending("sigprocmask exige worker descartável"));
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let previous = MASK.get();
    let mut next = previous;
    let mut data = [0; 8];
    let valid_out = old == 0 || space.accessible(old as usize, data.len(), true)?;
    if new != 0 {
        if !space.accessible(new as usize, data.len(), false)?
            || !copy::read(new as usize, &mut data)
        {
            return Ok(-EFAULT);
        }
        let set = u64::from_le_bytes(data);
        next = match how {
            0 => previous | set,
            1 => previous & !set,
            2 => set,
            _ => return Ok(-22),
        } & !UNCATCHABLE;
    }
    if old != 0 && valid_out {
        // SAFETY: o espaço RW foi validado sob o lock.
        if !unsafe { copy::write(old as usize, &previous.to_le_bytes()) } {
            return Ok(-EFAULT);
        }
    }
    drop(space);
    if new != 0 {
        MASK.set(next);
        if crate::platforms::signals::set_mask(host_mask(next)).is_err() {
            MASK.set(previous);
            return Err(Pending("Darwin recusou máscara de sinais"));
        }
    }
    Ok(if valid_out { 0 } else { -EFAULT })
}

static SIGNAL_WORKER: AtomicBool = AtomicBool::new(false);

pub(super) fn worker() {
    SIGNAL_WORKER.store(true, Relaxed);
    MASK.set(0);
}

extern "C" fn deliver(host: i32, info: *mut libc::siginfo_t, context: *mut libc::c_void) {
    let Some(signal) = (1..=31).find(|n| host_signal(*n) == Some(host)) else {
        return crate::platforms::signals::default_delivery(host);
    };
    // SAFETY: o Darwin chamou o trampoline SA_SIGINFO com um ucontext e uma
    // estrutura siginfo vivos até a volta pelo trampoline do sistema.
    let mut native = unsafe { crate::platforms::signals::SignalContext::from_raw(info, context) };
    let original_pc = native.pc();
    let Some(range) = code_range(original_pc as usize) else {
        return crate::platforms::signals::default_delivery(host);
    };
    let action = ACTIONS[signal - 1].load();
    let stack = alt_stack::current_range();
    if action.handler < 2
        || code_range(action.handler as usize).is_none()
        || action.flags & SA_ONSTACK == 0
        || stack.len() < 2 * super::PAGE_SIZE
    {
        return crate::platforms::signals::default_delivery(host);
    }
    let frame_address = std::ptr::addr_of!(stack) as usize;
    if !stack.contains(&frame_address) {
        return crate::platforms::signals::default_delivery(host);
    }
    let previous = MASK.get();
    let effective = guest_mask(native.mask()) | (previous & !GUEST_BITS);
    MASK.set((effective | action.mask | (1 << (signal - 1))) & !UNCATCHABLE);
    let mut header = [0; 22];
    header[2] = stack.start as u64;
    header[3] = u64::from(stack.contains(&(native.sp() as usize)));
    header[4] = stack.len() as u64;
    header[5] = effective;
    let mut registers = [0; 31];
    native.read_gpr(&mut registers);
    registers[18] = crate::platforms::thread_pointer::read_x18();
    registers[29] = native.frame_pointer();
    registers[30] = native.link_register();
    let fault = native.fault_address();
    let mut guest = GuestContext {
        header,
        fault,
        registers,
        sp: native.sp(),
        pc: original_pc,
        pstate: u64::from(native.pstate()),
        reserved: FpContext {
            magic: 0x46508001,
            size: 528,
            fpsr: native.fpsr(),
            fpcr: native.fpcr(),
            vector: *native.vectors(),
            rest: [0; 4096 - 528],
        },
    };
    let mut linux_info = [0u64; 16];
    let code = match (signal, native.signal_code()) {
        (11, 1) => 1,
        (11, 2) => 2,
        _ => 128, // SI_KERNEL, sem inventar um si_code Linux específico.
    };
    linux_info[0] = signal as u64;
    linux_info[1] = code;
    linux_info[2] = fault;
    // SAFETY: o endereço é código ARM64 auditado e publicado como RX. O
    // handler recebe a ABI Linux e só vê as cópias do contexto e siginfo.
    let function: unsafe extern "C" fn(i32, *mut u64, *mut GuestContext) =
        unsafe { std::mem::transmute(action.handler as usize) };
    // SAFETY: as estruturas da ABI permanecem vivas durante o handler.
    unsafe { function(signal as i32, linux_info.as_mut_ptr(), &mut guest) };
    if guest.sp != native.sp() || guest.pc % 4 != 0 || !range.contains(&(guest.pc as usize)) {
        return crate::platforms::signals::default_delivery(host);
    }
    native.restore_gpr(&guest.registers);
    crate::platforms::thread_pointer::write_x18(guest.registers[18]);
    native.resume(
        guest.registers[29],
        guest.registers[30],
        guest.pc,
        guest.pstate,
    );
    native.restore_fp(
        &guest.reserved.vector,
        guest.reserved.fpsr,
        guest.reserved.fpcr,
    );
    let restored = guest.header[5] & !UNCATCHABLE;
    MASK.set(restored);
    native.set_mask((native.mask() & !HOST_BITS) | host_mask(restored));
}
