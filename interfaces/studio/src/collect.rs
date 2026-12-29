//! Data acquired for the page on screen and released when it closes.
//!
//! Each page names the feeds it consumes. Files wake the collector through
//! one kernel queue. Incomplete coverage requires timed rediscovery.
use aether_admin::{
    art,
    bench::{self, Report},
    board::{Agents, Board, Detail, Issues, Presence, Stage, detail},
    builds,
    catalog::{self, App, Environment},
    faults::{Faults, Group},
    history::{History, Planned},
    host,
    journal::{self, ROOT, Run, TASKS},
    library::{self, Document},
    meter::{Live, Meter},
    records::{self, Record},
    runs,
    series::{self, Series},
    services::{FOCUS_FILES, FocusVersion, Methods},
    sessions::{self, Session, Sessions},
    workspace::{self, Build, Commit, Release},
};
use std::{
    collections::{HashMap, HashSet},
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
    Graphics,
    Qgk,
    Diagnostics,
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
        (
            "Engineering",
            &[
                Tests,
                Performance,
                Benchmarks,
                Graphics,
                Qgk,
                Diagnostics,
                Logs,
            ],
        ),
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
            Graphics => "Graphics",
            Qgk => "QGK Inspector",
            Diagnostics => "Diagnostics",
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
            Graphics => "image",
            Qgk => "diagram-project",
            Diagnostics => "triangle-exclamation",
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
                Build,
                Commits,
                Bench,
                Builds,
                Faults,
            ],
            Applications => &[Usage, Apps, Environments],
            Runtime => &[Usage, Art],
            Page::Environments => &[Usage, Apps, Environments, Sizes],
            Compatibility => &[Apps, History, Build, Faults],
            Tests => &[History, Plan],
            Performance => &[Series, Commits],
            Benchmarks => &[Series, Build, Bench, Apps],
            Graphics | Qgk => &[Usage, Focus],
            Diagnostics => &[Faults, Builds],
            Page::Logs => &[Agents, History, Logs],
            Roadmap | Tasks => &[Board, Commits, Issues],
            Page::Releases => &[Build, Commits, History, Releases, Builds],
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
    /// Services, scene and presentation of one session.
    Focus,
    Faults,
    Bench,
    Builds,
    Art,
}
impl Feed {
    /// What a timer repeats. The other feeds change only with a file.
    pub fn beats(self) -> bool {
        use Feed::*;
        matches!(
            self,
            Sessions | Run | Usage | Focus | Art | Faults | Logs | Own
        )
    }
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
            Self::Focus => "services and windows",
            Self::Faults => "failures",
            Self::Bench => "launch measurements",
            Self::Builds => "build history",
            Self::Art => "ART logs",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Scope {
    #[default]
    Any,
    Session(String),
    Exact { id: String, path: PathBuf },
    Batch(String),
}

impl Scope {
    /// A link from a particular journal must not merge batches sharing its ID.
    pub fn at(self, directory: &Path) -> Self {
        match self {
            Self::Session(id) => Self::Exact { id, path: directory.to_owned() },
            other => other,
        }
    }
}

/// What the interface needs right now.
#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub page: Page,
    pub batch: Option<String>,
    pub threads: Vec<i32>,
    pub scope: Scope,
    /// Session the person chose. Without one the collector takes the default.
    pub session: Option<SessionChoice>,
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
        // Walking a tree or asking the network must not delay the rest.
        all.sort_by_key(|f| matches!(f, Feed::Sizes | Feed::Issues));
        all
    }
}

/// Session a page shows when the person has not chosen one: live first, then
/// the newest with an application.
pub fn default<'a>(all: &'a [Session], chosen: Option<&str>) -> Option<&'a Session> {
    let live = || all.iter().filter(|s| s.is_live());
    chosen
        .and_then(|id| all.iter().find(|s| s.id.starts_with(id)))
        .or_else(|| live().find(|s| !s.package.is_empty()))
        .or_else(|| live().next())
        .or_else(|| all.iter().find(|s| !s.package.is_empty()))
        .or_else(|| all.first())
}

/// A capture may name an abbreviated session. Views opened from a record
/// already know its source, even when the person has paused the log stream.
#[derive(Clone, Debug, PartialEq)]
pub enum SessionChoice {
    Query(String),
    /// The performance chart alone requests presentation receipts.
    FrameChart(Option<String>),
    Exact { id: String, path: PathBuf },
    Unavailable,
}

impl SessionChoice {
    pub fn from_session(s: &Session) -> Self {
        Self::Exact { id: s.id.clone(), path: s.path.clone() }
    }

    /// Resolve a capture once, after the collector has published sessions.
    /// A full ID wins over any longer spelling. Reject ambiguous origins.
    pub fn pin(&mut self, all: &[Session]) {
        let Self::Query(id) = self else { return };
        if all.is_empty() {
            return;
        }
        let mut full = all.iter().filter(|s| s.id == *id);
        let found = if id.is_empty() {
            None
        } else if let Some(s) = full.next() {
            full.next().is_none().then_some(s)
        } else {
            let mut prefix = all.iter().filter(|s| s.id.starts_with(id.as_str()));
            prefix.next().filter(|_| prefix.next().is_none())
        };
        *self = found.map(Self::from_session).unwrap_or(Self::Unavailable);
    }

    fn id(&self) -> Option<&str> {
        match self {
            Self::Exact { id, .. } | Self::Query(id) => Some(id),
            Self::FrameChart(choice) => choice.as_deref(),
            Self::Unavailable => None,
        }
    }
}

pub fn inspector<'a>(all: &'a [Session], chosen: Option<&SessionChoice>) -> Option<&'a Session> {
    match chosen {
        None => default(all, None),
        Some(SessionChoice::Exact { id, path }) =>
            all.iter().find(|s| s.id == *id && s.path == *path),
        Some(SessionChoice::Query(_) | SessionChoice::FrameChart(_) | SessionChoice::Unavailable) => None,
    }
}

/// What one session recorded beyond its journal.
pub use aether_admin::services::Focus;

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
    /// Feeds read at least once and not dropped since. Until then an empty
    /// list means nothing.
    pub seen: HashSet<Feed>,
    pub sessions: Arc<Vec<Session>>,
    pub batches: Vec<String>,
    pub batch: Arc<Batch>,
    pub usage: HashMap<String, Live>,
    /// Declared by macOS for the whole Mac, read with the usage.
    pub pressure: Option<host::Pressure>,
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
    /// The origin of logs already published, independent of the requested
    /// scope until its first read completes.
    pub log_scope: Option<Scope>,
    pub issues: Option<Result<Issues, String>>,
    pub own: Own,
    /// The command of the checkout did not list the applications.
    pub unlisted: bool,
    pub focus: Arc<Focus>,
    pub offer_report: Arc<aether_admin::services::OfferReport>,
    pub frames: Option<(String, PathBuf, Arc<sessions::Frames>)>,
    pub methods: Arc<Methods>,
    /// Session and the runtimes its logs describe.
    pub art: Arc<(String, Vec<art::Runtime>)>,
    pub faults: Arc<Vec<Group>>,
    pub reports: Arc<Vec<Report>>,
    pub evolution: Arc<Vec<builds::Build>>,
    /// Runs no readable session describes, such as a private one.
    pub runs: Vec<runs::Run>,
    pub watched: usize,
}
impl Data {
    /// Whether the first reading of a page is still under way. A network answer
    /// and a measurement that repeats never hold the page back.
    pub fn pending(&self, want: &[Feed]) -> bool {
        want.iter().any(|f| {
            !matches!(f, Feed::Issues | Feed::Usage | Feed::Own | Feed::Sizes)
                && !self.seen.contains(f)
        })
    }
    pub fn live(&self) -> impl Iterator<Item = &Session> {
        self.sessions.iter().filter(|s| s.is_live())
    }
    pub fn session(&self, id: &str) -> Option<&Session> {
        self.sessions.iter().find(|s| s.id == id)
    }
    /// Drops what only the previous page used.
    pub fn release(&mut self, want: &Want) {
        let keep = want.feeds();
        if !keep.contains(&Feed::Logs) || self.log_scope.as_ref() != Some(&want.scope) {
            self.logs = Arc::default();
            self.log_scope = None;
            self.seen.remove(&Feed::Logs);
            self.loaded.remove(&Feed::Logs);
        }
        if !keep.contains(&Feed::Usage) {
            self.usage.clear();
        }
        if !keep.contains(&Feed::Focus) {
            self.focus = Arc::default();
            self.seen.remove(&Feed::Focus);
        }
        if !keep.contains(&Feed::Art) {
            self.art = Arc::default();
            self.seen.remove(&Feed::Art);
        }
        self.loaded.retain(|f, _| {
            keep.contains(f)
                || matches!(
                    f,
                    Feed::Build | Feed::Commits | Feed::Issues | Feed::Releases | Feed::Builds
                )
        });
    }
}

pub type Change = Box<dyn FnOnce(&mut Data) + Send>;

/// Newest batch, environments and date of the command: what an answer about
/// the applications depends on.
type Installed = (
    Option<String>,
    Vec<Environment>,
    Option<std::time::SystemTime>,
);

struct Preview {
    epoch: u64,
    version: sessions::PreviewVersion,
    id: String,
    path: PathBuf,
    frames: Arc<sessions::Frames>,
}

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
    meter: Meter,
    own: Option<(host::Usage, Instant)>,
    faults: Faults,
    methods: Option<Arc<Methods>>,
    /// State of the checkout when the applications were read, and the moment.
    installed: Option<(Installed, Instant)>,
    /// Explicit refresh and any changed input invalidate the published sample.
    focus: (Option<(u64, FocusVersion)>, Arc<Focus>),
    focus_frames: Option<Arc<sessions::Frames>>,
    // A terminal journal can arrive after the final broker write.
    focus_report: Option<(bool, Arc<aether_admin::services::OfferReport>)>,
    preview: Option<Preview>,
    art: (u64, Arc<(String, Vec<art::Runtime>)>),
    /// Epoch in which each slow feed was read last, and when.
    done: HashMap<Feed, (u64, Instant)>,
    /// Acquisition that last received each feed.
    sent: HashMap<Feed, u64>,
}

const RECENT: usize = 48;

// Reserve room for both generations while the pump replaces the old queue.
// Each subscribes to at most 96 names plus its kqueue. EMFILE is still
// handled by the pump, since the rest of the process also owns descriptors.
const WATCH_LIMIT: usize = 96;
#[derive(Default)]
struct WatchPlan {
    paths: std::collections::BTreeSet<PathBuf>,
    incomplete: bool,
}

impl WatchPlan {
    fn add(&mut self, path: PathBuf) {
        if self.paths.len() < WATCH_LIMIT {
            self.paths.insert(path);
        } else if !self.paths.contains(&path) {
            self.incomplete = true;
        }
    }

    fn session(&mut self, s: &Session) {
        self.add(s.path.clone());
        self.add(s.path.join("activation.jsonl"));
    }

    /// Bound temporary storage too. Directory enumeration order must never
    /// make a full queue change its subset and wake itself on every pass.
    fn children(&mut self, dir: &Path, eligible: impl Fn(&std::fs::DirEntry) -> std::io::Result<bool>) {
        if dir.is_symlink() {
            return;
        }
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) => {
                self.incomplete |= e.kind() != std::io::ErrorKind::NotFound;
                return;
            }
        };
        let free = WATCH_LIMIT - self.paths.len();
        let mut names = std::collections::BTreeSet::new();
        for entry in entries {
            let Ok(e) = entry else {
                self.incomplete = true;
                continue;
            };
            let Ok(keep) = eligible(&e) else {
                self.incomplete = true;
                continue;
            };
            if keep {
                names.insert(e.path());
                if names.len() > free {
                    self.incomplete = true;
                    names.pop_last();
                    if free == 0 {
                        break;
                    }
                }
            }
        }
        self.paths.append(&mut names);
    }

    fn workers(&mut self, dir: &Path) {
        // Same worker vocabulary as sessions::logs. Avoid joining the
        // directory twice and never subscribe to a symlink or a FIFO.
        self.children(dir, |e| {
            let name = e.file_name();
            let file = Path::new(&name);
            Ok(file.extension().is_some_and(|ext| ext == "stdout" || ext == "stderr")
                && file.file_stem().and_then(|n| n.to_str()).is_some_and(journal::id)
                && e.file_type()?.is_file())
        });
    }
}

impl Collector {
    /// The reader of the host, replaced so a test sees no launch but its own.
    #[cfg(test)]
    pub fn scan(&mut self, list: fn() -> Vec<runs::Run>) {
        self.sessions.scan = sessions::Scan(list);
    }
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

    /// Reads one feed. `beat` tells that a timer asked and no file changed.
    pub fn step(&mut self, feed: Feed, want: &Want, beat: bool) -> Option<Change> {
        match feed {
            Feed::Sessions => {
                let first = self.first(feed, want);
                let changed = if beat {
                    self.sessions.beat(RECENT)
                } else {
                    self.sessions.refresh(RECENT)
                };
                let frames = self.preview_change(want, first);
                if !changed && !first {
                    return frames;
                }
                Some({
                    let items = Arc::new(self.sessions.items.clone());
                    let runs: Vec<_> = self.sessions.unread().cloned().collect();
                    Box::new(move |d: &mut Data| {
                        d.sessions = items;
                        d.runs = runs;
                        if let Some(change) = frames {
                            change(d);
                        }
                    }) as Change
                })
            }
            Feed::Run => self.run(want),
            Feed::Usage => Some(self.sample(want)),
            Feed::Apps => {
                let names = journal::discover();
                // Asking the CLI starts a process, so a session that writes
                // its journal must not repeat it.
                let now = (
                    names.first().cloned(),
                    catalog::environments(),
                    Path::new(workspace::CLI)
                        .metadata()
                        .and_then(|m| m.modified())
                        .ok(),
                );
                let known = self
                    .installed
                    .as_ref()
                    .is_some_and(|(then, at)| *then == now && at.elapsed().as_secs() < 30);
                if !self.first(feed, want) && known {
                    return None;
                }
                self.installed = Some((now, Instant::now()));
                if !Arc::ptr_eq(&self.history, &Arc::default()) && self.history.batches.is_empty()
                    || self.history.batches.first().map(|b| &b.name) != names.first()
                {
                    self.history = Arc::new(History::load(&names));
                }
                let (apps, listed) = catalog::load(&self.history.latest());
                let apps = Arc::new(apps);
                Some(Box::new(move |d| {
                    d.apps = apps;
                    d.unlisted = !listed;
                }))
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
            Feed::Logs => Some(self.logs(want, beat)),
            Feed::Issues => self.due(feed, want, 600).then(|| {
                let i = Issues::fetch();
                Box::new(move |d: &mut Data| d.issues = Some(i)) as Change
            }),
            Feed::Own => self.own(),
            Feed::Focus => self.focus(want),
            Feed::Art => self.art(want),
            Feed::Faults => {
                let first = self.first(feed, want);
                (self.faults.refresh(&self.sessions.items) || first).then(|| {
                    let groups = Arc::new(self.faults.groups.clone());
                    Box::new(move |d: &mut Data| d.faults = groups) as Change
                })
            }
            Feed::Bench => {
                let reports = Arc::new(bench::reports());
                Some(Box::new(move |d| d.reports = reports))
            }
            Feed::Builds => self.due(feed, want, 120).then(|| {
                let all = Arc::new(builds::load());
                Box::new(move |d: &mut Data| d.evolution = all) as Change
            }),
        }
    }

    fn art(&mut self, want: &Want) -> Option<Change> {
        let first = self.first(Feed::Art, want);
        let requested = want.session.as_ref().and_then(SessionChoice::id);
        let Some(s) = default(&self.sessions.items, requested) else {
            return first.then(|| Box::new(|d: &mut Data| d.art = Arc::default()) as Change);
        };
        // The logs only grow, so their size tells whether to read them again.
        let size = art::size(s);
        let same = self.art.0 == size && self.art.1.0 == s.id;
        if !same {
            self.art = (size, Arc::new((s.id.clone(), art::read(s))));
        }
        let art = self.art.1.clone();
        (first || !same).then(|| Box::new(move |d: &mut Data| d.art = art) as Change)
    }

    /// Refresh the selected chart after the session list has enforced
    /// visibility. A preview-only event must not clone the session tree.
    fn preview_change(&mut self, want: &Want, first: bool) -> Option<Change> {
        let selected = match (&want.page, &want.session) {
            (Page::Performance, Some(SessionChoice::FrameChart(choice))) => {
                default(&self.sessions.items, choice.as_deref())
            }
            _ => None,
        };
        let clear = || Box::new(|d: &mut Data| d.frames = None) as Change;
        let Some(s) = selected else {
            let previous = self.preview.take();
            return (previous.is_some() || first).then(clear);
        };
        let Ok(version) = sessions::PreviewVersion::probe(s) else {
            self.preview = None;
            return Some(clear());
        };
        let same = self.preview.as_ref().is_some_and(|cached| {
            cached.epoch == want.epoch && cached.version == version
                && cached.id == s.id && cached.path == s.path
        });
        if !same {
            let Ok(frames) = version.read(s) else {
                self.preview = None;
                return Some(clear());
            };
            self.preview = Some(Preview {
                epoch: want.epoch,
                version,
                id: s.id.clone(),
                path: s.path.clone(),
                frames: Arc::new(frames),
            });
        } else if !first {
            return None;
        }
        let cached = self.preview.as_ref()?;
        let sample = (cached.id.clone(), cached.path.clone(), cached.frames.clone());
        Some(Box::new(move |d| d.frames = Some(sample)))
    }

    fn clear_focus(&mut self) -> Change {
        self.focus = Default::default();
        self.focus_frames = None;
        self.focus_report = None;
        Box::new(|d| {
            d.offer_report = Arc::default();
            d.focus = Arc::default();
            d.frames = None;
        })
    }

    fn focus(&mut self, want: &Want) -> Option<Change> {
        let first = self.first(Feed::Focus, want);
        let Some(s) = self.focus_session(want) else {
            // Forget stale services when an explicit target leaves the list.
            if !first && self.focus.1.id.is_empty() {
                return None;
            }
            return Some(self.clear_focus());
        };
        let chart = want.page == Page::Graphics;
        let eligible = !chart && aether_admin::services::OfferReport::eligible(s);
        let version = FocusVersion::probe(s).ok();
        let same = version.is_some()
            && self.focus.0 == version.map(|v| (want.epoch, v))
            && self.focus.1.id == s.id
            && self.focus.1.path == s.path
            && if chart {
                self.focus_frames.is_some()
            } else {
                self.focus_report.as_ref().is_some_and(|(old, _)| *old == eligible)
            };
        if same && !first {
            return None;
        }
        if !same {
            let loaded = version.and_then(|v| {
                if chart {
                    v.read_with_frames(s)
                        .ok()
                        .map(|(focus, frames)| (v, focus, Some(Arc::new(frames)), None))
                } else {
                    v.read_with_releases(s)
                        .ok()
                        .map(|(focus, report)| (v, focus, None, Some((eligible, Arc::new(report)))))
                }
            });
            let Some((stamp, value, frames, report)) = loaded else {
                // A refused or unstable sample cannot authorize stale data.
                // watched() requests a bounded retry even for an ended session.
                return Some(self.clear_focus());
            };
            self.focus_frames = frames;
            self.focus_report = report;
            self.focus = (Some((want.epoch, stamp)), Arc::new(value));
        }
        let methods = self
            .methods
            .get_or_insert_with(|| Arc::new(Methods::load()))
            .clone();
        let focus = self.focus.1.clone();
        let frames = self.focus_frames.clone();
        let report = self.focus_report.as_ref().map(|(_, r)| r.clone());
        Some(Box::new(move |d| {
            d.offer_report = report.unwrap_or_default();
            d.frames = frames.map(|f| (focus.id.clone(), focus.path.clone(), f));
            d.focus = focus;
            d.methods = methods;
        }))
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
        self.meter.sample(self.sessions.live(), &want.threads);
        let all = self.meter.usage.clone();
        let pressure = host::pressure();
        Box::new(move |d| {
            d.usage = all;
            d.pressure = pressure;
        })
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

    fn logs(&mut self, want: &Want, beat: bool) -> Change {
        // A full pass already published Agents. On a timer only the general
        // log consumes that tail, and the sidebar must see the same sample.
        let general = matches!(want.scope, Scope::Any);
        let updated = (general && beat && self.agents.refresh()).then(|| self.agents.items.clone());
        let all = self.log_sources(&want.scope, |sessions, batches| {
            let agents = if general { self.agents.items.as_slice() } else { &[] };
            records::collect(sessions, batches, agents)
        });
        let all = Arc::new(all);
        Box::new(move |d| {
            if let Some(items) = updated {
                d.agents = items;
            }
            d.logs = all;
        })
    }

    /// Both the reader and its wakeups must resolve links against the visible
    /// snapshot, even if a paused page still knows a directory that left it.
    fn log_sources<T>(&self, scope: &Scope, read: impl FnOnce(&[&Session], &[&str]) -> T) -> T {
        match scope {
            Scope::Any => {
                let picked: Vec<_> = self.sessions.items.iter().take(2).collect();
                let names: Vec<_> = self.names.iter().take(2).map(String::as_str).collect();
                read(&picked, &names)
            }
            Scope::Session(id) => {
                let picked: Vec<_> = self.sessions.items.iter().filter(|s| &s.id == id).collect();
                read(&picked, &[])
            }
            Scope::Exact { id, path } => {
                let picked = self.sessions.items.iter()
                    .find(|s| s.id == *id && s.path == *path);
                read(picked.as_slice(), &[])
            }
            Scope::Batch(name) => read(&[], &[name]),
        }
    }

    /// Prioritize ongoing work and visible journals. A directory announces
    /// creation and replacement, but appends require the file itself.
    pub fn watched(&self, want: &Want) -> (Vec<PathBuf>, bool) {
        let root = Path::new(ROOT);
        let suites = root.join("suites");
        let mut plan = WatchPlan::default();
        if !root.is_dir() {
            let target = Path::new("target");
            let parent = if target.is_dir() { target } else { Path::new(".") };
            plan.add(parent.to_owned());
        }
        plan.add(root.to_owned());
        plan.add(suites.clone());
        if self.run.exit.is_none() && !self.run.name.is_empty() {
            plan.add(self.run.path().join("events.jsonl"));
        }
        for s in self.sessions.live() {
            plan.add(s.path.join("activation.jsonl"));
        }
        let feeds = want.feeds();
        if feeds.contains(&Feed::Logs) {
            self.log_sources(&want.scope, |sessions, batches| {
                for s in sessions {
                    plan.session(s);
                }
                for name in batches {
                    if self.names.iter().any(|known| known == name) {
                        plan.add(root.join(name).join("events.jsonl"));
                    }
                }
                for s in sessions {
                    plan.workers(&s.path);
                }
            });
        } else if want.page == Page::Performance
            && let Some(SessionChoice::FrameChart(choice)) = &want.session
            && let Some(s) = default(&self.sessions.items, choice.as_deref())
        {
            plan.session(s);
            plan.add(s.path.join("preview.stdout"));
        } else if feeds.contains(&Feed::Focus) && let Some(s) = self.focus_session(want) {
            plan.session(s);
            plan.incomplete |= self.focus.0.is_none();
            for name in FOCUS_FILES {
                plan.add(s.path.join(name));
            }
        }
        for s in self.sessions.live() {
            plan.add(s.path.clone());
        }
        let mut opening = sessions::opening();
        opening.sort_unstable();
        for path in opening {
            plan.add(path);
        }
        if feeds.contains(&Feed::Bench) {
            plan.add("target/dashboard".into());
            plan.add(bench::STORE.into());
            if let Some(path) = self.measuring() {
                plan.add(path);
            }
        }
        if feeds.iter().any(|f| matches!(f, Feed::Board | Feed::Agents)) {
            for path in ["tasks/README.md", "tasks", "MARCOS.md", "target", "target/dashboard", TASKS] {
                plan.add(path.into());
            }
        }
        plan.children(&suites, |e| {
            Ok(e.file_type()?.is_dir() && journal::id(&e.file_name().to_string_lossy()))
        });
        (plan.paths.into_iter().collect(), plan.incomplete)
    }

    fn focus_session(&self, want: &Want) -> Option<&Session> {
        let requested = want.session.as_ref();
        if want.page == Page::Qgk {
            inspector(&self.sessions.items, requested)
        } else {
            default(&self.sessions.items, requested.and_then(SessionChoice::id))
        }
    }
    /// Bench logs that can still grow.
    fn measuring(&self) -> Option<PathBuf> {
        let newest = bench::reports().into_iter().next()?.file;
        newest
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|at| at.elapsed().is_ok_and(|e| e.as_secs() < 300))
            .then_some(newest)
    }
    /// Period of the timer, or none when only files matter.
    pub fn period(&self, want: &Want) -> Option<Duration> {
        let feeds = want.feeds();
        let live = self.sessions.live().next().is_some() || !self.sessions.runs.is_empty();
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
            session: None,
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
            [
                Feed::Sessions,
                Feed::Run,
                Feed::Usage,
                Feed::Focus,
                Feed::Build
            ]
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
        d.seen.extend([Feed::Logs, Feed::Build]);
        d.release(&want(Page::Documentation));
        assert!(d.usage.is_empty());
        assert_eq!(d.loaded.keys().collect::<Vec<_>>(), [&Feed::Build]);
        assert!(d.pending(&[Feed::Logs]) && !d.pending(&[Feed::Build]));
        assert!(!d.pending(&[Feed::Issues, Feed::Own]), "GitHub held a page");
    }
}
