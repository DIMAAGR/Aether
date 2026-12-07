//! Registro da pilha alternativa na thread Darwin corrente.
mod context;
pub(crate) use context::SignalContext;

use std::{io, mem::MaybeUninit, ops::Range};

pub(crate) struct AltStack(libc::stack_t);

impl AltStack {
    pub(crate) fn current() -> io::Result<Self> {
        let mut old = MaybeUninit::uninit();
        // SAFETY: só consulta a thread corrente e fornece um buffer válido.
        let status = unsafe { libc::sigaltstack(std::ptr::null(), old.as_mut_ptr()) };
        if status != 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: sigaltstack preencheu a estrutura em sucesso.
        Ok(Self(unsafe { old.assume_init() }))
    }

    /// # Safety
    /// A faixa permanece gravável e reservada até a restauração. O chamador
    /// impede remapeamento durante a instalação e vida da pilha.
    pub(crate) unsafe fn install(range: Option<Range<usize>>) -> io::Result<()> {
        let stack = range.map_or(
            libc::stack_t {
                ss_sp: std::ptr::null_mut(),
                ss_size: 0,
                ss_flags: libc::SS_DISABLE,
            },
            |r| libc::stack_t {
                ss_sp: r.start as *mut _,
                ss_size: r.len(),
                ss_flags: 0,
            },
        );
        // SAFETY: os dados da pilha obedecem ao contrato acima.
        let rc = unsafe { libc::sigaltstack(&stack, std::ptr::null_mut()) };
        if rc == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    /// # Safety
    /// O estado foi capturado nesta thread e o proprietário da pilha anterior
    /// ainda mantém sua memória viva.
    pub(crate) unsafe fn restore(self) -> io::Result<()> {
        // SAFETY: o registro veio da mesma thread e sua reserva continua viva.
        let rc = unsafe { libc::sigaltstack(&self.0, std::ptr::null_mut()) };
        if rc == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    pub(crate) fn on_stack(&self) -> bool {
        self.0.ss_flags & libc::SS_ONSTACK != 0
    }
}

pub(crate) type Handler = extern "C" fn(i32, *mut libc::siginfo_t, *mut libc::c_void);

/// Instala a disposição Darwin no processo descartável.
pub(crate) fn action(
    signal: i32,
    handler: usize,
    mask: libc::sigset_t,
    alt_stack: bool,
    restart: bool,
) -> io::Result<()> {
    let action = libc::sigaction {
        sa_sigaction: handler,
        sa_mask: mask,
        sa_flags: libc::SA_SIGINFO
            | if alt_stack { libc::SA_ONSTACK } else { 0 }
            | if restart { libc::SA_RESTART } else { 0 },
    };
    // SAFETY: handler é uma disposição padrão ou um trampoline com a ABI Darwin.
    if unsafe { libc::sigaction(signal, &action, std::ptr::null_mut()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(crate) fn set_mask(mask: libc::sigset_t) -> io::Result<()> {
    // SAFETY: a máscara vive durante a chamada e só altera esta thread.
    let rc = unsafe { libc::pthread_sigmask(libc::SIG_SETMASK, &mask, std::ptr::null_mut()) };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(rc))
    }
}

pub(crate) fn default_delivery(signal: i32) {
    // SAFETY: estas operações são async-signal-safe. A disposição padrão será
    // usada quando a entrega voltar a ficar desmascarada.
    unsafe {
        libc::signal(signal, libc::SIG_DFL);
        libc::raise(signal);
    }
}

pub(crate) fn wait(mask: libc::sigset_t) -> io::Result<i32> {
    let mut signal = 0;
    // SAFETY: máscara e saída vivem até sigwait retornar na mesma thread.
    let status = unsafe { libc::sigwait(&mask, &mut signal) };
    if status == 0 {
        Ok(signal)
    } else {
        Err(io::Error::from_raw_os_error(status))
    }
}
