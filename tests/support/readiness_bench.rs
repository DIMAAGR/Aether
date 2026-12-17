//! rustc --edition 2024 -O tests/support/readiness_bench.rs -o target/readiness-bench
//! Supply preserved managed.stderr files. Each sample scans two complete prefixes.
#[path = "../../src/core/app/activity/trace_match.rs"]
mod trace_match;
use std::{hint::black_box, time::Instant};
use trace_match::Marker;
const AUDIO: &[u8] = b"StartAudioService took to complete";
const STORAGE:&[u8]=b"V SystemServerTiming: OnBootPhase_550_com.android.server.StorageManagerService$Lifecycle took to complete:";

fn scan(data: &[u8], needle: &[u8], new: bool) -> usize {
    let marker = Marker::new(needle);
    data.split_inclusive(|b| *b == b'\n')
        .position(|raw| {
            let Some(line) = raw.strip_suffix(b"\n") else {
                return false;
            };
            if new {
                marker.found(line)
            } else {
                line.windows(needle.len()).any(|s| s == needle)
            }
        })
        .expect("missing complete marker")
}

fn main() {
    let mut inputs = 0;
    for (index, path) in std::env::args_os().skip(1).enumerate() {
        let bytes = std::fs::read(path).unwrap();
        let run =
            |new| [AUDIO, STORAGE].map(|needle| scan(black_box(&bytes), black_box(needle), new));
        let expected = run(false);
        assert_eq!(run(true), expected);
        for cycle in 0..5 {
            for new in [false, true, true, false] {
                let start = Instant::now();
                for _ in 0..5 {
                    assert_eq!(black_box(run(new)), expected);
                }
                let ns = start.elapsed().as_nanos();
                println!(
                    r#"{{"input":{index},"cycle":{cycle},"candidate":{new},"scans":5,"lines":{expected:?},"elapsed_ns":{ns}}}"#
                );
            }
        }
        inputs += 1;
    }
    assert!(inputs > 0);
}
