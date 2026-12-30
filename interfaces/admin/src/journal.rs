use serde_json::Value;
use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

pub const ROOT: &str = "target/differential";
/// Laboratory installations and external APK copies.
pub const APPS: &str = "essentials/apps";
pub const TASKS: &str = "target/dashboard/tasks.jsonl";
pub fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !c.is_control() && !matches!(*c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
        .take(1024)
        .collect()
}
pub fn field(v: &Value, k: &str) -> String {
    v[k].as_str().map(clean).unwrap_or_default()
}
pub fn id(s: &str) -> bool {
    !s.is_empty()
        && s.len() < 120
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
}
pub fn safe(p: &Path) -> bool {
    p.canonicalize().is_ok_and(|q| {
        let root = std::env::current_dir().unwrap_or_default();
        q.strip_prefix(root).is_ok_and(|inside| {
            ["target/differential", "tasks", "tests"]
                .iter()
                .any(|dir| inside.starts_with(dir))
        }) && q.is_file()
    })
}
pub fn read(p: &Path) -> String {
    if !safe(p) {
        return String::new();
    }
    let mut s = String::new();
    if let Ok(f) = File::open(p) {
        let _ = f.take(2_000_000).read_to_string(&mut s);
    }
    s
}
pub fn json(p: &Path) -> Value {
    serde_json::from_str(&read(p)).unwrap_or_default()
}
pub fn discover() -> Vec<String> {
    discover_in(Path::new(ROOT))
}

pub fn discover_in(root: &Path) -> Vec<String> {
    let mut list = vec![];
    let suites = root.join("suites");
    let mut parents = vec![root.to_owned()];
    if !suites.is_symlink()
        && let Ok(entries) = fs::read_dir(suites)
    {
        for e in entries.flatten() {
            if e.file_type().is_ok_and(|t| t.is_dir()) && id(&e.file_name().to_string_lossy()) {
                parents.push(e.path());
            }
        }
    }
    for dir in parents {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if (dir != root || name.starts_with("m05-suite-"))
                && id(&name)
                && e.file_type().is_ok_and(|t| t.is_dir())
                && let Ok(meta) = e.path().join("events.jsonl").symlink_metadata()
                && meta.is_file()
            {
                // An older parallel run finishing must not take back the display.
                let key = e
                    .path()
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .to_string();
                list.push((meta.created().ok(), key))
            }
        }
    }
    list.sort_unstable_by(|a, b| b.cmp(a));
    list.into_iter().map(|(_, n)| n).collect()
}

#[derive(Default)]
pub struct Tail {
    inode: u64,
    offset: u64,
    pending: Vec<u8>,
    skip: bool,
    pub invalid: usize,
}
impl Tail {
    pub fn poll(&mut self, p: &Path) -> (bool, Vec<Value>) {
        let mut events = vec![];
        let Ok(m) = p.metadata() else {
            return (false, events);
        };
        if m.ino() == self.inode && m.len() == self.offset {
            return (false, events);
        }
        if p == Path::new(TASKS)
            && p.canonicalize().ok() != std::env::current_dir().ok().map(|cwd| cwd.join(TASKS))
        {
            return (false, events);
        }
        if p != Path::new(TASKS) && !safe(p) {
            return (false, events);
        }
        let Ok(mut file) = File::open(p) else {
            return (false, events);
        };
        let reset = m.ino() != self.inode || m.len() < self.offset;
        if reset {
            *self = Self {
                inode: m.ino(),
                ..Self::default()
            }
        }
        if file.seek(SeekFrom::Start(self.offset)).is_err() {
            return (false, events);
        }
        let mut data = Vec::new();
        if file.take(262144).read_to_end(&mut data).is_err() {
            return (false, events);
        }
        self.offset += data.len() as u64;
        for c in data {
            if c == b'\n' {
                if !self.skip
                    && let Ok(v @ Value::Object(_)) = serde_json::from_slice(&self.pending)
                {
                    events.push(v)
                } else {
                    self.invalid += 1
                }
                self.skip = false;
                self.pending.clear()
            } else if self.pending.len() < 16384 {
                self.pending.push(c)
            } else {
                self.skip = true
            }
        }
        (reset, events)
    }
}
#[cfg(test)]
mod reconstrucao {
    use super::*;
    use serde_json::json;

    #[test]
    fn updates_keep_order_and_move_owned_fields_even_at_capacity() {
        let mut run = Run::default();
        run.merge_case("a", json!({"name":"a","status":"RUNNING","start":42}));
        run.cases.resize(2048, json!({"name":"b"}));
        run.merge_case("c", json!({"name":"c"}));
        let update = json!({"name":"a", "status":"FAILED","result":{"detail":"owned"}});
        let detail = update["result"]["detail"].as_str().unwrap().as_ptr();
        run.merge_case("a", update);
        assert_eq!(run.cases.len(), 2048);
        let row = &run.cases[0];
        assert_eq!(row["start"], 42);
        assert_eq!(row["status"], "FAILED");
        assert_eq!(row["result"]["detail"].as_str().unwrap().as_ptr(), detail);
    }
}

#[derive(Default)]
pub struct Run {
    pub name: String,
    pub cases: Vec<Value>,
    pub feed: std::collections::VecDeque<String>,
    pub elapsed: f64,
    // Presentation only. Never write an estimated duration to the journal.
    pub clock: Option<std::time::Instant>,
    pub exit: Option<i64>,
    pub tail: Tail,
}
impl Run {
    pub fn path(&self) -> PathBuf {
        Path::new(ROOT).join(&self.name)
    }
    pub fn refresh(&mut self) -> bool {
        let journal = self.path().join("events.jsonl");
        let (reset, ev) = self.tail.poll(&journal);
        if reset {
            self.cases.clear();
            self.feed.clear();
            self.exit = None;
            self.clock = None;
            self.elapsed = 0.
        }
        let redraw = reset || !ev.is_empty();
        for v in ev {
            if let Some(t) = v["elapsed"].as_f64() {
                self.elapsed = t
            }
            if v["done"] == true {
                self.exit = v["exit"].as_i64();
                continue;
            }
            let name = field(&v, "name");
            if !id(&name)
                || !matches!(
                    v["status"].as_str(),
                    Some(
                        "PENDING"
                            | "RUNNING"
                            | "APPROVED"
                            | "FAILED"
                            | "BLOCKED"
                            | "SKIPPED"
                            | "CANCELLED"
                    )
                )
            {
                self.tail.invalid += 1;
                continue;
            }
            self.feed.push_back(format!(
                "{:.2}s  {}  {}",
                self.elapsed,
                name,
                field(&v, "status")
            ));
            if self.feed.len() > 256 {
                self.feed.pop_front();
            }
            self.merge_case(&name, v);
        }
        if redraw {
            self.clock =
                if self.exit.is_none() && self.cases.iter().any(|v| v["status"] == "RUNNING") {
                    let age = journal
                        .metadata()
                        .ok()
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.elapsed().ok())
                        .unwrap_or_default();
                    std::time::Instant::now().checked_sub(age)
                } else {
                    None
                };
        }
        redraw || self.clock.is_some()
    }
    pub fn displayed_elapsed(&self) -> f64 {
        self.elapsed + self.clock.map_or(0., |start| start.elapsed().as_secs_f64())
    }
    fn merge_case(&mut self, name: &str, event: Value) {
        if let Some(row) = self.cases.iter_mut().find(|r| r["name"] == name) {
            // Tail::poll accepts objects only. The event is consumed here,
            // so even nested result fields can move into the retained row.
            let Value::Object(fields) = event else {
                unreachable!("journal event must be an object");
            };
            row.as_object_mut().unwrap().extend(fields);
        } else if self.cases.len() < 2048 {
            self.cases.push(event)
        }
    }
    pub fn status(&self) -> String {
        match self.exit {
            Some(0) => "APPROVED".into(),
            Some(c) => format!("FAILED ({c})"),
            None if self.name.is_empty() => "—".into(),
            None if self
                .path()
                .join("events.jsonl")
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|e| e.as_secs() < 60) =>
            {
                "aberta · sem exit".into()
            }
            _ => "sem sinal · sem exit".into(),
        }
    }
}
