//! Exercita somente tradução e despacho. Nenhum coletor externo é iniciado.
use super::*;
use crate::interfaces::cli::exit;

fn args(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

#[test]
fn core_errors_do_not_echo_inputs() {
    for line in [
        "vlc --profile --profile-source core --focus PRIVATE_MARKER",
        "vlc --profile --trace PRIVATE_MARKER",
        "vlc with profiling --trace --PRIVATE_MARKER",
        "vlc --profile --profile-metrics PRIVATE_MARKER",
        "vlc --profile --profile-min-duration PRIVATE_MARKER",
    ] {
        let message = parse_run_command(&args(line)).unwrap_err();
        assert!(!message.contains("PRIVATE_MARKER"));
    }
    let message =
        parse_profile_command(&args("vlc --profile-source core --PRIVATE_MARKER")).unwrap_err();
    assert!(!message.contains("PRIVATE_MARKER"));
    let legacy = ProfileOptions::parse_run_args(&args("vlc --profile --focus bad")).unwrap_err();
    assert_eq!(legacy, "unknown profiling focus `bad`");
}

#[test]
fn legacy_source_is_stable() {
    let canonical = args("uptodown --profile --focus memory,cpu --deep --html --out map.html");
    let plain = ProfileOptions::parse_run_args(&canonical).unwrap().unwrap();
    let ProfileRequest::Lab(ref lab) = plain else {
        panic!("lab required")
    };
    assert_eq!(lab.collector_app_key().unwrap(), "uptodown");
    for line in [
        "uptodown --profile-source lab --profile --focus mem,cpu --deep --html --out map.html",
        "uptodown --profile --focus memory,cpu --deep --html --out map.html --profile-source lab",
    ] {
        assert_eq!(
            ProfileOptions::parse_run_args(&args(line)),
            Ok(Some(plain.clone()))
        );
    }
    assert_eq!(
        parse_profile_command(&args(
            "uptodown memory and export as json --profile-source lab"
        )),
        parse_profile_command(&args("uptodown memory and export as json"))
    );
    for suffix in [
        "--bench",
        "--repeat 2",
        "--regime hybrid",
        "--html --json",
        "--unknown",
    ] {
        let legacy = format!("vlc --profile {suffix}");
        let explicit = format!("{legacy} --profile-source lab");
        assert_eq!(
            ProfileOptions::parse_run_args(&args(&explicit)).unwrap_err(),
            ProfileOptions::parse_run_args(&args(&legacy)).unwrap_err()
        );
    }
    assert_eq!(parse_run_command(&args("vlc --bench --repeat 2")), Ok(None));
}

#[test]
fn core_grammar_is_typed() {
    let raw = args(
        "com.google.android.gms --profile --profile-source core --profile-scope package --profile-min-duration 100us --focus mem,cpu --profile-metrics cpu,waits,alloc,stacks,gpu --deep --regime hybrid --json",
    );
    let ProfileRequest::Core(request) = ProfileOptions::parse_run_args(&raw).unwrap().unwrap()
    else {
        panic!("core required")
    };
    assert_eq!(request.mode, ProfileMode::Detailed);
    assert_eq!(request.regime.as_deref(), Some("hybrid"));
    assert_eq!(request.scope, Some(Scope::Package));
    assert_eq!(request.min_duration_ns, Some(100_000));
    assert_eq!(request.focuses, ["memory", "cpu"]);
    assert_eq!(request.format, Some(Format::Json));
    assert_eq!(
        request.metrics,
        [
            Metric::Cpu,
            Metric::Waits,
            Metric::Alloc,
            Metric::Stacks,
            Metric::Gpu
        ]
    );

    for (text, ns) in [
        ("0ns", 0),
        ("100us", 100_000),
        ("2ms", 2_000_000),
        ("1s", 1_000_000_000),
    ] {
        let line = format!("vlc --profile --profile-min-duration {text}");
        let ProfileRequest::Core(req) = parse_run_command(&args(&line)).unwrap().unwrap() else {
            panic!("duration belongs to Core")
        };
        assert_eq!(req.min_duration_ns, Some(ns));
    }
    for suffix in [
        "--profile-source other",
        "--profile-source lab --trace",
        "--trace --deep",
        "--profile-source core --profile-source lab",
        "--profile-min-duration 1.2ms",
        "--profile-min-duration -1s",
        "--profile-min-duration 1",
        "--profile-min-duration 18446744073709551615s",
        "--profile-scope host",
        "--profile-metrics passwords",
        "--trace --bench",
        "--trace --repeat 1",
        "--trace --no-evidence",
        "--trace --regime other",
        "--trace --json --html",
        "--trace other",
        "--trace --out --json",
        "--profile-source",
    ] {
        assert!(
            parse_run_command(&args(&format!("vlc --profile {suffix}"))).is_err(),
            "{suffix}"
        );
    }
    assert!(parse_run_command(&args("vlc --profile-source core")).is_err());
}

#[test]
fn core_never_falls_back() {
    let canonical = parse_run_command(&args(
        "org.videolan.vlc --profile --profile-source core --focus memory --trace --json",
    ))
    .unwrap()
    .unwrap();
    assert!(matches!(canonical, ProfileRequest::Core(_)));
    assert_eq!(
        parse_profile_command(&args("org.videolan.vlc memory and export as json --trace")),
        Ok(canonical.clone())
    );
    assert_eq!(
        parse_run_command(&args(
            "org.videolan.vlc with memory profiling and export as json --trace"
        )),
        Ok(Some(canonical.clone()))
    );
    assert_eq!(run_profile(&canonical), exit::HOST);
    let mut calls = 0;
    let status = run_profile_with(&canonical, |request| {
        calls += 1;
        assert_eq!(request.target, "org.videolan.vlc");
        assert_eq!(request.mode, ProfileMode::Trace);
        exit::REJECTED
    });
    assert_eq!((calls, status), (1, exit::REJECTED));
    let docs =
        parse_profile_command(&args("com.google.android.apps.docs --profile-source core")).unwrap();
    assert!(matches!(docs, ProfileRequest::Core(_)));
}
