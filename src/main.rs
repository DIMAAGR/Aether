//! Ponto de entrada do executável Aether.

use std::process::ExitCode;

mod interfaces;

fn main() -> ExitCode {
    interfaces::cli::run()
}
