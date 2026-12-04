//! Interpretação de sinais e status de processos no macOS.

use std::os::unix::process::ExitStatusExt;
use std::process::ExitStatus;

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

pub(crate) fn is_initial_thread() -> bool {
    // SAFETY: pthread_main_np consulta a thread chamadora.
    unsafe { libc::pthread_main_np() != 0 }
}

pub(crate) fn exit_worker(status: i32) -> ! {
    // SAFETY: modo explícito de execução em um processo filho dedicado.
    unsafe { libc::_exit(status) }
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
