//! Applications and the compatibility that recorded evidence supports.
use crate::{
    board,
    journal::{APPS, ROOT, clean, field, json},
    sessions::{Session, app_name},
    workspace::unix,
};
use serde_json::Value;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

const FIXTURES: &str = "tests/fixtures/visual-probes/verified.lock";
const APPROVED_LOT: &str = "tasks/evidencias/118/m06-f5779874ca.json";
const SCREENS: &str = "tasks/evidencias/118";

/// Opening a window never reaches `Functional`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Verdict {
    NotTested,
    Inspected,
    Installs,
    Boots,
    Partial,
    Functional,
    Failed,
    Blocked,
}
impl Verdict {
    pub const ALL: [Self; 8] = [
        Self::Inspected,
        Self::NotTested,
        Self::Installs,
        Self::Boots,
        Self::Partial,
        Self::Functional,
        Self::Failed,
        Self::Blocked,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::NotTested => "Not tested",
            Self::Inspected => "APK inspected",
            Self::Installs => "Install approved",
            Self::Boots => "Boot approved",
            Self::Partial => "Partial",
            Self::Functional => "Functional demo",
            Self::Failed => "Failed",
            Self::Blocked => "Blocked",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Passed,
    Failed,
    Pending,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scenario {
    pub name: &'static str,
    /// Executor case that proves it. Empty when no case exists yet.
    pub case: String,
    pub outcome: Outcome,
}

#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub name: String,
    pub package: String,
    pub version: String,
    pub own: bool,
    pub source: String,
    pub digest: String,
    pub abi: String,
    pub sdk: String,
    pub permissions: Vec<String>,
    pub limitation: String,
    /// A committed install the runtime can open.
    pub installation: Option<Installation>,
    /// Preserved by the installer, but not admitted by the current profile.
    pub pending: bool,
    pub scenarios: Vec<Scenario>,
    pub screens: Vec<PathBuf>,
    pub verdict: Verdict,
    pub inspected: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Installation {
    pub path: PathBuf,
    pub at: u64,
}

impl App {
    pub fn passed(&self) -> usize {
        self.scenarios
            .iter()
            .filter(|s| s.outcome == Outcome::Passed)
            .count()
    }
    /// Name the CLI resolves.
    pub fn target(&self) -> &str {
        &self.package
    }
    pub fn last<'a>(&self, sessions: &'a [Session]) -> Option<&'a Session> {
        sessions.iter().find(|s| s.package == self.package)
    }
}

/// Scenarios every own application is expected to demonstrate.
fn plan(stem: &str) -> Vec<(&'static str, String)> {
    let mut list = vec![
        ("Install and verify signature", format!("v6-store-{stem}")),
        ("First frame", format!("v6-{stem}")),
        (
            "Pixels match the Android reference",
            format!("v6-pixels-{stem}"),
        ),
        ("Resources released on close", format!("v6-metrics-{stem}")),
    ];
    match stem {
        "hello" => list.push(("Close before the first receipt", "v6-early".into())),
        "counter" => {
            list.push(("Two instances side by side", "v6-same".into()));
            list.push(("Recovery after a lost instance", "v6-loss".into()));
        }
        "input" => list.push(("Keyboard and symbols", "v6-keyboard".into())),
        "layout" => list.push(("Two apps side by side", "v6-distinct".into())),
        _ => (),
    }
    list.push(("Persistence after restart", String::new()));
    list.push(("Rotation", String::new()));
    list
}

fn outcome(status: Option<&str>) -> Outcome {
    match status {
        Some("APPROVED") => Outcome::Passed,
        Some("FAILED") => Outcome::Failed,
        _ => Outcome::Pending,
    }
}

fn judge(scenarios: &[Scenario]) -> Verdict {
    let mut passed = 0;
    let mut frame = None;
    let mut install = None;
    for scenario in scenarios {
        if scenario.outcome == Outcome::Failed {
            return Verdict::Failed;
        }
        passed += usize::from(scenario.outcome == Outcome::Passed);
        // Prefixes only break ties below Partial. Keep checking for failures.
        if passed > 2 {
            continue;
        }
        if frame.is_none() && scenario.name.starts_with("First frame") {
            frame = Some(scenario.outcome);
        }
        if install.is_none() && scenario.name.starts_with("Install") {
            install = Some(scenario.outcome);
        }
    }
    if passed == scenarios.len() {
        Verdict::Functional
    } else if passed > 2 {
        Verdict::Partial
    } else if frame == Some(Outcome::Passed) {
        Verdict::Boots
    } else if install == Some(Outcome::Passed) {
        Verdict::Installs
    } else {
        Verdict::Inspected
    }
}

/// Newest status of each case: live history first, then the approved lot.
fn evidence(recent: &HashMap<String, String>) -> HashMap<String, String> {
    let mut all: HashMap<String, String> = HashMap::new();
    for v in json(Path::new(APPROVED_LOT))["cases"]
        .as_array()
        .into_iter()
        .flatten()
    {
        all.insert(field(v, "name"), field(v, "status"));
    }
    for (k, v) in recent {
        if matches!(v.as_str(), "APPROVED" | "FAILED") {
            all.insert(k.clone(), v.clone());
        }
    }
    all
}

fn installation(package: &str) -> Option<Installation> {
    let path = Path::new(APPS).join(format!("installed-{package}"));
    // The final record is published last, so it marks a committed install.
    let meta = path.join("launcher-v1").symlink_metadata().ok()?;
    Some(Installation {
        at: meta.modified().map(unix).unwrap_or(0),
        path,
    })
}

fn fixtures(recent: &HashMap<String, String>) -> Vec<App> {
    let known = evidence(recent);
    fs::read_to_string(FIXTURES)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut p = l.split_ascii_whitespace();
            let (digest, file, _signer, package, code) =
                (p.next()?, p.next()?, p.next()?, p.next()?, p.next()?);
            let stem = file.strip_suffix(".apk")?;
            let scenarios: Vec<_> = plan(stem)
                .into_iter()
                .map(|(name, case)| Scenario {
                    name,
                    outcome: outcome(known.get(&case).map(String::as_str)),
                    case,
                })
                .collect();
            let screens = ["first", "panel", "close"]
                .iter()
                .map(|s| Path::new(SCREENS).join(format!("{stem}-{s}.png")))
                .filter(|p| p.is_file())
                .collect();
            Some(App {
                name: app_name(package),
                package: clean(package),
                version: format!("1.0 ({code})"),
                own: true,
                source: "Aether fixture".into(),
                digest: clean(digest),
                abi: "DEX only".into(),
                sdk: String::new(),
                permissions: vec![],
                limitation: "Audio plays on a logical output only. Persistence and rotation have no case yet.".into(),
                installation: installation(package),
                pending: false,
                verdict: judge(&scenarios),
                scenarios,
                screens,
                inspected: true,
            })
        })
        .collect()
}

fn words(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(clean))
        .collect()
}

fn external() -> Vec<App> {
    board::inventory()["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| {
            let inspected = v["inspected"] == true;
            let reason = field(v, "reason");
            let name = field(v, "name");
            let package = field(v, "package");
            let abi = words(&v["abi"]);
            App {
                name: if name.contains('.') { app_name(&name) } else { name },
                version: field(v, "version"),
                own: false,
                source: if field(v, "source").starts_with('/') || !inspected {
                    "AOSP"
                } else {
                    "F-Droid"
                }
                .into(),
                digest: field(v, "sha256"),
                abi: if !inspected {
                    String::new()
                } else if abi.is_empty() {
                    "DEX only".into()
                } else {
                    abi.join(", ")
                },
                sdk: match (words(&v["minSdk"]).first(), words(&v["targetSdk"]).first()) {
                    (Some(a), Some(b)) => format!("{a} to {b}"),
                    _ => String::new(),
                },
                permissions: words(&v["deps"])
                    .iter()
                    .filter_map(|d| {
                        let name = d.strip_prefix("uses-permission: name='")?;
                        Some(name.split('\'').next()?.trim_start_matches("android.permission.").into())
                    })
                    .collect(),
                limitation: if !inspected {
                    "Absent from the pinned Android image.".into()
                } else if reason.contains("16 MiB") {
                    "Larger than the 16 MiB accepted by the current profile. Third-party code also waits for AET-062.".into()
                } else {
                    "Third-party code is not admitted until the host isolation of AET-062 is proven.".into()
                },
                installation: None,
                pending: false,
                scenarios: vec![],
                screens: vec![],
                verdict: if inspected { Verdict::Blocked } else { Verdict::NotTested },
                inspected,
                package,
            }
        })
        .collect()
}

/// One line of `aether list apps --json`. The Core owns admission and
/// installation, so an interface repeats its answer instead of guessing it.
fn registry() -> Option<String> {
    crate::workspace::output(crate::workspace::CLI, &["list", "apps", "--json"])
}

fn merge(apps: &mut Vec<App>, listed: &str) {
    for v in listed
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
    {
        let (package, state) = (field(&v, "package"), field(&v, "state"));
        if package.is_empty() || field(&v, "origin") == "fixture" {
            continue;
        }
        let pending = state == "installed-pending-admission";
        let at = match apps.iter().position(|a| a.package == package) {
            Some(i) => i,
            None => {
                apps.push(App {
                    name: app_name(&package),
                    package: package.clone(),
                    version: String::new(),
                    own: false,
                    source: "Third party".into(),
                    digest: String::new(),
                    abi: String::new(),
                    sdk: String::new(),
                    permissions: vec![],
                    limitation: String::new(),
                    installation: None,
                    pending,
                    scenarios: vec![],
                    screens: vec![],
                    verdict: Verdict::Inspected,
                    inspected: true,
                });
                apps.len() - 1
            }
        };
        let app = &mut apps[at];
        // The inventory may describe another build of the same package.
        let digest = field(&v, "sha256");
        if app.digest != digest {
            app.digest = digest;
            app.version = format!("code {}", v["version"]);
            app.sdk = format!("target {}", v["target_sdk"]);
        }
        app.pending = pending;
        if pending {
            app.verdict = Verdict::Blocked;
            app.limitation =
                "Installed and preserved. The current profile does not admit it yet (AET-062)."
                    .into();
        } else {
            app.installation = installation(&package);
            app.verdict = Verdict::Inspected;
            app.limitation = match state.as_str() {
                "incomplete" => "The installation did not finish. Install it again.".into(),
                _ => "Admitted by the current profile. No scenario of the test plan proves it yet."
                    .into(),
            };
        }
    }
}

/// Applications this checkout knows.
///
/// The second value tells whether the command answered. An older one, or one
/// built without application support, does not know the installations. The
/// files alone are then all there is, and an interface must say so.
pub fn load(recent: &HashMap<String, String>) -> (Vec<App>, bool) {
    let mut apps = fixtures(recent);
    apps.extend(external());
    let listed = registry();
    merge(&mut apps, listed.as_deref().unwrap_or_default());
    (apps, listed.is_some())
}

/// Headline counts. Inspection is a fact about the APK, not a verdict.
pub fn count(apps: &[App], verdict: Verdict) -> usize {
    apps.iter()
        .filter(|a| match verdict {
            Verdict::Inspected => a.inspected,
            v => a.verdict == v,
        })
        .count()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Persistent,
    Laboratory,
    Disposable,
}

/// A directory that owns an application's files and state.
#[derive(Clone, Debug, PartialEq)]
pub struct Environment {
    pub name: String,
    pub kind: Kind,
    pub package: String,
    pub created: u64,
    pub modified: u64,
    pub path: PathBuf,
}

pub fn environments() -> Vec<Environment> {
    let mut items: Vec<_> = [ROOT, APPS]
        .into_iter()
        .filter_map(|folder| fs::read_dir(folder).ok())
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            let name = e.file_name().to_str()?.to_string();
            let (kind, package) = classify(&name)?;
            let meta = e.metadata().ok()?;
            let package = package.or_else(|| {
                fs::read_dir(e.path()).ok()?.flatten().find_map(|f| {
                    let f = f.file_name().to_str()?.strip_suffix(".apk")?.to_string();
                    Some(format!("dev.aether.probes.{f}"))
                })
            });
            Some(Environment {
                kind,
                package: package.unwrap_or_default(),
                created: meta.created().map(unix).unwrap_or(0),
                modified: meta.modified().map(unix).unwrap_or(0),
                path: e.path(),
                name,
            })
        })
        .collect();
    items.sort_by(|a, b| (a.kind as u8, b.modified).cmp(&(b.kind as u8, a.modified)));
    items
}

fn classify(name: &str) -> Option<(Kind, Option<String>)> {
    if let Some(package) = name.strip_prefix("installed-") {
        return Some((Kind::Persistent, Some(package.into())));
    }
    if name.starts_with("temporary-") {
        return Some((Kind::Disposable, None));
    }
    let (stem, key) = name.strip_prefix("m06-")?.split_once('-')?;
    (key.len() == 10 && key.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| (Kind::Laboratory, Some(format!("dev.aether.probes.{stem}"))))
}

/// Bytes and file count below an environment, without following links.
pub fn measure(path: &Path) -> (u64, usize) {
    let mut total = (0, 0);
    let mut pending = vec![path.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(meta) = e.path().symlink_metadata() else {
                continue;
            };
            if meta.is_dir() {
                pending.push(e.path());
            } else if meta.is_file() {
                total.0 += meta.len();
                total.1 += 1;
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_core_registry_decides_what_is_admitted() {
        let line = |package: &str, origin: &str, state: &str| {
            format!(
                "{{\"name\":\"x\",\"package\":\"{package}\",\"version\":10,\"target_sdk\":36,\"origin\":\"{origin}\",\"state\":\"{state}\",\"sha256\":\"ab\",\"launcher\":\"L\"}}\n"
            )
        };
        let mut apps = Vec::new();
        merge(
            &mut apps,
            &(line("org.a.calc", "third-party", "absent")
                + &line("org.a.notes", "third-party", "installed-pending-admission")
                + &line("dev.aether.probes.hello", "fixture", "installed")
                + "not json\n"),
        );
        assert_eq!(apps.len(), 2);
        assert_eq!(
            (apps[0].verdict, apps[0].pending),
            (Verdict::Inspected, false)
        );
        assert_eq!((apps[1].verdict, apps[1].pending), (Verdict::Blocked, true));
        assert_eq!(apps[0].version, "code 10");
        // The same package again updates the row that exists.
        merge(&mut apps, &line("org.a.notes", "third-party", "absent"));
        assert_eq!((apps.len(), apps[1].pending), (2, false));
    }
    fn scenarios(list: &[Outcome]) -> Vec<Scenario> {
        plan("hello")
            .into_iter()
            .zip(list)
            .map(|((name, case), o)| Scenario {
                name,
                case,
                outcome: *o,
            })
            .collect()
    }
    #[test]
    fn a_first_frame_is_never_functional() {
        use Outcome::*;
        assert_eq!(
            judge(&scenarios(&[Passed, Pending, Pending, Pending])),
            Verdict::Installs
        );
        assert_eq!(
            judge(&scenarios(&[Passed, Passed, Pending, Pending])),
            Verdict::Boots
        );
        assert_eq!(
            judge(&scenarios(&[Passed, Passed, Passed, Pending])),
            Verdict::Partial
        );
        assert_eq!(
            judge(&scenarios(&[Passed, Failed, Passed, Pending])),
            Verdict::Failed
        );
        assert_eq!(judge(&scenarios(&[Passed; 7])), Verdict::Functional);
    }
    #[test]
    fn environments_are_named_by_their_owner() {
        assert_eq!(
            classify("installed-a.b"),
            Some((Kind::Persistent, Some("a.b".into())))
        );
        assert_eq!(
            classify("m06-counter-c0aea7555f"),
            Some((Kind::Laboratory, Some("dev.aether.probes.counter".into())))
        );
        assert_eq!(classify("m06-counter"), None);
        assert_eq!(classify("activity-1"), None);
    }
}
