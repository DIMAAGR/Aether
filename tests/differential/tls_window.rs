//! Usa o mesmo harness pthread que produz as observações do kernel de referência.
use super::root;
use aether::execution::process::measure_thread_pointer;
use std::{
    ffi::{CStr, CString},
    process::ExitCode,
    time::Instant,
};

pub(super) fn run() -> ExitCode {
    let path = root().join("tests/fixtures/thread-pointer/build/libwindow.dylib");
    let path = CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
    // SAFETY: dylib própria compilada pelo script. Cada símbolo é conferido antes
    // da conversão à assinatura de threads.c; o handle vive até o fim do processo.
    unsafe {
        let handle = libc::dlopen(path.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
        assert!(!handle.is_null(), "dylib da fixture ausente");
        let symbol = |name: &CStr| {
            let ptr = libc::dlsym(handle, name.as_ptr());
            assert!(!ptr.is_null(), "símbolo ausente: {name:?}");
            ptr
        };
        let start = symbol(c"tls_window").cast::<u8>();
        let end = symbol(c"tls_window_end") as usize;
        let len = end
            .checked_sub(start as usize)
            .filter(|n| (1..=1024).contains(n))
            .unwrap();
        let bytes = std::slice::from_raw_parts(start, len);
        type Run = unsafe extern "C" fn(*const u8) -> i32;
        type Bench = unsafe extern "C" fn(*const u8, u32) -> u64;
        let run: Run = std::mem::transmute(symbol(c"run_window"));
        let bench: Bench = std::mem::transmute(symbol(c"bench_window"));
        let before = Instant::now();
        let success = measure_thread_pointer(bytes, |adapted| {
            println!("window_load_ns={}", before.elapsed().as_nanos());
            let result = run(adapted);
            if result != 0 {
                return false;
            }
            for _ in 0..7 {
                let original = bench(start, 10000);
                let adapted = bench(adapted, 10000);
                if original == 0 || adapted == 0 {
                    return false;
                }
                println!("batch=10000 original_ns={original} adapted_ns={adapted}");
            }
            true
        })
        .expect("janela validada e liberada");
        let hot_start = symbol(c"tls_hot").cast::<u8>();
        let size = (symbol(c"tls_hot_end") as usize)
            .checked_sub(hot_start as usize)
            .filter(|n| (1..=256).contains(n))
            .unwrap();
        let hot_code = std::slice::from_raw_parts(hot_start, size);
        type Hot = unsafe extern "C" fn(usize, usize);
        let clock = |code: *const u8, mode| {
            let func: Hot = std::mem::transmute(code);
            let now = Instant::now();
            func(100000, mode);
            now.elapsed().as_nanos()
        };
        measure_thread_pointer(hot_code, |adapted| {
            for i in 0..8 {
                for mode in 0..3 {
                    let (a, b) = if i % 2 == 0 {
                        (clock(hot_start, mode), clock(adapted, mode))
                    } else {
                        let b = clock(adapted, mode);
                        (clock(hot_start, mode), b)
                    };
                    if i > 0 {
                        println!("hot=100000 mode={mode} original_ns={a} adapted_ns={b}");
                    }
                }
            }
        })
        .expect("carga do microbenchmark");
        if success {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }
}
