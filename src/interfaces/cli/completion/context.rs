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
    // Filter out already-used non-repeatable clauses and match prefix.
    out.retain(|c| c.value.starts_with(current) || c.value.to_ascii_lowercase().starts_with(&current.to_ascii_lowercase()));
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

fn compute_raw(prev: &[String], current: &str) -> Vec<Candidate> {
    if prev.is_empty() {
        return vocabulary::TOP_VERBS
            .iter()
            .map(|(v, d)| Candidate::new(*v, *d))
            .collect();
    }
    let last = prev.last().map(String::as_str).unwrap_or("");
    let verb = prev[0].as_str();

    // Prepositional continuations across natural commands.
    match last {
        "on" | "--regime" => {
            return vocabulary::REGIMES
                .iter()
                .map(|(v, d)| Candidate::new(*v, *d))
                .collect();
        }
        "without" => {
            return vec![
                Candidate::new("evidence", "Do not retain session evidence"),
            ];
        }
        "as" => {
            return vec![
                Candidate::new("html", "Export offline interactive HTML report"),
                Candidate::new("json", "Export structured JSON"),
            ];
        }
        "--focus" => {
            return vocabulary::PROFILE_FOCUSES
                .iter()
                .map(|(v, d)| Candidate::new(*v, *d))
                .collect();
        }
        "--tab" => {
            return vocabulary::DASHBOARD_TABS
                .iter()
                .map(|t| Candidate::new(*t, "Dashboard tab"))
                .collect();
        }
        "--env" | "environment" => {
            return dynamic_environments();
        }
        "in" => {
            if prev.iter().any(|w| w == "dashboard") {
                return vocabulary::DASHBOARD_TABS
                    .iter()
                    .map(|t| Candidate::new(*t, "Dashboard tab"))
                    .collect();
            }
            return vec![
                Candidate::new("ephemeral mode", "Disposable session data"),
                Candidate::new("automation mode", "Automation mode (checks stay ON)"),
                Candidate::new("environment", "Named persistent environment"),
                Candidate::new("diagnostic mode", "Run with profiling"),
                Candidate::new("full diagnostic mode", "Deep profiling across all dimensions"),
            ];
        }
        "with" => {
            return match verb {
                "install" => vec![
                    Candidate::new("preview", "Preview APK metadata without installing"),
                    Candidate::new("update", "Allow update preserving data"),
                ],
                "uninstall" | "reset" => vec![
                    Candidate::new("preview", "Show what would be removed without changing data"),
                ],
                "inspect" => vec![
                    Candidate::new("signature", "Run signature diagnostic"),
                ],
                "test" => vec![
                    Candidate::new("watch", "Watch mode"),
                ],
                _ => vocabulary::RUN_WITH_SUGGESTIONS
                    .iter()
                    .map(|(v, d)| Candidate::new(*v, *d))
                    .collect(),
            };
        }
        "and" => {
            if prev.iter().any(|w| w.contains("profiling") || w == "--profile" || w == "diagnostics" || w == "benchmark" || w == "--bench") {
                return vec![
                    Candidate::new("export as html", "Export offline HTML report"),
                    Candidate::new("export as json", "Export JSON output"),
                ];
            }
            return vec![
                Candidate::new("cpu profiling", "Include CPU sampling"),
                Candidate::new("memory profiling", "Include memory profiling"),
                Candidate::new("warnings", "Include warning logs"),
                Candidate::new("policy", "Include policy logs"),
            ];
        }
        "for" if matches!(verb, "allow" | "deny" | "reset" | "show" | "list") => {
            return dynamic_apps();
        }
        _ => {}
    }

    match (verb, prev.len()) {
        ("run" | "open" | "stop" | "resolve" | "uninstall" | "reset" | "benchmark" | "profile", 1) => {
            let mut items = dynamic_apps();
            if verb == "run" || verb == "profile" {
                items.extend(complete_paths(current, &["apk", "aet"]));
            }
            items
        }
        ("run", _) => vec![
            Candidate::new("on", "Select execution regime"),
            Candidate::new("in", "Select execution mode or environment"),
            Candidate::new("with", "Enable additional capabilities"),
            Candidate::new("without", "Disable optional capabilities"),
            Candidate::new("for", "Set execution duration"),
            Candidate::new("--bench", "Measure startup performance"),
            Candidate::new("--profile", "Analyze runtime behavior"),
        ],
        ("open", _) => vec![
            Candidate::new("on", "Select execution regime"),
            Candidate::new("with", "Enable logs"),
            Candidate::new("for", "Set execution duration"),
        ],
        ("profile", _) => {
            let mut items: Vec<Candidate> = vocabulary::PROFILE_FOCUSES
                .iter()
                .map(|(v, d)| Candidate::new(*v, *d))
                .collect();
            items.push(Candidate::new("with", "Enable full diagnostics"));
            items.push(Candidate::new("and", "Export report"));
            items
        }
        ("install" | "doctor" | "diagnose" | "inspect", 1) => {
            complete_paths(current, if verb == "inspect" { &["apk", "aet"] } else { &["apk"] })
        }
        ("probe", 1) => complete_paths(current, &["so", "apk"]),
        ("call", 1) => complete_paths(current, &["so"]),
        ("allow" | "deny", 1) => vocabulary::PERMISSION_MAP
            .iter()
            .map(|(a, o)| Candidate::new(*a, *o))
            .collect(),
        ("show" | "list", 1) => vec![
            Candidate::new("installed apps", "List installed containers"),
            Candidate::new("apps", "List admitted apps"),
            Candidate::new("permissions", "List app permissions"),
            Candidate::new("environments", "List named environments"),
            Candidate::new("accounts", "List local account metadata"),
            Candidate::new("dashboard", "Open monitoring dashboard"),
            Candidate::new("display zoom", "Show current display zoom"),
            Candidate::new("microg status", "Show ADR 104 compatibility status"),
            Candidate::new("available tests", "List available M06 tests"),
        ],
        ("completion", 1) => vec![
            Candidate::new("zsh", "Print Zsh completion script"),
            Candidate::new("bash", "Print Bash completion script"),
            Candidate::new("fish", "Print Fish completion script"),
            Candidate::new("install", "Install completion into shell config"),
            Candidate::new("uninstall", "Remove installed completion block"),
            Candidate::new("status", "Show completion installation status"),
        ],
        ("completion", 2) if matches!(last, "install" | "uninstall") => vec![
            Candidate::new("zsh", "Zsh"),
            Candidate::new("bash", "Bash"),
            Candidate::new("fish", "Fish"),
        ],
        ("help", 1) => vec![
            Candidate::new("run", "Run command help"),
            Candidate::new("profile", "Profiler command help"),
            Candidate::new("permissions", "Permissions help"),
            Candidate::new("benchmark", "Benchmark help"),
            Candidate::new("natural", "Natural grammar reference"),
            Candidate::new("examples", "Curated CLI examples"),
        ],
        ("test", 1) => vocabulary::TEST_SUITES
            .iter()
            .map(|(v, d)| Candidate::new(*v, *d))
            .collect(),
        ("microg", 1) => vec![
            Candidate::new("status", "Show ADR 104 status"),
            Candidate::new("enable", "Enable (requires --accept-warning)"),
            Candidate::new("disable", "Disable ADR 104 compatibility"),
        ],
        ("gapps", 1) => vec![Candidate::new("inspect", "List the content of a distribution ZIP")],
        ("accounts", 1) => vec![
            Candidate::new("list", "List local accounts"),
            Candidate::new("remove", "Remove account by type and name"),
            Candidate::new("show", "Let an app see an account"),
            Candidate::new("hide", "Hide an account from an app"),
        ],
        ("display", 1) => vec![
            Candidate::new("zoom", "Get or set display zoom"),
            Candidate::new("graphics", "Get or set the graphics engine"),
            Candidate::new("window", "Get or set the shape of new windows"),
        ],
        ("display", 2) if last == "window" => vec![
            Candidate::new("16:9", "New windows open wide"),
            Candidate::new("9:16", "New windows open tall"),
            Candidate::new("size", "The size kept for an app"),
            Candidate::new("reset", "Back to the initial size of an app"),
        ],
        ("display", 2) if last == "zoom" => vocabulary::ZOOM_LEVELS
            .iter()
            .map(|z| Candidate::new(z.to_string(), "Display zoom percent"))
            .collect(),
        _ => Vec::new(),
    }
}

fn dynamic_apps() -> Vec<Candidate> {
    let mut items = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for app in aether::android::admission::AdmittedApp::all() {
        if seen.insert(app.stem().to_owned()) {
            items.push(Candidate::new(app.stem(), app.package()));
        }
    }
    #[cfg(feature = "keystore")]
    if let Ok(containers) = aether::activity::container_states() {
        for (pkg, _) in containers {
            if seen.insert(pkg.clone()) {
                items.push(Candidate::new(pkg, "installed .aet container"));
            }
        }
    }
    items
}

fn dynamic_environments() -> Vec<Candidate> {
    #[cfg(feature = "keystore")]
    if let Ok(names) = aether::activity::environments() {
        return names
            .into_iter()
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
            out.push(Candidate::new(shown, "directory"));
        } else if path.extension().and_then(|e| e.to_str()).is_some_and(|ext| exts.contains(&ext)) {
            let shown = if dir == Path::new(".") && !prefix.starts_with("./") {
                name
            } else {
                path.display().to_string()
            };
            out.push(Candidate::new(shown, "file"));
        }
    }
    out
}
