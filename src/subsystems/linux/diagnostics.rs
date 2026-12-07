//! Medições do worker habilitadas apenas no build de diagnóstico.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

use crate::platforms::process;

const PERIOD: u64 = 64;
const SYSCALL_SLOTS: usize = 512;

struct Counters {
    calls: AtomicU64,
    samples: AtomicU64,
    elapsed_ns: AtomicU64,
}

impl Counters {
    const fn new() -> Self {
        Self {
            calls: AtomicU64::new(0),
            samples: AtomicU64::new(0),
            elapsed_ns: AtomicU64::new(0),
        }
    }
}

static COUNTERS: [Counters; SYSCALL_SLOTS] = [const { Counters::new() }; SYSCALL_SLOTS];

pub(super) fn measure_syscall<T>(nr: u64, invoke: impl FnOnce() -> T) -> T {
    let Some(counter) = COUNTERS.get(nr as usize) else {
        return invoke();
    };
    #[cfg(feature = "guest-memory-diagnostics")]
    let _memory_scope = crate::platforms::memory::diagnostics::enter(nr as usize);
    let call = counter.calls.fetch_add(1, Relaxed);
    if call % PERIOD != 0 {
        return invoke();
    }
    let start = Instant::now();
    let result = invoke();
    counter
        .elapsed_ns
        .fetch_add(start.elapsed().as_nanos() as u64, Relaxed);
    counter.samples.fetch_add(1, Relaxed);
    result
}

pub(super) fn report() {
    #[cfg(feature = "guest-memory-diagnostics")]
    crate::platforms::memory::diagnostics::report();
    // Observação no encerramento do processo. A execução não espera outros
    // workers e a leitura não fornece uma barreira de sincronização.
    for (nr, counter) in COUNTERS.iter().enumerate() {
        let calls = counter.calls.load(Relaxed);
        if calls != 0 {
            eprintln!(
                "runner-diag syscall {nr} {calls} {} {}",
                counter.samples.load(Relaxed),
                counter.elapsed_ns.load(Relaxed)
            );
        }
    }
}

pub(super) fn mark(stage: &str) {
    if let Ok((seconds, nanos)) = process::clock_time(process::Clock::Monotonic) {
        let timestamp = i128::from(seconds) * 1_000_000_000 + i128::from(nanos);
        eprintln!("runner-diag phase {stage} {timestamp}");
    }
}

pub(super) fn sample_marker(bytes: &[u8]) {
    let Some(line) = bytes.strip_prefix(b"throughput ") else {
        return;
    };
    let Ok(line) = std::str::from_utf8(line) else {
        return;
    };
    let mut fields = line.split_ascii_whitespace();
    let (Some(phase), Some(round)) = (fields.next(), fields.next()) else {
        return;
    };
    eprintln!(
        "runner-diag sample {phase} {round} {} {} {} {} {} {} {}",
        COUNTERS[63].calls.load(Relaxed),
        COUNTERS[98].calls.load(Relaxed),
        COUNTERS[113].calls.load(Relaxed),
        COUNTERS[215].calls.load(Relaxed),
        COUNTERS[222].calls.load(Relaxed),
        COUNTERS[226].calls.load(Relaxed),
        COUNTERS[233].calls.load(Relaxed),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platforms::memory::{copy, protection_at};
    use crate::subsystems::linux::{MMAP, MUNMAP, PAGE_SIZE, SPACE, clock, syscall};
    use std::hint::black_box;

    // Controle Mach-O com o mesmo macro de frame e uma função C inerte.
    // O destino usa endereço PC-relativo Mach-O em vez do literal do stub ELF.
    std::arch::global_asm!(
        include_str!("../../platforms/macos/thread_pointer/bridge_frame.S"),
        "
        .text
        .p2align 2
        .private_extern _aether_diag_stub
    _aether_diag_stub:
        stp x16, x30, [sp, #-16]!
        adrp x16, _aether_diag_frame@PAGE
        add x16, x16, _aether_diag_frame@PAGEOFF
        blr x16
        ldp x16, x30, [sp], #16
        ret
        aether_save_frame _aether_diag_frame
        bl _aether_diag_noop
        str x0, [sp]
        aether_restore_frame
        "
    );

    unsafe extern "C" {
        fn aether_diag_stub(input: u64) -> u64;
    }

    #[unsafe(no_mangle)]
    extern "C" fn aether_diag_noop(input: u64) -> u64 {
        black_box(input)
    }

    #[test]
    #[ignore = "controle nativo do frame ARM64, build release de diagnóstico"]
    fn mediation_frame_controls() {
        let measure = |entry: unsafe extern "C" fn(u64) -> u64| {
            let entry = black_box(entry);
            let mut state = 42;
            let start = Instant::now();
            for _ in 0..1_000_000 {
                // SAFETY: os dois destinos usam a ABI C e apenas devolvem x0.
                state = unsafe { entry(black_box(state)) };
            }
            assert_eq!(state, 42);
            start.elapsed().as_nanos()
        };
        measure(aether_diag_noop);
        measure(aether_diag_stub);
        for round in 0..10 {
            let (direct, frame) = if round % 2 == 0 {
                (measure(aether_diag_noop), measure(aether_diag_stub))
            } else {
                let frame = measure(aether_diag_stub);
                (measure(aether_diag_noop), frame)
            };
            println!("frame-control {round} {direct} {frame}");
        }
    }

    #[test]
    #[ignore = "controle de mapeamento anônimo, build release de diagnóstico"]
    fn anonymous_memory_controls() {
        fn darwin_cycle() {
            // SAFETY: endereço escolhido pelo kernel, página anônima e descritor ausente.
            let address = unsafe {
                libc::mmap(
                    std::ptr::null_mut(),
                    PAGE_SIZE,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_PRIVATE | libc::MAP_ANON,
                    -1,
                    0,
                )
            };
            assert_ne!(address, libc::MAP_FAILED);
            // SAFETY: página exclusiva desta iteração, ainda sem referências Rust.
            let protected = unsafe { libc::mprotect(address, PAGE_SIZE, libc::PROT_READ) };
            assert_eq!(protected, 0);
            // SAFETY: libera exatamente a página mapeada acima.
            assert_eq!(unsafe { libc::munmap(address, PAGE_SIZE) }, 0);
        }

        fn guest_cycle() {
            let len = PAGE_SIZE as u64;
            let address = syscall(MMAP, [0, len, 3, 0x22, u64::MAX, 0]).unwrap();
            assert!(address > 0);
            assert_eq!(syscall(226, [address as u64, len, 1, 0, 0, 0]), Ok(0));
            assert_eq!(syscall(MUNMAP, [address as u64, len, 0, 0, 0, 0]), Ok(0));
        }

        let measure = |operation: fn()| {
            let operation = black_box(operation);
            let start = Instant::now();
            for _ in 0..2_000 {
                operation();
            }
            start.elapsed().as_nanos()
        };
        darwin_cycle();
        guest_cycle();
        for round in 0..10 {
            let (darwin, guest) = if round % 2 == 0 {
                (measure(darwin_cycle), measure(guest_cycle))
            } else {
                let guest = measure(guest_cycle);
                (measure(darwin_cycle), guest)
            };
            println!("vm-control {round} {darwin} {guest}");
        }
    }

    #[test]
    #[ignore = "controle host AET-096, build release de diagnóstico"]
    fn monotonic_service_controls() {
        let mapped = syscall(MMAP, [0, PAGE_SIZE as u64, 3, 0x22, u64::MAX, 0]).unwrap();
        assert!(mapped > 0);
        let address = mapped as usize;
        let args = [1, address as u64, 0, 0, 0, 0];
        let mut empty = || black_box(0) == 0;
        let mut host_clock = || {
            black_box(process::clock_time(process::Clock::Monotonic).unwrap());
            true
        };
        let mut guard = || {
            let locked = SPACE.lock().unwrap();
            black_box(&*locked);
            true
        };
        let mut permission = || protection_at(address).unwrap().unwrap().write;
        let mut validation = || SPACE.lock().unwrap().accessible(address, 16, true).unwrap();
        let mut copy_stamp = || {
            let data = black_box([0u8; 16]);
            // SAFETY: página anônima desta prova, exclusiva, gravável e sem referências Rust.
            unsafe { copy::write(address, &data) }
        };
        let mut direct_handler = || clock::clock_gettime(black_box(args)) == Ok(0);
        let mut dispatch = || syscall(black_box(113), black_box(args)) == Ok(0);
        let mut conditions: [(&str, &mut dyn FnMut() -> bool); 8] = [
            ("loop", &mut empty),
            ("darwin_clock", &mut host_clock),
            ("space_lock", &mut guard),
            ("mach_protection_query", &mut permission),
            ("guest_validation", &mut validation),
            ("mach_write_16", &mut copy_stamp),
            ("direct_handler", &mut direct_handler),
            ("full_dispatch", &mut dispatch),
        ];
        for (_, invoke) in &mut conditions {
            for _ in 0..1_000 {
                assert!(black_box(invoke()));
            }
        }
        for round in 0..10 {
            let width = conditions.len();
            for index in 0..width {
                let (label, invoke) = &mut conditions[(index + round) % width];
                let start = Instant::now();
                for _ in 0..200_000 {
                    assert!(black_box(invoke()));
                }
                println!(
                    "clock-control {round} {label} {}",
                    start.elapsed().as_nanos()
                );
            }
        }
        assert_eq!(
            syscall(MUNMAP, [address as u64, PAGE_SIZE as u64, 0, 0, 0, 0]),
            Ok(0)
        );
    }
}
