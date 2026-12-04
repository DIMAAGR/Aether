//! Identidades e esperas no único espaço de endereços convidado deste perfil.
use super::{Pending, SPACE};
use crate::platform::{memory::copy, process};
use std::{
    cell::Cell,
    collections::VecDeque,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

thread_local! {
    static THREAD: Cell<Option<Thread>> = const { Cell::new(None) };
}

#[derive(Clone, Copy)]
struct Thread {
    tid: i32,
    clear_child_tid: usize,
}

struct Threads {
    next: i32,
    attached: usize,
}

static THREADS: Mutex<Threads> = Mutex::new(Threads {
    next: 1,
    attached: 0,
});
static WAITERS: Mutex<VecDeque<(usize, Arc<Waiter>)>> = Mutex::new(VecDeque::new());

struct Waiter {
    ready: Mutex<bool>,
    signal: Condvar,
}

pub(super) fn tid() -> Result<i64, Pending> {
    THREAD
        .get()
        .map(|t| i64::from(t.tid))
        .ok_or(Pending("thread fora da sessão Linux"))
}

pub(super) fn set_tid_address(at: usize) -> Result<i64, Pending> {
    let mut thread = THREAD.get().ok_or(Pending("thread fora da sessão Linux"))?;
    thread.clear_child_tid = at;
    THREAD.set(Some(thread));
    Ok(i64::from(thread.tid))
}

struct Attachment;

impl Drop for Attachment {
    fn drop(&mut self) {
        super::signals::detach();
        let thread = THREAD.take().expect("thread anexada");
        let mut threads = THREADS.lock().unwrap_or_else(|e| e.into_inner());
        if threads.attached > 1 && thread.clear_child_tid != 0 {
            let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
            let at = thread.clear_child_tid;
            if space.atomic_word(at, true).unwrap_or(false) {
                // SAFETY: palavra alinhada, RW e não paginada a partir de arquivo.
                // O lock mantém o endereço válido e o contrato futex exige
                // acesso atômico concorrente a essa palavra.
                unsafe { AtomicU32::from_ptr(at as *mut u32) }.store(0, Ordering::Release);
            }
            if at % 4 == 0 {
                wake(at, 1);
            }
        }
        threads.attached -= 1;
    }
}

/// Anexa a thread hospedeira à sessão Linux durante a execução do convidado.
pub fn run<T>(f: impl FnOnce() -> T) -> Result<T, Pending> {
    if THREAD.get().is_some() {
        return Err(Pending("thread Linux já anexada"));
    }
    let tid = {
        let mut threads = THREADS.lock().unwrap_or_else(|e| e.into_inner());
        let pid = process::pid();
        let tid = if process::is_initial_thread() {
            pid
        } else {
            if threads.next == pid {
                threads.next += 1;
            }
            let tid = threads.next;
            threads.next = tid
                .checked_add(1)
                .ok_or(Pending("identidades Linux esgotadas"))?;
            tid
        };
        threads.attached += 1;
        tid
    };
    THREAD.set(Some(Thread {
        tid,
        clear_child_tid: 0,
    }));
    let _attachment = Attachment;
    Ok(f())
}

fn wake(at: usize, count: usize) -> i64 {
    let mut queues = WAITERS.lock().unwrap_or_else(|e| e.into_inner());
    let mut notified = 0;
    queues.retain(|(key, waiter)| {
        if *key != at || notified >= count {
            return true;
        }
        *waiter.ready.lock().unwrap_or_else(|e| e.into_inner()) = true;
        waiter.signal.notify_one();
        notified += 1;
        false
    });
    notified as i64
}

pub(super) fn futex(args: [u64; 6]) -> Result<i64, Pending> {
    let [at, op, value, time, ..] = args;
    let at = at as usize;
    if !matches!(op, 0 | 1 | 128 | 129) {
        return Err(Pending("operação futex fora do perfil"));
    }
    let waiting = (op & 1) == 0;
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let deadline = if waiting && time != 0 {
        let mut bytes = [0u8; 16];
        if !space.accessible(time as usize, 16, false)? || !copy::read(time as usize, &mut bytes) {
            return Ok(-14);
        }
        let secs = i64::from_le_bytes(bytes[..8].try_into().unwrap());
        let nanos = i64::from_le_bytes(bytes[8..].try_into().unwrap());
        if secs < 0 || !(0..1_000_000_000).contains(&nanos) {
            return Ok(-22);
        }
        Instant::now().checked_add(Duration::new(secs as u64, nanos as u32))
    } else {
        None
    };
    if at % 4 != 0 {
        return Ok(-22);
    }
    if !waiting {
        if value as i32 <= 0 {
            return Err(Pending("futex wake exige contagem positiva neste perfil"));
        }
        if op == 1 && !space.accessible(at, 4, false)? {
            return Ok(-14);
        }
        return Ok(wake(at, value as u32 as usize));
    }
    if !space.atomic_word(at, false)? {
        return Ok(-14);
    }
    let waiter = Arc::new(Waiter {
        ready: Mutex::new(false),
        signal: Condvar::new(),
    });
    {
        let mut queues = WAITERS.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: palavra alinhada, legível e excluída de remapeamento pelo
        // lock. O protocolo do convidado acessa essa palavra atomicamente.
        let word = unsafe { AtomicU32::from_ptr(at as *mut u32) }.load(Ordering::Acquire);
        if word != value as u32 {
            return Ok(-11);
        }
        queues.push_back((at, Arc::clone(&waiter)));
    }
    drop(space);

    let mut ready = waiter.ready.lock().unwrap_or_else(|e| e.into_inner());
    while !*ready {
        if let Some(deadline) = deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            ready = waiter
                .signal
                .wait_timeout(ready, remaining)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        } else {
            ready = waiter.signal.wait(ready).unwrap_or_else(|e| e.into_inner());
        }
    }
    drop(ready);

    let mut queues = WAITERS.lock().unwrap_or_else(|e| e.into_inner());
    let timed_out = queues.iter().position(|(_, w)| Arc::ptr_eq(w, &waiter));
    if let Some(i) = timed_out {
        queues.remove(i);
        Ok(-110)
    } else {
        Ok(0)
    }
}
