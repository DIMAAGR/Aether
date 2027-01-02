//! Replay the four locked containers without launching Android.
#[path = "../../src/shared/algorithms/digest.rs"]
mod digest;
use std::{
    fs::File,
    io::{self, Read},
    time::Instant,
};
const MAX: u64 = 64 * 1024 * 1024;
fn main() -> io::Result<()> {
    let inputs = include_str!("../../src/core/app/activity/role_apex.lock");
    let mut count = 0;
    for row in inputs.lines().skip(2) {
        let fields: Vec<_> = row.split_ascii_whitespace().collect();
        let [module, id, _, _, expected, _] = fields[..] else {
            panic!("invalid lock")
        };
        let path = format!("essentials/android/store/apex/{id}/container.apex");
        let len = std::fs::metadata(&path)?.len();
        assert!(len <= MAX);
        count += 1;
        for cycle in 0..5 {
            for streaming in [false, true, true, false] {
                let start = Instant::now();
                let file = File::open(&path)?;
                let matched = if streaming {
                    digest::sha256_matches(file, 0..=MAX, expected)?
                } else {
                    let mut bytes = Vec::new();
                    file.take(MAX + 1).read_to_end(&mut bytes)?;
                    bytes.len() as u64 <= MAX && digest::sha256_hex(&bytes) == expected
                };
                let ns = start.elapsed().as_nanos();
                assert!(matched, "{module}");
                println!(
                    r#"{{"module":"{module}","cycle":{cycle},"streaming":{streaming},"bytes":{len},"ns":{ns}}}"#
                );
            }
        }
    }
    assert_eq!(count, 4);
    Ok(())
}
