//! Ponto de entrada do executável Aether.

use std::process::ExitCode;

mod cli;

fn main() -> ExitCode {
    cli::run()
}
