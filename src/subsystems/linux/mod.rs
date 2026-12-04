//! ABI Linux AArch64 da thread inicial do processo de prova.
//! Números Linux só são interpretados aqui. O backend fornece os efeitos no host.
use crate::platform::process;

const GETPID: u64 = 172;
const GETTID: u64 = 178;

fn identity(number: u64) -> Option<i64> {
    match number {
        GETPID => Some(i64::from(process::pid())),
        GETTID if process::is_initial_thread() => Some(i64::from(process::pid())),
        _ => None,
    }
}

// SAFETY: símbolo chamado exclusivamente pela ponte ARM64 com x0..x8 salvos
// numa pilha alinhada e válida, no filho dedicado ao bootstrap da imagem fixada.
#[unsafe(no_mangle)]
unsafe extern "C" fn aether_linux_svc(regs: *const [u64; 9]) -> i64 {
    // SAFETY: a cópia dos registradores vive até o retorno da ponte.
    let regs = unsafe { &*regs };
    let nr = regs[8];
    if let Some(value) = identity(nr) {
        eprintln!("linux: nr={nr} retorno={value}");
        return value;
    }
    eprintln!("linux: syscall pendente nr={nr} args={:x?}", &regs[..6]);
    process::exit_worker(3)
}
