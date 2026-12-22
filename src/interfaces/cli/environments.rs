//! The environments that keep app data outside an installation, and the
//! orderly end of an open session.
use super::{exit, installer::confirm};
use aether::activity::Environment;
use std::{io, path::Path};

fn finish(command: &str, result: io::Result<()>) -> i32 {
    match result {
        Ok(()) => exit::OK,
        Err(error) => {
            eprintln!("{command}: {error}");
            exit::REJECTED
        }
    }
}

/// The contract for interfaces. A field is only ever added in version 1.
pub(super) fn list_json() -> i32 {
    finish(
        "env",
        aether::activity::environment_usage().map(|all| {
            for (name, usage) in all {
                println!(
                    r#"{{"schema":"1.0","name":{},"files":{},"bytes":{}}}"#,
                    super::apps::quoted(&name),
                    usage.files,
                    usage.bytes
                );
            }
        }),
    )
}

pub(super) fn list() -> i32 {
    finish(
        "env",
        aether::activity::environments().map(|names| {
            for name in names {
                println!("{name}");
            }
        }),
    )
}

pub(super) fn reset(name: &str, authorized: bool) -> i32 {
    let run = || {
        if !authorized
            && !confirm(&format!(
                "Apagar os dados de todos os aplicativos do ambiente {}?",
                name.escape_debug()
            ))?
        {
            println!("nada foi apagado");
            return Ok(());
        }
        aether::activity::reset_environment(name)?;
        println!("ambiente {name} apagado");
        Ok(())
    };
    finish("env", run())
}

pub(super) fn stop(target: &str, environment: Option<&str>) -> i32 {
    finish(
        "stop",
        aether::activity::stop(target, environment)
            .map(|()| println!("{} encerrado", target.escape_debug())),
    )
}

pub(super) const REVIEW: &str = "aether policy <install|run|debug> [--env <nome> | --ephemeral] [--automation] [--tool <sha256>] <caminho.apk>";

pub(super) struct Review<'a> {
    operation: &'a str,
    environment: Environment<'a>,
    automation: bool,
    tool: Option<&'a str>,
    apk: &'a Path,
}

pub(super) fn parse_review(args: &[String]) -> Option<Review<'_>> {
    let [operation, options @ .., apk] = args else {
        return None;
    };
    if !matches!(operation.as_str(), "install" | "run" | "debug") || apk.starts_with('-') {
        return None;
    }
    let mut request = Review {
        operation,
        environment: Environment::Installed,
        automation: false,
        tool: None,
        apk: Path::new(apk),
    };
    let mut options = options.iter().map(String::as_str);
    while let Some(option) = options.next() {
        let implied = request.environment == Environment::Installed;
        match option {
            "--env" if implied => request.environment = Environment::Named(options.next()?),
            "--ephemeral" if implied => request.environment = Environment::Disposable,
            "--automation" if !request.automation => request.automation = true,
            "--tool" if request.tool.is_none() => request.tool = Some(options.next()?),
            _ => return None,
        }
    }
    Some(request)
}

/// Says what the policy answers, without doing it.
pub(super) fn review(request: &Review<'_>) -> i32 {
    finish(
        "policy",
        aether::activity::review(
            request.apk,
            request.operation,
            request.environment,
            request.automation,
            request.tool,
        )
        .map(|()| println!("permitido")),
    )
}
