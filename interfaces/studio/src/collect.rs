//! Data acquired for the page on screen and released when it closes.
//!
//! Each page names the feeds it consumes. Files wake the collector through
//! one kernel queue. A timer exists only while a live session is on screen.
use aether_admin::{
    board::{Agents, Board, Detail, Issues, Presence, Stage, detail},
    catalog::{self, App, Environment},
    history::{History, Planned},
    host,
    journal::{self, ROOT, Run, TASKS},
    library::{self, Document},
    records::{self, Record},
    series::{self, Series},
    sessions::{Session, Sessions},
    workspace::{self, Build, Commit, Release},
};
use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Overview,
    Applications,
    Runtime,
    Environments,
    Compatibility,
    Tests,
    Performance,
    Benchmarks,
    Qgk,
    Logs,
    Roadmap,
    Tasks,
    Releases,
    Documentation,
    Settings,
}
use Page::*;
impl Page {
    pub const GROUPS: [(&str, &[Page]); 3] = [
        (
            "Workspace",
            &[Overview, Applications, Runtime, Environments, Compatibility],
        ),
        ("Engineering", &[Tests, Performance, Benchmarks, Qgk, Logs]),
        (
            "Project",
            &[Roadmap, Tasks, Releases, Documentation, Settings],
        ),
    ];
    pub fn all() -> impl Iterator<Item = Page> {
        Self::GROUPS.iter().flat_map(|(_, p)| p.iter().copied())
    }
    /// User mode keeps the library and leaves the diagnostics out.
    pub fn for_users(self) -> bool {
        matches!(
            self,
            Overview | Applications | Environments | Compatibility | Settings
        )
    }
    pub fn name(self) -> &'static str {
        match self {
            Overview => "Overview",
            Applications => "Applications",
            Runtime => "Runtime",
            Environments => "Environments",
            Compatibility => "Compatibility",
            Tests => "Tests",
            Performance => "Performance",
            Benchmarks => "Benchmarks",
            Qgk => "QGK Inspector",
            Logs => "Logs",
            Roadmap => "Roadmap",
            Tasks => "Tasks",
            Releases => "Releases",
            Documentation => "Documentation",
            Settings => "Settings",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Overview => "gauge",
            Applications => "table-cells-large",
            Runtime => "microchip",
            Environments => "cube",
            Compatibility => "circle-check",
            Tests => "vials",
            Performance => "chart-line",
            Benchmarks => "stopwatch",
            Qgk => "diagram-project",
            Logs => "terminal",
            Roadmap => "route",
            Tasks => "list-check",
            Releases => "tag",
            Documentation => "book",
            Settings => "gear",
        }
    }
    fn shows_build(self) -> bool {
        matches!(self, Overview | Releases)
    }
    /// Feeds of the page, after the two every page needs for the sidebar.
    fn feeds(self) -> &'static [Feed] {
        use Feed::*;
        match self {
            Overview => &[
                Usage,
                Apps,
                Environments,
                Board,
                History,
                Series,
                Build,
                Commits,
            ],
            Applications => &[Usage, Apps, Environments],
            Runtime => &[Usage],
            Page::Environments => &[Usage, Apps, Environments, Sizes],
            Compatibility => &[Apps, History, Build],
            Tests => &[History, Plan],
            Performance => &[Series, Commits],
            Benchmarks => &[Series, Build],
            Qgk => &[],
            Page::Logs => &[Agents, History, Logs],
            Roadmap | Tasks => &[Board, Commits, Issues],
            Page::Releases => &[Build, Commits, History, Releases],
            Documentation => &[Docs, Build],
            Settings => &[Own],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Feed {
    Sessions,
    Run,
    Usage,
    Apps,
    Environments,
    Sizes,
    Board,
    Agents,
    History,
    Series,
    Build,
    Commits,
    Releases,
    Plan,
    Docs,
    Logs,
    Issues,
    Own,
}
impl Feed {
    pub fn name(self) -> &'static str {
        match self {
            Self::Sessions => "session journals",
            Self::Run => "executor journal",
            Self::Usage => "process usage",
            Self::Apps => "applications",
            Self::Environments => "environments",
            Self::Sizes => "environment sizes",
            Self::Board => "task board",
            Self::Agents => "task journal",
            Self::History => "batch history",
            Self::Series => "measurements",
            Self::Build => "installed build",
            Self::Commits => "commits",
            Self::Releases => "versions",
            Self::Plan => "executor plan",
            Self::Docs => "documentation index",
            Self::Logs => "log files",
            Self::Issues => "GitHub issues",
            Self::Own => "Studio usage",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Scope {
    #[default]
    Any,
    Session(String),
    Batch(String),
}

/// What the interface needs right now.
#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub page: Page,
    pub batch: Option<String>,
    pub threads: Vec<i32>,
    pub scope: Scope,
    pub github: bool,
    /// Incremented by the refresh command.
    pub epoch: u64,
    /// Incremented by each acquisition. A change computed for an acquisition
    /// that was replaced never reached the window, so it is sent again.
    pub turn: u64,
    /// Feeds whose data the window already holds.
    pub held: Vec<Feed>,
}
impl Want {
    pub fn feeds(&self) -> Vec<Feed> {
        let mut all = vec![Feed::Sessions, Feed::Run];
        all.extend(
            self.page
                .feeds()
                .iter()
                .filter(|f| **f != Feed::Issues || self.github),
        );
        // The sidebar shows the installed version on every page.
        if !all.contains(&Feed::Build) {
            all.push(Feed::Build);
        }
        all
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub name: String,
    pub pid: i32,
    /// Needs two samples.
    pub cpu: Option<f32>,
    pub usage: host::Usage,
    pub descriptors: usize,
    pub threads: Vec<host::Thread>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    pub processes: Vec<Process>,
    /// Percent of one core, one value per sample.
    pub cpu: VecDeque<f32>,
    /// Bytes per second.
    pub io: f64,
}
impl Live {
    pub fn now(&self) -> Option<f32> {
        self.cpu.back().copied()
    }
    pub fn footprint(&self) -> u64 {
        self.processes.iter().map(|p| p.usage.footprint).sum()
    }
    pub fn resident(&self) -> u64 {
        self.processes.iter().map(|p| p.usage.resident).sum()
    }
    pub fn threads(&self) -> u32 {
        self.processes.iter().map(|p| p.usage.threads).sum()
    }
    pub fn descriptors(&self) -> usize {
        self.processes.iter().map(|p| p.descriptors).sum()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Own {
    pub memory: u64,
    pub cpu: f32,
    pub wakeups: f32,
    pub threads: u32,
}

/// The executor run on display.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Batch {
    pub name: String,
    pub started: u64,
    pub cases: Vec<Case>,
    pub elapsed: f64,
    pub exit: Option<i64>,
    pub running: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Case {
    pub name: String,
    pub component: String,
    pub contract: String,
    pub status: String,
    pub reason: String,
    pub seconds: f64,
}
impl Batch {
    pub fn count(&self, status: &str) -> usize {
        self.cases.iter().filter(|c| c.status == status).count()
    }
    pub fn settled(&self) -> usize {
        self.cases
            .iter()
            .filter(|c| !matches!(c.status.as_str(), "PENDING" | "RUNNING"))
            .count()
    }
}

#[derive(Default)]
pub struct Data {
    pub loaded: HashMap<Feed, u64>,
    pub sessions: Arc<Vec<Session>>,
    pub batches: Vec<String>,
    pub batch: Arc<Batch>,
    pub usage: HashMap<String, Live>,
    pub apps: Arc<Vec<App>>,
    pub environments: Arc<Vec<Environment>>,
    pub sizes: HashMap<PathBuf, (u64, usize)>,
    pub board: Arc<Board>,
    pub details: Arc<HashMap<String, Detail>>,
    pub agents: Vec<Presence>,
    pub history: Arc<History>,
    pub series: Arc<Vec<Series>>,
    pub build: Build,
    pub commits: Arc<Vec<Commit>>,
    pub releases: Arc<Vec<Release>>,
    pub digest: Option<(u64, String)>,
    pub plan: Arc<Vec<Planned>>,
    pub docs: Arc<Vec<Document>>,
    pub logs: Arc<Vec<Record>>,
    pub issues: Option<Result<Issues, String>>,
    pub own: Own,
    pub watched: usize,
}
impl Data {
    pub fn live(&self) -> impl Iterator<Item = &Session> {
        self.sessions.iter().filter(|s| s.is_live())
    }
    pub fn session(&self, id: &str) -> Option<&Session> {
        self.sessions.iter().find(|s| s.id == id)
    }
    /// Drops what only the previous page used.
    pub fn release(&mut self, want: &Want) {
        let keep = want.feeds();
        if !keep.contains(&Feed::Logs) {
            self.logs = Arc::default();
        }
        if !keep.contains(&Feed::Usage) {
            self.usage.clear();
        }
        self.loaded.retain(|f, _| {
            keep.contains(f)
                || matches!(
                    f,
                    Feed::Build | Feed::Commits | Feed::Issues | Feed::Releases
                )
        });
    }
}

pub type Change = Box<dyn FnOnce(&mut Data) + Send>;

#[derive(Default)]
pub struct Collector {
    sessions: Sessions,
    run: Run,
    names: Vec<String>,
    shown: Batch,
    agents: Agents,
    history: Arc<History>,
    board: Arc<Board>,
    stamp: Option<std::time::SystemTime>,
    previous: HashMap<i32, (u64, u64, Instant)>,
    usage: HashMap<String, Live>,
    own: Option<(host::Usage, Instant)>,
    /// Epoch in which each slow feed was read last, and when.
    done: HashMap<Feed, (u64, Instant)>,
    /// Acquisition that last received each feed.
    sent: HashMap<Feed, u64>,
}

const RECENT: usize = 48;
const POINTS: usize = 60;

impl Collector {
    /// First read of the feed for this acquisition.
    fn first(&mut self, feed: Feed, want: &Want) -> bool {
        self.sent.insert(feed, want.turn) != Some(want.turn)
    }
    /// True when a slow feed must be read again.
    fn due(&mut self, feed: Feed, want: &Want, age: u64) -> bool {
        let lost = self.first(feed, want) && !want.held.contains(&feed);
        let fresh = self.done.get(&feed).is_some_and(|(epoch, at)| {
            *epoch == want.epoch && at.elapsed() < Duration::from_secs(age)
        });
        if lost || !fresh {
            self.done.insert(feed, (want.epoch, Instant::now()));
        }
        lost || !fresh
    }

    pub fn step(&mut self, feed: Feed, want: &Want) -> Option<Change> {
        match feed {
            Feed::Sessions => {
                let first = self.first(feed, want);
                (self.sessions.refresh(RECENT) || first).then(|| {
                    let items = Arc::new(self.sessions.items.clone());
                    Box::new(move |d: &mut Data| d.sessions = items) as Change
                })
            }
            Feed::Run => self.run(want),
            Feed::Usage => Some(self.sample(want)),
            Feed::Apps => {
                let names = journal::discover();
                if !Arc::ptr_eq(&self.history, &Arc::default()) && self.history.batches.is_empty()
                    || self.history.batches.first().map(|b| &b.name) != names.first()
                {
                    self.history = Arc::new(History::load(&names));
                }
                let apps = Arc::new(catalog::load(&self.history.latest()));
                Some(Box::new(move |d| d.apps = apps))
            }
            Feed::Environments => {
                let list = Arc::new(catalog::environments());
                Some(Box::new(move |d| d.environments = list))
            }
            Feed::Sizes => self.due(feed, want, 300).then(|| {
                let sizes: HashMap<_, _> = catalog::environments()
                    .iter()
                    .map(|e| (e.path.clone(), catalog::measure(&e.path)))
                    .collect();
                Box::new(move |d: &mut Data| d.sizes = sizes) as Change
            }),
            Feed::Board => self.board(want),
            Feed::Agents => {
                let first = self.first(feed, want);
                (self.agents.refresh() || first).then(|| {
                    let items = self.agents.items.clone();
                    Box::new(move |d: &mut Data| d.agents = items) as Change
                })
            }
            Feed::History => {
                self.history = Arc::new(History::load(&self.names));
                let h = self.history.clone();
                Some(Box::new(move |d| d.history = h))
            }
            Feed::Series => self.due(feed, want, 600).then(|| {
                let s = Arc::new(series::load());
                Box::new(move |d: &mut Data| d.series = s) as Change
            }),
            Feed::Build => self
                .due(feed, want, if want.page.shows_build() { 60 } else { 3600 })
                .then(|| {
                    let b = Build::read();
                    Box::new(move |d: &mut Data| d.build = b) as Change
                }),
            Feed::Commits => self.due(feed, want, 60).then(|| {
                let c = Arc::new(workspace::commits(40));
                Box::new(move |d: &mut Data| d.commits = c) as Change
            }),
            Feed::Releases => self.due(feed, want, 60).then(|| {
                let r = Arc::new(workspace::releases());
                let path = Path::new(workspace::CLI);
                let digest = path
                    .metadata()
                    .ok()
                    .and_then(|m| Some((m.len(), workspace::digest(path)?)));
                Box::new(move |d: &mut Data| {
                    d.releases = r;
                    d.digest = digest;
                }) as Change
            }),
            Feed::Plan => self.due(feed, want, 3600).then(|| {
                let p = Arc::new(aether_admin::actions::plan());
                Box::new(move |d: &mut Data| d.plan = p) as Change
            }),
            Feed::Docs => self.due(feed, want, 600).then(|| {
                let docs = Arc::new(library::index());
                Box::new(move |d: &mut Data| d.docs = docs) as Change
            }),
            Feed::Logs => Some(self.logs(want)),
            Feed::Issues => self.due(feed, want, 600).then(|| {
                let i = Issues::fetch();
                Box::new(move |d: &mut Data| d.issues = Some(i)) as Change
            }),
            Feed::Own => self.own(),
        }
    }

    fn run(&mut self, want: &Want) -> Option<Change> {
        self.names = journal::discover();
        let name = want
            .batch
            .clone()
            .filter(|b| self.names.contains(b))
            .or_else(|| self.names.first().cloned())
            .unwrap_or_default();
        if self.run.name != name {
            self.run = Run {
                name: name.clone(),
                ..Run::default()
            };
        }
        // The tail reads a bounded block each time.
        while !name.is_empty() && self.run.refresh() && self.run.clock.is_none() {}
        let shown = Batch {
            started: aether_admin::history::batch_started(&name),
            elapsed: self.run.displayed_elapsed(),
            exit: self.run.exit,
            running: self.run.clock.is_some(),
            cases: self
                .run
                .cases
                .iter()
                .map(|v| Case {
                    name: journal::field(v, "name"),
                    component: journal::field(v, "component"),
                    contract: journal::field(v, "contract"),
                    status: journal::field(v, "status"),
                    reason: journal::field(v, "reason"),
                    seconds: v["seconds"].as_f64().unwrap_or(0.),
                })
                .collect(),
            name,
        };
        (self.first(Feed::Run, want) || shown != self.shown).then(|| {
            self.shown = shown.clone();
            let names = self.names.clone();
            Box::new(move |d: &mut Data| {
                d.batch = Arc::new(shown);
                d.batches = names;
            }) as Change
        })
    }

    fn board(&mut self, want: &Want) -> Option<Change> {
        let moved = self.agents.refresh();
        let stamp = Board::stamp();
        let fresh = !self.due(Feed::Board, want, 600) && stamp == self.stamp;
        if fresh && !moved {
            return None;
        }
        if !fresh {
            self.board = Arc::new(Board::load());
            self.stamp = stamp;
        }
        let details: HashMap<_, _> = self
            .board
            .tasks
            .iter()
            .filter(|t| t.stage != Stage::Done)
            .map(|t| (t.id.clone(), detail(&t.file)))
            .collect();
        let (board, agents) = (self.board.clone(), self.agents.items.clone());
        Some(Box::new(move |d| {
            d.board = board;
            d.details = Arc::new(details);
            d.agents = agents;
        }))
    }

    fn sample(&mut self, want: &Want) -> Change {
        let now = Instant::now();
        let mut seen = HashMap::new();
        let mut all = HashMap::new();
        for s in self.sessions.live() {
            let mut live = self.usage.remove(&s.id).unwrap_or_default();
            live.processes.clear();
            live.io = 0.;
            for w in s.running() {
                if !host::alive(w.pid, w.start) {
                    continue;
                }
                let Some(u) = host::usage(w.pid) else {
                    continue;
                };
                let disk = u.disk_read + u.disk_write;
                let mut cpu = None;
                if let Some((before, bytes, at)) = self.previous.get(&w.pid) {
                    let span = now.duration_since(*at).as_secs_f64().max(0.05);
                    cpu = Some((u.cpu_ns.saturating_sub(*before) as f64 / 1e7 / span) as f32);
                    live.io += disk.saturating_sub(*bytes) as f64 / span;
                }
                seen.insert(w.pid, (u.cpu_ns, disk, now));
                live.processes.push(Process {
                    name: w.name.clone(),
                    pid: w.pid,
                    cpu,
                    descriptors: host::descriptors(w.pid),
                    threads: if want.threads.contains(&w.pid) {
                        host::threads(w.pid)
                    } else {
                        vec![]
                    },
                    usage: u,
                });
            }
            live.processes.sort_by(|a, b| {
                let load = |p: &Process| p.cpu.unwrap_or(0.);
                load(b).total_cmp(&load(a)).then(a.pid.cmp(&b.pid))
            });
            if live.processes.iter().any(|p| p.cpu.is_some()) {
                live.cpu
                    .push_back(live.processes.iter().filter_map(|p| p.cpu).sum());
            }
            if live.cpu.len() > POINTS {
                live.cpu.pop_front();
            }
            all.insert(s.id.clone(), live);
        }
        self.previous = seen;
        self.usage = all.clone();
        Box::new(move |d| d.usage = all)
    }

    fn own(&mut self) -> Option<Change> {
        let u = host::usage(std::process::id() as i32)?;
        let now = Instant::now();
        let mut own = Own {
            memory: u.footprint,
            threads: u.threads,
            ..Own::default()
        };
        if let Some((p, at)) = &self.own {
            let span = now.duration_since(*at).as_secs_f64().max(0.05);
            own.cpu = (u.cpu_ns.saturating_sub(p.cpu_ns) as f64 / 1e7 / span) as f32;
            let wakes = u.idle_wakeups + u.interrupt_wakeups;
            own.wakeups =
                (wakes.saturating_sub(p.idle_wakeups + p.interrupt_wakeups) as f64 / span) as f32;
        }
        self.own = Some((u, now));
        Some(Box::new(move |d| d.own = own))
    }

    fn logs(&mut self, want: &Want) -> Change {
        self.agents.refresh();
        let all = match &want.scope {
            Scope::Any => {
                let picked: Vec<_> = self.sessions.items.iter().take(2).collect();
                let names: Vec<_> = self.names.iter().take(2).map(String::as_str).collect();
                records::collect(&picked, &names, &self.agents.items)
            }
            Scope::Session(id) => {
                let picked: Vec<_> = self.sessions.items.iter().filter(|s| &s.id == id).collect();
                records::collect(&picked, &[], &[])
            }
            Scope::Batch(name) => records::collect(&[], &[name], &[]),
        };
        let all = Arc::new(all);
        Box::new(move |d| d.logs = all)
    }

    /// Files whose change is worth a wakeup for this page.
    pub fn watched(&self, want: &Want) -> Vec<PathBuf> {
        let root = Path::new(ROOT);
        let mut all = vec![root.to_path_buf(), root.join("suites")];
        all.extend(
            std::fs::read_dir(root.join("suites"))
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path()),
        );
        if self.run.exit.is_none() && !self.run.name.is_empty() {
            all.push(self.run.path().join("events.jsonl"));
        }
        let feeds = want.feeds();
        for s in self.sessions.live() {
            all.push(s.path.clone());
            all.push(s.path.join("activation.jsonl"));
            if feeds.contains(&Feed::Logs) {
                all.extend(
                    ["managed", "activity-probe", "preview"]
                        .iter()
                        .map(|w| s.path.join(format!("{w}.stdout"))),
                );
            }
        }
        if feeds
            .iter()
            .any(|f| matches!(f, Feed::Board | Feed::Agents))
        {
            all.extend(
                [
                    "tasks/README.md",
                    "tasks",
                    "MARCOS.md",
                    // The journal and its directory can be created later.
                    "target",
                    "target/dashboard",
                    TASKS,
                ]
                .map(PathBuf::from),
            );
        }
        all
    }
    /// Period of the timer, or none when only files matter.
    pub fn period(&self, want: &Want) -> Option<Duration> {
        let feeds = want.feeds();
        let live = self.sessions.live().next().is_some();
        if feeds.contains(&Feed::Own) {
            Some(Duration::from_secs(2))
        } else if live && feeds.contains(&Feed::Usage)
            || self.run.clock.is_some() && want.page == Page::Tests
        {
            Some(Duration::from_secs(1))
        } else if live || self.run.clock.is_some() {
            // A worker can die without writing to the journal.
            Some(Duration::from_secs(5))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn want(page: Page) -> Want {
        Want {
            page,
            batch: None,
            threads: vec![],
            scope: Scope::Any,
            github: false,
            epoch: 0,
            turn: 1,
            held: vec![],
        }
    }
    #[test]
    fn pages_acquire_only_their_feeds() {
        assert_eq!(
            want(Page::Qgk).feeds(),
            [Feed::Sessions, Feed::Run, Feed::Build]
        );
        assert!(!want(Page::Tasks).feeds().contains(&Feed::Issues));
        assert!(
            Want {
                github: true,
                ..want(Page::Tasks)
            }
            .feeds()
            .contains(&Feed::Issues)
        );
        for p in Page::all().filter(|p| *p != Page::Logs) {
            assert!(!want(p).feeds().contains(&Feed::Logs), "{p:?}");
        }
    }
    #[test]
    fn nothing_live_means_no_timer() {
        let c = Collector::default();
        for p in Page::all().filter(|p| *p != Page::Settings) {
            assert_eq!(c.period(&want(p)), None, "{p:?}");
        }
    }
    #[test]
    fn a_replaced_acquisition_loses_nothing() {
        let mut c = Collector::default();
        let mut w = want(Page::Overview);
        assert!(c.due(Feed::Series, &w, 600));
        assert!(!c.due(Feed::Series, &w, 600));
        // The window never received it, so the next acquisition reads again.
        w.turn = 2;
        assert!(c.due(Feed::Series, &w, 600));
        w.turn = 3;
        w.held = vec![Feed::Series];
        assert!(!c.due(Feed::Series, &w, 600));
        assert!(c.first(Feed::Sessions, &w) && !c.first(Feed::Sessions, &w));
    }
    #[test]
    fn leaving_a_page_releases_its_records() {
        let mut d = Data::default();
        d.usage.insert("a".into(), Live::default());
        d.loaded.insert(Feed::Logs, 1);
        d.loaded.insert(Feed::Build, 1);
        d.release(&want(Page::Documentation));
        assert!(d.usage.is_empty());
        assert_eq!(d.loaded.keys().collect::<Vec<_>>(), [&Feed::Build]);
    }
}
