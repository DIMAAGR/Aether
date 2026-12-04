//! Entrada restrita ao executável de testes. A CLI mantém o contrato do M00.
use aether::execution::abi::{Invocation, MixedIntegers};
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

extern "C" fn callback(value: i64) -> i64 {
    let result = value.wrapping_mul(2).wrapping_add(3);
    let _ = writeln!(
        std::io::stdout().lock(),
        "abi: callback({value}) = {result}"
    );
    result
}

pub(super) fn child(args: &[String]) -> ExitCode {
    let [library, symbol, a, b, c, d, e, f, g, i, j] = args else {
        return ExitCode::from(2);
    };
    let parse = || {
        Some(MixedIntegers {
            signed: a.parse().ok()?,
            unsigned: b.parse().ok()?,
            words: [
                c.parse().ok()?,
                d.parse().ok()?,
                e.parse().ok()?,
                f.parse().ok()?,
                g.parse().ok()?,
            ],
            callback,
            stack_signed: i.parse().ok()?,
            stack_unsigned: j.parse().ok()?,
        })
    };
    let Some(params) = parse() else {
        return ExitCode::from(2);
    };
    match aether::runner::call(
        Path::new(library),
        symbol,
        Invocation::Mixed(params),
        &mut std::io::stdout().lock(),
    ) {
        Ok(_) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("erro: {error}");
            ExitCode::from(match error.class() {
                aether::FailureClass::Rejected => 3,
                aether::FailureClass::Host => 4,
            })
        }
    }
}
