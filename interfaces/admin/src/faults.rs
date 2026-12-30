//! Failures one session recorded, and the same failures grouped by cause.
//!
//! The fatal marks are the ones the runtime uses to refuse a run (ADR 084).
//! They are repeated here because an interface does not import the runtime.
use crate::{
    journal::clean,
    sessions::{APP, Regime, Session},
};
use std::{
    collections::HashMap,
    fs::File,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
};

/// Bytes read from the start of each log. The first failure is the useful one.
const LIMIT: u64 = 16 * crate::units::MIB;
/// Records kept per session and kind of failure.
const EACH: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// The runtime refuses the run because of this line.
    Fatal,
    /// The supervisor ended the session because of an error.
    Supervision,
    /// SurfaceFlinger refused a transaction.
    Graphics,
    /// The access policy refused an operation. Often expected by the system.
    Policy,
}
impl Kind {
    pub const ALL: [Self; 4] = [Self::Fatal, Self::Supervision, Self::Graphics, Self::Policy];
    pub fn name(self) -> &'static str {
        match self {
            Self::Fatal => "Fatal",
            Self::Supervision => "Supervision",
            Self::Graphics => "Graphics refusal",
            Self::Policy => "Policy denial",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub kind: Kind,
    /// Class of the failure, such as `Uncaught Java exception`.
    pub category: &'static str,
    /// Text with the volatile numbers removed. Equal causes compare equal.
    pub signature: String,
    pub text: String,
    /// `Caused by` lines, outermost first.
    pub causes: Vec<String>,
    pub frames: Vec<String>,
    pub thread: String,
    pub worker: String,
    pub file: PathBuf,
    pub line: usize,
    /// Repetitions of the same signature in the same session.
    pub times: usize,
}

const PREFIXES: [(&str, &str); 3] = [
    ("linux: SIGABRT thread=", "SIGABRT"),
    ("linux: syscall pendente ", "Pending syscall"),
    ("Exception in thread \"", "Uncaught Java exception"),
];
const MARKS: [(&str, &str); 6] = [
    ("fora do perfil", "Operation outside the profile"),
    ("JNI DETECTED ERROR", "Fatal JNI error"),
    ("JNI FATAL", "Fatal JNI error"),
    ("Runtime aborting", "Runtime abort"),
    ("FATAL EXCEPTION", "Fatal Java exception"),
    ("Fatal signal ", "Fatal signal"),
];

/// Class of a line the runtime treats as fatal.
pub fn fatal(line: &str) -> Option<&'static str> {
    let mut f = line.split_ascii_whitespace();
    let threadtime = f.next().is_some_and(|d| d.as_bytes().get(2) == Some(&b'-'))
        && f.next().is_some_and(|t| t.contains(':'))
        && (0..2).all(|_| f.next().is_some_and(|n| n.parse::<u32>().is_ok()));
    if threadtime && f.next() == Some("F") {
        return Some("Android fatal log");
    }
    PREFIXES
        .iter()
        .find(|(p, _)| line.starts_with(p))
        .or_else(|| MARKS.iter().find(|(m, _)| line.contains(m)))
        .map(|(_, c)| *c)
}

/// Numbers and addresses change between runs and say nothing about the cause.
pub fn signature(text: &str) -> String {
    let mut out = String::new();
    let mut words = text.split(' ').peekable();
    while let Some(w) = words.next() {
        let hex = w.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        if hex.starts_with("0x") || (hex.len() >= 8 && hex.bytes().all(|b| b.is_ascii_hexdigit())) {
            out.push('#');
        } else {
            let mut number = false;
            for c in w.chars() {
                if !c.is_ascii_digit() {
                    out.push(c);
                } else if !number {
                    out.push('#');
                }
                number = c.is_ascii_digit();
            }
        }
        if words.peek().is_some() {
            out.push(' ');
        }
        if out.len() > 240 {
            break;
        }
    }
    out.trim().into()
}

/// Class name without its package, and the message. Processes share some logs,
/// and a line of another one can land in the middle of this one.
fn exception(text: &str) -> String {
    let (class, message) = text.split_once(": ").unwrap_or((text, ""));
    if class.trim().contains(' ') || !class.contains(|c: char| c.is_ascii_alphabetic()) {
        return "cause mixed with another line of the log".into();
    }
    let class = class.trim().rsplit('.').next().unwrap_or(class);
    if message.is_empty() {
        class.into()
    } else {
        format!("{class}: {message}")
    }
}

/// `policy av: source target class requested=… allowed=…`, masks in hex.
/// The policy process writes every decision, so most lines are grants. A
/// request for all bits only asks what is allowed and refuses nothing.
fn denial(line: &str) -> Option<String> {
    // The decision ends at allowed. Do not collect trailing diagnostics.
    let mut words = line.split_once("policy av: ")?.1.split_ascii_whitespace();
    let source = words.next()?;
    let target = words.next()?;
    let class = words.next()?;
    let requested = words.next()?;
    let allowed = words.next()?;
    let mask = |text: &str, key: &str| {
        let text = text.strip_prefix(key)?.trim_start_matches("0x");
        u32::from_str_radix(text, 16).ok()
    };
    let requested = mask(requested, "requested=")?;
    let refused = requested & !mask(allowed, "allowed=")?;
    if refused == 0 || requested == u32::MAX {
        return None;
    }
    // `u:r:vold:s0` and `u:object_r:vold_service:s0` are known by the type.
    let kind = |context: &str| clean(context.split(':').nth(2).unwrap_or(context));
    Some(format!(
        "{} to {}, class {}, bits {refused:x} refused",
        kind(source),
        kind(target),
        clean(class)
    ))
}

/// Failures of one log, each signature once with its repetitions.
fn scan(file: &Path, worker: &str, input: impl Read, out: &mut Vec<Fault>) {
    let mut input = BufReader::new(input);
    let mut raw = Vec::new();
    let mut number = 0;
    // An open Java trace receives the lines that follow it.
    let mut open: Option<Fault> = None;
    let graphics = matches!(worker, "authority" | "manager");
    let policy = worker == "policy";
    while input.read_until(b'\n', &mut raw).is_ok_and(|n| n > 0) {
        number += 1;
        let line = String::from_utf8_lossy(&raw);
        let line = line.trim_end();
        if let Some(f) = &mut open {
            let trace = line.trim_start();
            if let Some(c) = trace.strip_prefix("Caused by: ") {
                f.causes.push(exception(&clean(c)));
                raw.clear();
                continue;
            } else if trace.starts_with("at ") || trace.starts_with("... ") {
                if f.frames.len() < 40 {
                    f.frames.push(clean(trace));
                }
                raw.clear();
                continue;
            }
            keep(open.take().expect("checked above"), out);
        }
        let new = |kind, category, text: String| Fault {
            kind,
            category,
            signature: String::new(),
            text,
            causes: vec![],
            frames: vec![],
            thread: String::new(),
            worker: worker.into(),
            file: file.into(),
            line: number,
            times: 1,
        };
        if policy {
            if let Some(d) = denial(line) {
                keep(new(Kind::Policy, "Access denied", d), out);
            }
        } else if graphics && line.contains("rejected with status") {
            keep(
                new(
                    Kind::Graphics,
                    "Transaction rejected",
                    clean(line.trim_start_matches("surfaceflinger: ")),
                ),
                out,
            );
        } else if let Some(category) = fatal(line) {
            let mut f = new(Kind::Fatal, category, clean(line));
            if let Some((thread, error)) = line
                .strip_prefix("Exception in thread \"")
                .and_then(|r| r.split_once("\" "))
            {
                f.thread = clean(thread);
                f.text = exception(&clean(error));
                open = Some(f);
            } else {
                // Date, time and thread of a threadtime line vary.
                if category == "Android fatal log" {
                    let l = crate::sessions::line(worker, line, file, number);
                    f.text = format!("{}: {}", l.tag, l.text);
                    f.thread = l.tid;
                }
                keep(f, out);
            }
        }
        raw.clear();
    }
    if let Some(f) = open {
        keep(f, out);
    }
}

fn keep(mut f: Fault, out: &mut Vec<Fault>) {
    let mut key = f.causes.last().unwrap_or(&f.text).clone();
    if !f.thread.is_empty() && f.category.contains("Java") {
        key = format!("{} · {key}", signature(&f.thread));
    }
    // The class and the bits are what tells two denials apart.
    f.signature = if f.kind == Kind::Policy {
        key
    } else {
        signature(&key)
    };
    if let Some(same) = out
        .iter_mut()
        .find(|o| o.kind == f.kind && o.signature == f.signature && o.worker == f.worker)
    {
        same.times += 1;
    } else if out.iter().filter(|o| o.kind == f.kind).count() < EACH {
        out.push(f);
    }
}

fn logs(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "stderr"))
        .collect();
    files.sort();
    files
}

/// Faults of a session. The app comes first, then the other workers.
pub fn read(session: &Session) -> Vec<Fault> {
    let mut out = Vec::new();
    for file in logs(&session.path) {
        let worker = file.file_stem().unwrap_or_default().to_string_lossy();
        if worker == "supervision" {
            continue;
        }
        if let Ok(f) = File::open(&file) {
            scan(&file, &worker, f.take(LIMIT), &mut out);
        }
    }
    if let Some(text) = &session.failure {
        let mut f = Fault {
            kind: Kind::Supervision,
            category: "Session ended by an error",
            signature: signature(text),
            text: text.clone(),
            causes: vec![],
            frames: vec![],
            thread: String::new(),
            worker: "supervision".into(),
            file: session.path.join("supervision.stderr"),
            line: 1,
            times: 1,
        };
        if let Some((at, _)) = f.text.char_indices().nth(400) {
            f.text.truncate(at);
        }
        out.push(f);
    }
    out.sort_by_key(|f| (f.kind, f.worker != APP));
    out
}

/// First fatal line of the app. It is the first one *in that log*, which is
/// the only order the record proves. Other logs have no common clock.
pub fn first(faults: &[Fault]) -> Option<&Fault> {
    let fatal = || faults.iter().filter(|f| f.kind == Kind::Fatal);
    fatal()
        .filter(|f| f.worker == APP)
        .min_by_key(|f| f.line)
        .or_else(|| fatal().min_by_key(|f| f.line))
}

/// One failure of one session.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub session: String,
    pub app: String,
    pub regime: Option<Regime>,
    pub at: u64,
    pub fault: Fault,
}

/// The same cause in every session that recorded it, newest first.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub kind: Kind,
    pub category: &'static str,
    pub signature: String,
    pub hits: Vec<Hit>,
}
impl Group {
    pub fn times(&self) -> usize {
        self.hits.iter().map(|h| h.fault.times).sum()
    }
    pub fn apps(&self) -> Vec<&str> {
        let mut a: Vec<_> = self.hits.iter().map(|h| h.app.as_str()).collect();
        a.sort_unstable();
        a.dedup();
        a
    }
    pub fn first(&self) -> &Hit {
        self.hits.last().expect("a group has a hit")
    }
    pub fn last(&self) -> &Hit {
        &self.hits[0]
    }
}

/// Faults of the sessions an interface shows, read once per log content.
#[derive(Default)]
pub struct Faults {
    cache: HashMap<PathBuf, (u64, Vec<Fault>)>,
    pub groups: Vec<Group>,
}
impl Faults {
    pub fn refresh(&mut self, sessions: &[Session]) -> bool {
        let mut seen = HashMap::new();
        for s in sessions {
            let size = logs(&s.path)
                .iter()
                .filter_map(|p| Some(p.metadata().ok()?.len()))
                .sum();
            let known = self.cache.remove(&s.path).filter(|(n, _)| *n == size);
            seen.insert(s.path.clone(), known.unwrap_or_else(|| (size, read(s))));
        }
        self.cache = seen;
        let groups = group(sessions.iter().map(|s| (s, self.of(s))));
        let changed = groups != self.groups;
        self.groups = groups;
        changed
    }
    pub fn of(&self, s: &Session) -> &[Fault] {
        self.cache.get(&s.path).map_or(&[], |(_, f)| f)
    }
}

pub fn group<'a>(all: impl Iterator<Item = (&'a Session, &'a [Fault])>) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    // Borrow for the duration of this rebuild. Only returned groups and hits
    // need to own their signatures independently of the session cache.
    let mut index: HashMap<(Kind, &str), usize> = HashMap::new();
    for (s, faults) in all {
        for f in faults {
            let n = *index
                .entry((f.kind, f.signature.as_str()))
                .or_insert_with(|| {
                    groups.push(Group {
                        kind: f.kind,
                        category: f.category,
                        signature: f.signature.clone(),
                        hits: vec![],
                    });
                    groups.len() - 1
                });
            groups[n].hits.push(Hit {
                session: s.id.clone(),
                app: s.app(),
                regime: s.regime,
                at: s.started,
                fault: f.clone(),
            });
        }
    }
    for g in &mut groups {
        g.hits.sort_by_key(|h| std::cmp::Reverse(h.at));
    }
    groups.sort_by_key(|g| (g.kind, std::cmp::Reverse(g.hits.len())));
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    fn all(worker: &str, text: &str) -> Vec<Fault> {
        let mut out = vec![];
        scan(Path::new("x"), worker, text.as_bytes(), &mut out);
        out
    }
    #[test]
    fn a_java_trace_is_one_fault_named_by_its_root_cause() {
        let f = all(
            APP,
            "ok\nException in thread \"main\" java.lang.reflect.InvocationTargetException\n\tat java.lang.reflect.Method.invoke(Native Method)\nCaused by: java.lang.SecurityException: No permission to set the priority of 4711\n\tat android.os.Process.setThreadPriority(Native Method)\n\t... 9 more\nvisual: done\n",
        );
        assert_eq!(f.len(), 1);
        assert_eq!((f[0].line, f[0].thread.as_str()), (2, "main"));
        assert_eq!(
            f[0].signature,
            "main · SecurityException: No permission to set the priority of #"
        );
        assert_eq!((f[0].causes.len(), f[0].frames.len()), (1, 3));
    }
    #[test]
    fn an_interleaved_line_is_not_taken_for_a_cause() {
        let f = all(
            "managed",
            "Exception in thread \"AS.SfxWorker\" 12-20 23:01:02.003 11 12 D Timing: boot\n",
        );
        assert_eq!(f[0].text, "cause mixed with another line of the log");
    }
    #[test]
    fn the_marks_match_the_ones_that_refuse_a_run() {
        for (l, c) in [
            ("12-20 23:01:02.003 11 12 F libc: boom", "Android fatal log"),
            ("linux: SIGABRT thread=3", "SIGABRT"),
            (
                "x syscall 5 fora do perfil",
                "Operation outside the profile",
            ),
            ("art: Runtime aborting...", "Runtime abort"),
        ] {
            assert_eq!(fatal(l), Some(c), "{l}");
        }
        assert_eq!(fatal("12-20 23:01:02.003 11 12 E libc: boom"), None);
        assert_eq!(fatal("the word Exception in the middle"), None);
    }
    #[test]
    fn repetitions_are_counted_and_never_listed_twice() {
        let f = all(
            "policy",
            "policy av: u:r:app:s0:c9,c256 u:object_r:vold_service:s0 100 requested=2 allowed=0\npolicy av: u:r:app:s0 u:object_r:vold_service:s0 100 requested=2 allowed=0\npolicy av: u:r:app:s0 u:object_r:vold_service:s0 8 requested=6 allowed=2\npolicy av: u:r:vold:s0 u:object_r:vold_service:s0 100 requested=1 allowed=3\npolicy av: u:r:installd:s0 u:object_r:app_data_file:s0 8 requested=ffffffff allowed=3f1421ff\n",
        );
        assert_eq!(f.iter().map(|f| f.times).collect::<Vec<_>>(), [2, 1]);
        let g = all(
            "authority",
            "surfaceflinger: layer transaction rejected with status -1\n",
        );
        assert_eq!(
            (g[0].kind, g[0].text.as_str()),
            (Kind::Graphics, "layer transaction rejected with status -1")
        );
        assert!(all(APP, "").is_empty());
    }
    #[test]
    fn the_same_cause_groups_across_sessions() {
        let s = |id: &str, started| Session {
            id: id.into(),
            started,
            ..Default::default()
        };
        let (a, b) = (s("a", 1), s("b", 2));
        let (x, y) = (
            all(APP, "linux: SIGABRT thread=3\nlinux: SIGABRT thread=9\n"),
            all(APP, "linux: SIGABRT thread=88\n"),
        );
        let g = group([(&a, &x[..]), (&b, &y[..])].into_iter());
        assert_eq!((g.len(), g[0].hits.len(), g[0].times()), (1, 2, 3));
        assert_eq!(
            (g[0].last().session.as_str(), g[0].first().session.as_str()),
            ("b", "a")
        );
        assert_eq!(first(&x).unwrap().line, 1);
    }
}
