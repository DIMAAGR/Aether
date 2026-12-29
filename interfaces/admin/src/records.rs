//! One log vocabulary over the executor journal, session workers and the
//! administrative journal, with the fields needed to correlate them.
use crate::{
    board::Presence,
    format,
    history::{self, Batch},
    journal::{ROOT, clean, field, id, read},
    sessions::{self, Level, Session},
    workspace::Commit,
};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Records kept in memory, whatever the size of the files.
pub const LIMIT: usize = 6000;
const PER_WORKER: usize = 400;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    Executor,
    Runtime,
    Application,
    Administrative,
}
impl Source {
    pub const ALL: [Self; 4] = [
        Self::Executor,
        Self::Runtime,
        Self::Application,
        Self::Administrative,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Executor => "executor",
            Self::Runtime => "runtime",
            Self::Application => "app",
            Self::Administrative => "admin",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Info,
    Pass,
    Warn,
    Fail,
}
impl Severity {
    pub fn name(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Pass => "PASS",
            Self::Warn => "WARN",
            Self::Fail => "FAIL",
        }
    }
    /// A filter keeps a severity and everything above it.
    pub fn rank(self) -> u8 {
        match self {
            Self::Info | Self::Pass => 0,
            Self::Warn => 1,
            Self::Fail => 2,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    /// Seconds since the epoch. Lines without a clock inherit the previous one.
    pub at: u64,
    pub time: String,
    pub severity: Severity,
    pub source: Source,
    /// Worker, case or task.
    pub scope: String,
    pub text: String,
    pub tag: String,
    pub pid: String,
    pub tid: String,
    pub session: Option<String>,
    pub batch: Option<String>,
    pub app: String,
    pub file: PathBuf,
    pub number: usize,
    // Only typed owner events may populate this. A worker can print the
    // entire JSON line without proving that it owns the corresponding gate.
    owner_gate: Option<&'static str>,
    task_agent: Option<Box<str>>,
}

impl Record {
    /// Together with scope, identifies a task presence across refreshes.
    /// Its display text joins fields and cannot recover this boundary.
    pub fn task_agent(&self) -> Option<&str> {
        self.task_agent.as_deref()
    }

    pub fn matches(&self, needle: &str) -> bool {
        needle.is_empty()
            || [&self.text, &self.scope, &self.tag, &self.app]
                .iter()
                .any(|s| s.to_lowercase().contains(needle))
    }
    /// `time severity source scope message`, for export and copy.
    pub fn line(&self) -> String {
        format!(
            "{} {} {} {} {}",
            self.time,
            self.severity.name(),
            self.source.name(),
            self.scope,
            self.text
        )
    }
    /// The gate whose provider produced the line, when there is one.
    pub fn gate(&self) -> Option<&'static str> {
        self.session.as_ref()?;
        if let Some(id) = self.owner_gate {
            return Some(id);
        }
        crate::gates::GATES
            .iter()
            .find(|g| g.worker == Some(&self.scope))
            .map(|g| g.id)
    }
}

pub fn session(s: &Session, per_worker: usize) -> Vec<Record> {
    if per_worker == 0 {
        return Vec::new();
    }
    let app = s.app();
    let mut rows: Vec<_> = sessions::logs(s, per_worker)
        .into_iter()
        .map(|l| Record {
            at: l.at / 1000,
            time: if l.time.is_empty() {
                "—".into()
            } else {
                l.time
            },
            severity: match l.level {
                Level::Info => Severity::Info,
                Level::Warn => Severity::Warn,
                Level::Error => Severity::Fail,
            },
            source: if l.source == sessions::APP {
                Source::Application
            } else {
                Source::Runtime
            },
            scope: l.source,
            text: l.text,
            tag: l.tag,
            pid: l.pid,
            tid: l.tid,
            session: Some(s.id.clone()),
            batch: None,
            app: app.clone(),
            file: l.file,
            number: l.number,
            owner_gate: None,
            task_agent: None,
        })
        .collect();
    // One budget for the entire activation journal, independent of the
    // endpoint count. Keep the newest N-1 reports. For N >= 2 the last
    // slot prefers the newest missing owner, falling back to the next
    // report. Only format selected rows, then restore journal order.
    let first = rows.len();
    let mut reports = s
        .events
        .iter()
        .rev()
        .filter(|event| event.snapshot.is_some() || event.suspend.is_some());
    let (mut health, mut suspend) = (false, false);
    for remaining in (0..per_worker).rev() {
        let Some(mut event) = reports.next() else {
            break;
        };
        if remaining == 0 && health != suspend {
            // Only one type has appeared. Search farther only if this
            // candidate would repeat it. No rescans or endpoint table.
            let repeats = |e: &sessions::Event| e.snapshot.is_some() == health;
            if repeats(event) {
                event = reports.find(|other| !repeats(other)).unwrap_or(event);
            }
        }
        let (id, pid, text) = if let Some(report) = event.snapshot.as_ref() {
            health = true;
            let text = format!(
                "qgk.snapshot schema=1 monotonic_ns={} pid={} generation={} state={} consumers={} resources={} policy={} resource={} reason={}",
                report.monotonic_ns, report.pid, report.generation, report.state.name(),
                report.consumers, report.resources, report.policy, report.resource, report.reason
            );
            (report.gate_id(), report.pid, text)
        } else if let Some(report) = event.suspend.as_ref() {
            suspend = true;
            (crate::gates::SUSPEND_ID, report.pid, report.trace_text())
        } else {
            continue;
        };
        let elapsed = event.monotonic_ns.saturating_sub(s.origin_ns);
        rows.push(Record {
            // Seconds are only for coarse ordering with other sources.
            // Preserve the original monotonic integer in every exported line.
            at: s.started.saturating_add(elapsed / 1_000_000_000),
            time: format!("+{}ms", elapsed / 1_000_000),
            severity: Severity::Info,
            source: Source::Runtime,
            scope: id.into(),
            text,
            tag: "qgk.snapshot".into(),
            pid: pid.to_string(),
            tid: String::new(),
            session: Some(s.id.clone()),
            batch: None,
            app: app.clone(),
            file: s.path.join(sessions::JOURNAL),
            number: event.journal_line,
            owner_gate: Some(id),
            task_agent: None,
        });
    }
    rows[first..].reverse();
    rows
}

pub fn batch(name: &str) -> Vec<Record> {
    let file = Path::new(ROOT).join(name).join("events.jsonl");
    let start = history::batch_started(name);
    let record = |at, severity, scope: String, text, number| Record {
        at,
        time: format::time(at),
        severity,
        source: Source::Executor,
        scope,
        text,
        tag: String::new(),
        pid: String::new(),
        tid: String::new(),
        session: None,
        batch: Some(name.into()),
        app: String::new(),
        file: file.clone(),
        number,
        owner_gate: None,
        task_agent: None,
    };
    let short = history::short(name).to_string();
    let mut out = vec![];
    for (n, l) in read(&file).lines().enumerate() {
        let Ok(v) = serde_json::from_str::<Value>(l) else {
            continue;
        };
        let at = start + v["elapsed"].as_f64().unwrap_or(0.) as u64;
        if v["done"] == true {
            let code = v["exit"].as_i64().unwrap_or(-1);
            let level = if code == 0 {
                Severity::Pass
            } else {
                Severity::Fail
            };
            out.push(record(
                at,
                level,
                short.clone(),
                format!("batch ended with exit {code}"),
                n + 1,
            ));
            continue;
        }
        let case = field(&v, "name");
        let status = field(&v, "status");
        if !id(&case) || status == "PENDING" {
            continue;
        }
        let reason = field(&v, "reason");
        let took = v["seconds"]
            .as_f64()
            .filter(|s| *s > 0.)
            .map(format::seconds);
        let mut text = status.to_lowercase();
        if let Some(t) = took.filter(|_| status != "RUNNING") {
            text += &format!(" in {t}");
        }
        if !reason.is_empty() {
            text += &format!(" · {reason}");
        }
        let level = match status.as_str() {
            "APPROVED" => Severity::Pass,
            "FAILED" => Severity::Fail,
            "BLOCKED" | "CANCELLED" => Severity::Warn,
            _ => Severity::Info,
        };
        out.push(record(at, level, case, text, n + 1));
    }
    out
}

pub fn administrative(agents: &[Presence]) -> Vec<Record> {
    agents
        .iter()
        .map(|p| Record {
            at: p.at,
            time: format::time(p.at),
            severity: Severity::Info,
            source: Source::Administrative,
            scope: p.task.clone(),
            text: [p.agent.as_str(), p.stage.as_str(), p.message.as_str()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · "),
            tag: String::new(),
            pid: String::new(),
            tid: String::new(),
            session: None,
            batch: None,
            app: String::new(),
            file: crate::journal::TASKS.into(),
            number: 0,
            owner_gate: None,
            task_agent: Some(p.agent.as_str().into()),
        })
        .collect()
}

/// Oldest first, keeping the newest [`LIMIT`] records.
pub fn merge(mut all: Vec<Record>) -> Vec<Record> {
    all.sort_by_key(|r| r.at);
    let extra = all.len().saturating_sub(LIMIT);
    all.drain(..extra);
    all
}

pub fn collect(sessions: &[&Session], batches: &[&str], agents: &[Presence]) -> Vec<Record> {
    let mut all = administrative(agents);
    for b in batches {
        all.extend(batch(b));
    }
    for s in sessions {
        all.extend(session(s, PER_WORKER));
    }
    merge(all)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    Good,
    Bad,
    Active,
    Neutral,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Activity {
    pub at: u64,
    pub tone: Tone,
    pub title: String,
    pub detail: String,
}

/// Newest facts of the workspace, each taken from the record that owns it.
pub fn recent<'a>(
    batches: &[Batch],
    sessions: impl IntoIterator<Item = &'a Session>,
    commits: &[Commit],
    agents: &[Presence],
) -> Vec<Activity> {
    let mut all = Vec::new();
    for b in batches.iter().take(12) {
        let failed = b.get("FAILED");
        all.push(Activity {
            at: b.started,
            tone: if failed > 0 { Tone::Bad } else { Tone::Good },
            title: if failed > 0 {
                format!("{failed} of {} tests failed", b.total)
            } else {
                format!("{} tests approved", b.get("APPROVED"))
            },
            detail: format!("Executor · {} batch {}", history::suite(&b.name), b.short()),
        });
    }
    for s in sessions
        .into_iter()
        .filter(|s| s.origin.is_empty())
        .take(12)
    {
        all.push(Activity {
            at: s.started,
            tone: if s.is_live() {
                Tone::Active
            } else {
                Tone::Neutral
            },
            title: match s.state {
                sessions::State::Live | sessions::State::Closing => {
                    format!("{} is running", s.app())
                }
                sessions::State::Ended => {
                    format!(
                        "{} ran for {}",
                        s.app(),
                        format::seconds(s.duration / 1000.)
                    )
                }
                sessions::State::Interrupted => format!("{} was interrupted", s.app()),
            },
            detail: format!("Runtime · session {}", s.short()),
        });
    }
    for c in commits.iter().take(8) {
        all.push(Activity {
            at: c.at,
            tone: Tone::Neutral,
            title: c.subject.clone(),
            detail: format!("Repository · {}", c.hash),
        });
    }
    for p in agents.iter().take(8) {
        all.push(Activity {
            at: p.at,
            tone: if p.finished { Tone::Good } else { Tone::Active },
            title: if p.message.is_empty() {
                format!(
                    "{} {}",
                    p.task,
                    if p.finished {
                        "finished"
                    } else {
                        "in progress"
                    }
                )
            } else {
                clean(&p.message)
            },
            detail: format!("Administrative · {} · {}", p.task, p.agent),
        });
    }
    all.sort_by_key(|b| std::cmp::Reverse(b.at));
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters() {
        let r = administrative(&[Presence {
            task: "AET-148".into(),
            agent: "Codex".into(),
            stage: "Validate".into(),
            message: String::new(),
            at: 10,
            finished: false,
        }])
        .remove(0);
        assert_eq!(r.text, "Codex · Validate");
        assert!(r.matches("aet-148") && !r.matches("missing"));
        assert_eq!(r.gate(), None);
    }
    #[test]
    fn merge_keeps_the_newest() {
        let base = administrative(&[Presence {
            task: "t".into(),
            agent: String::new(),
            stage: String::new(),
            message: String::new(),
            at: 0,
            finished: true,
        }])
        .remove(0);
        let all = (0..LIMIT as u64 + 5)
            .rev()
            .map(|at| Record { at, ..base.clone() })
            .collect();
        let all = merge(all);
        assert_eq!((all.len(), all[0].at), (LIMIT, 5));
    }
}
