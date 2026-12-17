//! Replay individual installed Counter launches, without granting suite verdicts.
use std::{io, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1).peekable();
    if args.peek().is_none() {
        return ExitCode::from(2);
    }
    let mut result = ExitCode::SUCCESS;
    for arg in args {
        let path = Path::new(&arg);
        match aether_dashboard::launch_sample(path) {
            Ok(row) => println!("{row}"),
            Err(e) => {
                result = ExitCode::FAILURE;
                let kind: io::ErrorKind = e.kind();
                eprintln!("{:?} {kind:?}", path.file_name());
            }
        }
    }
    result
}
