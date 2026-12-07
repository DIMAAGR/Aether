//! Identidades e esperas no único espaço de endereços convidado deste perfil.
mod futex;
pub(super) use futex::futex;
use futex::wake;

use super::{Pending, SPACE};
use crate::platforms::process;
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
    static HOST_FRAME: Cell<usize> = const { Cell::new(0) };
    static TEARDOWN: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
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
                if let Some((start, len)) = TEARDOWN.take() {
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

// O gate vem do único SVC admitido no __bionic_clone da libc pinada.
// Sua continuação usa x0=0 e SP, e o próprio Bionic prepara __start_thread.
pub(super) fn clone_bionic(regs: &[u64; 9], resume: usize) -> Result<i64, Pending> {
    const BIONIC_THREAD_FLAGS: u64 = 0x003d_0f00;
    if regs[8] != 220 || regs[0] != BIONIC_THREAD_FLAGS {
        return Err(Pending("clone fora do contrato de pthread Bionic"));
    }
    tid()?;
    let new_tid = allocate_tid()?;
    let [_, sp, parent_tid, tls, child_tid, ..] = regs.map(|word| word as usize);
    let pin = SPACE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .pin_thread_mapping(sp, tls, parent_tid, child_tid)?;
    let child_pin = pin.clone();
    let mask = super::signals::inherited_mask();
    let name = super::runtime::name();
    let (start, ready) = std::sync::mpsc::channel();
    let (registered, observe) = std::sync::mpsc::channel();
    let task = std::thread::Builder::new().spawn(move || {
        let _attachment = attach(new_tid, 0, Some(child_pin));
        if registered.send(()).is_err() || ready.recv().is_err() {
            return;
        }
        set_tid_address(child_tid).expect("thread filha anexada");
        super::signals::initialize_inherited_mask(mask);
        super::runtime::set_name(&name);
        // SAFETY: o gate fornece a continuação auditada e a reserva
        // permanece presa até o retorno à pilha Darwin do filho.
        unsafe { crate::platforms::thread_pointer::enter_guest_thread(sp, resume, tls) };
    });
    if task.is_err() {
        SPACE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .unpin_thread_mapping(&pin);
        return Ok(-11); // EAGAIN, criação recusada pelo host.
    }
    if observe.recv().is_err() {
        return Err(Pending("clone: filho encerrou antes do registro"));
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.atomic_word(parent_tid, true)? {
        return Ok(-14);
    }
    // SAFETY: o lock mantém o TID alinhado e gravável na reserva do convidado.
    unsafe { AtomicU32::from_ptr(parent_tid as *mut u32) }.store(new_tid as u32, Ordering::Release);
    drop(space);
    if start.send(()).is_err() {
        return Err(Pending("clone: filho encerrou antes da entrada"));
    }
    Ok(i64::from(new_tid))
}

#[unsafe(no_mangle)]
extern "C" fn aether_linux_set_thread_frame(frame: usize) {
    HOST_FRAME.set(frame);
}

#[unsafe(no_mangle)]
unsafe extern "C" fn aether_linux_teardown_frame(regs: *const [u64; 9]) -> usize {
    // SAFETY: o gate copiou os registradores no frame da thread atual.
    let regs = unsafe { &*regs };
    let (start, len) = (regs[0] as usize, regs[1] as usize);
    let frame = HOST_FRAME.replace(0);
    if frame == 0 || regs[8] != 215 || THREAD.get().and_then(|t| t.stack) != Some((start, len)) {
        eprintln!("linux: saída Bionic fora da pilha dedicada à thread");
        process::exit_worker(3);
    }
    TEARDOWN.set(Some((start, len)));
    frame
}

#[unsafe(no_mangle)]
unsafe extern "C" fn aether_linux_exit_thread_frame(regs: *const [u64; 9]) -> usize {
    let frame = HOST_FRAME.replace(0);
    if frame == 0 {
        if attached_count() == 1 {
            // SAFETY: a ponte guardou o status de saída nesta pilha.
            process::exit_worker(unsafe { (*regs)[0] } as i32 & 0xff);
        }
        eprintln!("linux: exit da thread inicial com outras threads ainda ativas");
        process::exit_worker(3);
    }
    frame
}
