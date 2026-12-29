//! Interpretação de sinais e status de processos no macOS.

use super::fd_events::{ReadQueue, read_pipe, set_nonblocking};
#[cfg(feature = "telemetry")]
pub(crate) use super::sysctl::boot_session;
use std::io;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd};
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, ExitStatus};
use std::time::{Duration, Instant};

#[cfg(feature = "keystore")]
pub(crate) fn ensure_descriptor_capacity(requested: libc::rlim_t) -> io::Result<(u64, u64)> {
    let mut limits = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: Darwin writes one initialized rlimit into this exclusive local.
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limits) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let inherited = limits.rlim_cur;
    let target = requested.min(limits.rlim_max);
    if limits.rlim_cur >= target {
        return Ok((inherited, inherited));
    }
    limits.rlim_cur = target;
    // SAFETY: the worker is still single-threaded. Darwin copies the live
    // structure synchronously and the inherited hard limit is preserved.
    if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &limits) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((inherited, target))
}

#[cfg(feature = "keystore")]
fn terminate_child(child: &mut Child) -> io::Result<bool> {
    if child.try_wait()?.is_some() {
        return Ok(false);
    }
    let pid = i32::try_from(child.id()).map_err(|_| io::ErrorKind::InvalidInput)?;
    if pid <= 0 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    // SAFETY: the caller exclusively owns this unreaped Child. An exit
    // racing with kill cannot release the PID until the caller waits.
    if unsafe { libc::kill(pid, libc::SIGTERM) } == -1 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::ESRCH) {
            return Ok(false);
        }
        return Err(error);
    }
    Ok(true)
}

/// Ends this process when the one that started it goes away without a word,
/// as after a SIGKILL. A session holds its volume while one process of it
/// lives, so no app of that volume would open again.
pub fn follow_parent() -> io::Result<()> {
    let queue = ReadQueue::new()?;
    // SAFETY: getppid has no arguments and cannot fail.
    let parent = unsafe { libc::getppid() };
    let change = move || libc::kevent {
        ident: parent as _,
        filter: libc::EVFILT_PROC,
        flags: libc::EV_ADD | libc::EV_ONESHOT,
        fflags: libc::NOTE_EXIT,
        data: 0,
        udata: std::ptr::null_mut(),
    };
    let wait = move |changes: &[libc::kevent], events: &mut [libc::kevent]| {
        // SAFETY: both slices are live and exclusive for the call, with their
        // own lengths, and the queue belongs to the closure.
        unsafe {
            libc::kevent(
                queue.as_fd().as_raw_fd(),
                changes.as_ptr(),
                changes.len() as _,
                events.as_mut_ptr(),
                events.len() as _,
                std::ptr::null(),
            )
        }
    };
    if parent > 1 && wait(&[change()], &mut []) < 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::ESRCH) {
            return Err(error);
        }
    }
    // It may have left before the subscription, and launchd took its place.
    // SAFETY: as above.
    if parent <= 1 || unsafe { libc::getppid() } != parent {
        return Err(io::ErrorKind::NotConnected.into());
    }
    std::thread::Builder::new()
        .name("parent-watch".into())
        .stack_size(64 << 10)
        .spawn(move || {
            let mut event = [change()];
            while wait(&[], &mut event) < 1 {}
            // SAFETY: nobody is left to hand anything over to.
            unsafe { libc::_exit(1) }
        })?;
    Ok(())
}

/// Owned waitpid endpoints used by Command and by the Mach-port launcher.
/// The implementation owns collection exclusively and caches a final status.
pub(crate) trait WaitChild {
    fn id(&self) -> u32;
    fn try_wait(&mut self) -> io::Result<Option<ExitStatus>>;
    fn wait(&mut self) -> io::Result<ExitStatus>;
}

impl WaitChild for Child {
    fn id(&self) -> u32 {
        self.id()
    }
    fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.try_wait()
    }
    fn wait(&mut self) -> io::Result<ExitStatus> {
        self.wait()
    }
}

/// Watch only an owned, unreaped child. Token zero is reserved for exit.
/// None means that the registration succeeded. A child already reaped
/// during registration returns its final status instead.
pub(crate) fn watch_child(
    queue: &ReadQueue,
    child: &mut impl WaitChild,
    start: Instant,
    timeout: Duration,
) -> io::Result<Option<ExitStatus>> {
    let change = libc::kevent {
        ident: child.id() as _,
        filter: libc::EVFILT_PROC,
        flags: libc::EV_ADD | libc::EV_ONESHOT,
        fflags: libc::NOTE_EXIT,
        data: 0,
        udata: std::ptr::null_mut(),
    };
    loop {
        // SAFETY: a live private kqueue and one initialized change, no output
        // slots. Closing the owned queue removes the subscription on all paths.
        let registered = unsafe {
            libc::kevent(
                queue.as_fd().as_raw_fd(),
                &change,
                1,
                std::ptr::null_mut(),
                0,
                std::ptr::null(),
            )
        };
        if registered >= 0 {
            break;
        }
        let error = io::Error::last_os_error();
        // Darwin may already have removed a short-lived child before EV_ADD.
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        // During exit Darwin can reject EVFILT_PROC before waitpid(WNOHANG)
        // can reap our child. No PID lookup grants ownership. Retry only
        // this registration race, with bounded backoff and the same deadline.
        // A large process takes far longer than a few tries to finish exiting.
        if error.raw_os_error() == Some(libc::ESRCH) {
            let left = timeout.saturating_sub(start.elapsed());
            if left.is_zero() {
                return Err(io::ErrorKind::TimedOut.into());
            }
            std::thread::sleep(left.min(Duration::from_millis(1)));
            if let Some(status) = child.try_wait()? {
                return Ok(Some(status));
            }
            if start.elapsed() >= timeout {
                return Err(io::ErrorKind::TimedOut.into());
            }
            continue;
        }
        if error.kind() != io::ErrorKind::Interrupted {
            return Err(error);
        }
        if start.elapsed() >= timeout {
            return Err(io::ErrorKind::TimedOut.into());
        }
    }
    Ok(None)
}

/// One subscription for the caller's unreaped child. The status always comes
/// from the owner via waitpid. No other thread may reap this child.
pub(crate) fn wait_for_exit<const N: usize>(
    child: &mut impl WaitChild,
    timeout: Duration,
    pipes: [BorrowedFd<'_>; N],
    capture: impl FnMut(usize, &[u8]),
) -> io::Result<Option<ExitStatus>> {
    watch_and_wait(child, timeout, pipes, capture, |_| Ok(()))
}

/// Arm NOTE_EXIT before signalling. A service may exit immediately on
/// SIGTERM while Darwin still has no status available to waitpid.
#[cfg(all(test, feature = "keystore"))]
pub(crate) fn terminate_and_wait(
    child: &mut Child,
    timeout: Duration,
) -> io::Result<Option<ExitStatus>> {
    Ok(terminate_observed(child, timeout)?.map(|exit| exit.status))
}

#[cfg(feature = "keystore")]
pub(crate) struct StopObservation {
    pub(crate) status: ExitStatus,
    /// kill succeeded. This does not establish which sender caused the exit.
    pub(crate) sent: bool,
}

/// A worker withdrawal may consume an existing status. An intentional
/// service stop additionally needs evidence of a successful signal request.
/// Keep one preflight here and recheck after NOTE_EXIT has been armed.
#[cfg(feature = "keystore")]
pub(crate) fn terminate_observed(
    child: &mut Child,
    timeout: Duration,
) -> io::Result<Option<StopObservation>> {
    if let Some(status) = child.try_wait()? {
        return Ok(Some(StopObservation {
            status,
            sent: false,
        }));
    }
    if timeout.is_zero() {
        return Ok(None);
    }
    let mut sent = false;
    let status = watch_and_wait(
        child,
        timeout,
        [],
        |_, _| {},
        |child| {
            sent = terminate_child(child)?;
            Ok(())
        },
    )?;
    Ok(status.map(|status| StopObservation { status, sent }))
}

fn watch_and_wait<const N: usize, C: WaitChild>(
    child: &mut C,
    timeout: Duration,
    pipes: [BorrowedFd<'_>; N],
    mut capture: impl FnMut(usize, &[u8]),
    registered: impl FnOnce(&mut C) -> io::Result<()>,
) -> io::Result<Option<ExitStatus>> {
    let start = Instant::now();
    let queue = ReadQueue::new()?;
    for (index, fd) in pipes.iter().copied().enumerate() {
        set_nonblocking(fd, true)?;
        queue.change(fd, Some(index))?;
    }
    if timeout.is_zero() {
        return child.try_wait();
    }
    let mut buffer = [0u8; 16384];
    match watch_child(&queue, child, start, timeout) {
        Ok(None) => {}
        Err(e) if e.kind() == io::ErrorKind::TimedOut => return child.try_wait(),
        other => return other,
    }
    registered(child)?;
    // Close the race with an exit before subscription, including zombies.
    if let Some(status) = child.try_wait()? {
        return Ok(Some(status));
    }
    loop {
        let left = timeout.saturating_sub(start.elapsed());
        if left.is_zero() {
            return child.try_wait();
        }
        let limit = libc::timespec {
            tv_sec: left.as_secs().min(i32::MAX as u64) as _,
            tv_nsec: left.subsec_nanos() as _,
        };
        let mut event = std::mem::MaybeUninit::<libc::kevent>::uninit();
        // SAFETY: one writable event, no changes, timeout valid through kevent.
        let count = unsafe {
            libc::kevent(
                queue.as_fd().as_raw_fd(),
                std::ptr::null(),
                0,
                event.as_mut_ptr(),
                1,
                &limit,
            )
        };
        if count < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(error);
        }
        if count == 0 {
            continue;
        }
        // SAFETY: kevent returned one complete event in the sole output slot.
        let event = unsafe { event.assume_init() };
        if event.flags & libc::EV_ERROR != 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if event.filter == libc::EVFILT_READ {
            let index = event.udata as usize;
            let fd = *pipes.get(index).ok_or(io::ErrorKind::InvalidData)?;
            if event.ident != fd.as_raw_fd() as _ {
                return Err(io::ErrorKind::InvalidData.into());
            }
            // Level triggered. One bounded read per turn keeps the other
            // stream, the exit event and the original deadline observable.
            match read_pipe(fd, &mut buffer) {
                Ok(0) => queue.change(fd, None)?,
                Ok(n) => capture(index, &buffer[..n]),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
                    ) => {}
                Err(e) => return Err(e),
            }
            continue;
        }
        if event.filter != libc::EVFILT_PROC
            || event.ident != child.id() as _
            || event.fflags & libc::NOTE_EXIT == 0
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        return child.wait().map(Some);
    }
}

pub(crate) fn signal_exit(status: &ExitStatus) -> Option<(i32, bool)> {
    status.signal().map(|signal| (signal, status.core_dumped()))
}

/// Nome do sinal para o diagnóstico.
pub fn signal_name(signal: i32) -> &'static str {
    match signal {
        libc::SIGILL => "SIGILL",
        libc::SIGTRAP => "SIGTRAP",
        libc::SIGABRT => "SIGABRT",
        libc::SIGBUS => "SIGBUS",
        libc::SIGFPE => "SIGFPE",
        libc::SIGKILL => "SIGKILL",
        libc::SIGSEGV => "SIGSEGV",
        libc::SIGSYS => "SIGSYS",
        libc::SIGTERM => "SIGTERM",
        _ => "sinal",
    }
}

pub(crate) fn pid() -> i32 {
    // SAFETY: getpid apenas consulta a identidade do próprio processo.
    unsafe { libc::getpid() }
}

pub(crate) fn process_nice() -> std::io::Result<i32> {
    // SAFETY: errno é local à thread e getpriority consulta este processo.
    unsafe {
        *libc::__error() = 0;
        let nice = libc::getpriority(libc::PRIO_PROCESS, 0);
        if nice == -1 && *libc::__error() != 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(nice)
        }
    }
}

/// CPU consumed by a live thread and whether it is running now, from Mach's
/// THREAD_BASIC_INFO. Read only when a guest asks, never sampled.
///
/// # Safety
/// The caller keeps the pthread alive during the query.
pub(crate) unsafe fn thread_cpu(
    key: usize,
) -> std::io::Result<(std::time::Duration, std::time::Duration, bool)> {
    // SAFETY: the struct is all integer fields, the output size matches
    // THREAD_BASIC_INFO, and the caller keeps the borrowed port live.
    unsafe {
        let mut info: libc::thread_basic_info = std::mem::zeroed();
        let mut count = (std::mem::size_of::<libc::thread_basic_info>()
            / std::mem::size_of::<libc::integer_t>())
            as libc::mach_msg_type_number_t;
        let status = libc::thread_info(
            libc::pthread_mach_thread_np(key as libc::pthread_t),
            libc::THREAD_BASIC_INFO as u32,
            (&mut info as *mut libc::thread_basic_info).cast(),
            &mut count,
        );
        if status != 0 {
            return Err(std::io::Error::from_raw_os_error(libc::ESRCH));
        }
        let time = |value: libc::time_value_t| {
            std::time::Duration::new(value.seconds as u64, value.microseconds as u32 * 1000)
        };
        Ok((
            time(info.user_time),
            time(info.system_time),
            info.run_state == libc::TH_STATE_RUNNING,
        ))
    }
}

pub(crate) fn thread_key() -> usize {
    // SAFETY: pthread_self consulta a identidade da thread atual.
    unsafe { libc::pthread_self() as usize }
}

/// # Safety
/// O dono mantém a thread viva durante o envio.
pub(crate) unsafe fn signal_thread(key: usize, number: i32) -> std::io::Result<()> {
    // SAFETY: o chamador mantém o handle no registro de threads vivas.
    let status = unsafe { libc::pthread_kill(key as libc::pthread_t, number) };
    if status == 0 {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(status))
    }
}

pub(crate) fn is_initial_thread() -> bool {
    // SAFETY: pthread_main_np consulta a thread chamadora.
    unsafe { libc::pthread_main_np() != 0 }
}

/// Whether the process that started this worker has died. The kernel then
/// hands the worker to launchd.
pub(crate) fn supervisor_gone() -> bool {
    // SAFETY: getppid only reads the identity of the parent.
    unsafe { libc::getppid() == 1 }
}

pub(crate) fn exit_worker(status: i32) -> ! {
    // SAFETY: modo explícito de execução em um processo filho dedicado.
    unsafe { libc::_exit(status) }
}

pub(crate) struct Stream {
    pub number: i32,
    pub file: std::fs::File,
    pub readable: bool,
    pub writable: bool,
    pub nonblocking: bool,
    pub append: bool,
}

/// Seconds to add to UTC for the local time of the Mac.
pub(crate) fn utc_offset() -> i64 {
    // SAFETY: both structures belong to this call. A null result leaves zero.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut local: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut local).is_null() {
            return 0;
        }
        local.tm_gmtoff
    }
}

pub(crate) fn inherited_streams() -> std::io::Result<Vec<Stream>> {
    use std::os::fd::FromRawFd;

    let mut streams = Vec::new();
    for fd in 0..=2 {
        // SAFETY: consulta apenas os descritores padrão herdados.
        let status = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        if status == -1 {
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() == Some(libc::EBADF) {
                continue;
            }
            return Err(error);
        }
        // SAFETY: duplica um descritor padrão e recebe propriedade exclusiva.
        let duplicate = unsafe { libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 3) };
        if duplicate < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: a duplicação teve sucesso. File recebe a propriedade.
        let file = unsafe { std::fs::File::from_raw_fd(duplicate) };
        let access = status & libc::O_ACCMODE;
        streams.push(Stream {
            number: fd,
            file,
            readable: access != libc::O_WRONLY,
            writable: access != libc::O_RDONLY,
            nonblocking: status & libc::O_NONBLOCK != 0,
            append: status & libc::O_APPEND != 0,
        });
    }
    Ok(streams)
}

/// `argc`, `argv` e `envp` do processo, que o linker do Android entrega aos
/// inicializadores das bibliotecas. Os ponteiros valem até o fim do processo.
pub(crate) fn arguments() -> (i32, *const *const libc::c_char, *const *const libc::c_char) {
    // SAFETY: funções do crt do Darwin sem argumentos; devolvem ponteiros
    // para as variáveis globais do processo, inicializadas antes de `main`.
    unsafe {
        (
            *libc::_NSGetArgc(),
            (*libc::_NSGetArgv()).cast_const().cast(),
            (*libc::_NSGetEnviron()).cast_const().cast(),
        )
    }
}

pub(crate) fn entropy(dst: &mut [u8]) -> std::io::Result<()> {
    for chunk in dst.chunks_mut(256) {
        // SAFETY: o slice é exclusivo, e Darwin aceita até 256 bytes por chamada.
        if unsafe { libc::getentropy(chunk.as_mut_ptr().cast(), chunk.len()) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(())
}

#[allow(deprecated)] // libc points to mach2, which the project does not use.
fn mach_scale() -> io::Result<[u32; 2]> {
    let mut base = libc::mach_timebase_info { numer: 0, denom: 0 };
    // SAFETY: the output is live and has the type the call fills.
    if unsafe { libc::mach_timebase_info(&mut base) } != libc::KERN_SUCCESS || base.denom == 0 {
        return Err(std::io::Error::other("unidade de tempo Mach indisponível"));
    }
    Ok([base.numer, base.denom])
}

/// Convert a time in Mach units, such as a process start, to nanoseconds.
pub(crate) fn absolute_to_nanos(absolute: u64) -> std::io::Result<u64> {
    let [numer, denom] = mach_scale()?;
    let nanos = u128::from(absolute) * u128::from(numer) / u128::from(denom);
    u64::try_from(nanos).map_err(std::io::Error::other)
}

pub(crate) enum Clock {
    #[cfg(feature = "keystore")]
    UptimeRaw,
    Monotonic,
    BootTime,
    Realtime,
    ProcessCpuTime,
    ThreadCpuTime,
}

pub(crate) fn clock_time(clock: Clock) -> std::io::Result<(i64, i64)> {
    let clock_id = match clock {
        #[cfg(feature = "keystore")]
        Clock::UptimeRaw => libc::CLOCK_UPTIME_RAW,
        Clock::Monotonic => libc::CLOCK_MONOTONIC,
        Clock::BootTime => libc::CLOCK_MONOTONIC_RAW, // Tempo contínuo, inclusive suspensão.
        Clock::Realtime => libc::CLOCK_REALTIME,
        Clock::ProcessCpuTime => libc::CLOCK_PROCESS_CPUTIME_ID,
        Clock::ThreadCpuTime => libc::CLOCK_THREAD_CPUTIME_ID,
    };
    let mut stamp = std::mem::MaybeUninit::<libc::timespec>::uninit();
    // SAFETY: o relógio é um identificador Darwin e a saída é exclusiva.
    if unsafe { libc::clock_gettime(clock_id, stamp.as_mut_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: clock_gettime inicializou a saída.
    let stamp = unsafe { stamp.assume_init() };
    Ok((stamp.tv_sec, stamp.tv_nsec))
}

/// Signed nanoseconds for startup marks and stage measurements. Keep the
/// caller's clock domain and propagate failures from clock_gettime unchanged.
pub(crate) fn clock_ns(clock: Clock) -> io::Result<i64> {
    let (seconds, nanos) = clock_time(clock)?;
    checked_clock_ns(seconds, nanos)
}

fn checked_clock_ns(seconds: i64, nanos: i64) -> io::Result<i64> {
    const NANOS_PER_SECOND: i64 = 1_000_000_000;
    // Reject malformed fractions before addition can fold them into an
    // apparently valid timestamp in the previous or following second.
    if seconds < 0 || !(0..NANOS_PER_SECOND).contains(&nanos) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    seconds
        .checked_mul(NANOS_PER_SECOND)
        .and_then(|total| total.checked_add(nanos))
        .ok_or_else(|| io::ErrorKind::InvalidData.into())
}

#[cfg(test)]
mod reconstrucao_relogio {
    use super::*;

    #[test]
    fn checked_clock_conversion_respects_signed_boundary() {
        let seconds = i64::MAX / 1_000_000_000;
        let fraction = i64::MAX % 1_000_000_000;
        assert_eq!(checked_clock_ns(0, 0).unwrap(), 0);
        assert_eq!(checked_clock_ns(2, 999_999_999).unwrap(), 2_999_999_999);
        assert_eq!(checked_clock_ns(seconds, fraction).unwrap(), i64::MAX);
        for (sec, ns) in [
            (-1, 999_999_999),
            (1, -1),
            (0, 1_000_000_000),
            (seconds, fraction + 1),
            (seconds + 1, 0),
            (i64::MAX, 0),
        ] {
            assert_eq!(
                checked_clock_ns(sec, ns).unwrap_err().kind(),
                io::ErrorKind::InvalidData,
                "{sec}s {ns}ns"
            );
        }
    }
}

/// Classe POSIX da thread corrente, sem expor os números do Darwin.
pub(crate) fn scheduling() -> std::io::Result<Scheduling> {
    let mut policy = 0;
    let mut param = std::mem::MaybeUninit::<libc::sched_param>::uninit();
    // SAFETY: pthread_self é válido nesta thread e as duas saídas estão vivas.
    let rc = unsafe {
        libc::pthread_getschedparam(libc::pthread_self(), &mut policy, param.as_mut_ptr())
    };
    if rc != 0 {
        return Err(std::io::Error::from_raw_os_error(rc));
    }
    match policy {
        libc::SCHED_OTHER => Ok(Scheduling::Other),
        libc::SCHED_FIFO => Ok(Scheduling::Fifo),
        libc::SCHED_RR => Ok(Scheduling::RoundRobin),
        _ => Err(std::io::Error::other(
            "classe de escalonamento desconhecida",
        )),
    }
}

pub(crate) enum Scheduling {
    Other,
    Fifo,
    RoundRobin,
}

pub(crate) fn sleep_relative(seconds: i64, nanos: i64) -> std::io::Result<Option<(i64, i64)>> {
    let request = libc::timespec {
        tv_sec: seconds,
        tv_nsec: nanos,
    };
    let mut remainder = std::mem::MaybeUninit::<libc::timespec>::uninit();
    // SAFETY: both native timespec slots are live, distinct stack allocations.
    if unsafe { libc::nanosleep(&request, remainder.as_mut_ptr()) } == 0 {
        return Ok(None);
    }
    let error = std::io::Error::last_os_error();
    if error.kind() != std::io::ErrorKind::Interrupted {
        return Err(error);
    }
    // SAFETY: Darwin writes the unslept interval to this slot on EINTR.
    let remainder = unsafe { remainder.assume_init() };
    Ok(Some((remainder.tv_sec, remainder.tv_nsec)))
}

/// # Safety
/// The caller keeps the native thread handle alive for the entire query or update.
pub(crate) unsafe fn thread_precedence(key: usize, update: Option<i32>) -> Result<i32, i32> {
    // SAFETY: the caller holds the live pthread reference. The Mach port is
    // borrowed from pthread and must not be deallocated by this routine.
    let port = unsafe { libc::pthread_mach_thread_np(key as libc::pthread_t) };
    if port == 0 {
        return Err(libc::KERN_INVALID_ARGUMENT);
    }
    let mut importance = update.unwrap_or_default();
    let mut count = libc::THREAD_PRECEDENCE_POLICY_COUNT;
    let mut defaults = 0;
    // SAFETY: THREAD_PRECEDENCE_POLICY contains exactly one signed integer.
    let status = unsafe {
        match update {
            Some(_) => libc::thread_policy_set(
                port,
                libc::THREAD_PRECEDENCE_POLICY as libc::thread_policy_flavor_t,
                &mut importance,
                count,
            ),
            None => libc::thread_policy_get(
                port,
                libc::THREAD_PRECEDENCE_POLICY as libc::thread_policy_flavor_t,
                &mut importance,
                &mut count,
                &mut defaults,
            ),
        }
    };
    if status != libc::KERN_SUCCESS {
        return Err(status);
    }
    Ok(importance)
}

/// libnotify prepares its state at its first use, on any thread, and again
/// touches it in the child of every fork. A fork during that first use leaves
/// the child a state that nobody will finish: macOS kills it with SIGKILL
/// before its program starts ("os_once_t is corrupt"). This is a first use
/// that ends before the fork, and costs one comparison afterwards.
fn ready_to_fork() {
    unsafe extern "C" {
        // <notify.h>, in libSystem.
        fn notify_is_valid_token(token: libc::c_int) -> bool;
    }
    // SAFETY: a lookup by number, valid for any value. It keeps nothing.
    unsafe { notify_is_valid_token(0) };
}

/// A command whose child keeps the standard streams and what
/// `inherit_private_fd` hands over, and nothing else.
///
/// Darwin has no `SOCK_CLOEXEC`: a socket is born inheritable and marked by a
/// second call. A process started by another thread in between would hold a
/// channel that belongs to somebody else for as long as it lives.
pub(crate) fn sealed(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    use std::os::unix::process::CommandExt;
    const RECORD: usize = size_of::<libc::proc_fdinfo>();
    const MOST: usize = 65_536;
    ready_to_fork();
    let mut command = std::process::Command::new(program);
    // Whole records, zeroed on demand. Allocated here because the child of a
    // process with threads must not allocate.
    let mut open = vec![0_u64; MOST * RECORD / size_of::<u64>()];
    // SAFETY: after fork the closure makes only system calls, over memory that
    // was reserved before it. This runs first, so later closures can still
    // make their own descriptors inheritable.
    unsafe {
        command.pre_exec(move || {
            let capacity = size_of_val(open.as_slice()) as libc::c_int;
            let list = open.as_mut_ptr();
            let bytes = libc::proc_pidinfo(
                libc::getpid(),
                libc::PROC_PIDLISTFDS,
                0,
                list.cast(),
                capacity,
            );
            if bytes <= 0 {
                return Err(io::Error::last_os_error());
            }
            if bytes >= capacity {
                return Err(io::Error::from_raw_os_error(libc::EMFILE));
            }
            for index in 0..bytes as usize / RECORD {
                let fd = (*list.cast::<libc::proc_fdinfo>().add(index)).proc_fd;
                if fd > 2 && libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) == -1 {
                    return Err(io::Error::last_os_error());
                }
            }
            Ok(())
        });
    }
    command
}

/// Claim the whole inherited set before starting workers or opening sockets.
/// The launcher clears CLOEXEC only for the capabilities it transfers. A
/// number reopened by the child must never silently replace a missing grant.
///
/// # Safety
/// The caller is the sole owner of these inherited descriptors. Call once,
/// before starting other threads. On validation failure none are adopted.
#[cfg(feature = "keystore")]
pub(crate) unsafe fn adopt_broker_fds(
    raw: &[i32],
    trace: bool,
) -> io::Result<Vec<std::os::fd::OwnedFd>> {
    use std::os::fd::{FromRawFd, OwnedFd};
    for (index, &fd) in raw.iter().enumerate() {
        // SAFETY: both getters only query status, even for invalid numbers.
        if fd < 3 || raw[..index].contains(&fd) || unsafe { libc::fcntl(fd, libc::F_GETFD) } != 0 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
    }
    if trace {
        let fd = *raw.last().ok_or(io::ErrorKind::InvalidInput)?;
        // SAFETY: no transfer or pointer argument for F_GETFL.
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        if flags < 0 || flags & (libc::O_ACCMODE | libc::O_APPEND) != libc::O_WRONLY | libc::O_APPEND {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    let mut owned = Vec::with_capacity(raw.len());
    for &fd in raw {
        // SAFETY: all numbers are distinct, live and exclusively transferred
        // at exec. Failure closes each previously adopted handle exactly once.
        let handle = unsafe { OwnedFd::from_raw_fd(fd) };
        // SAFETY: this handle remains exclusively owned until the move below.
        if unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) } < 0 {
            return Err(io::Error::last_os_error());
        }
        owned.push(handle);
    }
    Ok(owned)
}

/// Transfer one private control endpoint only to the immediate child.
#[cfg(feature = "keystore")]
pub(crate) fn inherit_adapter_endpoint(
    command: &mut std::process::Command,
    endpoint: std::os::unix::net::UnixStream,
) {
    let fd = inherit_private_fd(command, endpoint.into());
    command.arg(fd.to_string());
}

#[cfg(feature = "keystore")]
pub(crate) fn inherit_private_fd(
    command: &mut std::process::Command,
    endpoint: std::os::fd::OwnedFd,
) -> std::os::fd::RawFd {
    use std::os::{fd::AsRawFd, unix::process::CommandExt};
    let fd = endpoint.as_raw_fd();
    // SAFETY: the owned endpoint stays alive inside Command until spawn returns.
    // After fork, only async-signal-safe fcntl and errno access run. The parent
    // retains CLOEXEC. On failure spawn tears down the child and drops its copy.
    unsafe {
        command.pre_exec(move || {
            if libc::fcntl(endpoint.as_raw_fd(), libc::F_SETFD, 0) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    fd
}

#[cfg(feature = "keystore")]
unsafe extern "C" {
    // libsystem_kernel, declared in spawn_private.h of the public XNU source.
    fn posix_spawnattr_setjetsam_ext(
        attributes: *mut libc::posix_spawnattr_t,
        flags: libc::c_short,
        priority: libc::c_int,
        active: libc::c_int,
        inactive: libc::c_int,
    ) -> libc::c_int;
}

/// macOS ends the process when its footprint passes `megabytes`, before it
/// starves the Mac. The kernel applies this at exec, so nothing of the program
/// runs without it, and a refusal fails the spawn.
///
/// Call it last: the command must be complete and start from an empty
/// environment, because the program is started here and not by `Command`.
#[cfg(feature = "keystore")]
pub(crate) fn limit_memory(command: &mut std::process::Command, megabytes: u32) -> io::Result<()> {
    use std::{
        ffi::{CString, OsStr},
        os::unix::{ffi::OsStrExt, process::CommandExt},
    };
    struct Attributes(libc::posix_spawnattr_t);
    // SAFETY: an opaque heap object, used by one thread of the child only.
    unsafe impl Send for Attributes {}
    // SAFETY: as above. The closure takes no other reference to it.
    unsafe impl Sync for Attributes {}
    impl Drop for Attributes {
        fn drop(&mut self) {
            // SAFETY: initialized below and destroyed once.
            unsafe { libc::posix_spawnattr_destroy(&mut self.0) };
        }
    }
    struct Pointers(Vec<*mut libc::c_char>);
    // SAFETY: they point into the strings the same closure owns.
    unsafe impl Send for Pointers {}
    // SAFETY: as above, and nothing writes through them.
    unsafe impl Sync for Pointers {}

    let limit = libc::c_int::try_from(megabytes).map_err(|_| io::ErrorKind::InvalidInput)?;
    let failed = |code: libc::c_int| match code {
        0 => Ok(()),
        code => Err(io::Error::from_raw_os_error(code)),
    };
    let mut raw = std::ptr::null_mut();
    // SAFETY: init receives writable storage for one opaque handle.
    unsafe { failed(libc::posix_spawnattr_init(&mut raw))? };
    // Only successful initialization transfers the obligation to destroy.
    let mut attributes = Attributes(raw);
    // SAFETY: attributes is initialized and outlives each call.
    unsafe {
        failed(libc::posix_spawnattr_setflags(
            &mut attributes.0,
            libc::POSIX_SPAWN_SETEXEC as libc::c_short,
        ))?;
        // Fatal when active and inactive. Priority -1 is the default one.
        failed(posix_spawnattr_setjetsam_ext(
            &mut attributes.0,
            0x04 | 0x08,
            -1,
            limit,
            limit,
        ))?;
    }
    let text = |value: &OsStr| CString::new(value.as_bytes()).map_err(io::Error::from);
    let program = text(command.get_program())?;
    let arguments: Vec<_> = command.get_args().map(text).collect::<io::Result<_>>()?;
    let mut variables = Vec::new();
    for (name, value) in command.get_envs() {
        if let Some(value) = value {
            let mut entry = name.as_bytes().to_vec();
            entry.push(b'=');
            entry.extend_from_slice(value.as_bytes());
            variables.push(CString::new(entry)?);
        }
    }
    let pointers = |first: Option<&CString>, list: &[CString]| {
        Pointers(
            first.into_iter()
                .chain(list)
                .map(|s| s.as_ptr().cast_mut())
                .chain([std::ptr::null_mut()])
                .collect(),
        )
    };
    // argv[0] and the executable path share the same read-only buffer.
    // Moving program into the callback keeps both pointers valid.
    let argv = pointers(Some(&program), &arguments);
    let envp = pointers(None, &variables);
    // SAFETY: after fork the closure makes one system call with memory that was
    // built before it. POSIX_SPAWN_SETEXEC replaces the child in place, with
    // the descriptors and directory Command has already set.
    unsafe {
        command.pre_exec(move || {
            let (attributes, argv, envp) = (&attributes, &argv, &envp);
            let (_arguments, _variables) = (&arguments, &variables);
            let mut pid = 0;
            let code = libc::posix_spawn(
                &mut pid,
                program.as_ptr(),
                std::ptr::null(),
                &attributes.0,
                argv.0.as_ptr(),
                envp.0.as_ptr(),
            );
            Err(io::Error::from_raw_os_error(code))
        });
    }
    Ok(())
}

/// How a child ended.
#[cfg(feature = "keystore")]
#[derive(Debug, PartialEq)]
pub(crate) enum Ending {
    Exited(i32),
    /// SIGKILL, with the highest footprint in megabytes when it is known.
    Killed(Option<u64>),
}

/// None when the child is alive or another signal ended it. The child is not
/// reaped, so the kernel still answers for this PID and its owner still
/// collects the status.
#[cfg(feature = "keystore")]
pub(crate) fn ending(child: &Child, patience: Duration) -> Option<Ending> {
    let limit = Instant::now() + patience;
    loop {
        // SAFETY: a zeroed siginfo_t is valid, and waitid writes only into it.
        let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
        // SAFETY: WNOWAIT leaves this child to its only reaper.
        let status = unsafe {
            libc::waitid(
                libc::P_PID,
                child.id(),
                &mut info,
                libc::WEXITED | libc::WNOWAIT | libc::WNOHANG,
            )
        };
        if status != 0 {
            return None;
        }
        if info.si_pid != 0 {
            match info.si_code {
                libc::CLD_EXITED => return Some(Ending::Exited(info.si_status)),
                libc::CLD_KILLED if info.si_status == libc::SIGKILL => break,
                _ => return None,
            }
        }
        if Instant::now() >= limit {
            return None;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let mut usage = std::mem::MaybeUninit::<libc::rusage_info_v4>::zeroed();
    // SAFETY: the flavor matches the buffer, which is read only on success.
    let peak = unsafe {
        let pid = child.id() as libc::pid_t;
        (libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V4, usage.as_mut_ptr().cast()) == 0)
            .then(|| usage.assume_init().ri_lifetime_max_phys_footprint >> 20)
    };
    Some(Ending::Killed(peak))
}

#[cfg(feature = "keystore")]
pub(crate) mod session_usage;

#[cfg(feature = "keystore")]
pub(crate) struct ChildUsage {
    pub(crate) timebase: [u32; 2],
    pub(crate) usage: libc::rusage_info_v2,
    pub(crate) task: Option<libc::proc_taskinfo>,
    pub(crate) energy_nj: Option<u64>,
}

#[cfg(feature = "keystore")]
pub(crate) fn child_usage(child: &mut Child, include_energy: bool) -> io::Result<ChildUsage> {
    // This supervisor is the only reaper. An unreaped child retains its PID
    // throughout these synchronous Darwin calls, including a concurrent exit.
    if child.try_wait()?.is_some() {
        return Err(io::Error::from_raw_os_error(libc::ESRCH));
    }
    let sample = usage_for(child.id() as libc::pid_t, include_energy)?;
    if child.try_wait()?.is_some() {
        return Err(io::Error::from_raw_os_error(libc::ESRCH));
    }
    Ok(sample)
}

#[cfg(feature = "keystore")]
pub(crate) fn current_usage() -> io::Result<ChildUsage> {
    usage_for(std::process::id() as libc::pid_t, false)
}

#[cfg(feature = "keystore")]
fn rusage_for(pid: libc::pid_t) -> io::Result<libc::rusage_info_v2> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage_info_v2>::zeroed();
    // SAFETY: V2 writes a rusage_info_v2, not a pointer to another allocation.
    if unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V2, usage.as_mut_ptr().cast()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: proc_pid_rusage returned success for this V2 buffer.
    Ok(unsafe { usage.assume_init() })
}

// Darwin sys/resource.h rusage_info_v6, checked against energy_probe.c.
// Only the stable V2 prefix and ri_energy_nj are consumed.
#[cfg(feature = "keystore")]
#[repr(C)]
struct RusageV6 {
    prefix: libc::rusage_info_v2,
    before_energy: [u64; 22],
    energy_nj: u64,
    after_energy: [u64; 15],
}

#[cfg(feature = "keystore")]
const _: () = {
    assert!(size_of::<RusageV6>() == 464);
    assert!(std::mem::offset_of!(RusageV6, energy_nj) == 336);
};

#[cfg(feature = "keystore")]
fn rusage_with_energy(pid: libc::pid_t) -> Option<RusageV6> {
    const RUSAGE_INFO_V6: libc::c_int = 6;
    let mut usage = std::mem::MaybeUninit::<RusageV6>::zeroed();
    // SAFETY: the buffer matches the SDK V6 ABI and is writable. The prefix
    // and energy field are initialized only after a successful call.
    if unsafe { libc::proc_pid_rusage(pid, RUSAGE_INFO_V6, usage.as_mut_ptr().cast()) } != 0 {
        return None;
    }
    // SAFETY: success filled the integer-only V6 record, initially zeroed.
    Some(unsafe { usage.assume_init() })
}

#[cfg(feature = "keystore")]
fn usage_for(pid: libc::pid_t, include_energy: bool) -> io::Result<ChildUsage> {
    let timebase = mach_scale()?;
    let extended = if include_energy {
        rusage_with_energy(pid)
    } else {
        None
    };
    let (usage, energy_nj) = match extended {
        Some(v6) => (v6.prefix, Some(v6.energy_nj)),
        None => (rusage_for(pid)?, None),
    };
    let mut task = std::mem::MaybeUninit::<libc::proc_taskinfo>::zeroed();
    let size = size_of::<libc::proc_taskinfo>() as libc::c_int;
    // SAFETY: the exact byte count is checked before reading task information.
    let valid = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTASKINFO,
            0,
            task.as_mut_ptr().cast(),
            size,
        )
    } == size;
    Ok(ChildUsage {
        timebase,
        usage,
        energy_nj,
        // SAFETY: valid requires exactly one complete proc_taskinfo.
        task: valid.then(|| unsafe { task.assume_init() }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "keystore")]
    #[test]
    fn descriptor_capacity_respects_the_inherited_ceiling() -> io::Result<()> {
        fn current() -> io::Result<libc::rlimit> {
            let mut value = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            // SAFETY: exclusive writable storage for the duration of getrlimit.
            if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut value) } != 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(value)
        }
        let before = current()?;
        if let Ok(cap) = std::env::var("AETHER_TEST_FD_LIMIT_CHILD")
            && std::env::args().any(|arg| arg == "--exact")
        {
            let mut reduced = before;
            if cap == "512" {
                reduced.rlim_max = before.rlim_max.min(512);
            }
            reduced.rlim_cur = 256.min(reduced.rlim_max);
            // SAFETY: this test runs alone in a disposable subprocess.
            if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &reduced) } != 0 {
                return Err(io::Error::last_os_error());
            }
            ensure_descriptor_capacity(2048)?;
            ensure_descriptor_capacity(128)?;
            let after = current()?;
            assert_eq!(after.rlim_cur, 2048.min(reduced.rlim_max));
            assert_eq!(after.rlim_max, reduced.rlim_max);
            return Ok(());
        }
        let name = std::thread::current();
        for cap in ["inherited", "512"] {
            let result = super::sealed(std::env::current_exe()?)
                .args(["--exact", name.name().unwrap()])
                .env("AETHER_TEST_FD_LIMIT_CHILD", cap)
                .status()?;
            assert!(result.success());
        }
        assert_eq!(current()?.rlim_cur, before.rlim_cur);
        Ok(())
    }

    /// This test, its child and its grandchild are the same binary.
    #[test]
    fn a_follower_leaves_with_a_killed_parent() -> io::Result<()> {
        use std::io::Read;
        const ROLE: &str = "AETHER_TEST_FOLLOW_PARENT";
        let start = |role: &str| {
            let mut command = std::process::Command::new(std::env::current_exe()?);
            command
                .args(["--exact", "--nocapture"])
                .arg("platforms::macos::process::tests::a_follower_leaves_with_a_killed_parent")
                .env(ROLE, role);
            io::Result::Ok(command)
        };
        let nap = || std::thread::sleep(Duration::from_secs(20));
        match std::env::var(ROLE).as_deref() {
            Ok("follower") => {
                super::follow_parent()?;
                eprintln!("following");
                nap();
                std::process::exit(9);
            }
            Ok(_) => {
                let _child = start("follower")?.spawn()?;
                nap();
                std::process::exit(9);
            }
            Err(_) => {}
        }
        let mut parent = start("parent")?
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()?;
        // The follower inherits this pipe, which closes when both are gone.
        let mut pipe = parent.stderr.take().unwrap();
        let mut line = Vec::new();
        while !line.ends_with(b"following\n") {
            let mut byte = [0];
            pipe.read_exact(&mut byte)?;
            line.push(byte[0]);
        }
        let begin = Instant::now();
        parent.kill()?;
        parent.wait()?;
        pipe.read_to_end(&mut line)?;
        assert!(begin.elapsed() < Duration::from_secs(10));
        Ok(())
    }

    #[test]
    fn thread_cpu_reports_the_running_caller() {
        // The Mac may give this thread less than the time that passes.
        let spin = std::time::Instant::now();
        loop {
            // SAFETY: the calling thread keeps its own pthread alive.
            let (user, system, running) = unsafe { thread_cpu(thread_key()) }.unwrap();
            assert!(running);
            let elapsed = spin.elapsed();
            if user + system >= std::time::Duration::from_millis(10) {
                break;
            }
            assert!(elapsed < std::time::Duration::from_secs(5));
        }
    }

    /// The leak is made on purpose: an endpoint that is still inheritable, as
    /// one that another thread has just created.
    #[cfg(feature = "keystore")]
    #[test]
    fn a_child_holds_only_what_it_was_given() -> io::Result<()> {
        use std::{io::Read, os::unix::net::UnixStream};
        let eof = |socket: &mut UnixStream| match socket.read(&mut [0]) {
            Ok(0) => true,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => false,
            other => panic!("{other:?}"),
        };
        for sealed in [false, true] {
            let (leaked, mut mine) = UnixStream::pair()?;
            let (given, mut kept) = UnixStream::pair()?;
            mine.set_nonblocking(true)?;
            kept.set_nonblocking(true)?;
            // SAFETY: the flags of a live descriptor of this test.
            let inheritable = unsafe { libc::fcntl(leaked.as_raw_fd(), libc::F_SETFD, 0) };
            assert_eq!(inheritable, 0);
            let mut command = match sealed {
                true => super::sealed("/bin/sleep"),
                false => std::process::Command::new("/bin/sleep"),
            };
            command.arg("30");
            super::inherit_private_fd(&mut command, given.into());
            let mut child = command.spawn()?;
            drop((command, leaked));
            if sealed {
                crate::shared::testing::eventually(|| eof(&mut mine));
            }
            let observed = (eof(&mut mine), eof(&mut kept));
            child.kill()?;
            child.wait()?;
            assert_eq!(observed, (sealed, false));
        }
        Ok(())
    }

    #[cfg(feature = "keystore")]
    #[test]
    fn terminate_owned_child_preserves_status() -> io::Result<()> {
        let limit = Duration::from_secs(3);
        let mut done = super::sealed("/usr/bin/true").spawn()?;
        let status = done.wait()?;
        assert_eq!(terminate_and_wait(&mut done, limit)?, Some(status));
        for _ in 0..24 {
            let mut child = super::sealed("/bin/sleep").arg("3").spawn()?;
            assert!(terminate_and_wait(&mut child, Duration::ZERO)?.is_none());
            let result = terminate_and_wait(&mut child, limit);
            if !matches!(result, Ok(Some(_))) {
                let _ = child.kill();
                let _ = child.wait();
            }
            assert_eq!(result?.and_then(|s| s.signal()), Some(libc::SIGTERM));
        }
        Ok(())
    }

    #[test]
    fn precedence_update_preserves_the_other_live_threads_policy() {
        let (before, observe) = std::sync::mpsc::channel();
        let (update, after) = std::sync::mpsc::channel();
        let other = std::thread::spawn(move || {
            let key = thread_key();
            // SAFETY: both calls target this live thread.
            before
                .send(unsafe { thread_precedence(key, None) }.unwrap())
                .unwrap();
            after.recv().unwrap();
            // SAFETY: the thread stays live through the second read.
            unsafe { thread_precedence(key, None) }.unwrap()
        });
        let original_other = observe.recv().unwrap();
        let key = thread_key();
        // SAFETY: the test owns the current thread for the sequence.
        let changed = unsafe {
            let original = thread_precedence(key, None).unwrap();
            thread_precedence(key, Some(2)).unwrap();
            let observed = thread_precedence(key, None);
            let restored = thread_precedence(key, Some(original));
            (observed, restored.map(|_| original))
        };
        update.send(()).unwrap();
        assert_eq!(other.join().unwrap(), original_other);
        assert_eq!(changed.0, Ok(2));
        assert!(changed.1.is_ok());
    }
}
