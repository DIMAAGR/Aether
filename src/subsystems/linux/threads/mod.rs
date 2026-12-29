//! Identidades e esperas no único espaço de endereços convidado deste perfil.
mod clone;
mod scheduling;
pub(super) use scheduling::{
    SET_THREAD_CPUSET, SET_THREAD_GROUP, policy, priority, set_cpuset, set_group, settle,
};
mod futex;
pub(super) use clone::{clone_bionic, clone_process};
pub(super) use futex::futex;
use futex::wake;

use super::{Pending, SPACE};
use crate::platforms::{
    process,
    thread_policy::{DiskRequest, OwnQos},
};
use std::{
    cell::Cell,
    collections::BTreeMap,
    ops::Range,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, AtomicUsize, Ordering},
    },
};

thread_local! {
    static THREAD: Cell<Option<Thread>> = const { Cell::new(None) };
}

#[derive(Clone, Copy)]
struct Thread {
    tid: i32,
    clear_child_tid: usize,
    stack: Option<(usize, usize)>,
}

struct Attached {
    key: usize,
    scheduling: scheduling::Scheduling,
    disk: Arc<DiskRequest>,
    /// The nice value a thread of the app chose for itself, when not 0.
    own_qos: Option<(OwnQos, i32)>,
}

struct Threads {
    next: i32,
    attached: BTreeMap<i32, Attached>,
}

static THREADS: Mutex<Threads> = Mutex::new(Threads {
    next: 1,
    attached: BTreeMap::new(),
});
// Leitura sem adquirir THREADS enquanto uma consulta segura SPACE.
static ATTACHED: AtomicUsize = AtomicUsize::new(0);

/// Linux clock ticks (USER_HZ 100) of user and system time and the state
/// letter of a guest thread of this process, for /proc/self/task/<tid>/stat.
pub(super) fn cpu_ticks(tid: i32) -> Option<(u64, u64, u8)> {
    let threads = THREADS.lock().unwrap_or_else(|e| e.into_inner());
    let entry = threads.attached.get(&tid)?;
    // SAFETY: the registry keeps the thread alive under the lock.
    let (user, system, running) = unsafe { process::thread_cpu(entry.key) }.ok()?;
    let ticks = |time: std::time::Duration| (time.as_millis() / 10) as u64;
    Some((
        ticks(user),
        ticks(system),
        if running { b'R' } else { b'S' },
    ))
}

pub(super) fn attached_count() -> usize {
    ATTACHED.load(Ordering::Relaxed)
}

pub(super) fn tid() -> Result<i64, Pending> {
    THREAD
        .get()
        .map(|t| i64::from(t.tid))
        .ok_or(Pending("thread fora da sessão Linux"))
}

pub(super) fn signal(tid: i32, number: i32) -> Result<i64, Pending> {
    let threads = THREADS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(entry) = threads.attached.get(&tid) else {
        return Ok(-3);
    };
    let key = entry.key;
    if number == 0 {
        return Ok(0);
    }
    let same_thread = key == process::thread_key();
    let result = if same_thread {
        drop(threads);
        // SAFETY: a thread atual não pode sair enquanto faz a própria chamada.
        unsafe { process::signal_thread(key, number) }
    } else {
        // SAFETY: o registro mantém a thread viva sob o lock.
        unsafe { process::signal_thread(key, number) }
    };
    match result {
        Ok(()) => Ok(0),
        Err(error) if error.raw_os_error() == Some(libc::ESRCH) => Ok(-3),
        Err(_) => Err(Pending("Darwin recusou sinal direcionado à thread")),
    }
}

pub(super) fn set_tid_address(at: usize) -> Result<i64, Pending> {
    let mut thread = THREAD.get().ok_or(Pending("thread fora da sessão Linux"))?;
    thread.clear_child_tid = at;
    THREAD.set(Some(thread));
    Ok(i64::from(thread.tid))
}

struct Attachment {
    stack: Option<Range<usize>>,
}

impl Drop for Attachment {
    fn drop(&mut self) {
        super::signals::detach();
        let thread = THREAD.take().expect("thread anexada");
        super::binder::detach(i64::from(thread.tid));
        // A leitura de task/stat toma SPACE → FILES → THREADS para manter
        // a pthread viva durante cpu_ticks. Nunca esperar SPACE com o registro.
        // Só os dados locais antecipam a reserva, não a contagem de threads.
        let at = thread.clear_child_tid;
        let space = (self.stack.is_some() || at != 0)
            .then(|| SPACE.lock().unwrap_or_else(|e| e.into_inner()));
        let mut threads = THREADS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = threads.attached.get_mut(&thread.tid) {
            scheduling::retire(entry);
        }
        if let Some(mut space) = space
            && (self.stack.is_some() || threads.attached.len() > 1)
        {
            if let Some(stack) = &self.stack {
                space.unpin_thread_mapping(stack);
                if let Some((start, len)) = clone::TEARDOWN.take() {
                    // O gate já restaurou a pilha Darwin. Nem Rust nem o
                    // trampoline voltam para o intervalo liberado.
                    let args = [start as u64, len as u64, 0, 0, 0, 0];
                    if space.munmap(args) != Ok(0) {
                        eprintln!("linux: falha ao liberar a pilha da thread no encerramento");
                        process::exit_worker(3);
                    }
                    if super::trace_enabled() {
                        eprintln!("linux: pilha da thread {} liberada na saída", thread.tid);
                    }
                }
            }
            if at != 0 && space.atomic_word(at, true).unwrap_or(false) {
                // SAFETY: palavra alinhada, RW e anônima, protegida pelo lock.
                unsafe { AtomicU32::from_ptr(at as *mut u32) }.store(0, Ordering::Release);
                wake(at, 1);
            }
        }
        threads.attached.remove(&thread.tid);
        ATTACHED.store(threads.attached.len(), Ordering::Relaxed);
    }
}

fn allocate_tid() -> Result<i32, Pending> {
    let mut threads = THREADS.lock().unwrap_or_else(|e| e.into_inner());
    if threads.next == process::pid() {
        threads.next += 1;
    }
    let tid = threads.next;
    threads.next = tid
        .checked_add(1)
        .ok_or(Pending("identidades Linux esgotadas"))?;
    Ok(tid)
}

fn attach(
    tid: i32,
    clear_child_tid: usize,
    stack: Option<Range<usize>>,
    scheduling: scheduling::Scheduling,
    independent_default: bool,
) -> Result<Attachment, i64> {
    let mut threads = THREADS.lock().unwrap_or_else(|e| e.into_inner());
    if let Err(error) = scheduling::inherit(scheduling, independent_default) {
        // O TID ainda não foi publicado. A reserva continua presa até o
        // unpin e a falha só volta ao pai depois de concluída a limpeza.
        drop(threads);
        if let Some(stack) = &stack {
            SPACE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .unpin_thread_mapping(stack);
        }
        return Err(error);
    }
    let disk = scheduling::disk_request();
    disk.cancel();
    threads.attached.insert(
        tid,
        Attached {
            key: process::thread_key(),
            scheduling,
            disk,
            own_qos: None,
        },
    );
    ATTACHED.store(threads.attached.len(), Ordering::Relaxed);
    THREAD.set(Some(Thread {
        tid,
        clear_child_tid,
        stack: stack.as_ref().map(|r| (r.start, r.len())),
    }));
    Ok(Attachment { stack })
}

/// Anexa a thread hospedeira à sessão Linux durante a execução do convidado.
pub fn run<T>(f: impl FnOnce() -> T) -> Result<T, Pending> {
    if THREAD.get().is_some() {
        return Err(Pending("thread Linux já anexada"));
    }
    let tid = if process::is_initial_thread() {
        process::pid()
    } else {
        allocate_tid()?
    };
    let _attachment = attach(tid, 0, None, scheduling::Scheduling::default(), false)
        .map_err(|_| Pending("thread inicial sem política nativa"))?;
    Ok(f())
}
