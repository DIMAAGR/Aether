//! What each build changed, from the history of the repository.
//!
//! A subtask counts for the build that was current when its box was ticked.
//! Notes and test totals come from the record the build itself left.
use crate::journal::{clean, read};
use std::{collections::HashMap, path::Path, process::Command};

const NOTES: &str = "tasks/evidencias/043/cli.md";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tests {
    pub passed: u32,
    pub ignored: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Build {
    /// `0.10.15`
    pub version: String,
    pub number: u32,
    pub commit: String,
    pub at: u64,
    /// Subtasks ticked and unticked until the next build.
    pub closed: usize,
    pub reopened: usize,
    /// Identifiers of the tasks those subtasks belong to.
    pub tasks: Vec<String>,
    /// Commits that changed the version or a task file.
    pub commits: usize,
    /// First words of the build's own record. Empty when it left none.
    pub notes: String,
    /// Unit tests that record reported, never counted here.
    pub tests: Option<Tests>,
}

/// Newest first.
pub fn load() -> Vec<Build> {
    let out = Command::new("/usr/bin/git")
        .args([
            "log",
            "--reverse",
            "--format=@%h %ct",
            "-p",
            "-U0",
            "--no-color",
            "--no-ext-diff",
            "--",
            "Cargo.toml",
            "tasks/[0-9]*.md",
        ])
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output();
    let mut all = out.map_or_else(|_| vec![], |o| history(&String::from_utf8_lossy(&o.stdout)));
    let notes = notes(&read(Path::new(NOTES)));
    for b in &mut all {
        if let Some((text, tests)) = notes.get(&b.number) {
            (b.notes, b.tests) = (text.clone(), tests.clone());
        }
    }
    all
}

/// Commits before the version carried a build number have no build.
fn count(all: &mut [Build], commit: &str) {
    if let (Some(b), false) = (all.last_mut(), commit.is_empty()) {
        b.commits += 1;
    }
}

/// Trimmed text of a checkbox line, with its state.
fn checkbox(l: &str) -> Option<(bool, &str)> {
    let l = l.trim_start().strip_prefix("- [")?;
    let (mark, rest) = l.split_once("] ")?;
    Some((mark.eq_ignore_ascii_case("x"), rest))
}

pub fn history(text: &str) -> Vec<Build> {
    let mut all: Vec<Build> = Vec::new();
    let (mut commit, mut at, mut task) = ("", 0, String::new());
    // Boxes of the current file change. A moved or reworded line that keeps
    // its state cancels out.
    let mut change = 0i64;
    // Open boxes this change removed. Closing one replaces it, so a list
    // written already ticked closes nothing.
    let mut opened = 0i64;
    let flush = |all: &mut Vec<Build>, change: &mut i64, opened: &mut i64, task: &str| {
        let done = std::mem::take(change).min(std::mem::take(opened));
        if let Some(b) = all.last_mut()
            && done != 0
        {
            if done > 0 {
                b.closed += done as usize;
            } else {
                b.reopened += done.unsigned_abs() as usize;
            }
            if !task.is_empty() && !b.tasks.iter().any(|t| t == task) {
                b.tasks.push(task.into());
            }
        }
    };
    for l in text.lines() {
        if let Some(h) = l.strip_prefix('@')
            && !l.starts_with("@@")
        {
            flush(&mut all, &mut change, &mut opened, &task);
            count(&mut all, commit);
            let (c, t) = h.split_once(' ').unwrap_or((h, ""));
            (commit, at) = (c, t.parse().unwrap_or(0));
            task.clear();
        } else if let Some(path) = l.strip_prefix("+++ b/") {
            flush(&mut all, &mut change, &mut opened, &task);
            task = path
                .strip_prefix("tasks/")
                .and_then(|p| p.get(..3))
                .map(|n| format!("AET-{n}"))
                .unwrap_or_default();
        } else if l.starts_with("diff --git") {
            flush(&mut all, &mut change, &mut opened, &task);
            task.clear();
        } else if let Some(v) = l.strip_prefix("+version = \"") {
            if let Some((version, number)) = v.trim_end_matches('"').split_once('+')
                && let Ok(number) = number.parse()
                && task.is_empty()
                && all.last().is_none_or(|b| b.number < number)
            {
                all.push(Build {
                    version: clean(version),
                    number,
                    commit: clean(commit),
                    at,
                    ..Default::default()
                });
            }
        } else if let Some((true, _)) = l.strip_prefix('+').and_then(checkbox) {
            change += 1;
        } else if let Some((done, _)) = l.strip_prefix('-').and_then(checkbox) {
            if done {
                change -= 1;
            } else {
                opened += 1;
            }
        }
    }
    flush(&mut all, &mut change, &mut opened, &task);
    count(&mut all, commit);
    all.reverse();
    all
}

/// `## Build N`, a dated line and the results of the checks.
fn notes(text: &str) -> HashMap<u32, (String, Option<Tests>)> {
    let mut all = HashMap::new();
    for part in text.split("\n## Build ").skip(1) {
        let (head, body) = part.split_once('\n').unwrap_or((part, ""));
        let body = body.split("\n## ").next().unwrap_or("");
        let Some(number) = head.split(' ').next().and_then(|n| n.parse().ok()) else {
            continue;
        };
        let first = body.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
        // Date and version repeat what the list already shows.
        let text = first
            .split_once("ADR 078. ")
            .or_else(|| first.split_once(" · "))
            .map_or(first, |(_, t)| t);
        all.entry(number)
            .or_insert_with(|| (crate::board::plain(text), tests(body)));
    }
    all
}

/// `817 unitários, 25 ignorados`, in the wordings the records used.
fn tests(text: &str) -> Option<Tests> {
    let words: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || "(),;".contains(c))
        .filter(|w| !w.is_empty())
        .collect();
    let mut best: Option<Tests> = None;
    for (n, w) in words.windows(2).enumerate() {
        let Ok(passed) = w[0].parse::<u32>() else {
            continue;
        };
        let near = &words[n + 1..words.len().min(n + 4)];
        let unit = near.iter().any(|w| {
            w.starts_with("unitári")
                || w.starts_with("biblioteca")
                || w.starts_with("passaram")
                || w.starts_with("aprovad")
                || w.starts_with("testes")
        });
        // Local groups are smaller. The full suite is the largest one.
        if unit && passed >= 100 && best.as_ref().is_none_or(|b| b.passed < passed) {
            let ignored = words[n + 1..words.len().min(n + 9)]
                .windows(2)
                .find(|w| w[1].starts_with("ignorad"))
                .and_then(|w| w[0].parse().ok());
            best = Some(Tests { passed, ignored });
        }
    }
    best
}

/// Build that was current at a moment. Only the date links a session to it.
pub fn current(builds: &[Build], at: u64) -> Option<&Build> {
    builds.iter().find(|b| b.at <= at)
}

#[cfg(test)]
mod tests {
    use super::*;
    const LOG: &str = "@aa1 100\ndiff --git a/tasks/169-x.md b/tasks/169-x.md\n+++ b/tasks/169-x.md\n@@ -1 +1 @@\n+- [x] before any build\n@aa2 200\ndiff --git a/Cargo.toml b/Cargo.toml\n+++ b/Cargo.toml\n@@ -3 +3 @@\n-version = \"0.1.0\"\n+version = \"0.1.1+7\"\n@aa3 300\ndiff --git a/tasks/169-x.md b/tasks/169-x.md\n+++ b/tasks/169-x.md\n-- [ ] A1. one\n+- [x] A1. one\n-- [x] A2. old words\n+- [x] A2. new words\n+    - [x] nested\ndiff --git a/tasks/170-z.md b/tasks/170-z.md\n--- /dev/null\n+++ b/tasks/170-z.md\n+- [x] ticked before\n@aa4 400\ndiff --git a/Cargo.toml b/Cargo.toml\n+++ b/Cargo.toml\n+version = \"0.1.2+8\"\ndiff --git a/tasks/062-y.md b/tasks/062-y.md\n+++ b/tasks/062-y.md\n-- [x] reopened\n+- [ ] reopened\n";
    #[test]
    fn subtasks_belong_to_the_build_that_was_current() {
        let b = history(LOG);
        assert_eq!(b.iter().map(|b| b.number).collect::<Vec<_>>(), [8, 7]);
        assert_eq!((b[1].closed, b[1].reopened, b[1].commits), (1, 0, 2));
        assert_eq!(b[1].tasks, ["AET-169"]);
        assert_eq!((b[0].closed, b[0].reopened, b[0].commits), (0, 1, 1));
        assert_eq!(
            (b[0].version.as_str(), b[0].commit.as_str(), b[0].at),
            ("0.1.2", "aa4", 400)
        );
        assert!(history("").is_empty());
    }
    #[test]
    fn notes_keep_the_words_and_the_reported_tests() {
        let n = notes(
            "# T\n\n## Build 92\n\n20/12/2026 · 0.10.15+92, ADR 078. Concessão de **nice**.\n\nSaíram com zero 2310.G (817 unitários, 25 ignorados), 9 testes CLI.\n\n## Série\n\n500 unitários\n\n## Build 3\n\n1/1 · x\n",
        );
        assert_eq!(n[&92].0, "Concessão de nice.");
        assert_eq!(
            n[&92].1,
            Some(Tests {
                passed: 817,
                ignored: Some(25)
            })
        );
        assert_eq!(n[&3].1, None, "no report is not zero tests");
    }
    #[test]
    fn a_session_is_only_dated_against_the_builds() {
        let b = history(LOG);
        assert_eq!(current(&b, 350).unwrap().number, 7);
        assert_eq!(current(&b, 150), None);
    }
}
