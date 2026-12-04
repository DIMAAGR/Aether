//! Exercita identidade, comparação atômica, timeout e saída em duas threads.
use aether::linux::{PAGE_SIZE, run_thread, syscall};
use std::{
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant},
};

fn futex(at: usize, op: u64, value: u32, timeout: usize) -> i64 {
    syscall(98, [at as u64, op, value.into(), timeout as u64, 0, 0]).unwrap()
}

pub(super) fn probe(lines: &mut Vec<String>) {
    #[repr(C)]
    struct Words {
        gate: AtomicU32,
        child_tid: AtomicU32,
        timeout: [i64; 2],
        exit_timeout: [i64; 2],
    }

    let page = syscall(222, [0, PAGE_SIZE as u64, 3, 0x22, u64::MAX, 0]).unwrap();
    assert!(page > 0);
    let at = page as usize;
    // SAFETY: página anônima RW, alinhada e exclusiva. Inicializa todo o objeto
    // antes das threads. A página vive até depois do join.
    let words = unsafe {
        let ptr = at as *mut Words;
        ptr.write(Words {
            gate: AtomicU32::new(0),
            child_tid: AtomicU32::new(0),
            timeout: [0, 25_000_000],
            exit_timeout: [2, 0],
        });
        &*ptr
    };
    let time = at + 8;
    let clear = at + 4;
    let pid = syscall(172, [0; 6]).unwrap();
    assert_eq!(syscall(178, [0; 6]).unwrap(), pid);
    assert_eq!(futex(at, 128, 1, time), -11);
    assert_eq!(futex(at + 1, 128, 0, time), -22);
    assert_eq!(futex(at, 128, 0, 1), -14);
    let started = Instant::now();
    assert_eq!(futex(at, 128, 0, time), -110);
    assert!(started.elapsed() >= Duration::from_millis(25));
    lines.push("memoria: futex_erros EAGAIN EINVAL EFAULT ETIMEDOUT".into());

    std::thread::scope(|scope| {
        let child = scope.spawn(|| {
            run_thread(|| {
                let tid = syscall(178, [0; 6]).unwrap();
                assert!(tid > 0 && tid != pid);
                assert_eq!(syscall(172, [0; 6]).unwrap(), pid);
                assert_eq!(syscall(96, [clear as u64, 0, 0, 0, 0, 0]).unwrap(), tid);
                words.child_tid.store(tid as u32, Ordering::Release);
                let result = futex(at, 128, 0, 0);
                assert_eq!(result, 0);
                assert_eq!(syscall(178, [0; 6]).unwrap(), tid);
            })
            .unwrap()
        });
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut seen_tid = words.child_tid.load(Ordering::Acquire);
        while seen_tid == 0 {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
            seen_tid = words.child_tid.load(Ordering::Acquire);
        }
        while futex(at, 129, 1, 0) == 0 {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        let result = futex(clear, 0, seen_tid, time + 16);
        assert!(matches!(result, 0 | -11));
        child.join().unwrap();
        assert_eq!(words.child_tid.load(Ordering::Acquire), 0);
        assert_eq!(futex(at, 129, 1, 0), 0);
        assert_eq!(syscall(178, [0; 6]).unwrap(), pid);
    });
    lines.push("memoria: threads tid distinto, wake 1, clear_child_tid zero".into());
    assert_eq!(
        syscall(215, [at as u64, PAGE_SIZE as u64, 0, 0, 0, 0]).unwrap(),
        0
    );
}
