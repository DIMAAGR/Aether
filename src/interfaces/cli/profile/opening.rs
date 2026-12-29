//! Um pedido explícito ao Core mede apenas a abertura. A função de lançamento
//! valida o alvo e devolve JSON já saneado. Nenhuma saída do laboratório
//! pode ser usada como substituto nem nenhuma mensagem de erro vira JSON.

use super::{CoreRequest, Format, ProfileMode, Scope};
use crate::interfaces::cli::exit;
use aether::activity::{ProfileMode as CaptureMode, Regime};
use std::io::{self, Write};

pub(super) fn run(request: &CoreRequest, default: Regime) -> i32 {
    execute(
        request,
        default,
        io::stdout(),
        io::stderr(),
        |target, regime, mode| {
            let selection = (mode, request.min_duration_ns);
            aether::activity::launch_profiled(target, regime, selection)
        },
    )
}

fn execute(
    request: &CoreRequest,
    default: Regime,
    mut out: impl Write,
    mut err: impl Write,
    launch: impl FnOnce(&str, Regime, CaptureMode) -> io::Result<(bool, Vec<u8>)>,
) -> i32 {
    let mode = match supported_mode(request) {
        Ok(mode) => mode,
        Err(reason) => {
            let _ = writeln!(err, "profile: {reason}");
            return exit::USAGE;
        }
    };
    let regime = match request.regime.as_deref() {
        None => default,
        Some(name) => match Regime::parse(name) {
            Some(selected) => selected,
            None => {
                let _ = writeln!(err, "profile: invalid execution regime");
                return exit::USAGE;
            }
        },
    };
    let (success, json) = match launch(&request.target, regime, mode) {
        Ok(response) => response,
        Err(error) if error.kind() == io::ErrorKind::Unsupported => {
            let _ = writeln!(err, "profile: Core capture is unavailable");
            return exit::HOST;
        }
        Err(_) => {
            let _ = writeln!(err, "profile: opening or capture failed");
            return exit::REJECTED;
        }
    };
    if json.is_empty()
        || out.write_all(&json).is_err()
        || (!json.ends_with(b"\n") && out.write_all(b"\n").is_err())
        || out.flush().is_err()
    {
        let _ = writeln!(err, "profile: failed to deliver JSON report");
        return exit::HOST;
    }
    if success {
        exit::OK
    } else {
        exit::CHILD_FAILED
    }
}

/// Uma operação sem suporte deve falhar antes de resolver o alvo. Não
/// descartar silenciosamente um filtro ou converter trace em agregado. O motivo
/// é fixo e nomeia a opção, sem repetir nenhum valor recebido.
fn supported_mode(request: &CoreRequest) -> Result<CaptureMode, &'static str> {
    // A capture already covers this package and no other. A wider scope would
    // need its own arm here before it could be accepted.
    match request.scope {
        None | Some(Scope::Package) => (),
    }
    let refusal = if !request.metrics.is_empty() {
        "--profile-metrics is unavailable, Core stages measure elapsed time only"
    } else if request.focuses != ["all"] {
        "--focus is unavailable, Core records every stage of the opening"
    } else if request.format == Some(Format::Html) {
        "--html is unavailable, Core writes JSON only"
    } else if request.out_path.is_some() {
        "--out is unavailable, Core writes JSON to stdout only"
    } else {
        return Ok(match request.mode {
            ProfileMode::Aggregate => CaptureMode::Aggregate,
            ProfileMode::Detailed => CaptureMode::Detailed,
            ProfileMode::Trace => CaptureMode::Trace,
        });
    };
    Err(refusal)
}

#[cfg(test)]
mod reconstrucao_opening {
    use super::*;
    use crate::interfaces::cli::profile::{ProfileRequest, parse_run_command};

    fn intent(options: &str) -> CoreRequest {
        let command = format!("org.videolan.vlc --profile --profile-source core {options}");
        let args = command
            .split_whitespace()
            .map(String::from)
            .collect::<Vec<_>>();
        let Some(ProfileRequest::Core(request)) = parse_run_command(&args).unwrap() else {
            panic!("expected a Core request")
        };
        request
    }

    #[test]
    fn core_writes_one_json() {
        for (options, regime, mode, success) in [
            (
                "--regime hybrid --deep --json",
                Regime::Hybrid,
                CaptureMode::Detailed,
                true,
            ),
            ("", Regime::QuickCore, CaptureMode::Aggregate, false),
        ] {
            let mut output = Vec::new();
            let mut errors = Vec::new();
            let status = execute(
                &intent(options),
                Regime::QuickCore,
                &mut output,
                &mut errors,
                |target, actual, selected| {
                    assert_eq!(target, "org.videolan.vlc");
                    assert_eq!(actual, regime);
                    assert_eq!(selected, mode);
                    Ok((success, br#"{"v":2}"#.to_vec()))
                },
            );
            assert_eq!(
                status,
                if success {
                    exit::OK
                } else {
                    exit::CHILD_FAILED
                }
            );
            assert_eq!(output, b"{\"v\":2}\n");
            assert!(errors.is_empty());
        }
    }

    #[test]
    fn unsupported_never_launches() {
        for options in [
            "--html",
            "--out capture.json",
            "--trace --focus memory",
            "--profile-scope package --html",
            "--profile-min-duration 0ns --out capture.json",
            "--focus memory",
            "--profile-metrics cpu",
        ] {
            let mut output = Vec::new();
            let mut errors = Vec::new();
            let status = execute(
                &intent(options),
                Regime::default(),
                &mut output,
                &mut errors,
                |_, _, _| panic!("must reject before launching"),
            );
            assert_eq!(status, exit::USAGE, "{options}");
            assert!(output.is_empty());
            assert!(!errors.is_empty());
        }
    }

    #[test]
    fn selections_reach_the_core() {
        for (options, wanted, least) in [
            ("--trace", CaptureMode::Trace, None),
            ("--profile-scope package", CaptureMode::Aggregate, None),
            (
                "--deep --profile-min-duration 0ns",
                CaptureMode::Detailed,
                Some(0),
            ),
            (
                "--trace --profile-scope package --profile-min-duration 2us",
                CaptureMode::Trace,
                Some(2000),
            ),
        ] {
            let request = intent(options);
            assert_eq!(request.min_duration_ns, least);
            let mut output = Vec::new();
            let launch = |target: &str, _, mode| {
                assert_eq!((target, mode), ("org.videolan.vlc", wanted));
                Ok((true, br#"{"v":2}"#.to_vec()))
            };
            let status = execute(&request, Regime::default(), &mut output, io::sink(), launch);
            assert_eq!(
                (status, output.as_slice()),
                (exit::OK, b"{\"v\":2}\n".as_slice())
            );
        }
    }

    #[test]
    fn errors_are_private() {
        let mut output = Vec::new();
        let mut errors = Vec::new();
        let request = intent("--json");
        let status = execute(
            &request,
            Regime::default(),
            &mut output,
            &mut errors,
            |_, _, _| {
                Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "PRIVATE_MARKER",
                ))
            },
        );
        assert_eq!(status, exit::REJECTED);
        assert!(output.is_empty());
        assert!(!errors.is_empty());
        assert!(
            !String::from_utf8(errors)
                .unwrap()
                .contains("PRIVATE_MARKER")
        );
        let unavailable = execute(
            &request,
            Regime::default(),
            &mut output,
            io::sink(),
            |_, _, _| Err(io::ErrorKind::Unsupported.into()),
        );
        assert_eq!(unavailable, exit::HOST);
        assert!(output.is_empty());
        let mut full = &mut [0u8; 1][..];
        assert_eq!(
            execute(
                &request,
                Regime::default(),
                &mut full,
                io::sink(),
                |_, _, _| Ok((true, br#"{"v":2}"#.to_vec()))
            ),
            exit::HOST
        );
    }
}
