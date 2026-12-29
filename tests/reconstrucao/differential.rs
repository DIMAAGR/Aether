//! Explicit offline comparison only. Compile with the absolute source path
//! so the selected comparator cannot be shadowed by the capture directory.
#![forbid(unsafe_code)]
use std::{
    env,
    path::Path,
    process::{Command, ExitCode},
};

const CASES: &[(&str, &str)] = &[("PIF5", "differential/parcel_info/compare.py")];

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if matches!(args.as_slice(), [flag] if flag == "--list") {
        for (id, _) in CASES {
            println!("{id}");
        }
        return ExitCode::SUCCESS;
    }
    let [name, captures] = args.as_slice() else {
        eprintln!("usage: differential --list | CASE CAPTURES");
        return ExitCode::from(2);
    };
    let Some((_, relative)) = CASES.iter().find(|(id, _)| name == *id) else {
        eprintln!("unknown differential case");
        return ExitCode::from(2);
    };
    let source = Path::new(file!());
    if !source.is_absolute() {
        eprintln!("compile differential.rs with an absolute path");
        return ExitCode::from(2);
    }
    // The Python comparator owns marker and fatal-log policy. Pass through
    // both streams so evidence-run observes a refusal as well as success.
    match Command::new("python3")
        .args(["-I", "-B"])
        .arg(source.with_file_name(relative))
        .arg("--")
        .arg(captures)
        .status()
    {
        Ok(status) => ExitCode::from(
            status
                .code()
                .and_then(|n| u8::try_from(n).ok())
                .unwrap_or(1),
        ),
        Err(error) => {
            eprintln!("could not start comparator: {error}");
            ExitCode::from(2)
        }
    }
}
