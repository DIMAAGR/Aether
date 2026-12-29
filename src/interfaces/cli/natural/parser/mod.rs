//! Deterministic parser translating natural English CLI invocations into
//! canonical traditional `argv` without side effects, AI, or shell evaluation.

mod launch;
mod permissions;

pub(crate) use launch::parse_profile_command;
use launch::{parse_benchmark, parse_run_like};
use permissions::{parse_allow_deny_reset, parse_remove, parse_set, parse_toggle};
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
