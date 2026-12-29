//! Translate administrative requests without granting or implying consent.
use super::{Translation, validation, vocabulary};

pub(super) fn parse_allow_deny_reset(verb: &str, args: &[String]) -> Result<Translation, String> {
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

pub(super) fn parse_set(args: &[String]) -> Result<Translation, String> {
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

pub(super) fn parse_toggle(verb: &str, args: &[String]) -> Result<Translation, String> {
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

pub(super) fn parse_remove(args: &[String]) -> Result<Translation, String> {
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
