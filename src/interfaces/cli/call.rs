//! Entrada dos comandos `call` e `probe` no pai e no runner.

use std::path::Path;

use aether::execution::abi::Invocation;
use aether::probe;
use aether::runner;
use aether::supervisor::{self, Termination};

use super::RUNNER_MODE;
use super::args::{Request, Target};
use super::exit;

/// Pai: inicia o runner como filho, repassa o relatório e traduz o término.
pub(super) fn supervise(request: &Request) -> i32 {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => {
            eprintln!("erro: host: executável atual: {e}");
            return exit::HOST;
        }
    };
    // O filho herda um caminho absoluto, porque roda com ambiente vazio.
    let library = std::path::absolute(&request.library).unwrap_or_else(|_| request.library.clone());
    let library = library.display().to_string();
    // Só uma das formas de argv chega ao supervisor. Ambas podem consumir
    // o caminho já convertido sem retirar o original do pedido.
    let child_args: Vec<String> = match &request.target {
        Target::Call { symbol, args } => [
            RUNNER_MODE.to_owned(),
            "call".to_owned(),
            library,
            symbol.clone(),
        ]
        .into_iter()
        .chain(args.iter().map(i64::to_string))
        .collect(),
        Target::Probe => vec![RUNNER_MODE.to_owned(), "probe".to_owned(), library],
    };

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
    let mut stdout = std::io::stdout().lock();
    let result = match args {
        [command, library] if command == "probe" => {
            return match probe::probe(Path::new(library), &mut stdout) {
                Ok(_) => exit::OK,
                Err(e) => {
                    eprintln!("erro: {e}");
                    exit::for_failure(e.class())
                }
            };
        }
        [command, library, symbol, values @ ..] if command == "call" => {
            let Ok(values) = values
                .iter()
                .map(|v| v.parse::<i64>())
                .collect::<Result<Vec<_>, _>>()
            else {
                eprintln!("erro: runner: argumento interno inválido");
                return exit::USAGE;
            };
            runner::call(
                Path::new(library),
                symbol,
                Invocation::Int64(&values),
                &mut stdout,
            )
        }
        _ => {
            eprintln!("erro: runner: argumentos internos inválidos");
            return exit::USAGE;
        }
    };
    match result {
        Ok(_) => exit::OK,
        Err(e) => {
            eprintln!("erro: {e}");
            exit::for_failure(e.class())
        }
    }
}
