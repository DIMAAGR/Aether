//! Conversão dos argumentos públicos dos comandos `call` e `probe`.

use std::path::PathBuf;
use std::time::Duration;

use aether::execution::abi::MAX_ARGS;

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

/// O que o runner executa no processo filho.
pub(super) enum Target {
    /// `int64_t symbol(int64_t...)`.
    Call { symbol: String, args: Vec<i64> },
    /// `int32_t aether_probe(void)`.
    Probe,
}

pub(super) struct Request {
    pub(super) timeout: Duration,
    pub(super) library: PathBuf,
    pub(super) target: Target,
}

/// `call [--timeout <segundos>] <biblioteca.so> <símbolo> [inteiro...]`
pub(super) fn parse_call(args: &[String]) -> Result<Request, String> {
    let (timeout, rest) = parse_timeout(args)?;
    let [library, symbol, values @ ..] = rest else {
        return Err("informe a biblioteca e o símbolo".into());
    };
    if values.len() > MAX_ARGS {
        return Err(format!(
            "{} argumentos; o recorte aceita de 0 a {MAX_ARGS}",
            values.len()
        ));
    }
    let args = values
        .iter()
        .map(|v| {
            v.parse::<i64>()
                .map_err(|_| format!("argumento `{v}` não é um inteiro de 64 bits"))
        })
        .collect::<Result<_, _>>()?;
    Ok(Request {
        timeout,
        library: PathBuf::from(library),
        target: Target::Call {
            symbol: symbol.clone(),
            args,
        },
    })
}

/// `probe [--timeout <segundos>] <biblioteca.so | app.apk>`
pub(super) fn parse_probe(args: &[String]) -> Result<Request, String> {
    let (timeout, rest) = parse_timeout(args)?;
    let [library] = rest else {
        return Err("informe somente a biblioteca ou o APK do probe".into());
    };
    Ok(Request {
        timeout,
        library: PathBuf::from(library),
        target: Target::Probe,
    })
}

fn parse_timeout(args: &[String]) -> Result<(Duration, &[String]), String> {
    if args.first().map(String::as_str) != Some("--timeout") {
        return Ok((DEFAULT_TIMEOUT, args));
    }
    let value = args.get(1).ok_or("--timeout exige um valor")?;
    let seconds: f64 = value
        .parse()
        .ok()
        .filter(|s: &f64| s.is_finite() && *s > 0.0 && *s <= 3600.0)
        .ok_or_else(|| format!("timeout inválido `{value}`"))?;
    Ok((Duration::from_secs_f64(seconds), &args[2..]))
}
