//! Despacho, ajuda e resultados da interface de linha de comando.

use std::process::ExitCode;

#[cfg(feature = "keystore")]
mod apps;
mod args;
#[cfg(feature = "keystore")]
mod bench;
mod call;
#[cfg(feature = "keystore")]
mod commands;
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
#[cfg(feature = "keystore")]
mod launch;
mod natural;
#[cfg(feature = "keystore")]
mod permissions;
#[cfg(feature = "keystore")]
mod profile;
#[path = "../../release.rs"]
mod release;

#[cfg(feature = "keystore")]
use commands::{accounts_command, display_command, microg_command};
#[cfg(all(test, feature = "keystore"))]
use launch::{parse_install_options, parse_launch};
#[cfg(feature = "keystore")]
use launch::{run_profile_request, visual};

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
        return ExitCode::from(match explain(&raw_args[1..]) {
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

/// The regular explanation intentionally includes literal argv. Never forward
/// administrative or typed profile requests there, even on a reduced build.
fn explain(args: &[String]) -> Result<String, String> {
    let Some((verb, tail)) = args.split_first() else {
        return natural::explain(args);
    };
    if verb.eq_ignore_ascii_case("profile-next") {
        return Err("profile-next has no command preview".into());
    }
    let profile_command = verb.eq_ignore_ascii_case("profile");
    if !(profile_command || verb.eq_ignore_ascii_case("run"))
        || !tail.iter().any(|s| natural::vocabulary::is_extension(s))
    {
        return natural::explain(args);
    }
    #[cfg(not(feature = "keystore"))]
    return Err("Profile preview is unavailable in this build".into());
    #[cfg(feature = "keystore")]
    {
        use profile::{ProfileMode, ProfileRequest};
        let request = if profile_command {
            profile::parse_profile_command(tail).map(Some)
        } else {
            profile::parse_run_command(tail)
        };
        let description = match request {
            Ok(Some(ProfileRequest::Core(core))) => match core.mode {
                ProfileMode::Aggregate => "Core aggregate",
                ProfileMode::Detailed => "Core detailed",
                ProfileMode::Trace => "Core trace",
            },
            Ok(Some(ProfileRequest::Lab(_))) => "Laboratory",
            Err(_) | Ok(None) => return Err("Invalid profile request".into()),
        };
        Ok(format!("Requested profile: {description} (availability not checked)\n"))
    }
}

fn usage_error(message: &str) -> i32 {
    eprintln!("erro: {message}\n\n{USAGE}");
    exit::USAGE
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
