//! Keep the entry symbols and saved register layout together for the ARM64 bridge.
use super::*;

// Diagnose a pending rt_tgsigqueueinfo(SIGABRT) on the syscall bridge,
// outside the signal handler. Only report offsets inside guest RX mappings.
fn report_abort(frame: usize) {
    use crate::platforms::memory::copy;
    eprintln!(
        "linux: SIGABRT thread={}",
        String::from_utf8_lossy(&runtime::name())
    );
    let Ok(space) = SPACE.try_lock() else { return };
    let Ok(maps) = space.views() else { return };
    // bridge_frame.S saves the guest frame pointer at sp + 688.
    let mut at = frame + 688;
    for _ in 0..24 {
        let mut record = [0; 16];
        if !matches!(space.accessible(at, 16, false), Ok(true)) || !copy::read(at, &mut record) {
            break;
        }
        let next = usize::from_le_bytes(record[..8].try_into().unwrap());
        let pc = usize::from_le_bytes(record[8..].try_into().unwrap()).saturating_sub(4);
        if let Some(map) = maps
            .iter()
            .find(|m| m.range.contains(&pc) && m.protection.contains('x'))
        {
            eprintln!(
                "linux: abort caller {}+{:#x}",
                String::from_utf8_lossy(&map.name),
                map.offset + (pc - map.range.start) as u64
            );
        }
        if next <= at
            || next % 16 != 0
            || next - at > crate::core::contracts::bytes::mebibytes(1) as usize
        {
            break;
        }
        at = next;
    }
}

// SAFETY: símbolo chamado exclusivamente pela ponte ARM64 com x0..x8 salvos
// numa pilha alinhada e válida, no filho dedicado ao bootstrap da imagem fixada.
#[unsafe(no_mangle)]
unsafe extern "C" fn aether_linux_svc(regs: *const [u64; 9]) -> i64 {
    // SAFETY: a cópia dos registradores vive até o retorno da ponte.
    let regs = unsafe { &*regs };
    let nr = regs[8];
    let args = regs[..6].try_into().expect("seis argumentos");
    threads::settle();
    if nr == 94 {
        #[cfg(feature = "runner-diagnostics")]
        diagnostics::mark("exit_group");
        let status = (regs[0] & 0xff) as i32;
        if let Some(start) = BOOTSTRAP_START.get() {
            eprintln!(
                "medição: execução do bootstrap ns {}",
                start.elapsed().as_nanos()
            );
        }
        #[cfg(feature = "runner-diagnostics")]
        diagnostics::report();
        eprintln!("linux: exit_group={status}");
        process::exit_worker(status);
    }
    #[cfg(feature = "runner-diagnostics")]
    let result = diagnostics::measure_syscall(nr, || syscall(nr, args));
    #[cfg(not(feature = "runner-diagnostics"))]
    let result = syscall(nr, args);
    match result {
        Ok(value) => {
            if trace_enabled() && nr != 227 {
                eprintln!("linux: nr={nr} retorno={value:#x}");
            }
            value
        }
        Err(Pending(why)) => {
            if nr == 240 && regs[2] == 6 {
                report_abort(regs.as_ptr() as usize);
            }
            eprintln!("linux: syscall pendente nr={nr} args={args:x?}: {why}");
            process::exit_worker(3)
        }
    }
}

// SAFETY: o stub auditado salva x0..x8 no mesmo frame da ponte genérica.
#[cfg(feature = "localized-clock-diagnostics")]
#[unsafe(no_mangle)]
unsafe extern "C" fn aether_diagnostic_clock(regs: *const [u64; 9]) -> i64 {
    // SAFETY: o frame pertence à thread chamadora pelo tempo desta chamada.
    let args: [u64; 6] = unsafe { &*regs }[..6].try_into().expect("seis argumentos");
    // SAFETY: x8 é o último registrador salvo no frame.
    let nr = unsafe { (*regs)[8] };
    let trace = trace_enabled();
    if trace {
        eprintln!("clock-diag: entrada localizada pelo Bionic");
    }
    if nr != 113 || trace {
        // SAFETY: conserva o frame e os contratos de diagnóstico da ponte.
        return unsafe { aether_linux_svc(regs) };
    }
    match diagnostics::measure_syscall(nr, || clock::clock_gettime(args)) {
        Ok(value) => value,
        Err(Pending(why)) => {
            eprintln!("linux: syscall pendente nr={nr} args={args:x?}: {why}");
            process::exit_worker(3)
        }
    }
}

#[cfg(feature = "vdso-clock-diagnostics")]
#[unsafe(no_mangle)]
unsafe extern "C" fn aether_diagnostic_vdso_clock(regs: *const [u64; 9]) -> i64 {
    if trace_enabled() {
        eprintln!("clock-diag: entrada pelo vDSO");
    }
    // SAFETY: a ponte vDSO conserva o layout e a duração do frame SVC.
    unsafe { aether_linux_svc(regs) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn aether_linux_clone(regs: *const [u64; 9], resume: usize) -> i64 {
    #[cfg(feature = "guest-memory-diagnostics")]
    let _service = crate::platforms::memory::diagnostics::enter(220);
    // SAFETY: cópia íntegra dos registradores feita pelo gate Bionic em RX.
    match threads::clone_bionic(unsafe { &*regs }, resume) {
        Ok(tid) => {
            if trace_enabled() {
                eprintln!("linux: clone retorno={tid}");
            }
            tid
        }
        Err(Pending(why)) => {
            eprintln!("linux: syscall pendente nr=220: {why}");
            process::exit_worker(3);
        }
    }
}
