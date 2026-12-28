//! Aether Natural CLI: deterministic English grammar mapped onto the exact
//! traditional CLI commands, validations, and Core contracts.

pub(crate) mod examples;
pub(crate) mod grammar;
pub(crate) mod parser;
pub(crate) mod suggestions;
pub(crate) mod validation;
pub(crate) mod vocabulary;

pub(crate) use grammar::Translation;
pub(crate) use parser::{parse_profile_command, translate};

/// Side-effect-free explanation for `aether explain <command...>`.
pub(crate) fn explain(args: &[String]) -> Result<String, String> {
    if args.is_empty() {
        return Err("Expected a command after `explain`.\n\nExample:\n  aether explain run uptodown on quickcore with logs for 30 seconds".into());
    }
    let translated = if args[0].eq_ignore_ascii_case("profile") {
        parse_profile_command(&args[1..])?
    } else if let Some(t) = translate(args)? {
        t
    } else {
        Translation::new(
            args.to_vec(),
            vec![("Mode", "Traditional CLI syntax (passed through unchanged)".into())],
        )
    };
    let mut out = String::new();
    let width = translated
        .details
        .iter()
        .map(|(k, _)| k.len())
        .max()
        .unwrap_or(16)
        .max(16);
    for (k, v) in &translated.details {
        out.push_str(&format!("{k:<width$}  {v}\n"));
    }
    for note in &translated.notes {
        out.push_str(&format!("\nNote: {note}\n"));
    }
    out.push_str("\nEquivalent command:\n\n  ");
    out.push_str(&translated.equivalent_command());
    out.push('\n');
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_owned).collect()
    }

    fn eq(natural: &str, expected: &[&str]) {
        let got = translate(&args(natural))
            .unwrap_or_else(|e| panic!("failed `{natural}`: {e}"))
            .unwrap_or_else(|| panic!("expected natural translation for `{natural}`"));
        assert_eq!(got.argv, expected, "for `{natural}`");
    }

    #[test]
    fn traditional_commands_pass_through_unchanged() {
        for cmd in [
            "run counter --regime quickcore -l --hold 30",
            "open counter -l --hold 5",
            "stop counter --env lab",
            "install --yes app.apk",
            "uninstall --preview org.example",
            "reset --yes org.example",
            "permission allow org.example android.permission.CAMERA",
            "list apps --json",
            "list permissions --json --icons",
            "env list --json",
            "microg status",
            "gapps inspect --json open_gapps.zip",
            "accounts list --json",
            "inspect --signature app.apk",
            "doctor app.apk",
            "call --timeout 5 lib.so sym 1 2",
            "probe app.apk",
        ] {
            assert_eq!(translate(&args(cmd)).unwrap(), None, "must stay traditional: {cmd}");
        }
    }

    #[test]
    fn run_and_open_equivalences_match_traditional_argv() {
        eq(
            "run uptodown on quickcore with logs for 30 seconds",
            &["run", "uptodown", "--regime", "quickcore", "-l", "--hold", "30"],
        );
        eq(
            "run uptodown for 2 minutes on hybrid with error logs only without evidence",
            &["run", "uptodown", "--regime", "hybrid", "--no-evidence", "-l", "--only", "err", "--hold", "120"],
        );
        eq(
            "run uptodown with logs only errors and warnings",
            &["run", "uptodown", "-l", "--only", "err,warn"],
        );
        eq(
            "run uptodown in ephemeral mode with logs",
            &["run", "uptodown", "--ephemeral", "-l"],
        );
        eq(
            "run uptodown in automation mode on quickcore",
            &["run", "uptodown", "--regime", "quickcore", "--automation"],
        );
        eq(
            "run uptodown in environment laboratory",
            &["run", "uptodown", "--env", "laboratory"],
        );
        eq(
            "open vlc on quickcore with logs for 15 seconds",
            &["open", "vlc", "--regime", "quickcore", "-l", "--hold", "15"],
        );
        eq(
            "stop vlc in environment laboratory",
            &["stop", "vlc", "--env", "laboratory"],
        );
    }

    #[test]
    fn benchmark_and_profiler_equivalences() {
        eq(
            "run calculator with benchmark repeated 10 times",
            &["run", "calculator", "--bench", "--repeat", "10"],
        );
        eq(
            "benchmark calculator on quickcore 10 times",
            &["run", "calculator", "--regime", "quickcore", "--bench", "--repeat", "10"],
        );
        eq(
            "benchmark calculator and export as json",
            &["run", "calculator", "--bench", "--json"],
        );
        eq(
            "run uptodown with memory and cpu profiling and export as html to report.html",
            &["run", "uptodown", "--profile", "--focus", "memory,cpu", "--html", "--out", "report.html"],
        );
        eq(
            "run uptodown in full diagnostic mode and export as html",
            &["run", "uptodown", "--profile", "--focus", "all", "--deep", "--html"],
        );
        let p = parse_profile_command(&args("uptodown memory and export as json")).unwrap();
        assert_eq!(p.argv, ["run", "uptodown", "--profile", "--focus", "memory", "--json"]);
        // Strict separation between benchmark and profiler.
        assert!(translate(&args("run uptodown with benchmark and profiling")).is_err());
        assert!(translate(&args("run uptodown with benchmark for 10 seconds")).is_err());
        assert!(translate(&args("open vlc with benchmark")).is_err());
    }

    #[test]
    fn management_permissions_and_safety_guards() {
        eq("show installed apps as json", &["list", "installed", "--json"]);
        eq("show permissions for uptodown as json", &["list", "permissions", "--package", "uptodown", "--json"]);
        eq("allow camera for uptodown", &["permission", "allow", "uptodown", "android.permission.CAMERA"]);
        eq("deny microphone for uptodown", &["permission", "deny", "uptodown", "android.permission.RECORD_AUDIO"]);
        eq("reset camera permission for uptodown", &["permission", "reset", "uptodown", "android.permission.CAMERA"]);
        eq("allow notifications for uptodown", &["permission", "allow", "uptodown", "android.permission.POST_NOTIFICATIONS"]);
        eq("set display zoom to 125%", &["display", "zoom", "125"]);
        eq("show window shape", &["display", "window"]);
        eq("set window shape to 9:16", &["display", "window", "9:16"]);
        eq("set display window to wide", &["display", "window", "16:9"]);
        eq("show display graphics", &["display", "graphics"]);
        eq("show graphics engine", &["display", "graphics"]);
        eq("set display graphics to zephyr", &["display", "graphics", "zephyr"]);
        eq("set graphics engine to legacy", &["display", "graphics", "legacy"]);
        eq("show microg status", &["microg", "status"]);
        eq("disable microg compatibility", &["microg", "disable"]);
        eq("enable microg compatibility", &["microg", "enable"]);
        eq("enable microg compatibility with accepted warning", &["microg", "enable", "--accept-warning"]);
        eq("install app.apk with preview", &["install", "--preview", "app.apk"]);
        eq("uninstall uptodown with preview", &["uninstall", "--preview", "uptodown"]);
        eq("reset uptodown with preview", &["reset", "--preview", "uptodown"]);
        eq("check app.apk before installation", &["install", "--check", "app.apk"]);
        eq("verify installation of uptodown", &["install", "--verify", "uptodown"]);
        eq("inspect app.apk with signature", &["inspect", "--signature", "app.apk"]);
        eq("diagnose app.apk", &["doctor", "app.apk"]);
        eq("show compact dashboard for run 123 in memory tab".replace("memory", "Performance").as_str(), &["dashboard", "--compact", "--run", "123", "--tab", "Performance"]);
        eq("test graphics for 30 seconds", &["test", "graphics", "--hold", "30"]);
        eq("test local with watch", &["test", "--watch", "local"]);
        eq("show available tests", &["test", "m06", "--list"]);

        // Ambiguous sensitive permission MUST be rejected with alternatives.
        let err = translate(&args("allow storage access for uptodown")).unwrap_err();
        assert!(err.contains("MANAGE_EXTERNAL_STORAGE") && err.contains("WRITE_EXTERNAL_STORAGE"), "{err}");

        // Destructive operations NEVER imply --yes.
        assert!(translate(&args("install app.apk with yes")).is_err());
        assert!(translate(&args("uninstall uptodown with yes")).is_err());
        assert!(translate(&args("reset environment lab yes")).is_err());
    }

    #[test]
    fn reserved_words_unicode_spaces_and_typos() {
        // Spaces, Unicode, and reserved-word collisions preserved verbatim from argv.
        let argv = vec![
            "run".into(),
            "for".into(),
            "in".into(),
            "environment".into(),
            "café lab; rm -rf /".into(),
            "on".into(),
            "quickcore".into(),
        ];
        let t = translate(&argv).unwrap().unwrap();
        assert_eq!(t.argv, ["run", "for", "--regime", "quickcore", "--env", "café lab; rm -rf /"]);

        // Typos yield suggestions without executing.
        let typo = translate(&args("run uptodown with memry profiling")).unwrap_err();
        assert!(typo.contains("Did you mean?") && typo.contains("memory"), "{typo}");
        let missing = translate(&args("run uptodown on")).unwrap_err();
        assert!(missing.contains("quickcore") && missing.contains("hybrid"), "{missing}");
        // Explain is pure and renders equivalent command.
        let ex = explain(&args("run uptodown on quickcore with logs for 30 seconds")).unwrap();
        assert!(ex.contains("aether run uptodown --regime quickcore -l --hold 30"), "{ex}");
    }
}
