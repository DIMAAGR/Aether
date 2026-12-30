//! Keep the translated argument list and its provenance together until dispatch.
use super::natural::validation::{HOLD_SECONDS, PACKAGE_SOURCES};
use super::{bench, exit, installer, profile, release, usage_error};

pub(super) fn visual(action: &str, args: &[String], entry: std::io::Result<i64>, translated: bool) -> i32 {
    const HELP: &str = "aether resolve <nome|pacote|pasta.aet>, aether run <nome|pacote|pasta.aet|caminho.apk> [--env <nome> | --ephemeral] [--automation] [--no-evidence] [-l [--only err,warn,policy | -e]] [--hold segundos | --bench [--repeat N]] [--regime systemserver|hybrid|quickcore], aether open <nome|pacote|pasta.aet> [-l] [--hold segundos] [--regime systemserver|hybrid|quickcore] ou aether install [--yes | --check | --preflight | --prepare-stopped] <caminho.apk> ou aether install --verify <pacote>";
    let from_launcher = action == "open"
        && std::env::var(aether::launch_keys::LAUNCHER_CONTROL).as_deref() == Ok("1")
        && args
            .first()
            .is_some_and(|target| std::env::var(aether::launch_keys::LAUNCHER_PACKAGE).as_ref() == Ok(target));
    if from_launcher {
        println!("AETHER_BUILD {}", release::label(env!("CARGO_PKG_VERSION")));
    }
    let result = match (action, args) {
        ("resolve", [target]) => aether::activity::resolve_visual(target).map(|component| {
            println!("{component}");
            true
        }),
        ("install", [flag, apk]) if flag == "--preview" => installer::preview(std::path::Path::new(apk)),
        ("install", [flag, digest, apk]) if flag == "--confirmed" => aether::activity::install_confirmed(std::path::Path::new(apk), digest),
        ("install", [flag, apk]) if flag == "--check" => {
            aether::activity::check_visual_source(std::path::Path::new(apk)).map(|package| {
                println!("perfil visual reconhecido para {package}, sem concessão de execução");
                true
            })
        }
        ("install", [flag, apk]) if flag == "--preflight" => {
            return preflight(std::path::Path::new(apk));
        }
        ("install", [flag, package]) if flag == "--verify" => {
            aether::activity::verify_pending_app(package).map(|app| {
                println!("{} · identidade autenticada, origem de Settings e pré-requisitos de vínculo conferidos, admissão de execução pendente", app.package);
                true
            })
        }
        ("install", [flag, apk]) if flag == "--prepare-stopped" => {
            aether::activity::prepare_stopped(std::path::Path::new(apk))
        }
        ("install", [flag, apk]) if flag == "--yes" => {
            aether::activity::install_visual(std::path::Path::new(apk))
        }
        ("install", [apk]) if !apk.starts_with('-') => {
            installer::install(std::path::Path::new(apk))
        }
        ("install", args) => match parse_install_options(args) {
            Some((apk, options)) => {
                aether::activity::install_with_options(std::path::Path::new(apk), options)
            }
            None => return usage_error(HELP),
        },
        ("open", args) => match parse_launch(args) {
            Some(Launch {
                target,
                hold,
                logging,
                regime,
                bench: false,
                repeat: None,
                environment: None,
                automation: false,
            }) => aether::activity::open_or_show(target, hold, logging, regime),
            _ => return usage_error(HELP),
        },
        ("run", args) => {
            // An original run gets here only after parse_run_command found
            // no extension. Translation creates a new argv and can even
            // change a different verb (benchmark) into run.
            let request = if translated {
                profile::ProfileOptions::parse_run_args(args)
            } else {
                profile::ProfileOptions::parse_without_extensions(args)
            };
            match request {
                Ok(Some(opts)) => return run_profile_request(&opts),
                Ok(None) => {}
                Err(msg) => return usage_error(&msg),
            }
            // Strip optional `--json` / `--out <path>` when paired with `--bench`.
            let (bench_json, bench_out, filtered_args) = strip_bench_export(args);
            let Some(Launch {
                target,
                hold,
                logging,
                regime,
                bench,
                repeat,
                environment,
                automation,
            }) = parse_launch(&filtered_args)
            else {
                return usage_error(HELP);
            };
            if let Some(n) = repeat {
                if bench_json {
                    return usage_error("--json export currently supports single --bench runs (omit --repeat)");
                }
                bench::repeat(&filtered_args, n)
            } else if bench && bench_json {
                entry.and_then(|start| {
                    bench::single_json(start, target, logging, regime, bench_out)
                })
            } else if bench {
                entry.and_then(|start| bench::single(start, target, logging, regime))
            } else {
                match environment {
                    Some(environment) => Ok(environment),
                    None => aether::activity::Environment::implied(target),
                }
                .and_then(|environment| {
                    aether::activity::launch_in(target, environment, automation, hold, logging, regime)
                })
            }
        }
        _ => return usage_error(HELP),
    };
    if from_launcher && let Err(error) = &result {
        use std::io::Write;
        let message: String = error
            .to_string()
            .chars()
            .filter(|c| !c.is_control())
            .take(512)
            .collect();
        let mut out = std::io::stdout().lock();
        if matches!(aether::activity::has_app(&args[0]), Ok(false)) {
            let _ = writeln!(out, "AETHER_LAUNCH_ABSENT");
        }
        let _ = writeln!(out, "AETHER_LAUNCH_ERROR {message}");
    }
    match result {
        Ok(true) => exit::OK,
        Ok(false) => exit::CHILD_FAILED,
        Err(err) => {
            eprintln!("{action}: {err}");
            exit::REJECTED
        }
    }
}

fn strip_bench_export(args: &[String]) -> (bool, Option<&str>, std::borrow::Cow<'_, [String]>) {
    use std::borrow::Cow;
    if !args.iter().any(|a| a == "--bench") {
        return (false, None, Cow::Borrowed(args));
    }
    let mut json = false;
    let mut out_path = None;
    // parse_launch and repeat both read a single slice. Keep the original
    // strings whenever stripping export flags leaves one contiguous range.
    let mut rest = Cow::Borrowed(&args[..0]);
    let mut keep = |range: std::ops::Range<usize>| {
        let part = &args[range];
        if rest.is_empty() {
            rest = Cow::Borrowed(part);
        } else if !part.is_empty() {
            if let Cow::Borrowed(prefix) = rest {
                let mut joined = Vec::with_capacity(args.len() - 1);
                joined.extend_from_slice(prefix);
                rest = Cow::Owned(joined);
            }
            rest.to_mut().extend_from_slice(part);
        }
    };
    let mut start = 0;
    let mut i = 0usize;
    while i < args.len() {
        let skip = match args[i].as_str() {
            "--json" if !json => { json = true; 1 }
            "--out" if out_path.is_none() && i + 1 < args.len() => {
                out_path = Some(args[i + 1].as_str());
                2
            }
            _ => { i += 1; continue; }
        };
        keep(start..i);
        i += skip;
        start = i;
    }
    keep(start..args.len());
    (json, out_path, rest)
}

fn preflight(path: &std::path::Path) -> i32 {
    let report = match aether::admission_check::preflight(path) {
        Ok(report) => report,
        Err((class, error)) => {
            eprintln!("preflight: {error}");
            return exit::for_failure(class);
        }
    };
    let manifest = &report.inventory.manifest;
    println!("pacote: {:?}", manifest.package);
    println!("launcher: {:?}", manifest.launcher_activity.as_deref());
    println!(
        "API=35 scheme={} SHA256={}",
        report.signature.scheme, report.signature.sha256
    );
    for signer in &report.signature.signers {
        println!("signer={signer}");
    }
    for (certificate, _) in &report.signature.lineage {
        println!("lineage={certificate}");
    }
    println!(
        "registro de admissão: {}",
        if report.registered {
            "reconhecido"
        } else {
            "pendente"
        }
    );
    println!("preflight estático autenticado, sem concessão de execução");
    for reason in &report.incompatibilities {
        println!("incompatível: {reason}");
    }
    if report.incompatibilities.is_empty() {
        println!("perfil visual estático: compatível");
        exit::OK
    } else {
        println!("perfil visual estático: incompatível");
        exit::REJECTED
    }
}

pub(super) struct Launch<'a> {
    target: &'a str,
    hold: u16,
    pub(super) logging: aether::activity::LaunchLogs,
    pub(super) regime: aether::activity::Regime,
    pub(super) bench: bool,
    pub(super) repeat: Option<u16>,
    environment: Option<aether::activity::Environment<'a>>,
    automation: bool,
}

pub(super) fn parse_launch(mut args: &[String]) -> Option<Launch<'_>> {
    let mut discard = false;
    let (mut bench, mut repeat) = (false, None);
    use aether::activity::{Environment, LaunchLogs, Regime};
    let (mut environment, mut automation) = (None, false);
    let (mut target, mut hold, mut log, mut filter) = (None, 0, false, None);
    let mut regime = None;
    while !args.is_empty() {
        match args {
            [flag, rest @ ..]
                if matches!(flag.as_str(), "--no-evidence" | "--no-evidences") && !discard =>
            {
                discard = true;
                args = rest
            }
            [flag, rest @ ..] if flag == "-l" && !log => {
                log = true;
                args = rest
            }
            [flag, rest @ ..] if flag == "-e" && filter.is_none() => {
                filter = Some("err");
                args = rest
            }
            [flag, kind, rest @ ..] if flag == "--only" && filter.is_none() => {
                filter = Some(kind.as_str());
                args = rest
            }
            [flag, rest @ ..] if flag == "--bench" && !bench => {
                bench = true;
                args = rest
            }
            [flag, value, rest @ ..] if flag == "--repeat" && repeat.is_none() => {
                repeat = Some(value.parse().ok().filter(|&n| n > 0)?);
                args = rest
            }
            [flag, value, rest @ ..] if flag == "--regime" && regime.is_none() => {
                regime = Some(Regime::parse(value)?);
                args = rest
            }
            [flag, name, rest @ ..] if flag == "--env" && environment.is_none() => {
                environment = Some(Environment::Named(name));
                args = rest
            }
            [flag, rest @ ..] if flag == "--automation" && !automation => {
                automation = true;
                args = rest
            }
            [flag, rest @ ..] if flag == "--ephemeral" && environment.is_none() => {
                environment = Some(Environment::Disposable);
                args = rest
            }
            [flag, value, rest @ ..] if flag == "--hold" && hold == 0 => {
                hold = value.parse().ok().filter(|n| HOLD_SECONDS.contains(n))?;
                args = rest
            }
            [value, rest @ ..] if !value.starts_with('-') && target.is_none() => {
                target = Some(value.as_str());
                args = rest
            }
            _ => return None,
        }
    }
    let mode = match (log, filter) {
        (true, Some(categories)) => {
            let (mut err, mut warn, mut policy) = (false, false, false);
            for key in categories.split(',').map(str::trim) {
                match key {
                    "err" | "error" => err = true,
                    "warn" | "warning" => warn = true,
                    "policy" | "policies" | "policys" => policy = true,
                    _ => return None,
                }
            }
            if discard {
                LaunchLogs::TerminalOnly { err, warn, policy }
            } else {
                LaunchLogs::Only { err, warn, policy }
            }
        }
        (true, None) if discard => LaunchLogs::Terminal,
        (true, None) => LaunchLogs::Full,
        // An interactive Off is eligible for a reserved capture. An explicit
        // veto selects no terminal categories and leaves that reservation for
        // the next opening. Benchmarks already bypass discovery in the Core.
        (false, None) if discard && !bench => LaunchLogs::TerminalOnly {
            err: false,
            warn: false,
            policy: false,
        },
        (false, None) => LaunchLogs::Off,
        _ => return None,
    };
    // A benchmark measures the installed app, prepared before the first run.
    if (bench && (hold != 0 || environment.is_some() || automation)) || (!bench && repeat.is_some())
    {
        return None;
    }
    Some(Launch {
        target: target?,
        hold,
        logging: mode,
        regime: regime.unwrap_or_else(default_launch_regime),
        bench,
        repeat,
        environment,
        automation,
    })
}

fn default_launch_regime() -> aether::activity::Regime {
    use aether::activity::Regime;
    if cfg!(feature = "bundled-runtime") {
        Regime::QuickCore
    } else {
        Regime::default()
    }
}

pub(super) fn run_profile_request(request: &profile::ProfileRequest) -> i32 {
    #[cfg(feature = "telemetry")]
    { profile::launch(request, default_launch_regime()) }
    #[cfg(not(feature = "telemetry"))]
    { profile::run_profile(request) }
}

pub(super) fn parse_install_options(args: &[String]) -> Option<(&str, aether::activity::InstallOptions)> {
    use aether::activity::{InstallOptions, ManifestInstallSource};
    let mut options = InstallOptions::default();
    let mut yes = false;
    // Keep borrowed values through validation, including refusals late in argv.
    let mut installer = None;
    let mut confirmed = None;
    let mut package_source: Option<i32> = None;
    let mut apk: Option<&str> = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--yes" => yes = true,
            "--update" => options.allow_update = true,
            "--confirmed" => {
                let digest = iter.next()?;
                if confirmed.replace(digest).is_some() {
                    return None;
                }
            }
            "--installer" => {
                let pkg = iter.next()?;
                if installer.replace(pkg).is_some() {
                    return None;
                }
            }
            "--package-source" => {
                let v: i32 = iter.next()?.parse().ok()?;
                if !PACKAGE_SOURCES.contains(&v) || package_source.replace(v).is_some() {
                    return None;
                }
            }
            flag if flag.starts_with('-') => return None,
            path => {
                if apk.replace(path).is_some() {
                    return None;
                }
            }
        }
    }
    let apk = apk?;
    if !yes && confirmed.is_none() {
        return None;
    }
    options.confirmed = confirmed.cloned();
    if installer.is_some() || package_source.is_some() {
        let installer = installer.cloned();
        options.install_source = Some(ManifestInstallSource {
            initiating: installer.clone(),
            originating: None,
            installing: installer.clone(),
            update_owner: installer,
            package_source: package_source.unwrap_or(2), // PACKAGE_SOURCE_STORE
        });
    }
    Some((apk, options))
}
