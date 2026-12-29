//! Dynamic lightweight contextual completion engine (`aether __complete`).
//! Uses only static grammar tables plus fast directory/receipt lookups: never
//! starts JVM/ART, never reads full APKs, never hashes, never uses network.

use crate::interfaces::cli::natural::vocabulary;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Candidate {
    pub(crate) value: String,
    pub(crate) description: String,
}

impl Candidate {
    fn new(value: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            description: description.into(),
        }
    }
}

/// Computes valid contextual completions for `words` (arguments after `aether`),
/// where the last element is the prefix currently being typed.
pub(crate) fn complete(words: &[String]) -> Vec<Candidate> {
    let (prev, current) = match words.split_last() {
        Some((last, init)) => (init, last.as_str()),
        None => (&[][..], ""),
    };
    let mut out = compute_raw(prev, current);
    out.retain(|c| !already_used(prev, &c.value));
    out
}

fn already_used(prev: &[String], cand: &str) -> bool {
    match cand {
        "on" | "without" | "for" | "--bench" | "--profile" | "--ephemeral" | "--automation" | "--no-evidence" => {
            prev.iter().any(|w| w == cand)
        }
        _ => false,
    }
}

fn matches_prefix(value: &str, prefix: &str) -> bool {
    // A typed prefix can end midway through a different UTF-8 character
    // in the candidate. Compare bytes without slicing a str or folding names.
    value
        .as_bytes()
        .get(..prefix.len())
        .is_some_and(|s| s.eq_ignore_ascii_case(prefix.as_bytes()))
}

fn compute_raw(prev: &[String], current: &str) -> Vec<Candidate> {
    let choices = |pairs: &[(&str, &str)]| -> Vec<Candidate> {
        pairs
            .iter()
            .filter(|(value, _)| matches_prefix(value, current))
            .map(|&(value, description)| Candidate::new(value, description))
            .collect()
    };
    if prev.is_empty() {
        return choices(vocabulary::TOP_VERBS);
    }
    let last = prev.last().map(String::as_str).unwrap_or("");
    let verb = prev[0].as_str();

    // Prepositional continuations across natural commands.
    match last {
        "on" | "--regime" => {
            return choices(vocabulary::REGIMES);
        }
        "without" => {
            return choices(&[
                ("evidence", "Do not retain session evidence"),
            ]);
        }
        "as" => {
            return choices(&[
                ("html", "Export offline interactive HTML report"),
                ("json", "Export structured JSON"),
            ]);
        }
        "--focus" => {
            return choices(vocabulary::PROFILE_FOCUSES);
        }
        "--tab" => {
            return vocabulary::DASHBOARD_TABS
                .iter()
                .filter(|t| matches_prefix(t, current))
                .map(|t| Candidate::new(*t, "Dashboard tab"))
                .collect();
        }
        "--env" | "environment" => {
            return dynamic_environments(current);
        }
        "in" => {
            if prev.iter().any(|w| w == "dashboard") {
                return vocabulary::DASHBOARD_TABS
                    .iter()
                    .filter(|t| matches_prefix(t, current))
                    .map(|t| Candidate::new(*t, "Dashboard tab"))
                    .collect();
            }
            return choices(&[
                ("ephemeral mode", "Disposable session data"),
                ("automation mode", "Automation mode (checks stay ON)"),
                ("environment", "Named persistent environment"),
                ("diagnostic mode", "Run with profiling"),
                ("full diagnostic mode", "Deep profiling across all dimensions"),
            ]);
        }
        "with" => {
            return match verb {
                "install" => choices(&[
                    ("preview", "Preview APK metadata without installing"),
                    ("update", "Allow update preserving data"),
                ]),
                "uninstall" | "reset" => choices(&[
                    ("preview", "Show what would be removed without changing data"),
                ]),
                "inspect" => choices(&[
                    ("signature", "Run signature diagnostic"),
                ]),
                "test" => choices(&[
                    ("watch", "Watch mode"),
                ]),
                _ => choices(vocabulary::RUN_WITH_SUGGESTIONS),
            };
        }
        "and" => {
            if prev.iter().any(|w| w.contains("profiling") || w == "--profile" || w == "diagnostics" || w == "benchmark" || w == "--bench") {
                return choices(&[
                    ("export as html", "Export offline HTML report"),
                    ("export as json", "Export JSON output"),
                ]);
            }
            return choices(&[
                ("cpu profiling", "Include CPU sampling"),
                ("memory profiling", "Include memory profiling"),
                ("warnings", "Include warning logs"),
                ("policy", "Include policy logs"),
            ]);
        }
        "for" if matches!(verb, "allow" | "deny" | "reset" | "show" | "list") => {
            return dynamic_apps(current);
        }
        _ => {}
    }

    match (verb, prev.len()) {
        ("run" | "open" | "stop" | "resolve" | "uninstall" | "reset" | "benchmark" | "profile", 1) => {
            let mut items = dynamic_apps(current);
            if verb == "run" || verb == "profile" {
                items.extend(complete_paths(current, &["apk", "aet"]));
            }
            items
        }
        ("run", _) => choices(&[
            ("on", "Select execution regime"),
            ("in", "Select execution mode or environment"),
            ("with", "Enable additional capabilities"),
            ("without", "Disable optional capabilities"),
            ("for", "Set execution duration"),
            ("--bench", "Measure startup performance"),
            ("--profile", "Analyze runtime behavior"),
        ]),
        ("open", _) => choices(&[
            ("on", "Select execution regime"),
            ("with", "Enable logs"),
            ("for", "Set execution duration"),
        ]),
        ("profile", _) => {
            let mut items: Vec<Candidate> = choices(vocabulary::PROFILE_FOCUSES);
            for (value, description) in [("with", "Enable full diagnostics"), ("and", "Export report")] {
                if matches_prefix(value, current) {
                    items.push(Candidate::new(value, description));
                }
            }
            items
        }
        ("install" | "doctor" | "diagnose" | "inspect", 1) => {
            complete_paths(current, if verb == "inspect" { &["apk", "aet"] } else { &["apk"] })
        }
        ("probe", 1) => complete_paths(current, &["so", "apk"]),
        ("call", 1) => complete_paths(current, &["so"]),
        ("allow" | "deny", 1) => choices(vocabulary::PERMISSION_MAP),
        ("show" | "list", 1) => choices(&[
            ("installed apps", "List installed containers"),
            ("apps", "List admitted apps"),
            ("permissions", "List app permissions"),
            ("environments", "List named environments"),
            ("accounts", "List local account metadata"),
            ("dashboard", "Open monitoring dashboard"),
            ("display zoom", "Show current display zoom"),
            ("microg status", "Show ADR 104 compatibility status"),
            ("available tests", "List available M06 tests"),
        ]),
        ("completion", 1) => choices(&[
            ("zsh", "Print Zsh completion script"),
            ("bash", "Print Bash completion script"),
            ("fish", "Print Fish completion script"),
            ("install", "Install completion into shell config"),
            ("uninstall", "Remove installed completion block"),
            ("status", "Show completion installation status"),
        ]),
        ("completion", 2) if matches!(last, "install" | "uninstall") => choices(&[
            ("zsh", "Zsh"),
            ("bash", "Bash"),
            ("fish", "Fish"),
        ]),
        ("help", 1) => choices(&[
            ("run", "Run command help"),
            ("profile", "Profiler command help"),
            ("permissions", "Permissions help"),
            ("benchmark", "Benchmark help"),
            ("natural", "Natural grammar reference"),
            ("examples", "Curated CLI examples"),
        ]),
        ("test", 1) => choices(vocabulary::TEST_SUITES),
        ("microg", 1) => choices(&[
            ("status", "Show ADR 104 status"),
            ("enable", "Enable (requires --accept-warning)"),
            ("disable", "Disable ADR 104 compatibility"),
        ]),
        ("gapps", 1) => choices(&[("inspect", "List the content of a distribution ZIP")]),
        ("accounts", 1) => choices(&[
            ("list", "List local accounts"),
            ("remove", "Remove account by type and name"),
            ("show", "Let an app see an account"),
            ("hide", "Hide an account from an app"),
        ]),
        ("display", 1) => choices(&[
            ("zoom", "Get or set display zoom"),
            ("graphics", "Get or set the graphics engine"),
            ("window", "Get or set the shape of new windows"),
        ]),
        ("display", 2) if last == "window" => choices(&[
            ("16:9", "New windows open wide"),
            ("9:16", "New windows open tall"),
            ("size", "The size kept for an app"),
            ("reset", "Back to the initial size of an app"),
        ]),
        ("display", 2) if last == "zoom" => aether::display::ZOOM_LEVELS
            .iter()
            .map(u32::to_string)
            .filter(|z| matches_prefix(z, current))
            .map(|z| Candidate::new(z, "Display zoom percent"))
            .collect(),
        _ => Vec::new(),
    }
}

fn dynamic_apps(current: &str) -> Vec<Candidate> {
    // Deduplicate only matching names, preserving registry precedence and
    // exact spelling. The set borrows names for this request only.
    let mut items = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for app in aether::android::admission::AdmittedApp::all() {
        let stem = app.stem();
        if matches_prefix(stem, current) && seen.insert(stem) {
            items.push(Candidate::new(stem, app.package()));
        }
    }
    #[cfg(feature = "keystore")]
    if let Ok(containers) = aether::activity::container_states() {
        for (pkg, _) in &containers {
            if matches_prefix(pkg, current) && seen.insert(pkg.as_str()) {
                items.push(Candidate::new(pkg, "installed .aet container"));
            }
        }
    }
    items
}

fn dynamic_environments(current: &str) -> Vec<Candidate> {
    #[cfg(not(feature = "keystore"))]
    let _ = current;
    #[cfg(feature = "keystore")]
    if let Ok(names) = aether::activity::environments() {
        return names
            .into_iter()
            .filter(|n| matches_prefix(n, current))
            .map(|n| Candidate::new(n, "named environment"))
            .collect();
    }
    Vec::new()
}

fn complete_paths(prefix: &str, exts: &[&str]) -> Vec<Candidate> {
    use std::path::Path;
    let p = Path::new(prefix);
    let (dir, leaf_prefix) = if prefix.ends_with('/') {
        (p, "")
    } else {
        (p.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new(".")), p.file_name().and_then(|s| s.to_str()).unwrap_or(""))
    };
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in rd.flatten().take(64) {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with(leaf_prefix) {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            let shown = if dir == Path::new(".") && !prefix.starts_with("./") {
                format!("{name}/")
            } else {
                format!("{}/", path.display())
            };
            if matches_prefix(&shown, prefix) {
                out.push(Candidate::new(shown, "directory"));
            }
        } else if path.extension().and_then(|e| e.to_str()).is_some_and(|ext| exts.contains(&ext)) {
            let shown = if dir == Path::new(".") && !prefix.starts_with("./") {
                name
            } else {
                path.display().to_string()
            };
            if matches_prefix(&shown, prefix) {
                out.push(Candidate::new(shown, "file"));
            }
        }
    }
    out
}
