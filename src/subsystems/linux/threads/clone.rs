use super::{THREAD, allocate_tid, attach, attached_count, set_tid_address, tid};
use crate::platforms::process;
use crate::subsystems::linux::errno::EFAULT;
use crate::subsystems::linux::{Pending, SPACE, runtime, signals};
use std::{
    cell::Cell,
    sync::atomic::{AtomicU32, Ordering},
};

thread_local! {
    static HOST_FRAME: Cell<usize> = const { Cell::new(0) };
    pub(super) static TEARDOWN: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
}

/// fork e vfork da libc. A sessão tem um processo por aplicativo, então a
/// resposta é a do Linux no limite de processos do usuário, EAGAIN.
pub(in crate::subsystems::linux) fn clone_process(args: [u64; 6]) -> Result<i64, Pending> {
    const SIGCHLD: u64 = 17;
    const FORK: u64 = 0x0120_0000 | SIGCHLD; // CHILD_CLEARTID e CHILD_SETTID
    const VFORK: u64 = 0x4100 | SIGCHLD; // VM e VFORK
    if !matches!(args[0], FORK | VFORK) || args[1] != 0 {
        return Err(Pending("clone fora do contrato de fork Bionic"));
    }
    eprintln!("linux: novo processo recusado com EAGAIN");
    Ok(-11)
}

// O gate vem do único SVC admitido no __bionic_clone da libc pinada.
// Sua continuação usa x0=0 e SP, e o próprio Bionic prepara __start_thread.
pub(in crate::subsystems::linux) fn clone_bionic(
    regs: &[u64; 9],
    resume: usize,
) -> Result<i64, Pending> {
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
    let (scheduling, independent_default) = super::scheduling::current();
    let mask = signals::inherited_mask();
    let name = runtime::name();
    let (start, ready) = std::sync::mpsc::channel();
    let (registered, observe) = std::sync::mpsc::channel();
    let task = std::thread::Builder::new().spawn(move || {
        let _attachment = match attach(new_tid, 0, Some(child_pin), scheduling, independent_default)
        {
            Ok(attachment) => attachment,
            Err(error) => {
                let _ = registered.send(Err(error));
                return;
            }
        };
        if registered.send(Ok(())).is_err() || ready.recv().is_err() {
            return;
        }
        set_tid_address(child_tid).expect("thread filha anexada");
        signals::initialize_inherited_mask(mask);
        runtime::set_name(&name);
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
    match observe.recv() {
        Ok(Ok(())) => {}
        Ok(Err(error)) => return Ok(error),
        Err(_) => return Err(Pending("clone: filho encerrou antes do registro")),
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.atomic_word(parent_tid, true)? {
        return Ok(-EFAULT);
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
    if frame == 0
        || regs[8] != crate::subsystems::linux::memory::MUNMAP
        || THREAD.get().and_then(|t| t.stack) != Some((start, len))
    {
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

#[cfg(test)]
#[test]
fn fork_and_vfork_meet_the_process_limit() {
    for flags in [0x0120_0011, 0x4111] {
        assert_eq!(clone_process([flags, 0, 0, 0, 0, 0]), Ok(-11));
    }
    // A thread, a new stack or another namespace is not a libc fork.
    for (flags, stack) in [(0x003d_0f00, 0), (0x0120_0011, 16), (0x2000_0011, 0)] {
        assert!(clone_process([flags, stack, 0, 0, 0, 0]).is_err());
    }
}
