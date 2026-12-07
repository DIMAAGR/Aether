//! ABI Linux da pilha alternativa AArch64 e sua reserva por thread.
use super::{Pending, SPACE};
use crate::platforms::{memory::copy, signals::AltStack};
use crate::subsystems::linux::errno::EFAULT;
use std::{cell::RefCell, ops::Range};

const ONSTACK: i32 = 1;
const DISABLE: i32 = 2;
const MINIMUM: usize = 5120;
const SIZE: usize = 24;

struct Installed {
    host: AltStack,
    guest: Range<usize>,
}
thread_local! {
    static ALT:RefCell<Option<Installed>> = const {RefCell::new(None)};
}

pub(super) fn sigaltstack(args: [u64; 6]) -> Result<i64, Pending> {
    let [new, old, ..] = args;
    let mut space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    ALT.with(|slot| {
        let mut slot = slot.borrow_mut();
        let mut encoded = [0u8; SIZE];
        let current =
            AltStack::current().map_err(|_| Pending("falha ao consultar sigaltstack Darwin"))?;
        let request = if new == 0 {
            None
        } else {
            if !space.accessible(new as usize, SIZE, false)?
                || !copy::read(new as usize, &mut encoded)
            {
                return Ok(-EFAULT);
            }
            let at = u64::from_le_bytes(encoded[0..8].try_into().unwrap()) as usize;
            let flags = i32::from_le_bytes(encoded[8..12].try_into().unwrap());
            let len = u64::from_le_bytes(encoded[16..24].try_into().unwrap()) as usize;
            if current.on_stack() {
                return Ok(-1);
            }
            let range = match flags {
                DISABLE => None,
                0 | ONSTACK => {
                    if len < MINIMUM {
                        return Ok(-12);
                    }
                    let Some(end) = at.checked_add(len) else {
                        return Ok(-EFAULT);
                    };
                    if !space.accessible(at, len, true)? {
                        return Err(Pending(
                            "pilha de sinal não pertence ao convidado ou não é gravável",
                        ));
                    }
                    Some(at..end)
                }
                i32::MIN => return Err(Pending("sigaltstack SS_AUTODISARM fora do perfil")),
                _ => return Ok(-22),
            };
            Some(range)
        };
        if old != 0 && !space.accessible(old as usize, SIZE, true)? {
            return Ok(-EFAULT);
        }
        let (address, len, flags) = slot.as_ref().map_or((0, 0, DISABLE), |s| {
            (s.guest.start, s.guest.len(), i32::from(current.on_stack()))
        });
        if let Some(range) = request {
            if let Some(range) = range {
                if space.stack_conflicts(&range, slot.as_ref().map(|s| &s.guest)) {
                    return Err(Pending("pilha de sinal sobreposta à de outra thread"));
                }
                // SAFETY: propriedade e proteção verificadas sob o lock.
                // A faixa será protegida contra remapeamento antes do desbloqueio.
                unsafe { AltStack::install(Some(range.clone())) }
                    .map_err(|_| Pending("Darwin recusou a pilha alternativa"))?;
                let host = match slot.take() {
                    Some(old) => {
                        space.unpin_stack(&old.guest);
                        old.host
                    }
                    None => current,
                };
                space.pin_stack(range.clone());
                STACK_START.set(range.start);
                STACK_END.set(range.end);
                *slot = Some(Installed { host, guest: range });
            } else {
                restore(&mut space, &mut slot);
            }
        }
        if old != 0 {
            encoded.fill(0);
            encoded[0..8].copy_from_slice(&(address as u64).to_le_bytes());
            encoded[8..12].copy_from_slice(&flags.to_le_bytes());
            encoded[16..24].copy_from_slice(&(len as u64).to_le_bytes());
            // SAFETY: saída autorizada numa faixa RW, sob posse da sessão.
            if !unsafe { copy::write(old as usize, &encoded) } {
                return Ok(-EFAULT);
            }
        }
        Ok(0)
    })
}

fn restore(space: &mut super::memory::AddressSpace, active: &mut Option<Installed>) {
    if let Some(entry) = active.take() {
        // SAFETY: o registro foi capturado nesta thread, e a pilha anterior
        // continua sob o proprietário Darwin para toda a sessão convidada.
        if unsafe { entry.host.restore() }.is_err() {
            // Uma pilha ainda instalada nunca perde a autorização.
            std::process::abort();
        }
        space.unpin_stack(&entry.guest);
        STACK_START.set(0);
        STACK_END.set(0);
    }
}

pub(super) fn detach() {
    ALT.with(|slot| {
        if slot.borrow().is_some() {
            restore(
                &mut SPACE.lock().unwrap_or_else(|e| e.into_inner()),
                &mut slot.borrow_mut(),
            );
        }
    });
}

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

const SA_SIGINFO: u64 = 4;
const SA_UNSUPPORTED: u64 = 0x400;
const SA_EXPOSE_TAGBITS: u64 = 0x800;
const SA_ONSTACK: u64 = 0x08000000;
const SA_RESTART: u64 = 0x10000000;
const UNCATCHABLE: u64 = (1 << 8) | (1 << 18);

#[derive(Clone, Copy, Default)]
struct Action {
    handler: u64,
    flags: u64,
    mask: u64,
}

struct ActionSlot {
    handler: AtomicU64,
    flags: AtomicU64,
    mask: AtomicU64,
}
static ACTIONS: [ActionSlot; 64] = [const {
    ActionSlot {
        handler: AtomicU64::new(0),
        flags: AtomicU64::new(0),
        mask: AtomicU64::new(0),
    }
}; 64];
static SIGNAL_WORKER: AtomicBool = AtomicBool::new(false);
const MAX_CODE_RANGES: usize = 128;
static EXECUTABLE: [(AtomicUsize, AtomicUsize); MAX_CODE_RANGES] =
    [const { (AtomicUsize::new(0), AtomicUsize::new(0)) }; MAX_CODE_RANGES];

thread_local! {
    static MASK: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static STACK_START: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static STACK_END: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(super) fn inherited_mask() -> u64 {
    MASK.get()
}

pub(super) fn initialize_inherited_mask(mask: u64) {
    // pthread cria a thread com a mesma máscara Darwin. A célula guarda os
    // bits Linux, incluindo os que não têm correspondência no host.
    MASK.set(mask);
}

pub(super) fn worker() {
    SIGNAL_WORKER.store(true, Relaxed);
    MASK.set(0);
}

pub(super) fn add_code(range: Range<usize>) -> Result<(), Pending> {
    if !SIGNAL_WORKER.load(Relaxed) {
        return Ok(());
    }
    for (start, end) in &EXECUTABLE {
        if start.load(Relaxed) == 0 {
            end.store(range.end, Relaxed);
            start.store(range.start, std::sync::atomic::Ordering::Release);
            return Ok(());
        }
    }
    Err(Pending("limite de janelas executáveis para sinais"))
}

pub(super) fn remove_code(range: &Range<usize>) {
    for (start, end) in &EXECUTABLE {
        if start.load(Relaxed) < range.end && end.load(Relaxed) > range.start {
            start.store(0, std::sync::atomic::Ordering::Release);
        }
    }
}

fn code_range(pc: usize) -> Option<Range<usize>> {
    EXECUTABLE.iter().find_map(|(start, end)| {
        let start = start.load(std::sync::atomic::Ordering::Acquire);
        let end = end.load(Relaxed);
        (start != 0 && (start..end).contains(&pc)).then_some(start..end)
    })
}

fn host_signal(n: usize) -> Option<i32> {
    Some(match n {
        1 => libc::SIGHUP,
        2 => libc::SIGINT,
        3 => libc::SIGQUIT,
        4 => libc::SIGILL,
        5 => libc::SIGTRAP,
        6 => libc::SIGABRT,
        7 => libc::SIGBUS,
        8 => libc::SIGFPE,
        9 => libc::SIGKILL,
        10 => libc::SIGUSR1,
        11 => libc::SIGSEGV,
        12 => libc::SIGUSR2,
        13 => libc::SIGPIPE,
        14 => libc::SIGALRM,
        15 => libc::SIGTERM,
        17 => libc::SIGCHLD,
        18 => libc::SIGCONT,
        19 => libc::SIGSTOP,
        20 => libc::SIGTSTP,
        21 => libc::SIGTTIN,
        22 => libc::SIGTTOU,
        23 => libc::SIGURG,
        24 => libc::SIGXCPU,
        25 => libc::SIGXFSZ,
        26 => libc::SIGVTALRM,
        27 => libc::SIGPROF,
        28 => libc::SIGWINCH,
        29 => libc::SIGIO,
        31 => libc::SIGSYS,
        _ => return None,
    })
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

impl ActionSlot {
    fn load(&self) -> Action {
        Action {
            handler: self.handler.load(std::sync::atomic::Ordering::Acquire),
            flags: self.flags.load(Relaxed),
            mask: self.mask.load(Relaxed),
        }
    }

    fn store(&self, action: Action) {
        self.flags.store(action.flags, Relaxed);
        self.mask.store(action.mask, Relaxed);
        self.handler
            .store(action.handler, std::sync::atomic::Ordering::Release);
    }
}

pub(super) fn sigaction(args: [u64; 6]) -> Result<i64, Pending> {
    let [signal, new, old, size, ..] = args;
    if size != 8 || signal == 0 || signal > 64 || (new != 0 && matches!(signal, 9 | 19)) {
        return Ok(-22);
    }
    if !SIGNAL_WORKER.load(Relaxed) {
        return Err(Pending("sigaction exige worker descartável"));
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut data = [0; 32];
    let slot = &ACTIONS[signal as usize - 1];
    let previous = slot.load();
    if old != 0 && !space.accessible(old as usize, data.len(), true)? {
        return Ok(-EFAULT);
    }
    if new != 0 {
        if !space.accessible(new as usize, data.len(), false)?
            || !copy::read(new as usize, &mut data)
        {
            return Ok(-EFAULT);
        }
        let action = Action {
            handler: u64::from_le_bytes(data[0..8].try_into().unwrap()),
            // Linux usa o bit na consulta de suporte e o limpa no readback.
            flags: u64::from_le_bytes(data[8..16].try_into().unwrap()) & !SA_UNSUPPORTED,
            mask: u64::from_le_bytes(data[24..32].try_into().unwrap()) & !UNCATCHABLE,
        };
        if action.flags & !(SA_SIGINFO | SA_EXPOSE_TAGBITS | SA_ONSTACK | SA_RESTART) != 0
            || data[16..24] != [0; 8]
        {
            return Err(Pending("sigaction: flags ou restorer fora do perfil"));
        }
        if action.handler > 1
            && (action.handler % 4 != 0 || code_range(action.handler as usize).is_none())
        {
            return Err(Pending("sigaction: handler fora do código publicado"));
        }
        slot.store(action);
        if let Some(host) = host_signal(signal as usize) {
            let handler = if action.handler < 2 {
                action.handler as usize
            } else {
                let trampoline: crate::platforms::signals::Handler = deliver;
                trampoline as usize
            };
            if crate::platforms::signals::action(
                host,
                handler,
                host_mask(action.mask),
                action.flags & SA_ONSTACK != 0,
                action.flags & SA_RESTART != 0,
            )
            .is_err()
            {
                slot.store(previous);
                return Err(Pending("Darwin recusou sigaction"));
            }
        }
    }
    if old != 0 {
        data.fill(0);
        data[0..8].copy_from_slice(&previous.handler.to_le_bytes());
        data[8..16].copy_from_slice(&previous.flags.to_le_bytes());
        data[24..32].copy_from_slice(&previous.mask.to_le_bytes());
        // SAFETY: a faixa permanece autorizada pelo lock.
        if !unsafe { copy::write(old as usize, &data) } {
            return Ok(-EFAULT);
        }
    }
    Ok(0)
}

pub(super) fn tgkill(args: [u64; 6]) -> Result<i64, Pending> {
    let [tgid, tid, signal, ..] = args;
    let (tgid, tid) = (tgid as i32, tid as i32);
    if tgid <= 0 || tid <= 0 || signal > 64 {
        return Ok(-22);
    }
    if tgid != crate::platforms::process::pid() {
        return Ok(-3);
    }
    let host = if signal == 0 {
        0
    } else {
        host_signal(signal as usize).ok_or(Pending("tgkill: sinal sem equivalente Darwin"))?
    };
    super::threads::signal(tid, host)
}

pub(super) fn sigtimedwait(args: [u64; 6]) -> Result<i64, Pending> {
    let [set, info, timeout, size, ..] = args;
    if size != 8 {
        return Ok(-22);
    }
    if info != 0 || timeout != 0 {
        return Err(Pending("sigtimedwait com siginfo ou prazo fora do perfil"));
    }
    let mut data = [0; 8];
    {
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        if !space.accessible(set as usize, data.len(), false)?
            || !copy::read(set as usize, &mut data)
        {
            return Ok(-EFAULT);
        }
    }
    let requested = u64::from_le_bytes(data);
    let translated = host_mask(requested);
    // O convidado pode manter sinais sem equivalente Darwin bloqueados. O
    // perfil não oferece um emissor para eles.
    if translated == 0 || MASK.get() & requested != requested {
        if super::trace_enabled() {
            eprintln!(
                "linux: sigtimedwait conjunto={requested:#x} máscara={:#x}",
                MASK.get()
            );
        }
        return Err(Pending(
            "sigtimedwait exige sinais bloqueados e representáveis no convidado",
        ));
    }
    let got = crate::platforms::signals::wait(translated)
        .map_err(|_| Pending("Darwin recusou a espera por sinal"))?;
    (1..=31)
        .find(|n| host_signal(*n as usize) == Some(got))
        .ok_or(Pending("sinal recebido sem número Linux"))
}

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

#[repr(C, align(16))]
struct GuestContext {
    header: [u64; 22],
    fault: u64,
    registers: [u64; 31],
    sp: u64,
    pc: u64,
    pstate: u64,
    reserved: FpContext,
}

#[repr(C, align(16))]
struct FpContext {
    magic: u32,
    size: u32,
    fpsr: u32,
    fpcr: u32,
    vector: [u128; 32],
    rest: [u8; 4096 - 528],
}

extern "C" fn deliver(host: i32, info: *mut libc::siginfo_t, context: *mut libc::c_void) {
    let Some(signal) = (1..=31).find(|n| host_signal(*n) == Some(host)) else {
        return crate::platforms::signals::default_delivery(host);
    };
    // SAFETY: o Darwin chamou o trampoline SA_SIGINFO com um ucontext e uma
    // estrutura siginfo vivos até a volta pelo trampoline do sistema.
    let (uc, info) = unsafe { (&mut *context.cast::<libc::ucontext_t>(), &*info) };
    // SAFETY: uc_mcontext é o contexto mutável da thread interrompida.
    let machine = unsafe { &mut *uc.uc_mcontext };
    let state = &mut machine.__ss;
    let original_pc = state.__pc;
    let Some(range) = code_range(original_pc as usize) else {
        return crate::platforms::signals::default_delivery(host);
    };
    let action = ACTIONS[signal - 1].load();
    let stack = STACK_START.get()..STACK_END.get();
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
    let effective = guest_mask(uc.uc_sigmask) | (previous & !guest_mask(u32::MAX));
    MASK.set((effective | action.mask | (1 << (signal - 1))) & !UNCATCHABLE);
    let mut header = [0; 22];
    header[2] = stack.start as u64;
    header[3] = u64::from(stack.contains(&(state.__sp as usize)));
    header[4] = stack.len() as u64;
    header[5] = effective;
    let mut registers = [0; 31];
    registers[..29].copy_from_slice(&state.__x);
    registers[18] = crate::platforms::thread_pointer::read_x18();
    registers[29] = state.__fp;
    registers[30] = state.__lr;
    let fault = machine.__es.__far;
    let mut guest = GuestContext {
        header,
        fault,
        registers,
        sp: state.__sp,
        pc: original_pc,
        pstate: u64::from(state.__cpsr),
        reserved: FpContext {
            magic: 0x46508001,
            size: 528,
            fpsr: machine.__ns.__fpsr,
            fpcr: machine.__ns.__fpcr,
            vector: machine.__ns.__v,
            rest: [0; 4096 - 528],
        },
    };
    let mut linux_info = [0u64; 16];
    let code = match (signal, info.si_code) {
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
    if guest.sp != state.__sp || guest.pc % 4 != 0 || !range.contains(&(guest.pc as usize)) {
        return crate::platforms::signals::default_delivery(host);
    }
    let darwin_x18 = state.__x[18];
    state.__x.copy_from_slice(&guest.registers[..29]);
    state.__x[18] = darwin_x18;
    crate::platforms::thread_pointer::write_x18(guest.registers[18]);
    state.__fp = guest.registers[29];
    state.__lr = guest.registers[30];
    state.__pc = guest.pc;
    state.__cpsr = (state.__cpsr & !0xf000_0000) | guest.pstate as u32 & 0xf000_0000;
    machine.__ns.__v = guest.reserved.vector;
    machine.__ns.__fpsr = guest.reserved.fpsr;
    machine.__ns.__fpcr = guest.reserved.fpcr;
    let restored = guest.header[5] & !UNCATCHABLE;
    MASK.set(restored);
    uc.uc_sigmask = (uc.uc_sigmask & !host_mask(u64::MAX)) | host_mask(restored);
}
