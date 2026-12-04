//! Entrada da prova de inicializadores e finalizadores (AET-068). O callback
//! do host relata cada finalizador que o convidado chama no encerramento.
use aether::execution::abi::{HostCallback, Invocation};
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

extern "C" fn finalizer(step: i64) -> i64 {
    let _ = writeln!(std::io::stdout().lock(), "ciclo: finalizador {step}");
    step
}

pub(super) fn child(args: &[String]) -> ExitCode {
    let [library, symbol] = args else {
        return ExitCode::from(2);
    };
    match aether::runner::call(
        Path::new(library),
        symbol,
        Invocation::Callback(HostCallback(finalizer)),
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
