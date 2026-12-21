use crate::{
    journal::*,
    rows::{self, CLOSED},
    sources::*,
};
use aether_admin::{
    art, bench,
    board::{self, Board, Detail, Tally},
    catalog::{self, App},
    faults::Faults,
    format,
    history::{self, History as Past},
    meter::Meter,
    records::{self, Record},
    series::{self, Series},
    services::Services,
    sessions::{self, Frames, Sessions},
    workspace::{self, Commit},
};
use ratatui::layout::Rect;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Child,
    time::{Duration, SystemTime},
};

pub const OVERVIEW: usize = 0;
pub const TESTS: usize = 1;
pub const APPS: usize = 2;
pub const PERFORMANCE: usize = 3;
pub const TASKS_TAB: usize = 4;
pub const LOGS: usize = 5;
pub const RUNTIME: usize = 6;

/// Sessions read by a tab that lists them.
const SESSIONS: usize = 24;

/// Records a tab reads. They are acquired when it opens and released when
/// no visible panel needs them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    /// Results of each case, with the measurements of the visual ones.
    Index,
    /// Counts of the local batches.
    Past,
    Catalog,
    Board,
    Series,
    Sessions,
    Commits,
    Records,
    /// Services each listed session published and used.
    Services,
    /// Failures of the listed sessions, by cause.
    Faults,
    /// Launches measured by the CLI.
    Bench,
    /// Subtasks of every task on the board.
    Subtasks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grouping {
    /// Component of a case, milestone of a task.
    Owner,
    State,
    List,
}

/// Request that waits for Enter.
#[derive(Clone, Debug, PartialEq)]
pub struct Launch {
    pub app: String,
    pub name: String,
}

#[derive(Default)]
pub struct State {
    pub run: Run,
    pub details: crate::details::Details,
    pub names: Vec<String>,
    pub history: History,
    pub past: Past,
    pub tasks: Vec<Row>,
    pub board: Board,
    pub board_time: Option<SystemTime>,
    pub catalog: Vec<App>,
    /// The command of the checkout did not list the applications.
    pub unlisted: bool,
    pub series: Vec<Series>,
    pub sessions: Sessions,
    pub frames: HashMap<String, Frames>,
    pub meter: Meter,
    pub commits: Vec<Commit>,
    /// Tasks the last commits name, with their subtasks.
    pub recent: Vec<(String, Tally)>,
    pub records: Vec<Record>,
    pub services: HashMap<String, Services>,
    pub art: HashMap<String, Vec<art::Runtime>>,
    beating: bool,
    pub faults: Faults,
    pub launches: Vec<bench::Group>,
    pub subtasks: HashMap<String, Detail>,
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
    pub groups: [usize; 7],
    pub closed: HashSet<String>,
    pub failed: HashSet<String>,
    pub notice: String,
    pub picker: bool,
    pub pinned: bool,
    pub follow: bool,
    pub log: PathBuf,
    pub logs: VecDeque<Row>,
    pub overlay: String,
    pub palette: Option<crate::palette::Palette>,
    pub pending: Vec<String>,
    pub launch: Option<Launch>,
    pub children: Vec<(String, Child, PathBuf)>,
    pub areas: [Rect; 3],
    pub links: Vec<(u16, u16)>,
    pub cards: Vec<(Rect, usize)>,
    pub host: String,
    held: HashSet<Source>,
    /// The tab was just selected and its cursor was not moved yet.
    arrived: bool,
    /// Sessions whose group already got its first state.
    known: HashSet<String>,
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
        self.closed.retain(|k| k.starts_with(CLOSED));
        self.picker = false;
        self.select(OVERVIEW);
        self.set_log(PathBuf::new());
        self.held.remove(&Source::Index);
        self.held.remove(&Source::Records);
        self.refresh_current();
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
        self.palette = None;
        self.editing = false;
        self.pending.clear();
        self.launch = None;
        self.arrived = true
    }

    /// What the visible panels read.
    pub fn needs(&self) -> &'static [Source] {
        use Source::*;
        if self.picker {
            return &[Past];
        }
        match self.tab {
            OVERVIEW => &[Sessions, Board, Series, Past, Commits],
            TESTS => &[Index],
            APPS => &[Index, Past, Sessions, Catalog],
            PERFORMANCE => &[Index, Series, Bench],
            TASKS_TAB => &[Board, Subtasks],
            LOGS if self.causes() => &[Sessions, Faults],
            LOGS if self.log.as_os_str().is_empty() => &[Sessions, Records],
            LOGS => &[],
            _ => &[Sessions, Services],
        }
    }
    /// Loads what the tab is missing and lets go of what it does not read.
    pub fn acquire(&mut self) -> bool {
        let needs = self.needs();
        for old in self.held.clone() {
            if !needs.contains(&old) {
                self.held.remove(&old);
                self.release(old);
            }
        }
        let missing: Vec<_> = needs
            .iter()
            .filter(|n| !self.held.contains(n))
            .copied()
            .collect();
        for source in &missing {
            self.held.insert(*source);
            self.load(*source);
        }
        // The current milestone is what the reader came for.
        if std::mem::take(&mut self.arrived)
            && self.tab == TASKS_TAB
            && self.pos == 0
            && self.query.is_empty()
            && let Some(m) = self.board.current()
        {
            let key = format!("{CLOSED}t:{}", m.code);
            self.pos = self.rows().iter().position(|r| r.key == key).unwrap_or(0)
        }
        !missing.is_empty()
    }
    fn release(&mut self, source: Source) {
        match source {
            Source::Index => {
                self.history = Default::default();
                self.perf = vec![]
            }
            Source::Past => self.past = Default::default(),
            Source::Catalog => self.catalog = vec![],
            Source::Board => {
                self.board = Default::default();
                self.tasks = vec![];
                self.board_time = None
            }
            Source::Series => self.series = vec![],
            Source::Sessions => {
                self.sessions = Default::default();
                self.frames = Default::default();
                self.meter = Default::default()
            }
            Source::Commits => {
                self.commits = vec![];
                self.recent = vec![]
            }
            Source::Records => self.records = vec![],
            Source::Services => {
                self.services = Default::default();
                self.art = Default::default()
            }
            Source::Faults => self.faults = Default::default(),
            Source::Bench => self.launches = vec![],
            Source::Subtasks => self.subtasks = Default::default(),
        }
    }
    fn load(&mut self, source: Source) {
        match source {
            Source::Index => self.index(),
            Source::Past => self.past = Past::load(&self.names),
            Source::Catalog => {
                let (apps, listed) = catalog::load(&self.past.latest());
                self.catalog = apps;
                self.unlisted = !listed
            }
            Source::Board => {
                self.board_time = Board::stamp();
                self.board = Board::load();
                self.tasks = rows::tasks(&self.board);
                for m in &self.board.milestones {
                    let (done, total) = self.board.progress(m);
                    if done == total && self.known.insert(m.code.clone()) {
                        self.closed.insert(format!("{CLOSED}t:{}", m.code));
                    }
                }
            }
            Source::Series => self.series = series::load(),
            Source::Sessions => {
                self.load_sessions();
            }
            Source::Commits => {
                self.commits = workspace::commits(8);
                self.recent.clear();
                for c in &self.commits {
                    let id = c.subject.split(':').next().unwrap_or("");
                    if let Some(t) = self.board.task(id)
                        && !self.recent.iter().any(|(known, _)| known == id)
                    {
                        let tally = board::detail(&t.file).tally(None);
                        self.recent.push((id.into(), tally));
                    }
                }
            }
            Source::Records => {
                // Public sessions first. Executor sessions fill the gap.
                let picked: Vec<_> = self.sessions.items.iter().take(2).collect();
                let names: Vec<&str> = Some(self.run.name.as_str())
                    .into_iter()
                    .filter(|n| !n.is_empty())
                    .collect();
                let mut agents = aether_admin::board::Agents::default();
                agents.refresh();
                self.records = records::collect(&picked, &names, &agents.items)
            }
            Source::Services => self.load_services(),
            Source::Faults => {
                self.faults.refresh(&self.sessions.items);
            }
            Source::Bench => self.launches = bench::groups(&bench::reports()),
            Source::Subtasks => self.subtasks = board::tallies(&self.board),
        }
    }
    /// An ended session never publishes again, so it is read once.
    fn load_services(&mut self) {
        let mut old = std::mem::take(&mut self.services);
        let mut heaps = std::mem::take(&mut self.art);
        for s in &self.sessions.items {
            let heap = heaps.remove(&s.id).filter(|_| !s.is_live());
            self.art
                .insert(s.id.clone(), heap.unwrap_or_else(|| art::read(s)));
            let known = old.remove(&s.id).filter(|_| !s.is_live());
            self.services
                .insert(s.id.clone(), known.unwrap_or_else(|| Services::read(s)));
        }
    }
    /// Logs shows the failures by cause instead of the lines.
    pub fn causes(&self) -> bool {
        self.log.as_os_str().is_empty() && self.groups[LOGS] % 2 == 1
    }
    /// Repeats only what a timer can find: the end of a process and what a
    /// live session wrote. New files wake the interface by themselves.
    pub fn beat(&mut self) -> bool {
        self.beating = true;
        let changed = self.refresh();
        self.beating = false;
        changed
    }
    fn load_sessions(&mut self) -> bool {
        let before: Vec<_> = self.sessions.live().map(|s| s.id.clone()).collect();
        let changed = if self.beating {
            self.sessions.beat(SESSIONS)
        } else {
            self.sessions.refresh(SESSIONS)
        };
        self.meter.sample(self.sessions.live(), &[]);
        for (i, s) in self.sessions.items.iter().enumerate() {
            if s.is_live() || !self.frames.contains_key(&s.id) {
                self.frames.insert(s.id.clone(), Frames::read(s));
            }
            if self.known.insert(s.id.clone()) {
                if i > 0 && !s.is_live() {
                    self.closed.insert(format!("{CLOSED}s:{}", s.id));
                }
                self.closed.insert(format!("{CLOSED}b:{}", s.id));
            }
        }
        self.frames
            .retain(|id, _| self.sessions.items.iter().any(|s| &s.id == id));
        for id in before {
            if let Some(s) = self.sessions.items.iter().find(|s| s.id == id)
                && !s.is_live()
            {
                self.notice = format!(
                    "{} {} · {}",
                    rows::name(s),
                    rows::life(s),
                    format::seconds(s.duration / 1000.)
                )
            }
        }
        changed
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
                if self.held.contains(&Source::Past) {
                    self.load(Source::Past);
                }
                if let Some(key) = selected
                    && let Some(index) = self.rows().iter().position(|r| r.key == key)
                {
                    self.pos = index;
                }
                self.refresh_current();
                return true;
            }
        } else if !self.editing
            && self.overlay.is_empty()
            && self.palette.is_none()
            && self.follow_latest(discover())
        {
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
            if self.held.contains(&Source::Past) {
                self.load(Source::Past)
            }
            return true;
        }
        false
    }
    fn refresh_current(&mut self) -> bool {
        let before = self.run.exit;
        let mut changed = self.run.refresh();
        changed |= self.details.poll();
        if before != self.run.exit {
            for source in [Source::Index, Source::Past, Source::Catalog] {
                if self.held.contains(&source) {
                    self.load(source)
                }
            }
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
        if self.held.contains(&Source::Board) && Board::stamp() != self.board_time {
            self.load(Source::Board);
            if self.held.contains(&Source::Subtasks) {
                self.load(Source::Subtasks)
            }
            changed = true
        }
        if self.held.contains(&Source::Subtasks)
            && self.tab == TASKS_TAB
            && let Some(r) = self.rows().get(self.pos).filter(|r| !r.group)
        {
            let new = board::detail(&r.file);
            if self.subtasks.get(&r.key) != Some(&new) {
                self.subtasks.insert(r.key.clone(), new);
                changed = true
            }
        }
        if self.held.contains(&Source::Sessions) {
            let moved = self.load_sessions();
            changed |= moved || self.sessions.live().next().is_some();
            if moved && self.held.contains(&Source::Catalog) {
                self.load(Source::Catalog)
            }
            if self.held.contains(&Source::Services) {
                self.load(Source::Services)
            }
            if self.held.contains(&Source::Faults) {
                changed |= self.faults.refresh(&self.sessions.items)
            }
        }
        if self.held.contains(&Source::Bench) {
            let new = bench::groups(&bench::reports());
            changed |= new != self.launches;
            self.launches = new
        }
        if self.held.contains(&Source::Records) {
            let last = self.records.last().cloned();
            let len = self.records.len();
            self.load(Source::Records);
            changed |= len != self.records.len() || last.as_ref() != self.records.last()
        }
        if self.tab == LOGS {
            changed |= self.tail_log()
        }
        changed
    }
    /// Collects requests that ended. Their output stays in the log file.
    pub fn reap(&mut self) -> bool {
        let mut changed = false;
        let notice = &mut self.notice;
        self.children
            .retain_mut(|(name, child, log)| match child.try_wait() {
                Ok(None) => true,
                Ok(Some(status)) => {
                    let last = read(log)
                        .lines()
                        .rfind(|l| !l.trim().is_empty())
                        .map(clean)
                        .unwrap_or_default();
                    *notice = if status.success() {
                        format!("{name} encerrou")
                    } else {
                        format!("{name} não abriu · {last} · {}", log.display())
                    };
                    changed = true;
                    false
                }
                Err(_) => false,
            });
        changed
    }
    /// Files whose change is worth a redraw of the visible tab.
    pub fn watched(&self) -> Vec<PathBuf> {
        let root = Path::new(ROOT);
        let mut all = vec![
            "target".into(),
            root.to_path_buf(),
            root.join("suites"),
            root.join("suites/m05"),
            root.join("suites/m06"),
        ];
        if self.run.exit.is_none() && !self.run.name.is_empty() {
            all.push(self.run.path());
            all.push(self.run.path().join("events.jsonl"));
        }
        if matches!(self.tab, OVERVIEW | TASKS_TAB | LOGS) {
            all.extend(["target/dashboard".into(), PathBuf::from(TASKS)]);
        }
        if self.held.contains(&Source::Bench) {
            all.extend(["target/dashboard", bench::STORE].map(PathBuf::from));
        }
        if self.held.contains(&Source::Board) {
            all.extend(["tasks", "tasks/README.md", "MARCOS.md"].map(PathBuf::from));
            if let Some(r) = self.rows().get(self.pos).filter(|_| self.tab == TASKS_TAB) {
                all.push(r.file.clone())
            }
        }
        if self.held.contains(&Source::Sessions) {
            all.extend(sessions::opening());
            for s in self.sessions.live() {
                all.push(s.path.clone());
                all.push(s.path.join("activation.jsonl"));
                all.push(s.path.join("preview.stdout"));
                if self.held.contains(&Source::Records) {
                    all.extend(
                        ["managed", "activity-probe"].map(|w| s.path.join(format!("{w}.stdout"))),
                    );
                }
            }
        }
        if self.tab == TESTS {
            all.extend(self.details.watched());
        }
        if self.tab == LOGS && !self.log.as_os_str().is_empty() {
            all.push(self.log.clone());
        }
        all.retain(|p| !p.as_os_str().is_empty());
        all
    }
    /// Whether the host usage still waits for its second reading.
    pub fn warming(&self) -> bool {
        self.host.contains("host  —")
    }
    /// Period of the timer. None when only files can change the screen.
    pub fn period(&self) -> Option<Duration> {
        // A private run leaves nothing to watch, so its end is only sampled.
        let live = self.sessions.live().next().is_some() || self.sessions.unread().next().is_some();
        if self.run.clock.is_some() || live && matches!(self.tab, OVERVIEW | RUNTIME) {
            Some(Duration::from_secs(1))
        } else if live {
            // A worker can die without writing to the journal.
            Some(Duration::from_secs(5))
        } else if self.tab == OVERVIEW {
            Some(Duration::from_secs(if self.warming() { 1 } else { 15 }))
        } else {
            None
        }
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
    pub fn case_seconds(&self, v: &Value) -> f64 {
        if v["status"] == "RUNNING"
            && let Some(start) = v["elapsed"].as_f64()
        {
            return (self.run.displayed_elapsed() - start).max(0.);
        }
        seconds(v)
    }
    pub fn case(&self, v: &Value) -> Row {
        let k = field(v, "name");
        let file = self.run.path().join(format!("{k}.log"));
        let mut detail = format!(
            "{}\n{}\n{}  {}\n{}\n{}\n",
            field(v, "component"),
            field(v, "contract"),
            k,
            format::seconds(self.case_seconds(v)),
            field(v, "reason"),
            file.display()
        );
        let mut samples = vec![];
        let (mut good, mut bad) = (0, 0);
        let mut lines = String::new();
        if let Some(history) = self.history.get(&k) {
            for (batch, r) in history.iter().rev() {
                if r["contract"] != v["contract"] {
                    continue;
                }
                let status = field(r, "status");
                lines += &format!(
                    "{} {}  {}\n",
                    match status.as_str() {
                        "APPROVED" => "✓",
                        "FAILED" => "×",
                        _ => "○",
                    },
                    history::short(batch),
                    format::seconds(seconds(r))
                );
                if status == "APPROVED" {
                    good += 1;
                    samples.push(seconds(r))
                }
                bad += usize::from(status == "FAILED")
            }
        }
        if good > 0 && bad > 0 {
            detail += &format!("⚠ Instável  {bad} falhas em {} execuções\n", good + bad)
        }
        if samples.len() > 1 {
            let d = samples.last().unwrap() - samples[0];
            detail += &format!("Δ ante a base local  {d:+.3} s\n")
        }
        if !lines.is_empty() {
            detail += &format!("\nHistórico do mesmo contrato\n{lines}")
        }
        Row {
            key: k,
            file,
            samples,
            unit: "s",
            ..Row::new(
                format!(
                    "{}  {}  {}",
                    v["number"],
                    field(v, "contract"),
                    format::seconds(self.case_seconds(v))
                ),
                field(v, "status"),
                detail,
            )
        }
    }
    pub fn grouping(&self) -> Grouping {
        [Grouping::Owner, Grouping::State, Grouping::List][self.groups[self.tab] % 3]
    }
    pub fn settled(&self) -> usize {
        self.run
            .cases
            .iter()
            .filter(|v| v["status"] != "PENDING" && v["status"] != "RUNNING")
            .count()
    }
    fn groups_of(&self, case: &Value) -> Vec<String> {
        match self.grouping() {
            Grouping::Owner => parents(&field(case, "component")),
            Grouping::State => vec![field(case, "status")],
            Grouping::List => vec![],
        }
    }
    pub fn tree(&self) -> Vec<Row> {
        let mut rows = vec![];
        let mut seen: HashSet<String> = HashSet::new();
        let mut cases: Vec<&Value> = self.run.cases.iter().collect();
        if self.grouping() == Grouping::State {
            cases.sort_by_key(|v| {
                ["RUNNING", "FAILED", "BLOCKED", "PENDING", "APPROVED"]
                    .iter()
                    .position(|s| v["status"] == *s)
            });
        }
        for v in cases {
            let mut r = self.case(v);
            if !self.matches(&r) {
                continue;
            }
            let path = self.groups_of(v);
            let mut hidden = false;
            for (depth, g) in path.iter().enumerate() {
                let closed = self.closed.contains(g) && self.query.is_empty() && self.filter == 0;
                if seen.insert(g.clone()) {
                    rows.push(self.branch(g, depth, closed));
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
    fn branch(&self, key: &str, depth: usize, closed: bool) -> Row {
        let own: Vec<_> = self
            .run
            .cases
            .iter()
            .filter(|c| self.groups_of(c).iter().any(|g| g == key))
            .collect();
        let mut counts = [0; 4];
        for case in &own {
            counts[match case["status"].as_str() {
                Some("APPROVED") => 0,
                Some("FAILED") => 1,
                Some("BLOCKED") => 2,
                _ => 3,
            }] += 1
        }
        let mut detail = format!(
            "{key}\n\nAprovados  {}\nFalhas  {}\nBloqueados  {}\nPendentes  {}\nTempo somado  {}\n",
            counts[0],
            counts[1],
            counts[2],
            counts[3],
            format::seconds(own.iter().map(|c| seconds(c)).sum())
        );
        for c in own.iter().filter(|c| c["status"] == "FAILED").take(12) {
            detail += &format!("× {}  {}\n", field(c, "contract"), field(c, "reason"));
        }
        // Only what exists, so a clean group reads as one number.
        let summary = [
            ("✓", counts[0]),
            ("×", counts[1]),
            ("⊘", counts[2]),
            ("…", counts[3]),
        ]
        .iter()
        .filter(|(_, n)| *n > 0)
        .rev()
        .map(|(mark, n)| format!("{mark}{n}"))
        .collect::<Vec<_>>()
        .join(" ");
        Row {
            group: true,
            key: key.into(),
            visual: Visual::Progress(counts[0], own.len()),
            ..Row::new(
                format!(
                    "{}{} {}",
                    "  ".repeat(depth),
                    if closed { "▸" } else { "▾" },
                    key.rsplit(" › ").next().unwrap_or("")
                ),
                summary,
                detail,
            )
        }
    }
    fn matches(&self, r: &Row) -> bool {
        // An exact task ID selects its own checklist before mentions in dependencies.
        let query = self.query.trim();
        if self.tab == TASKS_TAB
            && !self.picker
            && query.len() == 7
            && query.as_bytes()[..4].eq_ignore_ascii_case(b"AET-")
            && query.as_bytes()[4..].iter().all(u8::is_ascii_digit)
        {
            return r.key.eq_ignore_ascii_case(query);
        }
        let filter = self.filter_name();
        (self.filter == 0 || r.state == filter || r.tags.contains(&filter))
            && (self.query.is_empty()
                || format!("{} {} {} {}", r.title, r.state, r.key, r.detail)
                    .to_lowercase()
                    .contains(&self.query.to_lowercase()))
    }
    pub fn filters(&self) -> &'static [&'static str] {
        if self.picker {
            return &["ALL"];
        }
        match self.tab {
            APPS => &["ALL", "INSTALADOS", "PENDENTES", "PRÓPRIOS", "EXTERNOS"],
            PERFORMANCE => &[
                "ALL",
                "LANÇAMENTOS",
                "MACRO",
                "MESO",
                "MICRO",
                "PERFIL",
                "DIFERENCIAL",
            ],
            TASKS_TAB => &[
                "ALL",
                "Em andamento",
                "Bloqueada",
                "Planejada",
                "Condicional",
                "Concluída",
            ],
            LOGS if self.causes() => &["ALL", "ERROR", "WARN"],
            LOGS => &[
                "ALL", "ERROR", "WARN", "INFO", "executor", "runtime", "app", "admin",
            ],
            RUNTIME => &["ALL", "ATIVAS", "EM USO", "LIBERADOS"],
            _ => &["ALL", "FAILED", "BLOCKED", "APPROVED", "RUNNING"],
        }
    }
    pub fn filter_name(&self) -> &'static str {
        let all = self.filters();
        all[self.filter % all.len()]
    }
    /// The row under the cursor, complete.
    pub fn current(&self, rows: &[Row]) -> Option<Row> {
        let row = rows.get(self.pos)?.clone();
        Some(
            if self.tab == LOGS && self.log.as_os_str().is_empty() && !self.picker && !self.causes()
            {
                rows::record(self, row)
            } else {
                row
            },
        )
    }
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = if self.picker {
            rows::batches(&self.names, &self.past)
        } else {
            match self.tab {
                OVERVIEW => rows::overview(self),
                TESTS => return self.tree(),
                APPS => rows::apps(self),
                PERFORMANCE => {
                    let filtering = self.filter != 0 || !self.query.is_empty();
                    let shut = |k: &str| !filtering && self.closed.contains(k);
                    let mut all = rows::launches::rows(&self.launches, &shut);
                    if !self.perf.is_empty() {
                        let key = format!("{CLOSED}p:CASOS");
                        let shut = shut(&key);
                        all.push(Row {
                            group: true,
                            key,
                            ..Row::new(
                                format!("{} Lote e histórico local", if shut { "▸" } else { "▾" }),
                                self.perf.len().to_string(),
                                "Medições dos casos visuais feitas pelo executor neste host",
                            )
                        });
                        if !shut {
                            all.extend(self.perf.iter().cloned().map(|mut r| {
                                r.title = format!("  {}", r.title);
                                r
                            }))
                        }
                    }
                    all.extend(measurements(&self.series, &shut));
                    all
                }
                TASKS_TAB => {
                    let list = self
                        .tasks
                        .iter()
                        .filter(|r| self.matches(r))
                        .cloned()
                        .map(|mut r| {
                            if let Some(d) = self.subtasks.get(&r.key) {
                                let t = d.tally(None);
                                if t.total() > 0 {
                                    r.state += &format!("  {}/{}", t.done, t.total());
                                }
                            }
                            let own = self.agents.iter().rev().filter(|v| v["task"] == r.key);
                            for (i, v) in own.take(12).enumerate() {
                                if i == 0 {
                                    r.detail += "\n\nPublicações"
                                }
                                r.detail += &format!("\n{}", agent(v))
                            }
                            r
                        })
                        .collect();
                    return rows::grouped_tasks(self, list);
                }
                LOGS if self.causes() => {
                    let filtering = self.filter != 0 || !self.query.is_empty();
                    rows::faults::rows(&self.faults.groups, &|k| {
                        !filtering && self.closed.contains(k)
                    })
                }
                LOGS if self.log.as_os_str().is_empty() => rows::records(self),
                LOGS => self.logs.iter().cloned().collect(),
                _ => rows::runtime(self),
            }
        };
        rows.retain(|r| self.matches(r));
        rows
    }
}
pub fn seconds(v: &Value) -> f64 {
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
