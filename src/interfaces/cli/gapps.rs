//! `aether gapps inspect`: what a distribution of the Google apps contains.

use super::{exit, usage_error};
use aether::android::package::gapps::{Distribution, ErrorKind, GappsError, Inventory};
use std::fs::File;
use std::io::{IsTerminal, Write};

const USAGE: &str = "aether gapps inspect [--json] <distribuição.zip>";

pub(super) fn run(args: &[String]) -> i32 {
    // Borrow argv through admission. Invalid tails must never reach File::open.
    let [command, rest @ ..] = args else {
        return usage_error(USAGE);
    };
    if command != "inspect" {
        return usage_error(USAGE);
    }
    let (json, path) = match rest {
        [path] if !path.starts_with('-') => (false, path),
        [flag, path] | [path, flag] if flag == "--json" && !path.starts_with('-') => (true, path),
        _ => return usage_error(USAGE),
    };
    match inspect(path) {
        Ok(found) => {
            let text = if json {
                found.to_json() + "\n"
            } else {
                found.to_text()
            };
            match std::io::stdout().write_all(text.as_bytes()) {
                Ok(()) => exit::OK,
                Err(_) => exit::HOST,
            }
        }
        Err(error) => {
            eprintln!("gapps: {error}");
            match error.kind {
                ErrorKind::Io => exit::HOST,
                _ => exit::REJECTED,
            }
        }
    }
}

fn inspect(path: &str) -> Result<Inventory, GappsError> {
    let found = Distribution::open(File::open(path)?)?;
    let total = found.components().len();
    let shown = std::io::stderr().is_terminal();
    let result = found.inventory(|done, component| {
        if shown {
            eprint!("\r\x1b[K{}/{total} {}", done + 1, component.name);
        }
    });
    if shown {
        eprint!("\r\x1b[K");
    }
    result
}
