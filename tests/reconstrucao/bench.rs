//! Freeze paired order before the first observation. This executable never
//! launches a workload or enables profiling. Commit the seed to the receipt.
#![forbid(unsafe_code)]
use std::{
    env,
    io::{self, Write},
    process::ExitCode,
};

fn plan(count: u32, mode: &str, seed: u64) -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(out, "seed\tmode\tblock\torder")?;
    let mut state = seed;
    for block in 0..count {
        // Only the high bit of this full-period LCG selects the order.
        // Low bits alternate predictably and would alias periodic workloads.
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let order = if state >> 63 == 0 { "RXXR" } else { "XRRX" };
        writeln!(out, "{seed}\t{mode}\t{block}\t{order}")?;
    }
    out.flush()
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    if let [flag, blocks, mode, seed] = args.as_slice() {
        // X is a slot in the order, even when its Gate label takes two bytes.
        let variant = matches!(mode.as_str(), "D" | "A" | "P" | "T" | "O1" | "O2" | "O3");
        if flag == "--plan" && variant {
            if let (Ok(count @ 30..=10000), Ok(seed)) = (blocks.parse(), seed.parse()) {
                return match plan(count, mode, seed) {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(error) => {
                        eprintln!("cannot write schedule: {error}");
                        ExitCode::FAILURE
                    }
                };
            }
        }
    }
    eprintln!("usage: bench --plan BLOCKS(30..10000) D|A|P|T|O1|O2|O3 SEED");
    ExitCode::from(2)
}
