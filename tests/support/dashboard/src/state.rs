use crate::{journal::*, sources::*};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

#[derive(Default)]
pub struct State {
    pub run: Run,
    pub details: crate::details::Details,
    pub names: Vec<String>,
    pub history: History,
    pub tasks: Vec<Row>,
    pub board_time: Option<std::time::SystemTime>,
    pub selected_time: Option<std::time::SystemTime>,
    pub apps: Vec<Row>,
    pub perf: Vec<Row>,
    pub agents: VecDeque<Value>,
    pub updates: Tail,
    pub meta: String,
    pub tab: usize,
    pub pos: usize,
    pub offset: usize,
    pub focus: usize,
    pub scroll: u16,
    pub query: String,
    pub editing: bool,
    pub compact: bool,
    pub inline: bool,
    pub filter: usize,
    pub closed: HashSet<String>,
    pub failed: HashSet<String>,
    pub notice: String,
    pub picker: bool,
    pub pinned: bool,
    pub follow: bool,
    pub log: PathBuf,
    pub logs: VecDeque<Row>,
    pub overlay: String,
    pub pending: Vec<String>,
    pub areas: [ratatui::layout::Rect; 3],
    pub links: Vec<(u16, u16)>,
    pub host: String,
    log_offset: u64,
    log_partial: Vec<u8>,
    log_skip: bool,
}
impl State {
    pub fn new(name: Option<String>) -> Self {
        let pinned = name.is_some();
        let names = discover();
        let name = name.or_else(|| names.first().cloned()).unwrap_or_default();
        let mut s = Self {
            pinned,
            names,
            meta: metadata(),
            apps: apps(),
            tasks: tasks(),
            ..Self::default()
        };
        s.attach(name);
        s
    }
    pub fn attach(&mut self, name: String) {
        self.run = Run {
            name,
            ..Run::default()
        };
        self.failed.clear();
        self.closed.clear();
        self.picker = false;
        self.select(0);
        self.set_log(PathBuf::new());
        self.refresh_current();
        if self.run.exit.is_none() {
            self.index()
        }
    }
    pub fn index(&mut self) {
        let mut names = self.names.clone();
        if let Some(i) = names.iter().position(|n| n == &self.run.name) {
            names.drain(0..i);
        }
        self.history = history(&names);
        self.perf = crate::counter::rows(&self.run);
        self.perf.extend(performance(&self.history));
    }
    pub fn select(&mut self, tab: usize) {
        self.tab = tab;
        self.details = Default::default();
        self.pos = 0;
        self.offset = 0;
        self.focus = 0;
        self.scroll = 0;
        self.query.clear();
        self.filter = 0;
        self.picker = false;
        self.overlay.clear();
        self.editing = false;
        self.pending.clear()
    }
    pub fn refresh(&mut self) -> bool {
        if self.picker || self.pinned {
            let names = discover();
            if names != self.names {
                let selected = self
                    .picker
                    .then(|| self.rows().get(self.pos).map(|r| r.key.clone()))
                    .flatten();
                self.names = names;
                if let Some(key) = selected
                    && let Some(index) = self.rows().iter().position(|r| r.key == key)
                {
                    self.pos = index;
                }
                self.refresh_current();
                return true;
            }
        } else if !self.editing && self.overlay.is_empty() && self.follow_latest(discover()) {
            return true;
        }
        self.refresh_current()
    }
    pub fn follow_latest(&mut self, names: Vec<String>) -> bool {
        self.names = names;
        if let Some(key) = self.names.first()
            && key != &self.run.name
            && !self.pinned
        {
            let tab = self.tab;
            self.attach(key.clone());
            self.select(tab);
            self.notice = format!("Ao vivo · {}", self.run.name);
            return true;
        }
        false
    }
    fn refresh_current(&mut self) -> bool {
        let before = self.run.exit;
        let mut changed = self.run.refresh();
        changed |= self.details.poll();
        if before != self.run.exit {
            self.index()
        }
        for v in &self.run.cases {
            if v["status"] == "FAILED" && self.failed.insert(field(v, "name")) {
                for g in parents(&field(v, "component")) {
                    self.closed.remove(&g);
                }
            }
        }
        let (reset, events) = self.updates.poll(Path::new(TASKS));
        if reset {
            self.agents.clear()
        }
        for v in events {
            if self.agents.len() == 512 {
                self.agents.pop_front();
            }
            self.agents.push_back(v);
            changed = true
        }
        if self.tab == 4 && !self.picker {
            let modified = |p: &Path| p.symlink_metadata().ok()?.modified().ok();
            let board = modified(Path::new("tasks/README.md"));
            if board != self.board_time {
                self.board_time = board;
                self.tasks = tasks();
                changed = true;
            }
            let selected = self
                .tasks
                .iter()
                .filter(|row| self.matches(row))
                .nth(self.pos)
                .and_then(|row| modified(&row.file));
            if self.selected_time != selected {
                self.selected_time = selected;
                changed = true;
            }
        }
        if self.tab == 5 {
            changed |= self.tail_log()
        }
        changed
    }
    pub fn set_log(&mut self, p: PathBuf) {
        self.logs.clear();
        self.log = p;
        self.log_offset = 0;
        self.log_partial.clear();
        self.log_skip = false;
        self.follow = true;
        self.tail_log();
    }
    fn tail_log(&mut self) -> bool {
        if self.log.as_os_str().is_empty() {
            return false;
        }
        let Ok(m) = self.log.metadata() else {
            return false;
        };
        if m.len() == self.log_offset || !safe(&self.log) {
            return false;
        }
        let Ok(mut file) = File::open(&self.log) else {
            return false;
        };
        if m.len() < self.log_offset {
            self.log_offset = 0;
            self.log_partial.clear();
            self.logs.clear();
            self.log_skip = false
        }
        if m.len() - self.log_offset > 262144 {
            self.log_offset = m.len() - 262144;
            self.log_skip = true
        }
        if file.seek(SeekFrom::Start(self.log_offset)).is_err() {
            return false;
        }
        let mut bytes = Vec::new();
        if file.take(262144).read_to_end(&mut bytes).is_err() {
            return false;
        }
        self.log_offset += bytes.len() as u64;
        for b in bytes {
            if b == b'\n' {
                if !self.log_skip {
                    let text = clean(&String::from_utf8_lossy(&self.log_partial));
                    let level = level(&text);
                    if self.logs.len() == 512 {
                        self.logs.pop_front();
                    }
                    self.logs.push_back(Row {
                        file: self.log.clone(),
                        ..Row::new(text.clone(), level, text)
                    });
                }
                self.log_partial.clear();
                self.log_skip = false
            } else if self.log_partial.len() < 4096 {
                self.log_partial.push(b)
            }
        }
        true
    }
    pub fn latest(&self) -> Vec<&Value> {
        let mut seen = HashSet::new();
        self.agents
            .iter()
            .rev()
            .filter(|v| seen.insert((field(v, "agent"), field(v, "task"))))
            .collect()
    }
    pub fn active(&self) -> usize {
        self.latest()
            .iter()
            .filter(|v| {
                v["event"] != "finish" && now().saturating_sub(v["at"].as_u64().unwrap_or(0)) <= 300
            })
            .map(|v| field(v, "agent"))
            .collect::<HashSet<_>>()
            .len()
    }
    pub fn overview(&self) -> Vec<Row> {
        let mut items = vec![Row::new(
            format!("{}  ·  {:.1}s", self.run.name, self.run.displayed_elapsed()),
            self.run.status(),
            format!(
                "{}  ·  rodada —\n{}\n{} eventos inválidos",
                self.meta, self.host, self.run.tail.invalid
            ),
        )];
        let stage = self
            .tasks
            .iter()
            .filter(|r| r.detail.starts_with("M06 "))
            .collect::<Vec<_>>();
        let done = stage
            .iter()
            .filter(|r| r.state.starts_with("Concluída"))
            .count();
        items.push(Row::new(
            "M06 · critérios no quadro",
            format!("{done}/{}", stage.len()),
            stage
                .iter()
                .map(|r| format!("{} · {}", r.title, r.state))
                .collect::<Vec<_>>()
                .join("\n"),
        ));
        for v in self.latest().into_iter().take(6) {
            items.push(Row::new(agent(v), field(v, "stage"), agent(v)))
        }
        let mut slow = self.run.cases.iter().collect::<Vec<_>>();
        slow.sort_by(|a, b| {
            (b["status"] == "RUNNING")
                .cmp(&(a["status"] == "RUNNING"))
                .then_with(|| (b["status"] == "FAILED").cmp(&(a["status"] == "FAILED")))
                .then_with(|| seconds(b).total_cmp(&seconds(a)))
        });
        for v in slow.into_iter().take(6) {
            let mut r = self.case(v);
            r.title = format!("  {:.2}s · {}", self.case_seconds(v), field(v, "contract"));
            items.push(r)
        }
        items.extend(self.perf.iter().take(4).cloned());
        for entry in self.run.feed.iter().rev().take(12) {
            items.push(Row::new(entry, "", entry))
        }
        items
    }
    fn case_seconds(&self, v: &Value) -> f64 {
        if v["status"] == "RUNNING"
            && let Some(start) = v["elapsed"].as_f64()
        {
            return (self.run.displayed_elapsed() - start).max(0.);
        }
        seconds(v)
    }
    fn case(&self, v: &Value) -> Row {
        let k = field(v, "name");
        let file = self.run.path().join(format!("{k}.log"));
        let mut detail = format!(
            "{}\n{}\n{}  {:.3}s\n{}\n{}\n",
            field(v, "component"),
            field(v, "contract"),
            k,
            self.case_seconds(v),
            field(v, "reason"),
            file.display()
        );
        let mut samples = vec![];
        let mut status = HashSet::new();
        if let Some(history) = self.history.get(&k) {
            for (batch, r) in history.iter().rev() {
                if r["contract"] != v["contract"] {
                    continue;
                }
                detail += &format!("{batch}  {}  {:.3}s\n", field(r, "status"), seconds(r));
                status.insert(field(r, "status"));
                if r["status"] == "APPROVED" {
                    samples.push(seconds(r))
                }
            }
        }
        if status.contains("FAILED") && status.contains("APPROVED") {
            detail += "⚠ resultados divergentes · investigar\n"
        }
        if samples.len() > 1 {
            let d = samples.last().unwrap() - samples[0];
            detail += &format!("Δ vs base local {d:+.3}s\n")
        }
        Row {
            key: k,
            file,
            samples,
            ..Row::new(
                format!(
                    "{}  {}  {:.2}s",
                    v["number"],
                    field(v, "contract"),
                    self.case_seconds(v)
                ),
                field(v, "status"),
                detail,
            )
        }
    }
    pub fn tree(&self) -> Vec<Row> {
        let mut rows = vec![];
        let mut groups: HashMap<String, usize> = HashMap::new();
        for v in &self.run.cases {
            let mut r = self.case(v);
            if !self.matches(&r) {
                continue;
            }
            let path = parents(&field(v, "component"));
            let mut hidden = false;
            for (depth, g) in path.iter().enumerate() {
                let closed = self.closed.contains(g) && self.query.is_empty() && self.filter == 0;
                if !groups.contains_key(g) {
                    let mut counts = [0; 4];
                    for case in &self.run.cases {
                        if parents(&field(case, "component")).contains(g) {
                            counts[match case["status"].as_str() {
                                Some("APPROVED") => 0,
                                Some("FAILED") => 1,
                                Some("BLOCKED") => 2,
                                _ => 3,
                            }] += 1
                        }
                    }
                    let summary = format!(
                        "✓{} ×{} ⊘{} …{}",
                        counts[0], counts[1], counts[2], counts[3]
                    );
                    let title = format!(
                        "{}{} {}",
                        "  ".repeat(depth),
                        if closed { "▸" } else { "▾" },
                        g.rsplit(" › ").next().unwrap_or("")
                    );
                    groups.insert(g.clone(), rows.len());
                    rows.push(Row {
                        group: true,
                        key: g.clone(),
                        ..Row::new(title, &summary, format!("{g}\n{summary}"))
                    });
                }
                if closed {
                    hidden = true;
                    break;
                }
            }
            if !hidden {
                r.title = format!("{}{}", "  ".repeat(path.len()), r.title);
                rows.push(r)
            }
        }
        rows
    }
    fn matches(&self, r: &Row) -> bool {
        // An exact task ID selects its own checklist before mentions in dependencies.
        let query = self.query.trim();
        if self.tab == 4
            && !self.picker
            && query.len() == 7
            && query.as_bytes()[..4].eq_ignore_ascii_case(b"AET-")
            && query.as_bytes()[4..].iter().all(u8::is_ascii_digit)
        {
            return r.key.eq_ignore_ascii_case(query);
        }
        (self.filter == 0 || r.state == self.filter_name())
            && (self.query.is_empty()
                || format!("{} {} {} {}", r.title, r.state, r.key, r.detail)
                    .to_lowercase()
                    .contains(&self.query.to_lowercase()))
    }
    pub fn filter_name(&self) -> &'static str {
        if self.tab == 5 {
            ["ALL", "ERROR", "WARN", "INFO"][self.filter % 4]
        } else {
            ["ALL", "FAILED", "BLOCKED", "APPROVED", "RUNNING"][self.filter % 5]
        }
    }
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = if self.picker {
            runs(&self.names)
        } else {
            match self.tab {
                0 => self.overview(),
                1 => return self.tree(),
                2 => {
                    let mut a = probes(&self.history);
                    a.extend(self.apps.clone());
                    a
                }
                3 => self.perf.clone(),
                4 => self
                    .tasks
                    .iter()
                    .map(|t| {
                        let mut r = t.clone();
                        for v in self
                            .agents
                            .iter()
                            .rev()
                            .filter(|v| v["task"] == t.key)
                            .take(12)
                        {
                            r.detail += &format!("\n{}", agent(v))
                        }
                        r
                    })
                    .collect(),
                _ if self.log.as_os_str().is_empty() => self
                    .run
                    .feed
                    .iter()
                    .map(|s| Row::new(s, level(s), s))
                    .collect(),
                _ => self.logs.iter().cloned().collect(),
            }
        };
        rows.retain(|r| self.matches(r));
        rows
    }
}
fn seconds(v: &Value) -> f64 {
    v["seconds"].as_f64().unwrap_or_default()
}
pub fn parents(group: &str) -> Vec<String> {
    let mut p = vec![];
    let mut key = String::new();
    for part in group.split(" › ") {
        if !key.is_empty() {
            key += " › "
        }
        key += part;
        p.push(key.clone())
    }
    p
}
fn level(text: &str) -> &'static str {
    let s = text.to_uppercase();
    if ["ERROR", "FAILED", "EXCEPTION", "TRACEBACK", "ERRO:"]
        .iter()
        .any(|x| s.contains(x))
    {
        "ERROR"
    } else if s.contains("WARN") || s.contains("BLOCKED") {
        "WARN"
    } else {
        "INFO"
    }
}
