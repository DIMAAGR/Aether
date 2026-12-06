//! A falha ARM64 e a alteração da retomada correspondem ao runner Android.
use aether::linux;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

std::arch::global_asm!(
    ".text",
    ".p2align 2",
    "_aether_signal_fault:",
    "ldr x0, [x0]",
    "ret",
);

unsafe extern "C" {
    fn aether_signal_fault(address: usize) -> u64;
}

static FLAG: AtomicBool = AtomicBool::new(false);
static STACK: AtomicUsize = AtomicUsize::new(0);

extern "C" fn handle(signal: i32, info: *const u64, context: *mut u64) {
    let stack = STACK.load(Relaxed);
    let current = std::ptr::addr_of!(stack) as usize;
    let mut mask = 0;
    // SAFETY: a máscara é uma saída válida. O handler recebe o siginfo e o
    // contexto ARM64 Linux inicializados pelo trampoline durante a chamada.
    unsafe {
        let read = libc::pthread_sigmask(libc::SIG_SETMASK, std::ptr::null(), &mut mask);
        let fault = aether_signal_fault as *const () as u64;
        FLAG.store(
            signal == 11
                && *info == 11
                && *info.add(2) == 0
                && *context.add(55) == fault
                && (stack..stack + 2 * linux::PAGE_SIZE).contains(&current)
                && read == 0
                && mask & (1 << (libc::SIGUSR1 - 1)) != 0,
            Relaxed,
        );
        *context.add(23) = 42; // uc_mcontext.regs[0]
        *context.add(55) += 4; // uc_mcontext.pc
    }
}

pub(super) fn probe() -> Result<(), Box<dyn std::error::Error>> {
    let fault = aether_signal_fault as *const () as usize;
    let handler = handle as *const () as usize;
    // SAFETY: este comando roda numa única thread no filho de testes. Ambas
    // as funções residem no executável deste filho por toda a execução.
    unsafe { linux::signal_fixture([fault..fault + 8, handler..handler + 4])? };
    let setup = linux::syscall(
        222,
        [0, (3 * linux::PAGE_SIZE) as u64, 3, 0x22, u64::MAX, 0],
    )?;
    assert!(setup > 0);
    let page = linux::PAGE_SIZE as u64;
    let stack = setup as u64 + page;
    STACK.store(stack as usize, Relaxed);
    let data = setup as *mut u64;
    // SAFETY: primeira página RW do bloco anônimo exclusivo da fixture.
    unsafe {
        data.write(stack);
        data.add(1).write(0);
        data.add(2).write(2 * page);
        data.add(4).write(handler as u64);
        data.add(5).write(0x08000004); // SA_ONSTACK | SA_SIGINFO
        data.add(6).write(0);
        data.add(7).write(1 << 9); // SIGUSR1 na máscara do handler.
        data.add(8).write(1 << 11); // SIGUSR2 na máscara da thread.
    }
    assert_eq!(linux::syscall(132, [setup as u64, 0, 0, 0, 0, 0])?, 0);
    assert_eq!(linux::syscall(135, [2, setup as u64 + 64, 0, 8, 0, 0])?, 0);
    assert_eq!(linux::syscall(134, [11, setup as u64 + 32, 0, 8, 0, 0])?, 0);
    // SAFETY: escreve os flags da mesma ação no buffer RW ainda exclusivo.
    unsafe { data.add(5).write(0x08000c04) }; // SA_ONSTACK | SA_SIGINFO | SA_UNSUPPORTED | SA_EXPOSE_TAGBITS
    assert_eq!(linux::syscall(134, [11, setup as u64 + 32, 0, 8, 0, 0])?, 0);
    assert_eq!(linux::syscall(134, [11, 0, setup as u64 + 80, 8, 0, 0])?, 0);
    // SAFETY: lê os flags retornados pela consulta no mesmo buffer.
    assert_eq!(unsafe { data.add(11).read() }, 0x08000804);
    // SAFETY: o handler decide a retomada após a leitura inválida proposital.
    let result = unsafe { aether_signal_fault(0) };
    assert!(FLAG.load(Relaxed));
    assert_eq!(result, 42);
    assert_eq!(linux::syscall(135, [0, 0, setup as u64 + 72, 8, 0, 0])?, 0);
    // SAFETY: saída da syscall num buffer da fixture ainda válido.
    assert_eq!(unsafe { data.add(9).read() }, 1 << 11);

    // SAFETY: o processo é descartável, tem uma thread e o fork só executará
    // operações async-signal-safe antes de falhar ou chamar _exit.
    let pid = unsafe { libc::fork() };
    if pid == 0 {
        // SAFETY: restaura a disposição padrão no filho e dispara a mesma falha.
        unsafe {
            libc::signal(libc::SIGSEGV, libc::SIG_DFL);
            aether_signal_fault(0);
            libc::_exit(99);
        }
    }
    assert!(pid > 0);
    let mut status = 0;
    // SAFETY: espera apenas pelo filho criado acima.
    assert_eq!(unsafe { libc::waitpid(pid, &mut status, 0) }, pid);
    assert!(libc::WIFSIGNALED(status) && libc::WTERMSIG(status) == libc::SIGSEGV);

    // SAFETY: desativa a pilha registrada antes de devolver sua memória ao host.
    unsafe { data.add(1).write(2) };
    assert_eq!(linux::syscall(132, [setup as u64, 0, 0, 0, 0, 0])?, 0);
    assert_eq!(
        linux::syscall(215, [setup as u64, 3 * page, 0, 0, 0, 0])?,
        0
    );
    Ok(())
}
