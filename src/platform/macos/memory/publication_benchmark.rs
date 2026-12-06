use super::{Protection, Reservation, page_size};
use std::{hint::black_box, sync::Barrier, time::Instant};

const ROUNDS: usize = 31;
const SIZES: [usize; 7] = [
    16 * 1024,
    64 * 1024,
    256 * 1024,
    1024 * 1024,
    4 * 1024 * 1024,
    16 * 1024 * 1024,
    64 * 1024 * 1024,
];
const STEADY_CALLS: usize = 2_000_000;
const THREAD_CALLS: usize = 250_000;

#[cfg(feature = "jit-publication")]
const STRATEGY: &str = "aether-map-jit";
#[cfg(not(feature = "jit-publication"))]
const STRATEGY: &str = "aether-copy-rw-rx";

fn cpu_time() -> (u64, u64) {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: `getrusage` initializes the supplied `rusage` structure.
    let status = unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) };
    assert_eq!(status, 0, "getrusage failed");
    // SAFETY: the successful call initialized `usage`.
    let usage = unsafe { usage.assume_init() };
    let micros = |time: libc::timeval| (time.tv_sec as u64) * 1_000_000 + (time.tv_usec as u64);
    (micros(usage.ru_utime), micros(usage.ru_stime))
}

fn code_image(size: usize, page: usize) -> Vec<u8> {
    let path = std::env::var_os("AET103_CODE_IMAGE").expect("AET103_CODE_IMAGE obrigatório");
    let image = std::fs::read(path).expect("lê imagem sintética gerada pelo harness");
    assert_eq!(image.len(), size);
    assert_eq!(size % page, 0);
    image
}

fn call(address: usize) -> u64 {
    // SAFETY: each page starts with `mov w0, #42; ret`, published by this
    // test through Reservation::load and retained until all calls finish.
    let function: extern "C" fn() -> u32 = unsafe { std::mem::transmute(address) };
    black_box(function() as u64)
}

struct Sample<'a> {
    size: usize,
    mode: &'a str,
    operation: &'a str,
    threads: usize,
    round: usize,
    elapsed_ns: u128,
    checksum: u64,
    cpu_us: (u64, u64),
}

fn emit(sample: Sample<'_>) {
    println!(
        "aet103\t{STRATEGY}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        sample.size,
        sample.mode,
        sample.operation,
        sample.threads,
        sample.round,
        sample.elapsed_ns,
        sample.checksum,
        sample.cpu_us.0,
        sample.cpu_us.1
    );
}

fn benchmark(size: usize, mode: &str, round: usize, page: usize) {
    let bytes = code_image(size, page);
    let (user_before, system_before) = cpu_time();
    let start = Instant::now();
    let mut reservation = Reservation::new(size).expect("reserva");
    let reserve_ns = start.elapsed().as_nanos();
    emit(Sample {
        size,
        mode,
        operation: "reserve",
        threads: 0,
        round,
        elapsed_ns: reserve_ns,
        checksum: size as u64,
        cpu_us: (0, 0),
    });

    let start = Instant::now();
    if mode == "batch" {
        reservation
            .load(0..size, 0, &bytes, Protection::ReadExecute)
            .expect("publicação em lote");
    } else {
        for offset in (0..size).step_by(page) {
            reservation
                .load(
                    offset..offset + page,
                    offset,
                    &bytes[offset..offset + page],
                    Protection::ReadExecute,
                )
                .expect("publicação individual por página");
        }
    }
    let publish_ns = start.elapsed().as_nanos();
    emit(Sample {
        size,
        mode,
        operation: "publish_pipeline",
        threads: 0,
        round,
        elapsed_ns: publish_ns,
        checksum: 0,
        cpu_us: (0, 0),
    });
    emit(Sample {
        size,
        mode,
        operation: "publish_pipeline_total",
        threads: 0,
        round,
        elapsed_ns: reserve_ns + publish_ns,
        checksum: 42 * (size / page) as u64,
        cpu_us: (0, 0),
    });

    let pages = size / page;
    let start = Instant::now();
    let mut checksum = 0u64;
    for index in 0..pages {
        checksum = checksum.wrapping_add(call(reservation.base() + index * page));
    }
    let first_ns = start.elapsed().as_nanos();
    assert_eq!(checksum, 42 * pages as u64);
    emit(Sample {
        size,
        mode,
        operation: "first_exec",
        threads: 0,
        round,
        elapsed_ns: first_ns,
        checksum,
        cpu_us: (0, 0),
    });

    let start = Instant::now();
    checksum = 0;
    for _ in 0..STEADY_CALLS {
        checksum = checksum.wrapping_add(call(reservation.base()));
    }
    let steady_ns = start.elapsed().as_nanos();
    assert_eq!(checksum, 42 * STEADY_CALLS as u64);
    emit(Sample {
        size,
        mode,
        operation: "steady_calls",
        threads: 1,
        round,
        elapsed_ns: steady_ns,
        checksum,
        cpu_us: (0, 0),
    });

    for thread_count in [1, 2, 4, 8] {
        let start = Instant::now();
        let barrier = Barrier::new(thread_count);
        let checksum = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..thread_count)
                .map(|_| {
                    let barrier = &barrier;
                    let address = reservation.base();
                    scope.spawn(move || {
                        barrier.wait();
                        let mut result = 0u64;
                        for _ in 0..THREAD_CALLS {
                            result = result.wrapping_add(call(address));
                        }
                        result
                    })
                })
                .collect();
            workers
                .into_iter()
                .map(|worker| worker.join().expect("threaded execution"))
                .sum::<u64>()
        });
        let elapsed = start.elapsed().as_nanos();
        assert_eq!(checksum, 42 * THREAD_CALLS as u64 * thread_count as u64);
        emit(Sample {
            size,
            mode,
            operation: "threaded_calls",
            threads: thread_count,
            round,
            elapsed_ns: elapsed,
            checksum,
            cpu_us: (0, 0),
        });
    }

    let start = Instant::now();
    let released = reservation.release().expect("liberação confirmada");
    let release_ns = start.elapsed().as_nanos();
    assert_eq!(released, size);
    emit(Sample {
        size,
        mode,
        operation: "release",
        threads: 0,
        round,
        elapsed_ns: release_ns,
        checksum: released as u64,
        cpu_us: (0, 0),
    });
    let (user_after, system_after) = cpu_time();
    emit(Sample {
        size,
        mode,
        operation: "process_cpu",
        threads: 0,
        round,
        elapsed_ns: 0,
        checksum: 0,
        cpu_us: (user_after - user_before, system_after - system_before),
    });
}

#[test]
#[ignore = "benchmark explícito da AET-103; requer execução otimizada no Apple Silicon"]
fn aet_103_publication_benchmark() {
    let page = page_size();
    assert_eq!(page, 16 * 1024, "benchmark requer páginas de 16 KiB");
    println!("aet103\tmeta\tpage_size\t{page}");
    let selected_size = std::env::var("AET103_SIZE")
        .ok()
        .map(|value| value.parse::<usize>().expect("AET103_SIZE numérico"));
    let selected_mode = std::env::var("AET103_MODE").unwrap_or_else(|_| "all".to_owned());
    let modes = match selected_mode.as_str() {
        "all" => vec!["batch", "individual_page_calls"],
        "batch" => vec!["batch"],
        "individual_page_calls" => vec!["individual_page_calls"],
        _ => panic!("AET103_MODE inválido"),
    };
    let sizes = SIZES
        .into_iter()
        .filter(|size| selected_size.is_none_or(|selected| selected == *size))
        .collect::<Vec<_>>();
    assert!(
        !sizes.is_empty(),
        "AET103_SIZE não está na matriz suportada"
    );
    for size in sizes.iter().copied() {
        for mode in &modes {
            if *mode == "individual_page_calls" && size > 256 * 1024 {
                continue;
            }
            for round in 0..ROUNDS {
                benchmark(size, mode, round, page);
            }
        }
    }
}
