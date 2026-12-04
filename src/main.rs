//! CLI do Aether: argumentação, composição e modo interno de runner.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use aether::runner::{self, exit};
use aether::supervisor::{self, Termination};

/// Argumento que coloca o executável no papel de runner (processo filho).
const RUNNER_MODE: &str = "__runner";
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

const USAGE: &str = "\
uso: aether call [--timeout <segundos>] <biblioteca.so> <símbolo> [inteiro...]

Valida a biblioteca ELF Android ARM64, mapeia seus segmentos com W^X e chama
<símbolo> em um processo filho como `int64_t f(int64_t...)`, com 0 a 2
argumentos.

Códigos de saída:
  0  retorno obtido
  2  uso incorreto
  3  entrada rejeitada antes da execução
  4  falha do host ao mapear ou verificar a memória
  5  processo filho encerrado de forma anormal
  6  processo filho encerrado por timeout";

struct CallRequest {
    timeout: Duration,
    library: PathBuf,
    symbol: String,
    args: Vec<i64>,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some(RUNNER_MODE) => run_as_runner(&args[1..]),
        Some("call") => match parse_call(&args[1..]) {
            Ok(request) => supervise(&request),
            Err(message) => usage_error(&message),
        },
        Some("-h" | "--help" | "help") => {
            println!("{USAGE}");
            exit::OK
        }
        Some("-V" | "--version") => {
            println!("aether {}", env!("CARGO_PKG_VERSION"));
            exit::OK
        }
        Some(other) => usage_error(&format!("comando desconhecido `{other}`")),
        None => usage_error("nenhum comando informado"),
    };
    ExitCode::from(code as u8)
}

fn usage_error(message: &str) -> i32 {
    eprintln!("erro: {message}\n\n{USAGE}");
    exit::USAGE
}

fn parse_call(args: &[String]) -> Result<CallRequest, String> {
    let mut timeout = DEFAULT_TIMEOUT;
    let mut rest = args;
    if rest.first().map(String::as_str) == Some("--timeout") {
        let value = rest.get(1).ok_or("--timeout exige um valor")?;
        let seconds: f64 = value
            .parse()
            .ok()
            .filter(|s: &f64| s.is_finite() && *s > 0.0 && *s <= 3600.0)
            .ok_or_else(|| format!("timeout inválido `{value}`"))?;
        timeout = Duration::from_secs_f64(seconds);
        rest = &rest[2..];
    }
    let [library, symbol, values @ ..] = rest else {
        return Err("informe a biblioteca e o símbolo".into());
    };
    if values.len() > aether::execution::loader::MAX_ARGS {
        return Err(format!(
            "{} argumentos; o recorte aceita de 0 a {}",
            values.len(),
            aether::execution::loader::MAX_ARGS
        ));
    }
    let args = values
        .iter()
        .map(|v| {
            v.parse::<i64>()
                .map_err(|_| format!("argumento `{v}` não é um inteiro de 64 bits"))
        })
        .collect::<Result<_, _>>()?;
    Ok(CallRequest {
        timeout,
        library: PathBuf::from(library),
        symbol: symbol.clone(),
        args,
    })
}

/// Pai: inicia o runner como filho, repassa o relatório e traduz o término.
fn supervise(request: &CallRequest) -> i32 {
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
fn run_as_runner(args: &[String]) -> i32 {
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
