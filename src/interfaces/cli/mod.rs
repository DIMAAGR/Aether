//! Despacho, ajuda e resultados da interface de linha de comando.

use std::process::ExitCode;

#[cfg(feature = "keystore")]
mod apps;
mod args;
#[cfg(feature = "keystore")]
mod bench;
mod call;
mod completion;
mod doctor;
#[cfg(feature = "keystore")]
mod environments;
mod exit;
#[cfg(feature = "keystore")]
mod gapps;
mod inspect;
#[cfg(feature = "keystore")]
mod installer;
mod natural;
#[cfg(feature = "keystore")]
mod permissions;
#[cfg(feature = "keystore")]
mod profile;
#[path = "../../release.rs"]
mod release;

/// Argumento que coloca o executável no papel de runner (processo filho).
const RUNNER_MODE: &str = "__runner";
const USAGE: &str = "\
uso: aether call [--timeout <segundos>] <biblioteca.so> <símbolo> [inteiro...]
     aether probe [--timeout <segundos>] <biblioteca.so | app.apk>
     aether inspect [--signature] <app.apk>
     aether inspect <pasta.aet>
     aether doctor <app.apk>
     aether list <apps|installed> [--json] (build keystore)
     aether display zoom [100|125|150|200] (build keystore)
     aether display graphics [legacy|zephyr] (build keystore)
     aether list permissions [--json [--icons]] (build keystore)
     aether permission <allow|deny|reset> <pacote> <permissão...> (build keystore)
     aether resolve <nome|pacote|pasta.aet> (build keystore)
     aether install [--yes] <caminho.apk> (build keystore)
     aether install [--check | --preflight | --prepare-stopped] <caminho.apk> (build keystore)
     aether install --verify <pacote> (build keystore)
     aether gapps inspect [--json] <distribuição.zip> (build keystore)
     aether uninstall [--yes | --preview] <pacote> (build keystore)
     aether reset [--yes | --preview] <pacote> (build keystore)
     aether run <nome|pacote|pasta.aet|caminho.apk> [--env <nome> | --ephemeral] [--automation] [--no-evidence] [-l [--only err,warn,policy | -e]] [--hold <segundos> | --bench [--repeat N]] [--regime systemserver|hybrid|quickcore] (build keystore)
     aether open <nome|pacote|pasta.aet> [-l] [--hold <segundos>] [--regime systemserver|hybrid|quickcore] (build keystore)
     aether stop <nome|pacote> [--env <nome>] (build keystore)
     aether policy <install|run|debug> [--env <nome> | --ephemeral] [--automation] [--tool <sha256>] <caminho.apk> (build keystore)
     aether env list [--json] (build keystore)
     aether env reset [--yes] <nome> (build keystore)
     aether dashboard [--compact|--inline] [--run <id>] [--tab <aba>]
     aether task <start|progress|finish> AET-NNN [--stage etapa] [--message texto]
     aether test graphics [--hold <segundos>]
     aether test m06 [--list] [--only <caso> ...]
     aether test visual [--early-close | --pair [--lose-guest]] <ambientes...>
     aether test corpus [--resume <lote>] [nome-ou-pacote...]
     aether test signatures
     aether test [--watch] [local|host|custody|baseline|reset|sandbox|pair|graphics|visual-install ...]

Valida a biblioteca ELF Android ARM64, mapeia seus segmentos com W^X e chama
uma função exportada em um processo filho.

  call   chama <símbolo> como `int64_t f(int64_t...)`, com 0 a 2 argumentos
  probe  executa o Native Probe: `int32_t aether_probe(void)`, da biblioteca
         ou de lib/arm64-v8a/libprobe.so dentro do APK

`inspect` lista pacote, Activity inicial, DEX e bibliotecas nativas do APK sem
executar nada. Em uma pasta .aet, confere o manifest, os caminhos e o hash.
`doctor` verifica as condições estáticas do APK e aponta as etapas que
precisam de evidência de execução.

Códigos de saída:
  0  retorno obtido
  2  uso incorreto
  3  entrada rejeitada antes da execução
  4  falha do host
  5  processo filho encerrado de forma anormal
  6  processo filho encerrado por timeout
  7  resultado indeterminado (doctor, inspect de .aet)";

pub(crate) fn run(#[cfg(feature = "keystore")] entry: std::io::Result<i64>) -> ExitCode {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    // Fast paths that bypass natural translation completely. Only the
    // original argv shares this verb. Translation may replace it below.
    let verb = raw_args.first().map(String::as_str);
    if verb == Some(RUNNER_MODE) {
        return ExitCode::from(call::run_as_runner(&raw_args[1..]) as u8);
    }
    if verb == Some("__complete") {
        return ExitCode::from(completion::complete_command(&raw_args[1..]) as u8);
    }
    if verb == Some("completion") {
        return ExitCode::from(completion::run(&raw_args[1..]) as u8);
    }
    if verb == Some("explain") {
        return ExitCode::from(match natural::explain(&raw_args[1..]) {
            Ok(text) => { print!("{text}"); exit::OK }
            Err(msg) => usage_error(&msg),
        } as u8);
    }
    #[cfg(all(feature = "keystore", feature = "telemetry"))]
    if verb == Some("profile-next") {
        return ExitCode::from(profile::run_next(&raw_args[1..]) as u8);
    }
    #[cfg(feature = "keystore")]
    if matches!(verb, Some("profile" | "run")) {
        // Consume only the profile extensions here, before the natural parser
        // can mistake them for unsupported options. Other runs keep their path.
        let request = if verb == Some("profile") {
            profile::parse_profile_command(&raw_args[1..]).map(Some)
        } else {
            profile::parse_run_command(&raw_args[1..])
        };
        match request {
            Ok(Some(opts)) => return ExitCode::from(run_profile_request(&opts) as u8),
            Ok(None) => {}
            Err(msg) => return ExitCode::from(usage_error(&msg) as u8),
        }
    }
    if matches!(verb, Some("-h" | "--help" | "help")) {
        if let Some(topic) = raw_args.get(1).map(String::as_str) {
            if let Some(text) = natural::examples::topic(Some(topic)) {
                println!("{text}");
                return ExitCode::from(exit::OK as u8);
            }
        }
        println!("{USAGE}\n\n{}", natural::examples::NATURAL_OVERVIEW);
        #[cfg(all(feature = "keystore", feature = "telemetry"))]
        println!("{}", profile::NEXT_USAGE);
        #[cfg(feature = "keystore")]
        println!(
            "\nperfil experimental: aether activity <install|open> <ambiente> <activity-probe.apk>"
        );
        return ExitCode::from(exit::OK as u8);
    }
    #[cfg(feature = "keystore")]
    let mut translated = false;
    let args: Vec<String> = match natural::translate(&raw_args) {
        Ok(Some(t)) => {
            #[cfg(feature = "keystore")]
            {
                translated = true;
            }
            t.argv
        }
        Ok(None) => raw_args,
        Err(msg) => return ExitCode::from(usage_error(&msg) as u8),
    };
    let code = match args.first().map(String::as_str) {
        Some(RUNNER_MODE) => call::run_as_runner(&args[1..]),
        Some("dashboard" | "task") => {
            use std::os::unix::process::CommandExt;
            #[cfg(feature = "bundled-runtime")]
            let dashboard = std::path::PathBuf::from("/Applications/Aether/aether-dashboard");
            #[cfg(not(feature = "bundled-runtime"))]
            let dashboard = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("target/release/aether-dashboard");
            let mut command = std::process::Command::new(dashboard);
            #[cfg(not(feature = "bundled-runtime"))]
            command.current_dir(env!("CARGO_MANIFEST_DIR"));
            let error = command
                .env("AETHER_CLI_VERSION", env!("CARGO_PKG_VERSION"))
                .args(&args)
                .exec();
            eprintln!(
                "dashboard: {error}. Compile com cargo build --release --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target"
            );
            4
        }
        #[cfg(feature = "bundled-runtime")]
        Some("test") => usage_error("aether test requer a versão de desenvolvimento"),
        #[cfg(not(feature = "bundled-runtime"))]
        Some("test") => {
            use std::os::unix::process::CommandExt;
            // Match the development runner to the checkout that built this binary.
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
            let (entry, rest) = match args.get(1).map(String::as_str) {
                Some("m06") => ("m06_suite.py", &args[2..]),
                Some("visual") => ("visual_cohort.py", &args[2..]),
                Some("corpus") => ("compat_campaign.py", &args[2..]),
                Some("signatures") if args.len() == 2 => ("signature_campaign.py", &args[2..]),
                _ => ("m05_suite.py", &args[1..]),
            };
            let error = std::process::Command::new("python3")
                .current_dir(root)
                .arg("-u")
                .arg(root.join("tests/differential").join(entry))
                .args(rest)
                .exec();
            eprintln!("executor de testes: {error}");
            4
        }
        Some("call") => match args::parse_call(&args[1..]) {
            Ok(request) => call::supervise(&request),
            Err(message) => usage_error(&message),
        },
        #[cfg(feature = "keystore")]
        Some("list") => match args.get(1).map(String::as_str) {
            Some("apps") => apps::run(&args[2..]),
            Some("installed") => apps::installed(&args[2..]),
            Some("permissions") => permissions::list(&args[2..]),
            _ => usage_error("aether list <apps|installed|permissions> [--json]"),
        },
        #[cfg(feature = "keystore")]
        Some("permission") => permissions::decide(&args[1..]),
        #[cfg(feature = "keystore")]
        Some("display") => display_command(&args[1..]),
        #[cfg(feature = "keystore")]
        Some("microg") => microg_command(&args[1..]),
        #[cfg(feature = "keystore")]
        Some("gapps") => gapps::run(&args[1..]),
        #[cfg(feature = "keystore")]
        Some("accounts") => accounts_command(&args[1..]),
        #[cfg(feature = "keystore")]
        Some("uninstall") => installer::lose(installer::Loss::Uninstall, &args[1..]),
        #[cfg(feature = "keystore")]
        Some("reset") => installer::lose(installer::Loss::Reset, &args[1..]),
        #[cfg(feature = "keystore")]
        Some("stop") => match &args[1..] {
            [target] if !target.starts_with('-') => environments::stop(target, None),
            [target, flag, name] if !target.starts_with('-') && flag == "--env" => {
                environments::stop(target, Some(name))
            }
            _ => usage_error("aether stop <nome|pacote> [--env <nome>]"),
        },
        #[cfg(feature = "keystore")]
        Some("policy") => match environments::parse_review(&args[1..]) {
            Some(request) => environments::review(&request),
            None => usage_error(environments::REVIEW),
        },
        #[cfg(feature = "keystore")]
        Some("env") => match &args[1..] {
            [action] if action == "list" => environments::list(),
            [action, flag] if action == "list" && flag == "--json" => environments::list_json(),
            [action, name] if action == "reset" && !name.starts_with('-') => {
                environments::reset(name, false)
            }
            [action, flag, name] if action == "reset" && flag == "--yes" => {
                environments::reset(name, true)
            }
            _ => usage_error("aether env list [--json] ou aether env reset [--yes] <nome>"),
        },
        #[cfg(feature = "keystore")]
        Some("run" | "open" | "install" | "resolve") => {
            visual(&args[0], &args[1..], entry, translated)
        }
        #[cfg(feature = "keystore")]
        Some("activity") => match &args[1..] {
            [action, environment, apk, options @ ..]
                if matches!(action.as_str(), "install" | "open" | "preview" | "run")
                    && (options.is_empty() || action == "run") =>
            {
                let path = std::path::Path::new(apk);
                let result = if action == "run" {
                    let hold = match options {
                        [] => 0,
                        [flag, seconds] if flag == "--hold" => match seconds.parse::<u16>() {
                            Ok(value @ 1..=300) => value,
                            _ => {
                                return ExitCode::from(
                                    usage_error("use --hold de 1 a 300 segundos") as u8,
                                );
                            }
                        },
                        _ => {
                            return ExitCode::from(usage_error(
                                "aether activity run <ambiente> <apk> [--hold segundos]",
                            ) as u8);
                        }
                    };
                    aether::activity::window(environment, path, hold)
                } else if action == "preview" {
                    aether::activity::preview(environment, path)
                } else {
                    aether::activity::run(environment, path, action == "install")
                };
                match result {
                    Ok(true) => exit::OK,
                    Ok(false) => exit::CHILD_FAILED,
                    Err(error) => {
                        eprintln!("activity: {error}");
                        exit::REJECTED
                    }
                }
            }
            _ => usage_error(
                "aether activity <install|open> <ambiente> <activity-probe.apk> ou aether activity <preview|run> <ambiente> <hello.apk|counter.apk|input.apk|layout.apk>",
            ),
        },
        Some("inspect") => match &args[1..] {
            [flag, apk] if flag == "--signature" => {
                inspect::signature::run(std::path::Path::new(apk))
            }
            [apk] => inspect::run(std::path::Path::new(apk)),
            _ => usage_error("informe somente o APK ou a pasta .aet"),
        },
        Some("doctor") => match &args[1..] {
            [apk] => doctor::run(std::path::Path::new(apk)),
            _ => usage_error("informe somente o APK"),
        },
        Some("probe") => match args::parse_probe(&args[1..]) {
            Ok(request) => call::supervise(&request),
            Err(message) => usage_error(&message),
        },
        Some("-h" | "--help" | "help") => {
            println!("{USAGE}\n\n{}", natural::examples::NATURAL_OVERVIEW);
            #[cfg(feature = "keystore")]
            println!(
                "perfil experimental: aether activity <install|open> <ambiente> <activity-probe.apk>"
            );
            exit::OK
        }
        Some("-V" | "--version") => {
            println!("aether {}", release::label(env!("CARGO_PKG_VERSION")));
            exit::OK
        }
        Some(other) => {
            let verbs: Vec<&str> = natural::vocabulary::TOP_VERBS.iter().map(|(v, _)| *v).collect();
            usage_error(&natural::suggestions::format_suggestion(other, &verbs, ""))
        }
        None => usage_error("nenhum comando informado"),
    };
    ExitCode::from(code as u8)
}

fn usage_error(message: &str) -> i32 {
    eprintln!("erro: {message}\n\n{USAGE}");
    exit::USAGE
}

#[cfg(feature = "keystore")]
fn visual(action: &str, args: &[String], entry: std::io::Result<i64>, translated: bool) -> i32 {
    const HELP: &str = "aether resolve <nome|pacote|pasta.aet>, aether run <nome|pacote|pasta.aet|caminho.apk> [--env <nome> | --ephemeral] [--automation] [--no-evidence] [-l [--only err,warn,policy | -e]] [--hold segundos | --bench [--repeat N]] [--regime systemserver|hybrid|quickcore], aether open <nome|pacote|pasta.aet> [-l] [--hold segundos] [--regime systemserver|hybrid|quickcore] ou aether install [--yes | --check | --preflight | --prepare-stopped] <caminho.apk> ou aether install --verify <pacote>";
    let from_launcher = action == "open"
        && std::env::var("AETHER_LAUNCHER_CONTROL").as_deref() == Ok("1")
        && args
            .first()
            .is_some_and(|target| std::env::var("AETHER_LAUNCHER_PACKAGE").as_ref() == Ok(target));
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

#[cfg(feature = "keystore")]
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

#[cfg(feature = "keystore")]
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

#[cfg(feature = "keystore")]
struct Launch<'a> {
    target: &'a str,
    hold: u16,
    logging: aether::activity::LaunchLogs,
    regime: aether::activity::Regime,
    bench: bool,
    repeat: Option<u16>,
    environment: Option<aether::activity::Environment<'a>>,
    automation: bool,
}

#[cfg(feature = "keystore")]
fn parse_launch(mut args: &[String]) -> Option<Launch<'_>> {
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
                hold = value.parse().ok().filter(|n| (1..=300).contains(n))?;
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

#[cfg(feature = "keystore")]
fn default_launch_regime() -> aether::activity::Regime {
    use aether::activity::Regime;
    if cfg!(feature = "bundled-runtime") {
        Regime::QuickCore
    } else {
        Regime::default()
    }
}

#[cfg(feature = "keystore")]
fn run_profile_request(request: &profile::ProfileRequest) -> i32 {
    #[cfg(feature = "telemetry")]
    { profile::launch(request, default_launch_regime()) }
    #[cfg(not(feature = "telemetry"))]
    { profile::run_profile(request) }
}

#[cfg(all(test, feature = "keystore"))]
#[test]
fn launch_logging_is_opt_in() {
    use aether::activity::LaunchLogs;
    let mode = |s: &str| {
        parse_launch(&s.split_whitespace().map(String::from).collect::<Vec<_>>())
            .map(|run| run.logging)
    };
    for regime in ["systemserver", "hybrid", "quickcore"] {
        assert_eq!(
            mode(&format!(
                "counter --no-evidence --bench --repeat 3 --regime {regime}"
            )),
            Some(LaunchLogs::Off)
        );
        assert_eq!(
            mode(&format!("--no-evidences counter -l --regime {regime}")),
            Some(LaunchLogs::Terminal)
        );
    }
    assert_eq!(
        mode("counter -l -e --no-evidence"),
        Some(LaunchLogs::TerminalOnly {
            err: true,
            warn: false,
            policy: false
        })
    );
    assert_eq!(mode("counter --no-evidence --no-evidences"), None);
    assert_eq!(mode("counter --no-evidence --only err"), None);
    assert_eq!(mode("counter"), Some(LaunchLogs::Off));
    assert_eq!(mode("-l counter --hold 4"), Some(LaunchLogs::Full));
    for args in ["-l --only err counter", "counter --hold 4 -l -e"] {
        assert_eq!(
            mode(args),
            Some(LaunchLogs::Only {
                err: true,
                warn: false,
                policy: false
            })
        )
    }
    assert_eq!(
        mode("counter -l --only err,warn,policys"),
        Some(LaunchLogs::Only {
            err: true,
            warn: true,
            policy: true
        })
    );
    for args in [
        "counter -l --only warn,",
        "counter -e",
        "counter -l -o err",
        "counter --only err",
        "counter -l --only debug",
        "counter -l -l",
        "counter --hold 0",
    ] {
        assert_eq!(mode(args), None)
    }
}

#[cfg(feature = "keystore")]
fn display_command(args: &[String]) -> i32 {
    let usage = "aether display <zoom [100|125|150|200] | graphics [legacy|zephyr] | window [16:9|9:16 | size PACKAGE | reset PACKAGE]>";
    match args {
        [verb] if verb == "zoom" => match aether::display::zoom() {
            Ok(percent) => { println!("{percent}"); 0 }
            Err(err) => { eprintln!("display zoom: {err}"); 1 }
        },
        [verb, value] if verb == "zoom" => {
            let Some(percent) = value.parse().ok().filter(|n| aether::display::ZOOM_LEVELS.contains(n)) else {
                return usage_error(usage);
            };
            match aether::display::set_zoom(percent) {
                Ok(()) => { println!("{percent}"); 0 }
                Err(err) => { eprintln!("display zoom: {err}"); 1 }
            }
        }
        [verb] if verb == "graphics" => match aether::display::graphics_engine() {
            Ok(engine) => { println!("{}", engine.as_str()); 0 }
            Err(err) => { eprintln!("display graphics: {err}"); 1 }
        },
        [verb, value] if verb == "graphics" => {
            let Some(engine) = aether::display::GraphicsEngine::parse(value) else {
                return usage_error(usage);
            };
            match aether::display::set_graphics_engine(engine) {
                Ok(()) => { println!("{}", engine.as_str()); 0 }
                Err(err) => { eprintln!("display graphics: {err}"); 1 }
            }
        }
        [verb] if verb == "window" => match aether::display::window_shape() {
            Ok(shape) => { println!("{}", shape.as_str()); 0 }
            Err(err) => { eprintln!("display window: {err}"); 1 }
        },
        [verb, op, package] if verb == "window" && op == "size" => match aether::activity::window_size(package) {
            Ok(Some([width, height])) => { println!("{width}x{height}"); 0 }
            Ok(None) => { println!("initial"); 0 }
            Err(err) => { eprintln!("display window: {package}: {err}"); 1 }
        },
        [verb, op, package] if verb == "window" && op == "reset" => match aether::activity::reset_window_size(package) {
            Ok(()) => { println!("initial"); 0 }
            Err(err) => { eprintln!("display window: {package}: {err}"); 1 }
        },
        [verb, value] if verb == "window" => {
            let Some(shape) = aether::display::WindowShape::parse(value) else {
                return usage_error(usage);
            };
            match aether::display::set_window_shape(shape) {
                Ok(()) => { println!("{}", shape.as_str()); 0 }
                Err(err) => { eprintln!("display window: {err}"); 1 }
            }
        }
        _ => usage_error(usage),
    }
}

#[cfg(feature = "keystore")]
fn microg_command(args: &[String]) -> i32 {
    use aether::android::package::microg;
    let Some(home) = std::env::home_dir().filter(|p| p.is_absolute()) else {
        eprintln!("microg: HOME indisponível");
        return 4;
    };
    match args {
        [] | [_] if args.first().is_none_or(|verb| verb == "status") => {
            let enabled = microg::load_enabled(&home);
            println!(
                "microG assinatura (ADR 104): {}",
                if enabled { "ativado" } else { "desativado (padrão)" }
            );
            println!("pacotes: {}, {}", microg::GMS_PACKAGE, microg::COMPANION_PACKAGE);
            println!("SHA-256 microG oficial: {}", microg::MICROG_SIGNER_SHA256);
            println!("SHA-256 Google: {}", microg::GOOGLE_SIGNER_SHA256);
            0
        }
        [verb] if verb == "enable" => {
            eprintln!("{}", microg::WARNING_PT_BR);
            eprintln!("\nPara confirmar conscientemente, execute:");
            eprintln!("  aether microg enable --accept-warning");
            2
        }
        [verb, flag] if verb == "enable" && flag == "--accept-warning" => {
            println!("{}", microg::WARNING_PT_BR);
            match microg::save_enabled(&home, true) {
                Ok(()) => {
                    println!("microG assinatura (ADR 104): ativado.");
                    0
                }
                Err(e) => {
                    eprintln!("microg: falha ao salvar configuração: {e}");
                    4
                }
            }
        }
        [verb] if verb == "disable" => match microg::save_enabled(&home, false) {
            Ok(()) => {
                println!("microG assinatura (ADR 104): desativado.");
                0
            }
            Err(e) => {
                eprintln!("microg: falha ao salvar configuração: {e}");
                4
            }
        },
        _ => usage_error("aether microg <status | enable --accept-warning | disable>"),
    }
}

#[cfg(feature = "keystore")]
fn accounts_command(args: &[String]) -> i32 {
    use aether::android::accounts;
    let Some(home) = std::env::home_dir().filter(|p| p.is_absolute()) else {
        eprintln!("accounts: HOME indisponível");
        return 4;
    };
    match args {
        [] | [_] if args.first().is_none_or(|verb| verb == "list") => {
            let list = match accounts::list_public(&home) {
                Ok(list) => list,
                Err(e) => {
                    eprintln!("accounts: falha ao ler as contas: {e}");
                    return 4;
                }
            };
            if list.is_empty() {
                println!("nenhuma conta registrada");
            } else {
                for a in list {
                    println!("{}\t{}\t{}", a.account_type, a.name, a.owner_package);
                }
            }
            0
        }
        [verb, flag] if verb == "list" && flag == "--json" => {
            let list = match accounts::list_public(&home) {
                Ok(list) => list,
                Err(e) => {
                    eprintln!("accounts: falha ao ler as contas: {e}");
                    return 4;
                }
            };
            for a in list {
                println!(
                    "{{\"type\":{},\"name\":{},\"owner\":{}}}",
                    apps::quoted(&a.account_type),
                    apps::quoted(&a.name),
                    apps::quoted(&a.owner_package)
                );
            }
            0
        }
        [verb, account_type, name] if verb == "remove" => {
            match accounts::remove_account(&home, account_type, name) {
                Ok(true) => {
                    println!("conta removida: {account_type} / {name}");
                    0
                }
                Ok(false) => {
                    eprintln!("conta não encontrada: {account_type} / {name}");
                    3
                }
                Err(e) => {
                    eprintln!("accounts: falha ao remover conta: {e}");
                    4
                }
            }
        }
        [verb, rest @ ..]
            if verb == "allowed"
                && (rest.is_empty() || matches!(rest, [flag] if flag == "--json")) =>
        match accounts::list_token_grants(&home) {
            Ok(grants) => {
                let json = !rest.is_empty();
                if grants.is_empty() && !json {
                    println!("nenhum app com acesso a contas de outro");
                }
                for grant in grants {
                    if json {
                        println!(
                            "{{\"type\":{},\"name\":{},\"package\":{},\"token\":{}}}",
                            apps::quoted(&grant.account_type),
                            apps::quoted(&grant.name),
                            apps::quoted(&grant.package),
                            apps::quoted(&grant.token_type)
                        );
                        continue;
                    }
                    println!(
                        "{}\t{}\t{}\t{}",
                        grant.account_type, grant.name, grant.package, grant.token_type
                    );
                }
                0
            }
            Err(e) => {
                eprintln!("accounts: falha ao ler as contas: {e}");
                4
            }
        },
        [verb, account_type, name, package] if matches!(verb.as_str(), "show" | "hide") => {
            let shown = verb == "show";
            match accounts::set_shown(&home, account_type, name, package, shown) {
                Ok(Some(())) if shown => {
                    println!("{package} agora vê a conta {account_type} / {name}");
                    0
                }
                Ok(Some(())) => {
                    println!("{package} não vê mais a conta {account_type} / {name}");
                    0
                }
                Ok(None) => {
                    eprintln!("conta não encontrada: {account_type} / {name}");
                    3
                }
                Err(e) => {
                    eprintln!("accounts: não foi possível mudar quem vê a conta: {e}");
                    4
                }
            }
        }
        [verb, account_type, name, package] if verb == "revoke" => {
            match accounts::revoke_tokens(&home, account_type, name, package) {
                Ok(0) => {
                    eprintln!("{package} não tem acesso à conta {account_type} / {name}");
                    3
                }
                Ok(_) => {
                    println!("acesso retirado: {package} à conta {account_type} / {name}");
                    0
                }
                Err(e) => {
                    eprintln!("accounts: falha ao retirar o acesso: {e}");
                    4
                }
            }
        }
        _ => usage_error(
            "aether accounts <list [--json] | remove <tipo> <nome> | show <tipo> <nome> <pacote> | hide <tipo> <nome> <pacote> | allowed [--json] | revoke <tipo> <nome> <pacote>>",
        ),
    }
}

#[cfg(feature = "keystore")]
fn parse_install_options(args: &[String]) -> Option<(&str, aether::activity::InstallOptions)> {
    use aether::activity::{InstallOptions, ManifestInstallSource};
    let mut options = InstallOptions::default();
    let mut yes_or_confirmed = false;
    let mut installer: Option<String> = None;
    let mut package_source: Option<i32> = None;
    let mut apk: Option<&str> = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--yes" => yes_or_confirmed = true,
            "--update" => options.allow_update = true,
            "--confirmed" => {
                let digest = iter.next()?;
                if options.confirmed.replace(digest.clone()).is_some() {
                    return None;
                }
                yes_or_confirmed = true;
            }
            "--installer" => {
                let pkg = iter.next()?;
                if installer.replace(pkg.clone()).is_some() {
                    return None;
                }
            }
            "--package-source" => {
                let v: i32 = iter.next()?.parse().ok()?;
                if !(0..=5).contains(&v) || package_source.replace(v).is_some() {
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
    if !yes_or_confirmed {
        return None;
    }
    if installer.is_some() || package_source.is_some() {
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

#[cfg(all(test, feature = "keystore"))]
#[test]
fn parse_install_options_accepts_update_and_installer_and_rejects_unconfirmed() {
    let parse = |s: &str| {
        let v: Vec<String> = s.split_whitespace().map(String::from).collect();
        parse_install_options(&v).map(|(p, o)| (p.to_owned(), o))
    };
    let (apk, opts) = parse("--update --yes --installer org.example.store --package-source 2 app.apk").unwrap();
    assert_eq!(apk, "app.apk");
    assert!(opts.allow_update);
    let src = opts.install_source.unwrap();
    assert_eq!(src.installing.as_deref(), Some("org.example.store"));
    assert_eq!(src.update_owner.as_deref(), Some("org.example.store"));
    assert_eq!(src.package_source, 2);
    // Without --yes or --confirmed it is refused.
    assert!(parse("--update app.apk").is_none());
    // Out-of-range package source is refused.
    assert!(parse("--yes --package-source 9 app.apk").is_none());
}

#[cfg(all(test, feature = "keystore"))]
#[test]
fn regime_is_explicit_and_defaults_to_the_build_profile() {
    use aether::activity::Regime;
    let regime = |s: &str| {
        parse_launch(&s.split_whitespace().map(String::from).collect::<Vec<_>>())
            .map(|run| run.regime)
    };
    #[cfg(not(feature = "bundled-runtime"))]
    assert_eq!(regime("counter"), Some(Regime::SystemServer));
    #[cfg(feature = "bundled-runtime")]
    assert_eq!(regime("counter"), Some(Regime::QuickCore));
    assert_eq!(
        regime("counter --regime quickcore"),
        Some(Regime::QuickCore)
    );
    assert_eq!(regime("--regime hybrid -l counter"), Some(Regime::Hybrid));
    for args in [
        "counter --regime",
        "counter --regime QuickCore",
        "counter --regime quickcore --regime hybrid",
    ] {
        assert_eq!(regime(args), None)
    }
}
