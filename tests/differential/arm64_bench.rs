//! Warm calls to identical ARM64 code published through dyld and Aether.
use aether::{
    execution::abi::{HostCallback, Invocation},
    runner,
};
use std::{
    ffi::{CStr, CString},
    hint::black_box,
    process::ExitCode,
    sync::OnceLock,
    time::Instant,
};

const WARMUP: usize = 4;
const ROUNDS: usize = 40;
const SEED: u64 = 0x1234_5678_9abc_def0;
type Target = unsafe extern "C" fn(u64, u64) -> u64;

#[repr(C)]
#[derive(Clone, Copy)]
struct Targets {
    echo: usize,
    body: usize,
    body_end: usize,
}

static NATIVE: OnceLock<Targets> = OnceLock::new();

fn reference(seed: u64, iterations: u64) -> u64 {
    let mut lanes = [seed, seed ^ seed.rotate_right(17), !seed];
    for _ in 0..iterations {
        for (lane, (add, rotate)) in lanes.iter_mut().zip([(0x37, 13), (0x59, 23), (0x83, 31)]) {
            let sum = lane.wrapping_add(add);
            *lane = sum ^ sum.rotate_right(rotate);
        }
    }
    lanes.into_iter().fold(0, |acc, lane| acc ^ lane)
}

#[inline(never)]
fn measure(target: Target, calls: usize, iterations: u64, mut state: u64) -> (u128, u64) {
    let target = black_box(target);
    let start = Instant::now();
    for _ in 0..calls {
        // SAFETY: both fixtures use this exact two-register signature. Each
        // address is kept mapped for the whole callback and iterations > 0.
        state = unsafe { target(state, iterations) };
    }
    (start.elapsed().as_nanos(), black_box(state))
}

extern "C" fn compare(table: i64) -> i64 {
    // SAFETY: the owned fixture passes three naturally aligned addresses on
    // its live stack. The host dylib and guest ELF remain mapped throughout.
    let elf = unsafe { *(table as *const Targets) };
    let native = *NATIVE.get().expect("controle Mach-O carregado");

    for (mode, native_entry, elf_entry, native_size, elf_size, calls, iterations) in [
        ("entrada", native.echo, elf.echo, 4, 4, 4_000_000, 1),
        (
            "corpo",
            native.body,
            elf.body,
            native.body_end - native.body,
            elf.body_end - elf.body,
            512,
            65_536,
        ),
    ] {
        assert_eq!(native_entry % 64, 0);
        assert_eq!(elf_entry % 64, 0);
        let expected_size = if mode == "entrada" { 4 } else { 52 };
        assert_eq!((native_size, elf_size), (expected_size, expected_size));
        // SAFETY: these are the checked ranges bounded by labels in payload.S,
        // published read/execute by the respective loader.
        let (native_bytes, elf_bytes) = unsafe {
            (
                std::slice::from_raw_parts(native_entry as *const u8, native_size),
                std::slice::from_raw_parts(elf_entry as *const u8, elf_size),
            )
        };
        assert_eq!(native_bytes, elf_bytes, "instruções diferentes na memória");
        println!(
            "codigo\t{mode}\t{native_size}\t{}",
            super::sha256(native_bytes)
        );

        // SAFETY: both functions are owned ARM64 code conforming to Target.
        let (native_target, elf_target): (Target, Target) = unsafe {
            (
                std::mem::transmute::<usize, Target>(native_entry),
                std::mem::transmute::<usize, Target>(elf_entry),
            )
        };
        for (seed, count) in [(0, 1), (u64::MAX, 7), (SEED, 23)] {
            let expected = if mode == "entrada" {
                seed
            } else {
                reference(seed, count)
            };
            // SAFETY: the two resolved pointers have the validated signature.
            unsafe {
                assert_eq!(native_target(seed, count), expected);
                assert_eq!(elf_target(seed, count), expected);
            }
        }
        for round in 0..WARMUP + ROUNDS {
            let seed = black_box(SEED ^ round as u64);
            let native_sample = || measure(native_target, calls, iterations, seed);
            let elf_sample = || measure(elf_target, calls, iterations, seed);
            let ((native_ns, native_check), (elf_ns, elf_check)) = if round % 2 == 0 {
                (native_sample(), elf_sample())
            } else {
                let elf = elf_sample();
                (native_sample(), elf)
            };
            assert_eq!(native_check, elf_check, "resultado na rodada {round}");
            assert!(native_ns > 0 && elf_ns > 0);
            if round >= WARMUP {
                println!(
                    "amostra\t{mode}\t{}\t{calls}\t{iterations}\t{native_ns}\t{elf_ns}\t{elf_check:016x}",
                    round - WARMUP
                );
            }
        }
    }
    42
}

pub(super) fn run() -> ExitCode {
    let fixture = super::root().join("tests/fixtures/arm64-bench/build");
    let native = fixture.join("libarm64_bench.dylib");
    let path = CString::new(native.as_os_str().as_encoded_bytes()).expect("caminho Mach-O válido");
    // SAFETY: the harness builds its own dylib. The handle and the symbol
    // addresses stay alive for the synchronous benchmark callback.
    let handle = unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    assert!(!handle.is_null(), "carrega a dylib da fixture");
    let symbol = |name: &CStr| {
        // SAFETY: handle valid until the call to dlclose below.
        let address = unsafe { libc::dlsym(handle, name.as_ptr()) };
        assert!(!address.is_null(), "símbolo Mach-O ausente: {name:?}");
        address as usize
    };
    assert!(
        NATIVE
            .set(Targets {
                echo: symbol(c"aether_bench_echo"),
                body: symbol(c"aether_bench_body"),
                body_end: symbol(c"aether_bench_body_end"),
            })
            .is_ok()
    );
    let invoke = Invocation::Callback(HostCallback(compare));
    let result = runner::call(
        &fixture.join("libarm64_bench.so"),
        "aether_bench_targets",
        invoke,
        &mut std::io::stdout(),
    );
    // SAFETY: the callback has returned and the addresses will not be used again.
    assert_eq!(unsafe { libc::dlclose(handle) }, 0);
    assert_eq!(result.expect("loader concluiu a prova"), 42);
    ExitCode::SUCCESS
}
