//! Conversão dos argumentos públicos do comando call.

use std::path::PathBuf;
use std::time::Duration;

use aether::execution::abi::MAX_ARGS;

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

pub(super) struct CallRequest {
    pub(super) timeout: Duration,
    pub(super) library: PathBuf,
    pub(super) symbol: String,
    pub(super) args: Vec<i64>,
}

pub(super) fn parse_call(args: &[String]) -> Result<CallRequest, String> {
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
    if values.len() > MAX_ARGS {
        return Err(format!(
            "{} argumentos; o recorte aceita de 0 a {}",
            values.len(),
            MAX_ARGS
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
