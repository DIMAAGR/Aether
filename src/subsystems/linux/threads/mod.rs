//! Identidades e esperas no único espaço de endereços convidado deste perfil.
mod clone;
mod futex;
pub(super) use clone::clone_bionic;
pub(super) use futex::futex;
use futex::wake;

use super::{FILES, Pending, SPACE};
use crate::platforms::process;
use crate::subsystems::linux::errno::EACCES;
use std::{
    cell::Cell,
    collections::BTreeMap,
    ops::Range,
    sync::{
        Mutex,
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

struct Threads {
    next: i32,
    attached: BTreeMap<i32, usize>,
}

static THREADS: Mutex<Threads> = Mutex::new(Threads {
    next: 1,
    attached: BTreeMap::new(),
});
// Leitura sem adquirir THREADS enquanto uma consulta segura SPACE.
static ATTACHED: AtomicUsize = AtomicUsize::new(0);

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
    let Some(&key) = threads.attached.get(&tid) else {
        return Ok(-3);
    };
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

pub(super) fn priority(target: i32, new: Option<i32>) -> Result<i64, Pending> {
    let caller = tid()? as i32;
    let target = if target == 0 { caller } else { target };
    let system_server = FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .binder_domain()
        .is_some_and(|identity| identity.is_system_server());
    if !system_server {
        if target != caller {
            return Err(Pending("prioridade fora da thread admitida"));
        }
        if new.is_some() {
            return Ok(-EACCES); // The baseline has no scheduling grant.
        }
        let nice =
            process::process_nice().map_err(|_| Pending("prioridade do worker indisponível"))?;
        return Ok(i64::from(20 - nice.clamp(-20, 19)));
    }

    let threads = THREADS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(&key) = threads.attached.get(&target) else {
        return Ok(-3); // ESRCH: no live thread in this worker.
    };
    // SAFETY: the registry keeps the selected pthread alive under its lock.
    let result = unsafe { process::thread_precedence(key, new.map(|nice| -nice.clamp(-20, 19))) };
    match result {
        Ok(importance) => Ok(if new.is_some() {
            0
        } else {
            20 + i64::from(importance.clamp(-19, 20))
        }),
        Err(libc::KERN_PROTECTION_FAILURE) => Ok(-EACCES),
        Err(_) => Err(Pending("prioridade por thread Darwin indisponível")),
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
        let mut threads = THREADS.lock().unwrap_or_else(|e| e.into_inner());
        if self.stack.is_some() || threads.attached.len() > 1 {
            let mut space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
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
            let at = thread.clear_child_tid;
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

fn attach(tid: i32, clear_child_tid: usize, stack: Option<Range<usize>>) -> Attachment {
    let mut threads = THREADS.lock().unwrap_or_else(|e| e.into_inner());
    threads.attached.insert(tid, process::thread_key());
    ATTACHED.store(threads.attached.len(), Ordering::Relaxed);
    THREAD.set(Some(Thread {
        tid,
        clear_child_tid,
        stack: stack.as_ref().map(|r| (r.start, r.len())),
    }));
    Attachment { stack }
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
    let _attachment = attach(tid, 0, None);
    Ok(f())
}
