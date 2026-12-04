//! Entrada do comando call no pai e no runner.

use std::path::Path;

use aether::runner::{self, exit};
use aether::supervisor::{self, Termination};

use super::{RUNNER_MODE, args::CallRequest};

/// Pai: inicia o runner como filho, repassa o relatório e traduz o término.
pub(super) fn supervise(request: &CallRequest) -> i32 {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => {
            eprintln!("erro: host: executável atual: {e}");
            return exit::HOST;
        }
    };
    // O filho herda um caminho absoluto, porque roda com ambiente vazio.
    let library = std::path::absolute(&request.library).unwrap_or_else(|_| request.library.clone());
    let mut child_args = vec![
        RUNNER_MODE.to_owned(),
        "call".to_owned(),
        library.display().to_string(),
        request.symbol.clone(),
    ];
    child_args.extend(request.args.iter().map(i64::to_string));

    let outcome = match supervisor::run(&exe, &child_args, request.timeout) {
        Ok(outcome) => outcome,
        Err(e) => {
            eprintln!("erro: host: iniciar processo filho: {e}");
            return exit::HOST;
        }
    };
    print!("{}", outcome.stdout);
    eprint!("{}", outcome.stderr);

    let pid = outcome.pid;
    match outcome.termination {
        Termination::Exited(code @ (exit::OK | exit::REJECTED | exit::HOST)) => {
            println!("filho {pid}: saída {code}");
            code
        }
        Termination::Exited(code) => {
            println!("filho {pid}: saída inesperada {code}");
            eprintln!("erro: execução: o processo filho terminou com status {code}");
            exit::CHILD_FAILED
        }
        Termination::Signaled {
            signal,
            core_dumped,
        } => {
            let core = if core_dumped { ", core gerado" } else { "" };
            let name = supervisor::signal_name(signal);
            println!("filho {pid}: encerrado por {name} ({signal}){core}");
            eprintln!("erro: execução: o processo filho foi encerrado por {name}");
            exit::CHILD_FAILED
        }
        Termination::TimedOut(limit) => {
            println!(
                "filho {pid}: encerrado após timeout de {:.1} s",
                limit.as_secs_f64()
            );
            eprintln!("erro: execução: o processo filho excedeu o timeout");
            exit::TIMEOUT
        }
    }
}

/// Filho: executa a chamada e relata por stdout/stderr.
pub(super) fn run_as_runner(args: &[String]) -> i32 {
    let [command, library, symbol, values @ ..] = args else {
        eprintln!("erro: runner: argumentos internos inválidos");
        return exit::USAGE;
    };
    if command != "call" {
        eprintln!("erro: runner: modo interno desconhecido `{command}`");
        return exit::USAGE;
    }
    let Ok(values) = values
        .iter()
        .map(|v| v.parse::<i64>())
        .collect::<Result<Vec<_>, _>>()
    else {
        eprintln!("erro: runner: argumento interno inválido");
        return exit::USAGE;
    };

    let mut stdout = std::io::stdout().lock();
    match runner::call(Path::new(library), symbol, &values, &mut stdout) {
        Ok(_) => exit::OK,
        Err(e) => {
            eprintln!("erro: {e}");
            e.exit_code()
        }
    }
}
