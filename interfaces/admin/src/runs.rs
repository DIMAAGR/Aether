//! Applications that are running now, read from the process tree of each
//! `aether run`.
//!
//! The journal only exists with `-l`, so it cannot answer what is running.
//! This reads the host instead: nothing is asked from the runtime. A run
//! started with `--no-evidence` keeps its privacy. Its processes are counted
//! and its target is never read out.
use crate::{host, sessions::Regime};
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub name: String,
    pub pid: i32,
    pub start: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub pid: i32,
    pub start: u64,
    /// Seconds since the epoch.
    pub at: u64,
    /// Name, package or file name given to the CLI. Empty when private.
    pub target: String,
    pub regime: Regime,
    pub bench: bool,
    /// Started with `--no-evidence`.
    pub private: bool,
    /// The CLI first, then its descendants.
    pub processes: Vec<Process>,
}

impl Run {
    pub fn title(&self) -> String {
        if self.private {
            "Private session".into()
        } else {
            crate::sessions::app_name(&self.target)
        }
    }
    pub fn owns(&self, w: &crate::sessions::Worker) -> bool {
        self.processes
            .iter()
            .any(|p| p.pid == w.pid && p.start == w.start)
    }
}

/// Launch options of `aether run …`, or nothing for any other command.
fn parse(args: &[String]) -> Option<(String, Regime, bool, bool)> {
    let program = Path::new(args.first()?).file_name()?;
    if program != "aether" || args.get(1).map(String::as_str) != Some("run") {
        return None;
    }
    let private = args.iter().any(|a| a.starts_with("--no-evidence"));
    let (mut target, mut regime, mut bench) = (String::new(), Regime::default(), false);
    let mut rest = args[2..].iter();
    while let Some(a) = rest.next() {
        match a.as_str() {
            "--regime" => regime = Regime::parse(rest.next()?)?,
            "--hold" | "--repeat" | "--only" => drop(rest.next()),
            "--bench" => bench = true,
            a if a.starts_with('-') => (),
            a if target.is_empty() && !private => {
                // A path names a file of the person. Its last part is enough.
                let file = Path::new(a).file_name().unwrap_or_default();
                target = crate::journal::clean(&file.to_string_lossy());
            }
            _ => (),
        }
    }
    Some((target, regime, bench, private))
}

/// Role of a worker from the subcommand the supervisor gave it.
fn role(args: &[String]) -> String {
    let known = |a: &str| args.iter().any(|x| x == a);
    if known("activity-thread") {
        return crate::sessions::APP.into();
    }
    if known("server-bootstrap") {
        return "managed".into();
    }
    if known("binder-service-manager") {
        return "manager".into();
    }
    let mut rest = args.iter().skip_while(|a| *a != "__hosted").skip(1);
    let name = match rest.next().map(String::as_str) {
        Some("linux-launch") => rest.next().map(String::as_str),
        other => other,
    };
    let file = || Path::new(args.first()?).file_name()?.to_str();
    match name.or_else(file) {
        Some("angle_display") => "renderer".into(),
        Some(n) => crate::journal::clean(n).chars().take(32).collect(),
        None => "worker".into(),
    }
}

/// Runs in progress, oldest first.
pub fn list() -> Vec<Run> {
    let all = host::processes();
    let mut found = Vec::new();
    for p in all.iter().filter(|p| p.command == "aether") {
        let Some(args) = host::arguments(p.pid) else {
            continue;
        };
        let Some((target, regime, bench, private)) = parse(&args) else {
            continue;
        };
        let mut processes = vec![Process {
            name: "aether".into(),
            pid: p.pid,
            start: p.start,
        }];
        let mut at = 0;
        while at < processes.len() && processes.len() < 256 {
            let parent = processes[at].pid;
            at += 1;
            for c in all.iter().filter(|c| c.parent == parent) {
                // `--repeat` starts each sample as a run of its own.
                let args = host::arguments(c.pid).unwrap_or_default();
                if parse(&args).is_some() {
                    continue;
                }
                processes.push(Process {
                    name: if args.is_empty() {
                        c.command.clone()
                    } else {
                        role(&args)
                    },
                    pid: c.pid,
                    start: c.start,
                });
            }
        }
        found.push(Run {
            pid: p.pid,
            start: p.start,
            at: p.at,
            target,
            regime,
            bench,
            private,
            processes,
        });
    }
    found.sort_by_key(|r| r.at);
    // The parent of a repeated bench only waits for its samples.
    let waiting: Vec<i32> = found
        .iter()
        .filter(|r| {
            r.bench
                && all
                    .iter()
                    .any(|c| c.parent == r.pid && found.iter().any(|f| f.pid == c.pid))
        })
        .map(|r| r.pid)
        .collect();
    found.retain(|r| !waiting.contains(&r.pid));
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(s: &str) -> Vec<String> {
        s.split(' ').map(String::from).collect()
    }
    #[test]
    fn launches_are_recognised_with_their_regime() {
        let (t, r, b, p) = parse(&args(
            "/x/target/release/aether run calc.apk -l --regime quickcore --bench --repeat 3",
        ))
        .unwrap();
        assert_eq!(
            (t.as_str(), r, b, p),
            ("calc.apk", Regime::QuickCore, true, false)
        );
        assert_eq!(parse(&args("aether dashboard")), None);
        assert_eq!(parse(&args("vim run x")), None);
        assert_eq!(
            parse(&args("aether run /home/p/My.apk")).unwrap().0,
            "My.apk"
        );
    }
    #[test]
    fn a_private_run_never_names_its_target() {
        for line in [
            "aether run secret.app --no-evidence",
            "aether run --no-evidence secret.app --regime hybrid",
        ] {
            let (target, .., private) = parse(&args(line)).unwrap();
            assert!(private && target.is_empty(), "{line}");
        }
    }
    #[test]
    fn workers_are_named_by_their_role() {
        for (line, name) in [
            (
                "aether __hosted linux-launch dex-high-heap --no-trace framework a activity-thread",
                "activity-probe",
            ),
            (
                "aether __hosted linux-launch dex-high-heap framework a server-bootstrap",
                "managed",
            ),
            (
                "aether __hosted linux-launch binder-service-manager --no-trace remote",
                "manager",
            ),
            ("aether __hosted linux-launch artd --no-trace", "artd"),
            ("aether __hosted installd 5", "installd"),
            ("/a/m05-egl/angle_display 3", "renderer"),
            ("/a/aether-preview 3", "aether-preview"),
        ] {
            assert_eq!(role(&args(line)), name);
        }
        assert_eq!(role(&[]), "worker");
    }
    #[test]
    fn the_host_is_readable() {
        let own = std::process::id() as i32;
        let all = host::processes();
        let me = all.iter().find(|p| p.pid == own).unwrap();
        assert!(me.parent > 0 && me.at > 1_600_000_000 && me.start > 0);
        assert!(!host::arguments(own).unwrap().is_empty());
        list();
    }
}
