//! Run, open, benchmark and profile share a single clause state.
use super::{Translation, consume_duration, suggestions, validation, vocabulary};

/// Parses `aether profile <target> [focus...] [clauses...]` (both natural and
/// concise shorthand). Always produces canonical `run <target> --profile ...`.
pub(crate) fn parse_profile_command(rest: &[String]) -> Result<Translation, String> {
    let Some(target) = rest.first().filter(|t| !t.starts_with('-')) else {
        return Err("Expected an application name, package, or APK path.\n\nExample:\n  aether profile uptodown\n  aether profile uptodown memory and export as html".into());
    };
    validation::check_no_control("target", target)?;
    let mut i = 1usize;
    let mut focuses = Vec::new();
    while i < rest.len() && !vocabulary::is_keyword(&rest[i]) && !rest[i].starts_with('-') {
        let w = rest[i].as_str();
        if w == "and" {
            break;
        }
        if let Some(canon) = vocabulary::canonical_focus(w) {
            push_unique(&mut focuses, canon);
            i += 1;
        } else {
            break;
        }
    }
    let mut rewritten = Vec::with_capacity(rest.len() + 4);
    rewritten.push(target.clone());
    rewritten.push("with".into());
    if focuses.is_empty() {
        rewritten.push("profiling".into());
    } else {
        for (idx, f) in focuses.iter().enumerate() {
            if idx > 0 {
                rewritten.push("and".into());
            }
            rewritten.push((*f).to_owned());
        }
        rewritten.push("profiling".into());
    }
    rewritten.extend_from_slice(&rest[i..]);
    parse_run_like("run", &rewritten)
}

#[derive(Default)]
struct RunState {
    regime: Option<&'static str>,
    environment: Option<String>,
    ephemeral: bool,
    automation: bool,
    no_evidence: bool,
    logs: bool,
    log_err: bool,
    log_warn: bool,
    log_policy: bool,
    hold: Option<u16>,
    bench: bool,
    repeat: Option<u16>,
    profile: bool,
    profile_deep: bool,
    focuses: Vec<&'static str>,
    export_format: Option<&'static str>,
    export_path: Option<String>,
}

pub(super) fn parse_run_like(verb: &str, args: &[String]) -> Result<Translation, String> {
    let Some(target) = args.first() else {
        return Err(format!("Expected an application name, package, .aet, or APK path.\n\nExample:\n  aether {verb} uptodown on quickcore"));
    };
    validation::check_no_control("target", target)?;
    let mut st = RunState::default();
    let mut i = 1usize;

    while i < args.len() {
        let word = args[i].as_str();
        // Allow interleaving explicit traditional flags seamlessly.
        if word.starts_with('-') {
            match word {
                "-l" if !st.logs => {
                    st.logs = true;
                    i += 1;
                }
                "-e" if !st.log_err => {
                    st.log_err = true;
                    i += 1;
                }
                "--no-evidence" | "--no-evidences" if !st.no_evidence => {
                    st.no_evidence = true;
                    i += 1;
                }
                "--ephemeral" if !st.ephemeral && st.environment.is_none() => {
                    st.ephemeral = true;
                    i += 1;
                }
                "--automation" if !st.automation => {
                    st.automation = true;
                    i += 1;
                }
                "--bench" if !st.bench => {
                    st.bench = true;
                    i += 1;
                }
                "--profile" if !st.profile => {
                    st.profile = true;
                    i += 1;
                }
                "--deep" => {
                    st.profile = true;
                    st.profile_deep = true;
                    i += 1;
                }
                "--html" if st.export_format.is_none() => {
                    st.export_format = Some("html");
                    i += 1;
                }
                "--json" if st.export_format.is_none() => {
                    st.export_format = Some("json");
                    i += 1;
                }
                "--regime" if st.regime.is_none() => {
                    let v = args.get(i + 1).ok_or("Expected a regime after --regime")?;
                    st.regime = Some(parse_regime(v)?);
                    i += 2;
                }
                "--env" if !st.ephemeral && st.environment.is_none() => {
                    let v = args.get(i + 1).ok_or("Expected an environment name after --env")?;
                    validation::check_no_control("environment", v)?;
                    st.environment = Some(v.clone());
                    i += 2;
                }
                "--hold" if st.hold.is_none() => {
                    let v = args.get(i + 1).ok_or("Expected seconds after --hold")?;
                    let sec: u32 = v.parse().map_err(|_| format!("invalid hold duration `{v}`"))?;
                    st.hold = Some(validation::check_hold_seconds(sec)?);
                    i += 2;
                }
                "--repeat" if st.repeat.is_none() => {
                    let v = args.get(i + 1).ok_or("Expected count after --repeat")?;
                    let n: u32 = v.parse().map_err(|_| format!("invalid repeat count `{v}`"))?;
                    st.repeat = Some(validation::check_repeat(n)?);
                    i += 2;
                }
                "--focus" => {
                    let v = args.get(i + 1).ok_or("Expected focus list after --focus")?;
                    st.profile = true;
                    for item in v.split(',') {
                        let canon = vocabulary::canonical_focus(item.trim())
                            .ok_or_else(|| format!("unknown profiling focus `{item}`"))?;
                        push_unique(&mut st.focuses, canon);
                    }
                    i += 2;
                }
                "--out" if st.export_path.is_none() => {
                    let v = args.get(i + 1).ok_or("Expected output path after --out")?;
                    validation::check_no_control("output path", v)?;
                    st.export_path = Some(v.clone());
                    i += 2;
                }
                other => return Err(format!("Unexpected or duplicate flag `{other}`.")),
            }
            continue;
        }

        match vocabulary::lower(word).as_ref() {
            "on" => {
                if st.regime.is_some() {
                    return Err("Duplicate execution regime (`on` specified more than once).".into());
                }
                let Some(value) = args.get(i + 1) else {
                    return Err("Expected an execution regime.\n\nAvailable options:\n  quickcore\n  hybrid\n  systemserver".into());
                };
                st.regime = Some(parse_regime(value)?);
                i += 2;
            }
            "in" => {
                let Some(first) = args.get(i + 1).map(|s| vocabulary::lower(s)) else {
                    return Err("Expected a mode or environment after `in` (e.g. `ephemeral mode`, `automation mode`, `full diagnostic mode`, or `environment <name>`).".into());
                };
                match first.as_ref() {
                    "ephemeral" => {
                        if st.ephemeral || st.environment.is_some() {
                            return Err("Conflicting or duplicate environment/mode (`in ephemeral`).".into());
                        }
                        st.ephemeral = true;
                        i += 2;
                        if args.get(i).is_some_and(|w| w.eq_ignore_ascii_case("mode")) {
                            i += 1;
                        }
                    }
                    "automation" => {
                        if st.automation {
                            return Err("Duplicate `in automation mode` clause.".into());
                        }
                        st.automation = true;
                        i += 2;
                        if args.get(i).is_some_and(|w| w.eq_ignore_ascii_case("mode")) {
                            i += 1;
                        }
                    }
                    "environment" | "env" => {
                        if st.ephemeral || st.environment.is_some() {
                            return Err("Conflicting or duplicate environment (`in environment`).".into());
                        }
                        let Some(name) = args.get(i + 2) else {
                            return Err("Expected an environment name after `in environment`.".into());
                        };
                        validation::check_no_control("environment", name)?;
                        st.environment = Some(name.clone());
                        i += 3;
                    }
                    "diagnostic" | "diagnostics" => {
                        st.profile = true;
                        i += 2;
                        if args.get(i).is_some_and(|w| w.eq_ignore_ascii_case("mode")) {
                            i += 1;
                        }
                    }
                    "full" => {
                        let next = args.get(i + 2).map(|s| vocabulary::lower(s));
                        if !matches!(next.as_deref(), Some("diagnostic" | "diagnostics")) {
                            return Err("Expected `diagnostic mode` after `in full`.".into());
                        }
                        st.profile = true;
                        st.profile_deep = true;
                        push_unique(&mut st.focuses, "all");
                        i += 3;
                        if args.get(i).is_some_and(|w| w.eq_ignore_ascii_case("mode")) {
                            i += 1;
                        }
                    }
                    other => {
                        let opts = ["ephemeral", "automation", "environment", "diagnostic", "full"];
                        return Err(suggestions::format_suggestion(other, &opts, &format!("aether {verb} {target} in")));
                    }
                }
            }
            "with" => {
                i += 1;
                if i >= args.len() {
                    return Err("Expected an option after `with` (e.g. `logs`, `benchmark`, `memory profiling`, `full diagnostics`).".into());
                }
                i = parse_with_clause(verb, target, args, i, &mut st)?;
            }
            "without" => {
                let Some(next) = args.get(i + 1).map(|s| vocabulary::lower(s)) else {
                    return Err("Expected an option after `without` (available: `evidence`).".into());
                };
                if matches!(next.as_ref(), "evidence" | "evidences") {
                    if st.no_evidence {
                        return Err("Duplicate `without evidence` clause.".into());
                    }
                    st.no_evidence = true;
                    i += 2;
                } else {
                    return Err(suggestions::format_suggestion(&next, &["evidence", "evidences"], &format!("aether {verb} {target} without")));
                }
            }
            "for" => {
                let Some(raw) = args.get(i + 1) else {
                    return Err("Expected a duration after `for` (e.g. `30 seconds`, `2 minutes`).".into());
                };
                let (secs, step) = consume_duration(raw, args.get(i + 2).map(String::as_str))?;
                if st.hold.is_some() {
                    return Err("Duplicate duration (`for` specified more than once).".into());
                }
                st.hold = Some(validation::check_hold_seconds(secs)?);
                i += step;
            }
            "repeat" | "repeated" => {
                let Some(raw) = args.get(i + 1) else {
                    return Err("Expected a repetition count after `repeat` (e.g. `repeated 10 times`).".into());
                };
                let n: u32 = raw.parse().map_err(|_| format!("invalid repeat count `{raw}`"))?;
                if st.repeat.is_some() {
                    return Err("Duplicate `repeat` clause.".into());
                }
                st.repeat = Some(validation::check_repeat(n)?);
                i += 2;
                if args.get(i).is_some_and(|w| matches!(vocabulary::lower(w).as_ref(), "time" | "times")) {
                    i += 1;
                }
            }
            "and" => {
                let Some(next) = args.get(i + 1).map(|s| vocabulary::lower(s)) else {
                    return Err("Expected an option after `and` (e.g. `export as html`).".into());
                };
                if next == "export" {
                    i = parse_export_clause(args, i + 2, &mut st)?;
                } else {
                    i = parse_with_clause(verb, target, args, i + 1, &mut st)?;
                }
            }
            "export" => {
                i = parse_export_clause(args, i + 1, &mut st)?;
            }
            other => {
                let opts = ["on", "in", "with", "without", "for", "repeated", "and", "export"];
                return Err(suggestions::format_suggestion(other, &opts, &format!("aether {verb} {target}")));
            }
        }
    }

    // Validate cross-option constraints strictly.
    if verb == "open" && (st.bench || st.repeat.is_some() || st.profile || st.ephemeral || st.environment.is_some() || st.automation) {
        return Err("`open` only accepts regime, logs, and duration. Use `run` for benchmark, profiling, ephemeral, automation, or named environments.".into());
    }
    if st.bench && st.profile {
        return Err("Cannot combine `--bench` and `--profile`. Benchmarking must remain free of heavy profiler instrumentation.".into());
    }
    if st.bench && (st.hold.is_some() || st.ephemeral || st.environment.is_some() || st.automation) {
        return Err("Benchmarking cannot be combined with duration (`for`), ephemeral mode, named environments, or automation mode.".into());
    }
    if st.repeat.is_some() && !st.bench {
        return Err("`repeat` / `times` requires `benchmark`.".into());
    }
    if (st.export_format.is_some() || st.export_path.is_some()) && !st.profile && !st.bench {
        return Err("`export as ...` requires `with profiling` or `with benchmark`.".into());
    }
    if st.export_format == Some("html") && st.bench {
        return Err("Benchmark supports `--json` export only; HTML reports belong to `profile`.".into());
    }
    if st.no_evidence && !st.logs && !st.bench {
        return Err("`without evidence` requires `with logs` or `with benchmark`.".into());
    }

    let mut argv = vec![verb.to_owned(), target.clone()];
    let mut details = vec![("Application", target.clone())];
    if let Some(regime) = st.regime {
        argv.push("--regime".into());
        argv.push(regime.into());
        details.push(("Execution regime", regime.into()));
    }
    if st.ephemeral {
        argv.push("--ephemeral".into());
        details.push(("Mode", "Ephemeral".into()));
    } else if let Some(env) = st.environment {
        argv.push("--env".into());
        argv.push(env.clone());
        details.push(("Environment", env));
    }
    if st.automation {
        argv.push("--automation".into());
        details.push(("Automation", "Enabled".into()));
    }
    if st.no_evidence {
        argv.push("--no-evidence".into());
        details.push(("Evidence", "Disabled".into()));
    }
    if st.logs {
        argv.push("-l".into());
        let mut only = Vec::new();
        if st.log_err { only.push("err"); }
        if st.log_warn { only.push("warn"); }
        if st.log_policy { only.push("policy"); }
        if !only.is_empty() {
            argv.push("--only".into());
            argv.push(only.join(","));
            details.push(("Logs", format!("Only ({})", only.join(", "))));
        } else {
            details.push(("Logs", "Enabled (full)".into()));
        }
    }
    if let Some(hold) = st.hold {
        argv.push("--hold".into());
        argv.push(hold.to_string());
        details.push(("Duration", format!("{hold} seconds")));
    }
    if st.bench {
        argv.push("--bench".into());
        details.push(("Benchmark", "Enabled (uninstrumented T0->T8)".into()));
        if let Some(n) = st.repeat {
            argv.push("--repeat".into());
            argv.push(n.to_string());
            details.push(("Repetitions", n.to_string()));
        }
        if st.export_format == Some("json") {
            argv.push("--json".into());
            details.push(("Export", "json".into()));
        }
    }
    if st.profile {
        argv.push("--profile".into());
        details.push(("Profiling", if st.profile_deep { "Deep diagnostics".into() } else { "Enabled".into() }));
        if !st.focuses.is_empty() {
            let joined = st.focuses.join(",");
            argv.push("--focus".into());
            argv.push(joined.clone());
            details.push(("Focus", joined));
        }
        if st.profile_deep {
            argv.push("--deep".into());
        }
        if let Some(fmt) = st.export_format {
            argv.push(format!("--{fmt}"));
            details.push(("Export", fmt.into()));
        }
    }
    // Validation guarantees exactly one destination for this owned path.
    if let Some(path) = st.export_path {
        argv.push("--out".into());
        argv.push(path.clone());
        details.push(("Output path", path));
    }
    Ok(Translation::new(argv, details))
}

fn parse_with_clause(
    verb: &str,
    target: &str,
    args: &[String],
    mut i: usize,
    st: &mut RunState,
) -> Result<usize, String> {
    let mut pending_focuses: Vec<&'static str> = Vec::new();
    while i < args.len() {
        let w = vocabulary::lower(&args[i]);
        if w == "and" {
            // Stop before `and export ...` or `and <new clause>`; otherwise keep reading combined focuses/logs.
            if args.get(i + 1).is_some_and(|n| n.eq_ignore_ascii_case("export")) {
                break;
            }
            i += 1;
            continue;
        }
        match w.as_ref() {
            "logs" | "log" => {
                if st.logs {
                    return Err("Duplicate `logs` option.".into());
                }
                st.logs = true;
                i += 1;
                if args.get(i).is_some_and(|n| n.eq_ignore_ascii_case("only")) {
                    i += 1;
                    i = parse_log_filter_words(args, i, st)?;
                }
            }
            "error" | "errors" => {
                st.logs = true;
                st.log_err = true;
                i += 1;
                if args.get(i).is_some_and(|n| matches!(vocabulary::lower(n).as_ref(), "log" | "logs")) {
                    i += 1;
                }
                if args.get(i).is_some_and(|n| n.eq_ignore_ascii_case("only")) {
                    i += 1;
                }
            }
            "warning" | "warnings" | "warn" => {
                st.logs = true;
                st.log_warn = true;
                i += 1;
                if args.get(i).is_some_and(|n| matches!(vocabulary::lower(n).as_ref(), "log" | "logs")) {
                    i += 1;
                }
                if args.get(i).is_some_and(|n| n.eq_ignore_ascii_case("only")) {
                    i += 1;
                }
            }
            "policy" | "policies" => {
                st.logs = true;
                st.log_policy = true;
                i += 1;
                if args.get(i).is_some_and(|n| matches!(vocabulary::lower(n).as_ref(), "log" | "logs")) {
                    i += 1;
                }
                if args.get(i).is_some_and(|n| n.eq_ignore_ascii_case("only")) {
                    i += 1;
                }
            }
            "benchmark" | "bench" => {
                if st.bench {
                    return Err("Duplicate `benchmark` option.".into());
                }
                st.bench = true;
                i += 1;
            }
            "profiling" | "profile" => {
                st.profile = true;
                for f in pending_focuses.drain(..) {
                    push_unique(&mut st.focuses, f);
                }
                i += 1;
            }
            "diagnostic" | "diagnostics" => {
                st.profile = true;
                if pending_focuses.contains(&"all") {
                    st.profile_deep = true;
                    push_unique(&mut st.focuses, "all");
                    pending_focuses.clear();
                } else {
                    for f in pending_focuses.drain(..) {
                        push_unique(&mut st.focuses, f);
                    }
                }
                i += 1;
            }
            "memory" if args.get(i + 1).is_some_and(|n| n.eq_ignore_ascii_case("mapping") || n.eq_ignore_ascii_case("mappings")) => {
                pending_focuses.push("memory-mapping");
                i += 2;
            }
            "on" | "in" | "without" | "for" | "repeat" | "repeated" | "export" => break,
            "with" => {
                i += 1;
            }
            other => {
                if let Some(focus) = vocabulary::canonical_focus(other) {
                    pending_focuses.push(focus);
                    i += 1;
                    continue;
                }
                let candidates = [
                    "logs", "error", "warning", "policy", "benchmark", "profiling",
                    "full", "memory", "cpu", "startup", "graphics", "binder", "qgk",
                    "thread", "allocation", "diagnostics",
                ];
                return Err(suggestions::format_suggestion(other, &candidates, &format!("aether {verb} {target} with")));
            }
        }
    }
    if !pending_focuses.is_empty() {
        return Err(format!(
            "Expected `profiling` or `diagnostics` after {}.",
            pending_focuses.join(", ")
        ));
    }
    Ok(i)
}

fn parse_log_filter_words(args: &[String], mut i: usize, st: &mut RunState) -> Result<usize, String> {
    let mut matched = false;
    while i < args.len() {
        match vocabulary::lower(&args[i]).as_ref() {
            "err" | "error" | "errors" => { st.log_err = true; matched = true; i += 1; }
            "warn" | "warning" | "warnings" => { st.log_warn = true; matched = true; i += 1; }
            "policy" | "policies" => { st.log_policy = true; matched = true; i += 1; }
            "and" => { i += 1; }
            _ => break,
        }
    }
    if !matched {
        return Err("Expected at least one log category after `only` (`errors`, `warnings`, or `policy`).".into());
    }
    Ok(i)
}

fn parse_export_clause(args: &[String], mut i: usize, st: &mut RunState) -> Result<usize, String> {
    if args.get(i).is_some_and(|w| w.eq_ignore_ascii_case("as")) {
        i += 1;
    }
    let Some(fmt) = args.get(i).map(|w| vocabulary::lower(w)) else {
        return Err("Expected an export format after `export as` (`html` or `json`).".into());
    };
    let canon = match fmt.as_ref() {
        "html" => "html",
        "json" => "json",
        other => return Err(suggestions::format_suggestion(other, &["html", "json"], "export as")),
    };
    if st.export_format.replace(canon).is_some() {
        return Err("Duplicate export format.".into());
    }
    i += 1;
    if args.get(i).is_some_and(|w| w.eq_ignore_ascii_case("to")) {
        let Some(path) = args.get(i + 1) else {
            return Err("Expected a file path after `to`.".into());
        };
        validation::check_no_control("output path", path)?;
        st.export_path = Some(path.clone());
        i += 2;
    }
    Ok(i)
}

pub(super) fn parse_benchmark(args: &[String]) -> Result<Translation, String> {
    let Some(target) = args.first() else {
        return Err("Expected an application name or package.\n\nExample:\n  aether benchmark calculator on quickcore 10 times".into());
    };
    let mut rewritten = vec![target.clone(), "with".into(), "benchmark".into()];
    let mut i = 1usize;
    while i < args.len() {
        if let Ok(n) = args[i].parse::<u32>() {
            rewritten.push("repeated".into());
            rewritten.push(n.to_string());
            i += 1;
            if args.get(i).is_some_and(|w| matches!(vocabulary::lower(w).as_ref(), "time" | "times")) {
                i += 1;
            }
        } else {
            rewritten.push(args[i].clone());
            i += 1;
        }
    }
    parse_run_like("run", &rewritten)
}

fn parse_regime(raw: &str) -> Result<&'static str, String> {
    for (name, _) in vocabulary::REGIMES {
        if raw.eq_ignore_ascii_case(name) {
            return Ok(name);
        }
    }
    let names: Vec<&str> = vocabulary::REGIMES.iter().map(|(n, _)| *n).collect();
    Err(suggestions::format_suggestion(raw, &names, "on"))
}

fn push_unique<T: PartialEq>(list: &mut Vec<T>, item: T) {
    if !list.contains(&item) {
        list.push(item);
    }
}
