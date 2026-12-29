//! Data acquired for the page on screen and released when it closes.
//!
//! Each page names the feeds it consumes. Files wake the collector through
//! one kernel queue. Incomplete coverage requires timed rediscovery.
mod feeds;
mod session;

pub use feeds::{Feed, Page, Scope, Want};
pub use session::{SessionChoice, default, inspector};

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
                // An empty history still requires discovery even without a newest name.
                if self.history.batches.first().is_none_or(|b| Some(&b.name) != names.first()) {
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
