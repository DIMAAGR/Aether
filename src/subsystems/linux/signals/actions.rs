use super::{MASK, SIGNAL_WORKER, code_range, deliver, host_mask};
use crate::platforms::memory::copy;
use crate::subsystems::linux::{Pending, SPACE, errno::EFAULT};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

const SA_SIGINFO: u64 = 4;
const SA_UNSUPPORTED: u64 = 0x400;
const SA_EXPOSE_TAGBITS: u64 = 0x800;
pub(super) const SA_ONSTACK: u64 = 0x08000000;
const SA_RESTART: u64 = 0x10000000;
const SA_NOCLDSTOP: u64 = 1;
const SIGCHLD: u64 = 17;
pub(super) const UNCATCHABLE: u64 = (1 << 8) | (1 << 18);

#[derive(Clone, Copy, Default)]
pub(super) struct Action {
    pub(super) handler: u64,
    pub(super) flags: u64,
    pub(super) mask: u64,
}

pub(super) struct ActionSlot {
    handler: AtomicU64,
    flags: AtomicU64,
    mask: AtomicU64,
}
pub(super) static ACTIONS: [ActionSlot; 64] = [const {
    ActionSlot {
        handler: AtomicU64::new(0),
        flags: AtomicU64::new(0),
        mask: AtomicU64::new(0),
    }
}; 64];
pub(super) fn host_signal(n: usize) -> Option<i32> {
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

impl ActionSlot {
    pub(super) fn load(&self) -> Action {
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

pub(in crate::subsystems::linux) fn sigaction(args: [u64; 6]) -> Result<i64, Pending> {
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
        // A guest has no child process (clone answers EAGAIN), so none stops.
        let childless = if signal == SIGCHLD { SA_NOCLDSTOP } else { 0 };
        if action.flags & !(SA_SIGINFO | SA_EXPOSE_TAGBITS | SA_ONSTACK | SA_RESTART | childless)
            != 0
            || data[16..24] != [0; 8]
        {
            #[cfg(feature = "counter-audit")]
            eprintln!(
                "signals: refused sigaction signal={signal} handler={:#x} flags={:#x} restorer={:#x} previous={:#x}/{:#x}",
                action.handler,
                action.flags,
                u64::from_le_bytes(data[16..24].try_into().unwrap()),
                previous.handler,
                previous.flags
            );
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

pub(in crate::subsystems::linux) fn tgkill(args: [u64; 6]) -> Result<i64, Pending> {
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
    } else if let Some(host) = host_signal(signal as usize) {
        host
    } else if signal >= 32 {
        // A real-time signal Darwin cannot carry, such as libunwindstack's
        // thread unwind (33) under ART's SIGQUIT dump. Linux refuses one
        // when the RT queue is full (RLIMIT_SIGPENDING), and the callers
        // already take that path: the unwinder records the thread as not
        // unwound and ART keeps dumping the Java stacks.
        return Ok(-11); // EAGAIN
    } else {
        return Err(Pending("tgkill: sinal sem equivalente Darwin"));
    };
    crate::subsystems::linux::threads::signal(tid, host)
}

/// kill(2) of an app process. Linux refuses a signal to a process of
/// another uid without CAP_KILL, which no app holds. The session hides
/// whether such a process exists. Signal 0 to itself only probes.
/// What a signal an app sends to its own process does.
#[derive(Debug, PartialEq)]
enum OwnSignal {
    End,
    Ignored,
    Unsupported,
}

fn own_signal(signal: u64, handler: u64) -> OwnSignal {
    const DEFAULT: u64 = 0;
    const IGNORE: u64 = 1;
    match (signal, handler) {
        // SIGKILL has no handler. Process.killProcess sends it.
        (9, _) | (1 | 2 | 13 | 14 | 15, DEFAULT) => OwnSignal::End,
        (19, _) => OwnSignal::Unsupported,
        (17 | 18 | 23 | 28, DEFAULT) | (1..=31, IGNORE) => OwnSignal::Ignored,
        // A handler needs the choice of a guest thread that accepts it, and
        // the default of the others is a crash with a core dump or a stop.
        _ => OwnSignal::Unsupported,
    }
}

pub(in crate::subsystems::linux) fn kill(args: [u64; 6], app: bool) -> Result<i64, Pending> {
    let [pid, signal, ..] = args;
    let pid = pid as i32;
    if signal > 64 {
        return Ok(-22);
    }
    if pid == crate::platforms::process::pid() && signal == 0 {
        return Ok(0);
    }
    if app && pid > 0 && pid != crate::platforms::process::pid() {
        return Ok(-1); // EPERM
    }
    if app && pid == crate::platforms::process::pid() {
        match own_signal(signal, ACTIONS[signal as usize - 1].load().handler) {
            OwnSignal::Ignored => return Ok(0),
            OwnSignal::Unsupported => {}
            OwnSignal::End => {
                eprintln!("linux: the app ended its own process, signal={signal}");
                // The supervisor reads 0 as an end that the app asked for.
                crate::platforms::process::exit_worker(0);
            }
        }
    }
    // SystemServer and the other workers: every process is its own worker,
    // and the supervisor owns its lifetime. No worker holds CAP_KILL over
    // another, so a signal to another process or process group fails like
    // Linux without the capability. ProcessList's killProcessGroup after an
    // app died reaches here through libprocessgroup, which logs and returns.
    let own = crate::platforms::process::pid();
    if !app && pid != 0 && pid != -1 && pid != own && pid != -own {
        return Ok(-1); // EPERM
    }
    Err(Pending("kill fora do perfil"))
}

pub(in crate::subsystems::linux) fn sigtimedwait(args: [u64; 6]) -> Result<i64, Pending> {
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
        if crate::subsystems::linux::trace_enabled() {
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

#[cfg(test)]
mod kill_tests {
    use super::{OwnSignal, kill, own_signal, tgkill};

    #[test]
    fn a_real_time_signal_without_darwin_equivalent_is_refused_like_a_full_queue() {
        let own = u64::try_from(crate::platforms::process::pid()).unwrap();
        assert_eq!(tgkill([own, 1, 33, 0, 0, 0]), Ok(-11));
        assert_eq!(tgkill([own, 1, 64, 0, 0, 0]), Ok(-11));
        assert_eq!(tgkill([own, 1, 65, 0, 0, 0]), Ok(-22));
        assert_eq!(tgkill([own + 1, 1, 33, 0, 0, 0]), Ok(-3));
    }

    #[test]
    fn an_app_probes_itself_and_cannot_signal_another_process() {
        let own = u64::try_from(crate::platforms::process::pid()).unwrap();
        assert_eq!(kill([own, 0, 0, 0, 0, 0], true), Ok(0));
        assert_eq!(kill([own + 1, 0, 0, 0, 0, 0], true), Ok(-1));
        assert_eq!(kill([1, 9, 0, 0, 0, 0], true), Ok(-1));
        assert_eq!(kill([1, 65, 0, 0, 0, 0], true), Ok(-22));
        // Process groups and system processes stay outside the profile.
        assert!(kill([0, 9, 0, 0, 0, 0], true).is_err());
        assert!(kill([own, 6, 0, 0, 0, 0], true).is_err());
        assert_eq!(kill([own, 17, 0, 0, 0, 0], true), Ok(0));
    }

    #[test]
    fn an_app_ends_itself_only_by_a_signal_that_is_no_crash() {
        for handler in [0, 1, 0x7000] {
            assert_eq!(own_signal(9, handler), OwnSignal::End);
            assert_eq!(own_signal(19, handler), OwnSignal::Unsupported);
        }
        assert_eq!(own_signal(15, 0), OwnSignal::End);
        assert_eq!(own_signal(15, 1), OwnSignal::Ignored);
        assert_eq!(own_signal(15, 0x7000), OwnSignal::Unsupported);
        for crash in [3, 4, 5, 6, 7, 8, 11, 31] {
            assert_eq!(own_signal(crash, 0), OwnSignal::Unsupported);
        }
    }

    #[test]
    fn a_worker_cannot_signal_another_worker_or_its_group() {
        let own = crate::platforms::process::pid();
        let raw = |pid: i32| u64::from(pid as u32);
        // ProcessList.killProcessGroup of a dead app: kill(-pid, SIGKILL).
        assert_eq!(kill([raw(-73655), 9, 0, 0, 0, 0], false), Ok(-1));
        assert_eq!(kill([raw(own + 1), 9, 0, 0, 0, 0], false), Ok(-1));
        assert_eq!(kill([1, 0, 0, 0, 0, 0], false), Ok(-1));
        // Its own process, its own group, every process and group 0 stay outside.
        assert_eq!(kill([raw(own), 0, 0, 0, 0, 0], false), Ok(0));
        assert!(kill([raw(own), 9, 0, 0, 0, 0], false).is_err());
        assert!(kill([raw(-own), 9, 0, 0, 0, 0], false).is_err());
        assert!(kill([raw(-1), 9, 0, 0, 0, 0], false).is_err());
        assert!(kill([0, 9, 0, 0, 0, 0], false).is_err());
    }
}
