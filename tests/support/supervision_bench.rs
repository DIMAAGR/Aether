//! Standalone macOS benchmark of the actual supervisor, outside cargo test.
use aether::supervisor::{Termination, run};
use std::path::Path;
use std::time::{Duration, Instant};

unsafe extern "C" {
    fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut u64) -> i32;
    fn mach_timebase_info(scale: *mut u32) -> i32;
}

fn usage() -> [u64; 20] {
    let mut data = [0; 20];
    // SAFETY: Darwin RUSAGE_INFO_V2 is a UUID and 18 uint64_t fields.
    // The aligned writable buffer lives through the synchronous call for self.
    assert_eq!(
        unsafe { proc_pid_rusage(std::process::id() as i32, 2, data.as_mut_ptr()) },
        0
    );
    data
}

fn main() {
    let mut scale = [0u32; 2];
    // SAFETY: mach_timebase_info writes two consecutive uint32_t values.
    assert_eq!(unsafe { mach_timebase_info(scale.as_mut_ptr()) }, 0);
    for (program, args, n) in [
        ("/usr/bin/true", vec![], 20),
        ("/bin/sleep", vec!["0.4".into()], 1),
    ] {
        let before = usage();
        let start = Instant::now();
        for _ in 0..n {
            let result = run(Path::new(program), &args, Duration::from_secs(3)).unwrap();
            assert_eq!(result.termination, Termination::Exited(0));
            assert!(result.stdout.is_empty() && result.stderr.is_empty());
        }
        let elapsed = start.elapsed().as_micros();
        let after = usage();
        let cpu = (after[2] - before[2] + after[3] - before[3]) * u64::from(scale[0])
            / u64::from(scale[1]);
        println!(
            "{program}\t{n}\t{elapsed}\t{}\t{}\t{}",
            cpu / 1000,
            after[4] - before[4],
            after[5] - before[5]
        );
    }
}
