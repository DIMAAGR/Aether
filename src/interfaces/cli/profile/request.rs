//! O Core recebe a intenção sem iniciar uma instalação, criar uma reserva
//! ou repetir o lançamento. A autoridade do destino permanece no runtime.

use super::options::ProfileOptions;
use crate::interfaces::cli::natural;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ProfileRequest {
    Lab(ProfileOptions),
    Core(CoreRequest),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CoreRequest {
    pub target: String,
    pub regime: Option<String>,
    pub mode: ProfileMode,
    pub focuses: Vec<String>,
    pub scope: Option<Scope>,
    pub min_duration_ns: Option<u64>,
    pub metrics: Vec<Metric>,
    pub format: Option<Format>,
    pub out_path: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProfileMode {
    Aggregate,
    Detailed,
    Trace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scope {
    Package,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Metric {
    Cpu,
    Waits,
    Alloc,
    Stacks,
    Gpu,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Format {
    Json,
    Html,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Lab,
    Core,
}

#[derive(Default)]
struct Extensions {
    source: Option<Source>,
    trace: bool,
    scope: Option<Scope>,
    min_duration_ns: Option<u64>,
    metrics: Vec<Metric>,
}

fn duration_ns(value: &str) -> Result<u64, String> {
    for (unit, factor) in [
        ("ns", 1),
        ("us", 1000),
        ("ms", 1_000_000),
        ("s", 1_000_000_000),
    ] {
        if let Some(raw) = value.strip_suffix(unit) {
            if raw.bytes().all(|b| b.is_ascii_digit()) {
                if let Some(ns) = raw.parse::<u64>().ok().and_then(|v| v.checked_mul(factor)) {
                    return Ok(ns);
                }
            }
            break;
        }
    }
    Err("expected a nonnegative integer duration in ns, us, ms or s".into())
}

fn is_extension(flag: &str) -> bool {
    matches!(
        flag,
        "--profile-source"
            | "--trace"
            | "--profile-scope"
            | "--profile-min-duration"
            | "--profile-metrics"
    )
}

impl Extensions {
    fn core_only(&self) -> bool {
        self.trace
            || self.scope.is_some()
            || self.min_duration_ns.is_some()
            || !self.metrics.is_empty()
    }

    fn source(&self) -> Source {
        self.source.unwrap_or(if self.core_only() {
            Source::Core
        } else {
            Source::Lab
        })
    }

    /// Alguns erros legados incluem valores literais da linha de comando.
    /// A solicitação do Core só expõe categorias estáticas ao usuário.
    fn parser_error(&self, legacy: String) -> String {
        match self.source() {
            Source::Lab => legacy,
            Source::Core => "invalid Core profile arguments; check target, focus, options and incompatible benchmark flags".into(),
        }
    }

    /// Extraia somente opções novas. O tradutor existente continua sendo a
    /// autoridade de cláusulas naturais, aliases e conflitos de benchmark.
    fn split(args: &[String]) -> Result<Option<(Self, Vec<String>)>, String> {
        let Some(first) = args.iter().position(|arg| is_extension(arg)) else {
            return Ok(None);
        };
        let mut ext = Self::default();
        let mut rest = Vec::with_capacity(args.len());
        rest.extend_from_slice(&args[..first]);
        let mut args = args[first..].iter();
        while let Some(arg) = args.next() {
            let flag = arg.as_str();
            if !is_extension(flag) {
                rest.push(arg.clone());
                continue;
            }
            let mut value = || {
                args.next()
                    .filter(|v| !v.starts_with('-') && !v.is_empty())
                    .map(String::as_str)
                    .ok_or_else(|| format!("missing value for {flag}"))
            };
            match flag {
                "--profile-source" if ext.source.is_none() => {
                    ext.source = Some(match value()? {
                        "lab" => Source::Lab,
                        "core" => Source::Core,
                        _ => return Err("expected --profile-source lab or core".into()),
                    });
                }
                "--trace" if !ext.trace => ext.trace = true,
                "--profile-scope" if ext.scope.is_none() => {
                    if value()? != "package" {
                        return Err("expected --profile-scope package".into());
                    }
                    ext.scope = Some(Scope::Package);
                }
                "--profile-min-duration" if ext.min_duration_ns.is_none() => {
                    ext.min_duration_ns = Some(duration_ns(value()?)?);
                }
                "--profile-metrics" if ext.metrics.is_empty() => {
                    for raw in value()?.split(',') {
                        let metric = match raw.trim() {
                            "cpu" => Metric::Cpu,
                            "waits" => Metric::Waits,
                            "alloc" => Metric::Alloc,
                            "stacks" => Metric::Stacks,
                            "gpu" => Metric::Gpu,
                            _ => return Err("expected cpu, waits, alloc, stacks or gpu".into()),
                        };
                        if !ext.metrics.contains(&metric) {
                            ext.metrics.push(metric);
                        }
                    }
                }
                _ => return Err(format!("duplicate {flag}")),
            }
        }
        Ok(Some((ext, rest)))
    }

    fn resolve(self, args: &[String]) -> Result<ProfileRequest, String> {
        let source = self.source();
        if self.core_only() && source == Source::Lab {
            return Err("Core profiling options are unavailable in the laboratory".into());
        }
        let opts = ProfileOptions::parse_base(args, source)
            .map_err(|error| self.parser_error(error))?
            .ok_or("missing --profile")?;
        if source == Source::Lab {
            return Ok(ProfileRequest::Lab(opts));
        }
        natural::validation::check_no_control("target", &opts.target)?;
        if let Some(path) = &opts.out_path {
            natural::validation::check_no_control("output path", path)?;
            if path.starts_with('-') {
                return Err("missing value for --out".into());
            }
        }
        if let Some(regime) = &opts.regime {
            if !natural::vocabulary::REGIMES
                .iter()
                .any(|(name, _)| name == regime)
            {
                return Err("unknown execution regime".into());
            }
        }
        let mode = match (opts.deep, self.trace) {
            (true, true) => return Err("choose either --deep or --trace".into()),
            (true, false) => ProfileMode::Detailed,
            (false, true) => ProfileMode::Trace,
            _ => ProfileMode::Aggregate,
        };
        Ok(ProfileRequest::Core(CoreRequest {
            target: opts.target,
            regime: opts.regime,
            mode,
            focuses: opts.focuses,
            scope: self.scope,
            min_duration_ns: self.min_duration_ns,
            metrics: self.metrics,
            format: if opts.export_html {
                Some(Format::Html)
            } else if opts.export_json {
                Some(Format::Json)
            } else {
                None
            },
            out_path: opts.out_path,
        }))
    }
}

pub(super) fn canonical(args: &[String]) -> Result<Option<ProfileRequest>, String> {
    let Some((ext, clean)) = Extensions::split(args)? else {
        return Ok(ProfileOptions::parse_base(args, Source::Lab)?.map(ProfileRequest::Lab));
    };
    ext.resolve(&clean).map(Some)
}

pub(crate) fn parse_profile_command(rest: &[String]) -> Result<ProfileRequest, String> {
    let (ext, clean) = Extensions::split(rest)?.unzip();
    let ext = ext.unwrap_or_default();
    let translated = natural::parse_profile_command(clean.as_deref().unwrap_or(rest))
        .map_err(|e| ext.parser_error(e))?;
    ext.resolve(&translated.argv[1..])
}

/// Recebe apenas a cauda de run, antes da tradução natural. Sem opções
/// novas o chamador preserva integralmente o caminho antigo.
pub(crate) fn parse_run_command(rest: &[String]) -> Result<Option<ProfileRequest>, String> {
    let Some((ext, mut command)) = Extensions::split(rest)? else {
        return Ok(None);
    };
    command.insert(0, "run".to_owned());
    let args = natural::translate(&command)
        .map_err(|e| ext.parser_error(e))?
        .map_or(command, |t| t.argv);
    ext.resolve(&args[1..]).map(Some)
}
