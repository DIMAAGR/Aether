//! Reserve a profile without starting an app or resolving a display name.

use crate::interfaces::cli::exit;
use aether::activity::{NextProfile, ProfileMode, profile_next};
use std::io::{self, Write};

pub(in crate::interfaces::cli) const USAGE: &str = "\
aether profile-next arm <pacote> [--deep]
aether profile-next status <pacote>
aether profile-next cancel <pacote>";

// Only reject malformed argv here. The Core owns package and installation identity.
fn parse(args: &[String]) -> Option<(&str, NextProfile)> {
    let [verb, package, options @ ..] = args else {
        return None;
    };
    if package.is_empty() || package.starts_with('-') {
        return None;
    }
    let command = match (verb.as_str(), options) {
        ("arm", []) => NextProfile::Arm(ProfileMode::Aggregate),
        ("arm", [flag]) if flag == "--deep" => NextProfile::Arm(ProfileMode::Detailed),
        ("status", []) => NextProfile::Status,
        ("cancel", []) => NextProfile::Cancel,
        _ => return None,
    };
    Some((package, command))
}

/// The fixed record of a reservation keeps the mode only. Name the choice that
/// it would lose, never the value that came with it.
fn unavailable(args: &[String]) -> Option<&'static str> {
    let [verb, _, options @ ..] = args else {
        return None;
    };
    if verb != "arm" {
        return None;
    }
    options.iter().find_map(|option| match option.as_str() {
        "--trace" => Some("--trace is unavailable for a reserved opening"),
        "--profile-scope" => {
            Some("--profile-scope is unavailable, a reservation always covers its own package only")
        }
        "--profile-min-duration" => {
            Some("--profile-min-duration is unavailable for a reserved opening")
        }
        _ => None,
    })
}

pub(in crate::interfaces::cli) fn run(args: &[String]) -> i32 {
    use NextProfile::{Arm, Cancel, Status};
    use ProfileMode::{Aggregate, Detailed};

    let Some((package, command)) = parse(args) else {
        if let Some(reason) = unavailable(args) {
            eprintln!("profile-next: {reason}");
            eprintln!("Use: aether run <pacote> --profile --profile-source core");
        }
        eprintln!("{USAGE}");
        return exit::USAGE;
    };
    // Settings treats this line as the acknowledgement of this exact command.
    // An inconsistent reply may follow a committed mutation. Never retry it.
    let line = match (command, profile_next(package, command)) {
        (Status | Cancel, Ok(None)) => "{\"state\":\"off\"}\n",
        (Status | Arm(Aggregate), Ok(Some(Aggregate))) => "{\"state\":\"aggregate\"}\n",
        (Status | Arm(Detailed), Ok(Some(Detailed))) => "{\"state\":\"detailed\"}\n",
        (_, Ok(_)) => {
            eprintln!("profile-next: resposta incompatível com a solicitação");
            return exit::HOST;
        }
        (_, Err(error)) if error.kind() == io::ErrorKind::Unsupported => {
            eprintln!("profile-next: operação indisponível");
            return exit::HOST;
        }
        (_, Err(_)) => {
            eprintln!("profile-next: solicitação recusada");
            return exit::REJECTED;
        }
    };
    let mut out = io::stdout().lock();
    if out
        .write_all(line.as_bytes())
        .and_then(|()| out.flush())
        .is_err()
    {
        eprintln!("profile-next: falha ao entregar o estado");
        return exit::HOST;
    }
    exit::OK
}
