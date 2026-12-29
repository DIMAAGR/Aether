//! Deterministic parser translating natural English CLI invocations into
//! canonical traditional `argv` without side effects, AI, or shell evaluation.

use super::grammar::Translation;
use super::suggestions;
use super::validation;
use super::vocabulary;

/// Translates `args` (excluding binary name). Returns `Ok(Some(t))` for natural
/// syntax, `Ok(None)` when the invocation belongs to the traditional parser.
pub(crate) fn translate(args: &[String]) -> Result<Option<Translation>, String> {
    if !super::grammar::is_natural(args) {
        return Ok(None);
    }
    let verb = args[0].as_str();
    let rest = &args[1..];
    let t = match verb {
        "run" => parse_run_like(verb, rest)?,
        "open" => parse_run_like(verb, rest)?,
        "benchmark" => parse_benchmark(rest)?,
        "stop" => parse_stop(rest)?,
        "show" | "list" => parse_show(rest)?,
        "allow" | "deny" | "reset" => parse_allow_deny_reset(verb, rest)?,
        "set" => parse_set(rest)?,
        "enable" | "disable" => parse_toggle(verb, rest)?,
        "remove" => parse_remove(rest)?,
        "install" => parse_install(rest)?,
        "check" => parse_check(rest)?,
        "verify" => parse_verify(rest)?,
        "uninstall" => parse_uninstall(rest)?,
        "inspect" => parse_inspect(rest)?,
        "diagnose" | "doctor" => parse_diagnose(rest)?,
        "resolve" => parse_resolve(rest)?,
        "call" | "probe" => parse_call_or_probe(verb, rest)?,
        "test" => parse_test(rest)?,
        "activity" => parse_activity(rest)?,
        _ => return Ok(None),
    };
    Ok(Some(t))
}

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

fn parse_run_like(verb: &str, args: &[String]) -> Result<Translation, String> {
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
    } else if let Some(env) = &st.environment {
        argv.push("--env".into());
        argv.push(env.clone());
        details.push(("Environment", env.clone()));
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
        if let Some(path) = &st.export_path {
            argv.push("--out".into());
            argv.push(path.clone());
            details.push(("Output path", path.clone()));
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
        if let Some(path) = &st.export_path {
            argv.push("--out".into());
            argv.push(path.clone());
            details.push(("Output path", path.clone()));
        }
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

fn parse_benchmark(args: &[String]) -> Result<Translation, String> {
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

fn parse_stop(args: &[String]) -> Result<Translation, String> {
    let Some(target) = args.first() else {
        return Err("Expected an application name or package to stop.".into());
    };
    validation::check_no_control("target", target)?;
    let mut argv = vec!["stop".into(), target.clone()];
    let mut details = vec![("Application", target.clone())];
    match &args[1..] {
        [] => {}
        [k1, k2, name] if k1.eq_ignore_ascii_case("in") && matches!(k2.to_ascii_lowercase().as_str(), "environment" | "env") => {
            validation::check_no_control("environment", name)?;
            argv.push("--env".into());
            argv.push(name.clone());
            details.push(("Environment", name.clone()));
        }
        [k1, name] if k1.eq_ignore_ascii_case("in") => {
            validation::check_no_control("environment", name)?;
            argv.push("--env".into());
            argv.push(name.clone());
            details.push(("Environment", name.clone()));
        }
        _ => return Err("Expected `in environment <name>` after target.".into()),
    }
    Ok(Translation::new(argv, details))
}

fn parse_show(args: &[String]) -> Result<Translation, String> {
    // Fixed queries use at most five words. Keep original case for operands
    // and pass the entire argv to the variable-length dashboard grammar.
    let mut words = [const { std::borrow::Cow::Borrowed("") }; 5];
    if let Some(slots) = words.get_mut(..args.len()) {
        for (slot, value) in slots.iter_mut().zip(args) {
            *slot = vocabulary::lower(value);
        }
    }
    let ws = words.each_ref().map(|word| word.as_ref());
    match ws.get(..args.len()).unwrap_or_default() {
        ["apps"] => Ok(Translation::new(vec!["list".into(), "apps".into()], vec![("Query", "Admitted apps".into())])),
        ["apps", "as", "json"] => Ok(Translation::new(vec!["list".into(), "apps".into(), "--json".into()], vec![("Query", "Admitted apps".into()), ("Format", "json".into())])),
        ["installed", "apps"] => Ok(Translation::new(vec!["list".into(), "installed".into()], vec![("Query", "Installed apps".into())])),
        ["installed", "apps", "as", "json"] => Ok(Translation::new(vec!["list".into(), "installed".into(), "--json".into()], vec![("Query", "Installed apps".into()), ("Format", "json".into())])),
        ["permissions"] => Ok(Translation::new(vec!["list".into(), "permissions".into()], vec![("Query", "Permissions".into())])),
        ["permissions", "as", "json"] => Ok(Translation::new(vec!["list".into(), "permissions".into(), "--json".into()], vec![("Query", "Permissions".into()), ("Format", "json".into())])),
        ["permissions", "as", "json", "with", "icons"] => Ok(Translation::new(vec!["list".into(), "permissions".into(), "--json".into(), "--icons".into()], vec![("Query", "Permissions".into()), ("Format", "json + icons".into())])),
        ["permissions", "for", _] => Ok(Translation::new(vec!["list".into(), "permissions".into(), "--package".into(), args[2].clone()], vec![("Query", "Permissions".into()), ("Package", args[2].clone())])),
        ["permissions", "for", _, "as", "json"] => Ok(Translation::new(vec!["list".into(), "permissions".into(), "--package".into(), args[2].clone(), "--json".into()], vec![("Query", "Permissions".into()), ("Package", args[2].clone()), ("Format", "json".into())])),
        ["display", "zoom"] => Ok(Translation::new(vec!["display".into(), "zoom".into()], vec![("Query", "Display zoom".into())])),
        ["display", "window"] | ["window", "shape"] => Ok(Translation::new(vec!["display".into(), "window".into()], vec![("Query", "Window shape".into())])),
        ["display", "graphics"] | ["graphics", "engine"] | ["graphics", "mode"] => Ok(Translation::new(vec!["display".into(), "graphics".into()], vec![("Query", "Graphics engine".into())])),
        ["microg", "status"] | ["microg"] => Ok(Translation::new(vec!["microg".into(), "status".into()], vec![("Query", "microG ADR 104 status".into())])),
        ["accounts"] => Ok(Translation::new(vec!["accounts".into(), "list".into()], vec![("Query", "Accounts".into())])),
        ["accounts", "as", "json"] => Ok(Translation::new(vec!["accounts".into(), "list".into(), "--json".into()], vec![("Query", "Accounts".into()), ("Format", "json".into())])),
        ["environments"] | ["environment"] | ["envs"] => Ok(Translation::new(vec!["env".into(), "list".into()], vec![("Query", "Environments".into())])),
        ["environments", "as", "json"] | ["envs", "as", "json"] => Ok(Translation::new(vec!["env".into(), "list".into(), "--json".into()], vec![("Query", "Environments".into()), ("Format", "json".into())])),
        ["available", "tests"] | ["tests"] => Ok(Translation::new(vec!["test".into(), "m06".into(), "--list".into()], vec![("Query", "Available M06 tests".into())])),
        ["information", "about", _] | ["info", "about", _] => Ok(Translation::new(vec!["resolve".into(), args[2].clone()], vec![("Query", "App info / launcher resolution".into()), ("Target", args[2].clone())])),
        ["task", _] => Ok(Translation::new(vec!["dashboard".into(), "--tab".into(), "Tasks".into()], vec![("Task", args[1].clone()), ("Dashboard tab", "Tasks".into())]).with_note("Opens the dashboard Tasks tab (direct single-task query is not yet exposed by aether-dashboard).")),
        _ if args.iter().any(|word| word.eq_ignore_ascii_case("dashboard")) => parse_show_dashboard(args),
        _ => Err(format!("Unknown `show` query `{}`. Try `aether help examples`.", args.join(" "))),
    }
}

fn parse_show_dashboard(args: &[String]) -> Result<Translation, String> {
    let mut argv = vec!["dashboard".into()];
    let mut details = Vec::new();
    let mut i = 0usize;
    while i < args.len() {
        match vocabulary::lower(&args[i]).as_ref() {
            "dashboard" => i += 1,
            "compact" => { argv.push("--compact".into()); details.push(("Layout", "compact".into())); i += 1; }
            "inline" => { argv.push("--inline".into()); details.push(("Layout", "inline".into())); i += 1; }
            "for" => {
                let mut j = i + 1;
                if args.get(j).is_some_and(|w| w.eq_ignore_ascii_case("run")) { j += 1; }
                let id = args.get(j).ok_or("Expected a run id after `for run`.")?;
                validation::check_no_control("run id", id)?;
                argv.push("--run".into());
                argv.push(id.clone());
                details.push(("Run", id.clone()));
                i = j + 1;
            }
            "in" => {
                let raw = args.get(i + 1).ok_or("Expected a dashboard tab after `in`.")?;
                let tab = vocabulary::canonical_tab(raw).ok_or_else(|| {
                    suggestions::format_suggestion(raw, vocabulary::DASHBOARD_TABS, "in")
                })?;
                argv.push("--tab".into());
                argv.push(tab.into());
                details.push(("Tab", tab.into()));
                i += 2;
                if args.get(i).is_some_and(|w| w.eq_ignore_ascii_case("tab")) { i += 1; }
            }
            other => return Err(format!("Unexpected token `{other}` in `show dashboard`.")),
        }
    }
    Ok(Translation::new(argv, details))
}

fn parse_allow_deny_reset(verb: &str, args: &[String]) -> Result<Translation, String> {
    if verb == "reset" {
        if let Some(first) = args.first() {
            if first.eq_ignore_ascii_case("environment") || first.eq_ignore_ascii_case("env") {
                let name = args.get(1).ok_or("Expected an environment name after `reset environment`.")?;
                if let Some(extra) = args.get(2) {
                    validation::reject_implicit_yes(extra)?;
                    return Err(format!("Unexpected option `{extra}` for `reset environment`."));
                }
                validation::check_no_control("environment", name)?;
                return Ok(Translation::new(
                    vec!["env".into(), "reset".into(), name.clone()],
                    vec![("Operation", "Reset environment (confirmation required)".into()), ("Environment", name.clone())],
                ));
            }
            // `reset <pkg> with preview`
            if args.get(1).is_some_and(|w| w.eq_ignore_ascii_case("with")) {
                let third = args.get(2).map(|s| s.to_ascii_lowercase());
                if third.as_deref() == Some("preview") && args.len() == 3 {
                    return Ok(Translation::new(
                        vec!["reset".into(), "--preview".into(), first.clone()],
                        vec![("Operation", "Reset app preview".into()), ("Package", first.clone())],
                    ));
                }
                if let Some(t) = third.as_deref() {
                    validation::reject_implicit_yes(t)?;
                }
                return Err("Expected `with preview` after package name.".into());
            }
        }
    }
    // `allow|deny|reset <permission phrase...> [permission] for <pkg>`
    let Some(for_pos) = args.iter().rposition(|w| w.eq_ignore_ascii_case("for")) else {
        return Err(format!("Expected `for <package>` in `{verb}` command.\n\nExample:\n  aether {verb} camera for uptodown"));
    };
    let pkg = args.get(for_pos + 1).ok_or("Expected a package or app name after `for`.")?;
    if for_pos + 2 != args.len() {
        return Err("Unexpected trailing arguments after package name.".into());
    }
    validation::check_no_control("package", pkg)?;
    let mut perm_words: Vec<&str> = args[..for_pos].iter().map(String::as_str).collect();
    if perm_words.last().is_some_and(|w| matches!(w.to_ascii_lowercase().as_str(), "permission" | "permissions")) {
        perm_words.pop();
    }
    let phrase = perm_words.join(" ");
    let official = vocabulary::resolve_permission(&phrase)?;
    Ok(Translation::new(
        vec!["permission".into(), verb.into(), pkg.clone(), official.clone()],
        vec![("Action", verb.into()), ("Package", pkg.clone()), ("Permission", official)],
    ))
}

fn parse_set(args: &[String]) -> Result<Translation, String> {
    let lower: Vec<String> = args.iter().map(|s| s.to_ascii_lowercase()).collect();
    let ls: Vec<&str> = lower.iter().map(String::as_str).collect();
    match ls.as_slice() {
        ["display", "zoom", "to", raw] | ["display", "zoom", raw] => {
            let pct = validation::check_zoom(raw)?;
            Ok(Translation::new(
                vec!["display".into(), "zoom".into(), pct.to_string()],
                vec![("Setting", "Display zoom".into()), ("Value", format!("{pct}%"))],
            ))
        }
        ["display", "window", "to", raw]
        | ["display", "window", raw]
        | ["window", "shape", "to", raw]
        | ["window", "shape", raw] => {
            let shape = match *raw {
                "16:9" | "wide" => "16:9",
                "9:16" | "tall" => "9:16",
                _ => return Err(format!("invalid window shape `{raw}` (expected `16:9` or `9:16`)")),
            };
            Ok(Translation::new(
                vec!["display".into(), "window".into(), shape.into()],
                vec![("Setting", "Window shape".into()), ("Value", shape.into())],
            ))
        }
        ["display", "graphics", "to", raw]
        | ["display", "graphics", raw]
        | ["graphics", "engine", "to", raw]
        | ["graphics", "engine", raw]
        | ["graphics", "mode", "to", raw]
        | ["graphics", "mode", raw] => {
            let mode = match *raw {
                "legacy" | "classic" => "legacy",
                "zephyr" => "zephyr",
                _ => {
                    return Err(format!(
                        "invalid graphics engine `{raw}` (expected `legacy` or `zephyr`)"
                    ));
                }
            };
            Ok(Translation::new(
                vec!["display".into(), "graphics".into(), mode.into()],
                vec![("Setting", "Graphics engine".into()), ("Value", mode.into())],
            ))
        }
        _ => Err("Unknown `set` command. Supported: `aether set display zoom to <100|125|150|200>%`, `aether set window shape to <16:9|9:16>`, `aether set graphics engine to <legacy|zephyr>`.".into()),
    }
}

fn parse_toggle(verb: &str, args: &[String]) -> Result<Translation, String> {
    let lower: Vec<String> = args.iter().map(|s| s.to_ascii_lowercase()).collect();
    let ls: Vec<&str> = lower.iter().map(String::as_str).collect();
    match (verb, ls.as_slice()) {
        ("disable", ["microg", "compatibility"] | ["microg"]) => Ok(Translation::new(
            vec!["microg".into(), "disable".into()],
            vec![("Setting", "microG ADR 104 compatibility".into()), ("Value", "disabled".into())],
        )),
        ("enable", ["microg", "compatibility"] | ["microg"]) => Ok(Translation::new(
            vec!["microg".into(), "enable".into()],
            vec![("Setting", "microG ADR 104 compatibility".into()), ("Warning", "Not accepted (command will print ADR 104 warning and exit 2)".into())],
        )),
        ("enable", ["microg", "compatibility", "with", "accepted", "warning"] | ["microg", "with", "accepted", "warning"]) => Ok(Translation::new(
            vec!["microg".into(), "enable".into(), "--accept-warning".into()],
            vec![("Setting", "microG ADR 104 compatibility".into()), ("Warning", "Explicitly accepted".into())],
        )),
        _ => Err(format!("Unknown `{verb}` command. Supported: `microg compatibility` (ADR 104 requires `with accepted warning` to enable).")),
    }
}

fn parse_remove(args: &[String]) -> Result<Translation, String> {
    if args.len() == 4
        && args[0].eq_ignore_ascii_case("account")
        && args[2].eq_ignore_ascii_case("from")
    {
        return Ok(Translation::new(
            vec!["accounts".into(), "remove".into(), args[3].clone(), args[1].clone()],
            vec![("Action", "Remove account".into()), ("Name", args[1].clone()), ("Type", args[3].clone())],
        ));
    }
    Err("Expected `aether remove account <name> from <type>`.".into())
}

fn parse_install(args: &[String]) -> Result<Translation, String> {
    let Some(apk) = args.first() else {
        return Err("Expected an APK path.".into());
    };
    validation::check_no_control("APK path", apk)?;
    let mut preview = false;
    let mut update = false;
    let mut installer: Option<String> = None;
    let mut source: Option<i32> = None;
    let mut i = 1usize;
    while i < args.len() {
        match args[i].to_ascii_lowercase().as_str() {
            "with" => {
                let next = args.get(i + 1).map(|s| s.to_ascii_lowercase());
                match next.as_deref() {
                    Some("preview") => { preview = true; i += 2; }
                    Some("update") => { update = true; i += 2; }
                    Some(other) => {
                        validation::reject_implicit_yes(other)?;
                        return Err(suggestions::format_suggestion(other, &["preview", "update"], &format!("aether install {apk} with")));
                    }
                    None => return Err("Expected `preview` or `update` after `with`.".into()),
                }
            }
            "from" => {
                let pkg = args.get(i + 1).ok_or("Expected installer package after `from`.")?;
                validation::check_no_control("installer package", pkg)?;
                installer = Some(pkg.clone());
                i += 2;
            }
            "as" => {
                let mut j = i + 1;
                if args.get(j).is_some_and(|w| w.eq_ignore_ascii_case("source")) { j += 1; }
                let raw = args.get(j).ok_or("Expected source code 0..=5 after `as source`.")?;
                source = Some(validation::check_package_source(raw)?);
                i = j + 1;
            }
            other => {
                validation::reject_implicit_yes(other)?;
                return Err(format!("Unexpected option `{other}` for `install`."));
            }
        }
    }
    if preview && (update || installer.is_some() || source.is_some()) {
        return Err("`with preview` cannot be combined with update/installer options.".into());
    }
    let mut argv = vec!["install".into()];
    let mut details = vec![("APK", apk.clone())];
    if preview {
        argv.push("--preview".into());
        details.push(("Mode", "Preview (read-only)".into()));
    } else {
        if update { argv.push("--update".into()); details.push(("Update", "Requested (still requires confirmation)".into())); }
        if let Some(pkg) = installer { argv.push("--installer".into()); argv.push(pkg.clone()); details.push(("Installer", pkg)); }
        if let Some(src) = source { argv.push("--package-source".into()); argv.push(src.to_string()); details.push(("Package source", src.to_string())); }
    }
    argv.push(apk.clone());
    Ok(Translation::new(argv, details))
}

fn parse_check(args: &[String]) -> Result<Translation, String> {
    let lower: Vec<String> = args.iter().map(|s| s.to_ascii_lowercase()).collect();
    let ls: Vec<&str> = lower.iter().map(String::as_str).collect();
    match ls.as_slice() {
        [_, "before", "installation"] | [_, "before", "install"] => Ok(Translation::new(
            vec!["install".into(), "--check".into(), args[0].clone()],
            vec![("Operation", "Static admission registry check".into()), ("APK", args[0].clone())],
        )),
        ["policy", "for", op, "of", _] => Ok(Translation::new(
            vec!["policy".into(), (*op).to_owned(), args[4].clone()],
            vec![("Operation", format!("Policy review ({op})")), ("APK", args[4].clone())],
        )),
        _ => Err("Expected `aether check <apk> before installation` or `aether check policy for <install|run|debug> of <apk>`.".into()),
    }
}

fn parse_verify(args: &[String]) -> Result<Translation, String> {
    let lower: Vec<String> = args.iter().map(|s| s.to_ascii_lowercase()).collect();
    let ls: Vec<&str> = lower.iter().map(String::as_str).collect();
    match ls.as_slice() {
        ["installation", "of", _] => Ok(Translation::new(
            vec!["install".into(), "--verify".into(), args[2].clone()],
            vec![("Operation", "Verify pending installation".into()), ("Package", args[2].clone())],
        )),
        [_] => Ok(Translation::new(
            vec!["install".into(), "--verify".into(), args[0].clone()],
            vec![("Operation", "Verify pending installation".into()), ("Package", args[0].clone())],
        )),
        _ => Err("Expected `aether verify installation of <package>`.".into()),
    }
}

fn parse_uninstall(args: &[String]) -> Result<Translation, String> {
    match args.iter().map(|s| s.to_ascii_lowercase()).collect::<Vec<_>>().iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [_] => Ok(Translation::new(vec!["uninstall".into(), args[0].clone()], vec![("Package", args[0].clone())])),
        [_, "with", "preview"] => Ok(Translation::new(vec!["uninstall".into(), "--preview".into(), args[0].clone()], vec![("Package", args[0].clone()), ("Mode", "Preview".into())])),
        [_, "with", other] => {
            validation::reject_implicit_yes(other)?;
            Err(format!("Unknown option `{other}` for `uninstall`. Expected `with preview`."))
        }
        _ => Err("Expected `aether uninstall <package> [with preview]`.".into()),
    }
}

fn parse_inspect(args: &[String]) -> Result<Translation, String> {
    match args.iter().map(|s| s.to_ascii_lowercase()).collect::<Vec<_>>().iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [_] => Ok(Translation::new(vec!["inspect".into(), args[0].clone()], vec![("Path", args[0].clone())])),
        [_, "with", "signature"] | [_, "with", "signatures"] => Ok(Translation::new(vec!["inspect".into(), "--signature".into(), args[0].clone()], vec![("Path", args[0].clone()), ("Mode", "Signature diagnostic".into())])),
        _ => Err("Expected `aether inspect <apk|.aet> [with signature]`.".into()),
    }
}

fn parse_diagnose(args: &[String]) -> Result<Translation, String> {
    let [apk] = args else {
        return Err("Expected `aether diagnose <apk>`.".into());
    };
    Ok(Translation::new(vec!["doctor".into(), apk.clone()], vec![("Operation", "Static APK doctor".into()), ("APK", apk.clone())]))
}

fn parse_resolve(args: &[String]) -> Result<Translation, String> {
    let [target] = args else {
        return Err("Expected `aether resolve <target>`.".into());
    };
    Ok(Translation::new(vec!["resolve".into(), target.clone()], vec![("Target", target.clone())]))
}

fn parse_call_or_probe(verb: &str, args: &[String]) -> Result<Translation, String> {
    let mut timeout = None;
    let mut positionals = Vec::new();
    let mut i = 0usize;
    while i < args.len() {
        let w = vocabulary::lower(&args[i]);
        if w == "for" || (w == "with" && args.get(i + 1).is_some_and(|n| n.eq_ignore_ascii_case("timeout"))) {
            let start = if w == "for" { i + 1 } else { i + 2 };
            let raw = args.get(start).ok_or("Expected a duration for timeout.")?;
            let (secs, step) = consume_duration(raw, args.get(start + 1).map(String::as_str))?;
            timeout = Some(validation::check_tool_timeout(secs)?);
            // start points at the number. The duration step already includes
            // its introducer, so leave the next ABI argument for the loop.
            i = start + step - 1;
        } else {
            positionals.push(args[i].clone());
            i += 1;
        }
    }
    let mut argv = vec![verb.to_owned()];
    let mut details = Vec::new();
    if let Some(secs) = timeout {
        argv.push("--timeout".into());
        argv.push(secs.to_string());
        details.push(("Timeout", format!("{secs} seconds")));
    }
    argv.extend(positionals);
    Ok(Translation::new(argv, details))
}

fn parse_test(args: &[String]) -> Result<Translation, String> {
    let mut argv = vec!["test".into()];
    let mut watch = false;
    let mut suites = Vec::new();
    let mut only = Vec::new();
    let mut hold = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].to_ascii_lowercase().as_str() {
            "with" if args.get(i + 1).is_some_and(|w| w.eq_ignore_ascii_case("watch")) => {
                watch = true;
                i += 2;
            }
            "for" => {
                let raw = args.get(i + 1).ok_or("Expected a duration after `for`.")?;
                let (secs, step) = consume_duration(raw, args.get(i + 2).map(String::as_str))?;
                hold = Some(validation::check_hold_seconds(secs)?);
                i += step;
            }
            "only" => {
                let case = args.get(i + 1).ok_or("Expected a case name after `only`.")?;
                only.push(case.clone());
                i += 2;
            }
            _ => {
                suites.push(args[i].clone());
                i += 1;
            }
        }
    }
    if watch {
        argv.push("--watch".into());
    }
    argv.extend(suites.clone());
    if let Some(s) = hold {
        argv.push("--hold".into());
        argv.push(s.to_string());
    }
    for case in &only {
        argv.push("--only".into());
        argv.push(case.clone());
    }
    let mut details = vec![("Suites", suites.join(", "))];
    if let Some(s) = hold { details.push(("Hold", format!("{s} seconds"))); }
    if watch { details.push(("Watch", "Enabled".into())); }
    Ok(Translation::new(argv, details))
}

fn parse_activity(args: &[String]) -> Result<Translation, String> {
    // `activity <install|open|preview|run> <apk> in environment <env> [for <dur>]`
    if args.len() >= 5 && args[2].eq_ignore_ascii_case("in") && matches!(args[3].to_ascii_lowercase().as_str(), "environment" | "env") {
        let (action, apk, env) = (&args[0], &args[1], &args[4]);
        let mut argv = vec!["activity".into(), action.clone(), env.clone(), apk.clone()];
        let mut details = vec![("Action", action.clone()), ("Environment", env.clone()), ("APK", apk.clone())];
        if let Some(rest) = args.get(5..) && !rest.is_empty() {
            if rest.first().is_some_and(|w| w.eq_ignore_ascii_case("for")) {
                let raw = rest.get(1).ok_or("Expected duration after `for`.")?;
                let (secs, step) = consume_duration(raw, rest.get(2).map(String::as_str))?;
                let hold = validation::check_hold_seconds(secs)?;
                // This is the last clause accepted by the activity runner.
                if step != rest.len() {
                    return Err("Unexpected trailing arguments after activity duration.".into());
                }
                argv.push("--hold".into());
                argv.push(hold.to_string());
                details.push(("Duration", format!("{hold} seconds")));
            } else {
                return Err("Expected `for <duration>` after environment name.".into());
            }
        }
        return Ok(Translation::new(argv, details));
    }
    Err("Expected `aether activity <install|open|preview|run> <apk> in environment <env> [for <dur>]`.".into())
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

fn consume_duration(raw: &str, unit: Option<&str>) -> Result<(u32, usize), String> {
    if let Some(secs) = unit.and_then(|unit| vocabulary::parse_duration_unit(raw, Some(unit))) {
        return Ok((secs, 3));
    }
    if let Some(secs) = vocabulary::parse_duration_unit(raw, None) {
        return Ok((secs, 2));
    }
    if let Ok(secs) = raw.parse::<u32>() {
        return Ok((secs, 2));
    }
    Err(format!(
        "Invalid duration `{raw}`. Expected e.g. `30 seconds`, `2 minutes`, or `30s`."
    ))
}

fn push_unique<T: PartialEq>(list: &mut Vec<T>, item: T) {
    if !list.contains(&item) {
        list.push(item);
    }
}
