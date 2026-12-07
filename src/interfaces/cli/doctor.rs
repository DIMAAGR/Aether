//! Diagnóstico estático pela CLI e seu contrato de saída.

use std::path::Path;

use aether::android::package::ErrorKind;
use aether::doctor::{self, State};

use super::exit;

fn label(state: State) -> &'static str {
    match state {
        State::Verified => "verificado",
        State::Incompatible => "incompatível",
        State::Indeterminate => "indeterminado",
    }
}

pub(super) fn run(path: &Path) -> i32 {
    let checks = match doctor::check(path) {
        Ok(checks) => checks,
        Err(error) => {
            let (state, code) = if error.kind == ErrorKind::Read {
                (State::Indeterminate, exit::HOST)
            } else {
                (State::Incompatible, exit::REJECTED)
            };
            println!(
                "{} [{}] {}",
                label(state),
                error.kind.label(),
                error.message
            );
            println!("resultado: {}", label(state));
            return code;
        }
    };

    let mut result = State::Verified;
    for check in checks {
        println!(
            "{} [{}] {}",
            label(check.state),
            check.phase,
            check.evidence
        );
        if check.state == State::Incompatible || result == State::Verified {
            result = check.state;
        }
    }
    println!("modo: inspeção estática");
    println!("resultado: {}", label(result));
    match result {
        State::Verified => exit::OK,
        State::Incompatible => exit::REJECTED,
        State::Indeterminate => exit::INDETERMINATE,
    }
}
