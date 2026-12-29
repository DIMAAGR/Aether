//! Window state: page on screen, preferences, acquired data and requests.
mod navigation;
mod updates;

use crate::{
    Launch,
    assets::MARK,
    collect::{Collector, Data, Feed, Page, Scope, SessionChoice, Want},
    input::{Changed, TextInput},
    overlay::{Menu, Overlay},
    prefs::{Appearance, Prefs},
    presenter,
    theme::{self, SANS, t},
    ui::*,
};
use aether_admin::{
    actions, format, journal,
    records::{Record, Severity, Source},
    sessions::State,
    workspace,
};
use futures::future::{Either, select};
use gpui::{
    AnyElement, App, AsyncApp, ClipboardItem, Context, Entity, ExternalPaths, FocusHandle,
    Focusable, MouseButton, PathPromptOptions, ScrollHandle, SharedString, Subscription, Task,
    UniformListScrollHandle, WeakEntity, Window, WindowAppearance, div, img, prelude::*, px,
};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

pub fn now() -> u64 {
    workspace::unix(SystemTime::now())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub at: u64,
    pub tone: Severity,
    pub title: String,
    pub detail: String,
    pub file: Option<PathBuf>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub id: u64,
    pub title: String,
    pub started: u64,
    pub log: PathBuf,
}

/// Choices the person made on each page. None of them is runtime state.
#[derive(Default)]
pub struct View {
    pub app: Option<String>,
    pub app_tab: usize,
    pub app_sort: usize,
    pub app_grid: bool,
    pub session: Option<String>,
    pub open: HashSet<String>,
    pub environment: Option<PathBuf>,
    pub package: Option<String>,
    pub verdict: Option<aether_admin::catalog::Verdict>,
    pub status: Option<&'static str>,
    pub closed: HashSet<String>,
    pub checked: HashSet<String>,
    pub case: Option<String>,
    pub batch: Option<String>,
    pub compare: Option<String>,
    pub perf: usize,
    pub startup: Option<String>,
    pub against: Option<String>,
    pub kind: usize,
    pub group: Option<String>,
    pub series: Option<String>,
    pub gates: usize,
    pub gate: Option<String>,
    pub gate_session: Option<SessionChoice>,
    pub source: Option<Source>,
    pub severity: u8,
    pub scope: Scope,
    pub paused: Option<Arc<Vec<Record>>>,
    pub record: Option<RecordKey>,
    pub milestone: Option<String>,
    pub task: Option<String>,
    pub task_view: usize,
    pub stage: Option<aether_admin::board::Stage>,
    pub priority: Option<String>,
    pub area: Option<String>,
    pub release: Option<String>,
    pub document: Option<(Option<String>, PathBuf)>,
    pub blocks: Arc<Vec<aether_admin::library::Block>>,
    pub evidence: Option<((String, String, String), aether_admin::history::Evidence)>,
    pub detail: Option<(String, aether_admin::board::Detail)>,
    /// Boxes a task shows: all, or only what is still open.
    pub open_only: bool,
    /// Section of the Benchmarks page: launches or laboratory.
    pub lab: bool,
    pub bench_app: Option<String>,
    pub bench_regime: Option<aether_admin::sessions::Regime>,
    /// Groups of launch samples being compared, by position.
    pub bench_group: Option<usize>,
    pub bench_against: Option<usize>,
    /// What the next measurement runs: app, regimes and samples.
    pub plan: Option<Plan>,
    pub fault: Option<String>,
    pub fault_kind: Option<aether_admin::faults::Kind>,
    pub fault_app: Option<String>,
    pub fault_regime: Option<aether_admin::sessions::Regime>,
    pub layers_all: bool,
    pub layer: Option<u32>,
    pub service: Option<String>,
    pub service_use: Option<aether_admin::services::Use>,
    pub build: Option<u32>,
    pub section: usize,
}

/// A launch measurement being prepared. Nothing runs before it is confirmed.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub app: String,
    pub regimes: Vec<aether_admin::sessions::Regime>,
    pub samples: u32,
}

pub struct Inputs {
    pub palette: Entity<TextInput>,
    pub apps: Entity<TextInput>,
    pub tests: Entity<TextInput>,
    pub benchmarks: Entity<TextInput>,
    pub gates: Entity<TextInput>,
    pub logs: Entity<TextInput>,
    pub docs: Entity<TextInput>,
    pub faults: Entity<TextInput>,
}

/// Live sessions, and the last batch with whether it was running.
type Known = (HashSet<String>, Option<(String, bool)>);

/// One immutable view. Positions belong to this snapshot even if the
/// collector replaces its journal while a row or export action is pending.
pub struct LogsCache {
    pub(crate) base: Arc<Vec<Record>>,
    pub(crate) filter: (Option<Source>, u8, String),
    pub(crate) positions: Option<Vec<usize>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RecordKey {
    File(PathBuf, usize, u64),
    Task(String, String),
}

pub struct Studio {
    pub page: Page,
    pub trail: Vec<Page>,
    pub prefs: Prefs,
    pub root: Option<PathBuf>,
    pub data: Data,
    pub view: View,
    pub inputs: Inputs,
    pub overlay: Option<Overlay>,
    pub menu: Option<Menu>,
    pub notices: Vec<Notice>,
    pub unread: usize,
    pub jobs: Vec<Job>,
    pub updated: u64,
    pub feeding: bool,
    pub scroll: ScrollHandle,
    pub lines: UniformListScrollHandle,
    /// Records of the last drawn list, to follow only what grows.
    pub tail: usize,
    /// The filtered Logs list and what it was made from.
    pub shown_logs: Option<Arc<LogsCache>>,
    pub chosen: usize,
    focus: FocusHandle,
    pub collector: Arc<Mutex<Collector>>,
    pump: Option<Task<()>>,
    epoch: u64,
    turn: u64,
    visible: bool,
    serial: u64,
    /// Sessions and batches already announced.
    known: Option<Known>,
    _subscriptions: Vec<Subscription>,
}

impl Focusable for Studio {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Places where a developer checkout is usually kept, tried in order.
fn find_workspace(launch: &Launch, prefs: &Prefs) -> Option<PathBuf> {
    let env = std::env::var_os("AETHER_WORKSPACE").map(PathBuf::from);
    let bundle = std::env::current_exe().ok().and_then(|p| {
        p.ancestors()
            .find(|p| workspace::is_checkout(p))
            .map(Path::to_path_buf)
    });
    // A checkout named by the person is the only candidate.
    if let Some(p) = &launch.workspace {
        return workspace::enter(p).ok();
    }
    [
        env,
        prefs.repository.clone(),
        std::env::current_dir().ok(),
        bundle,
    ]
    .into_iter()
    .flatten()
    .find_map(|p| workspace::enter(&p).ok())
}

impl Studio {
    pub fn new(launch: Launch, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut prefs = Prefs::load();
        if launch.user {
            prefs.developer = false;
        }
        if let Some(a) = launch.appearance {
            prefs.appearance = a;
        }
        let root = find_workspace(&launch, &prefs);
        let mut field = |text: &str| cx.new(|cx| TextInput::new(text, cx));
        let inputs = Inputs {
            palette: field("Search or run a command"),
            apps: field("Search apps"),
            tests: field("Filter tests"),
            benchmarks: field("Filter benchmarks"),
            gates: field("Filter services and gates"),
            logs: field("Search logs"),
            docs: field("Search docs"),
            faults: field("Search failures"),
        };
        let mut subscriptions = Vec::new();
        for i in [
            &inputs.palette,
            &inputs.apps,
            &inputs.tests,
            &inputs.benchmarks,
            &inputs.gates,
            &inputs.logs,
            &inputs.docs,
            &inputs.faults,
        ] {
            subscriptions.push(cx.subscribe(i, |this, _, _: &Changed, cx| {
                this.chosen = 0;
                cx.notify();
            }));
        }
        subscriptions.push(cx.observe_window_appearance(window, |this, window, cx| {
            this.restyle(window);
            cx.notify();
        }));
        subscriptions.push(cx.observe_window_visibility(window, |this, v, _, cx| {
            // Nothing is collected for a window nobody can see.
            this.visible = v.is_visible();
            this.acquire(cx);
        }));
        subscriptions.push(cx.observe_window_activation(window, |_, _, cx| cx.notify()));
        let page = launch
            .page
            .or(root.is_none().then_some(Page::Settings))
            .unwrap_or(Page::Overview);
        let mut this = Self {
            page,
            trail: vec![],
            prefs,
            root,
            data: Data::default(),
            view: View {
                perf: 1,
                ..View::default()
            },
            inputs,
            overlay: None,
            menu: None,
            notices: vec![],
            unread: 0,
            jobs: vec![],
            updated: 0,
            feeding: false,
            scroll: ScrollHandle::new(),
            lines: UniformListScrollHandle::new(),
            tail: 0,
            shown_logs: None,
            chosen: 0,
            focus: cx.focus_handle(),
            collector: Arc::default(),
            pump: None,
            epoch: 0,
            turn: 0,
            visible: true,
            serial: 0,
            known: None,
            _subscriptions: subscriptions,
        };
        window.focus(&this.focus, cx);
        this.restyle(window);
        this.prepare(&launch.state, cx);
        this.acquire(cx);
        this
    }

    /// `--state key=value`, used to reach a view in an automated capture.
    fn prepare(&mut self, states: &[String], cx: &mut Context<Self>) {
        for s in states {
            let (key, value) = s.split_once('=').unwrap_or((s, ""));
            let text = || Some(value.to_string());
            let n = value.parse().unwrap_or(0);
            match key {
                "app" => self.view.app = text(),
                "app-grid" => self.view.app_grid = true,
                "session" => self.view.session = text(),
                "gate" => self.view.gate = text(),
                "gates" => self.view.gates = n,
                "gate-session" => self.view.gate_session = Some(SessionChoice::Query(value.into())),
                "case" => self.view.case = text(),
                "batch" => self.view.batch = text(),
                "perf" => self.view.perf = n,
                "startup" => self.view.startup = text(),
                "kind" => self.view.kind = n,
                "task" => self.view.task = text(),
                "task-view" => self.view.task_view = n,
                "milestone" => self.view.milestone = text(),
                "package" => self.view.package = text(),
                "lab" => self.view.lab = true,
                "fault" => self.view.fault = text(),
                "service" => self.view.service = text(),
                "layers" => self.view.layers_all = true,
                "build" => self.view.build = value.parse().ok(),
                "palette" => {
                    self.overlay = Some(Overlay::Palette);
                    let value = value.to_string();
                    self.inputs.palette.update(cx, |i, cx| i.set(&value, cx));
                }
                "notices" => self.overlay = Some(Overlay::Notices),
                "inspect" => self.inspect(value.into(), cx),
                _ => eprintln!("aether-studio: unknown state {key}"),
            }
        }
    }

    pub fn restyle(&mut self, window: &mut Window) {
        let light = match self.prefs.appearance {
            Appearance::Light => true,
            Appearance::Dark => false,
            Appearance::Auto => matches!(
                window.appearance(),
                WindowAppearance::Light | WindowAppearance::VibrantLight
            ),
        };
        theme::set_light(light);
        set_roomy(self.prefs.roomy);
    }

    pub fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.restyle(window);
        if let Err(e) = self.prefs.save() {
            self.notify(
                Severity::Fail,
                "Settings were not saved",
                e.to_string(),
                None,
                cx,
            );
        }
        cx.notify();
    }

    pub fn set_developer(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.prefs.developer = on;
        self.save(window, cx);
        if !on && !self.page.for_users() {
            self.go(Page::Overview, cx);
        }
    }

    pub fn notify(
        &mut self,
        tone: Severity,
        title: impl Into<String>,
        detail: impl Into<String>,
        file: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        self.notices.insert(
            0,
            Notice {
                at: now(),
                tone,
                title: title.into(),
                detail: detail.into(),
                file,
            },
        );
        self.notices.truncate(64);
        self.unread += 1;
        cx.notify();
    }

    /// Follows a detached command without polling it.
    fn follow(
        &mut self,
        title: String,
        started: std::io::Result<(std::process::Child, PathBuf)>,
        cx: &mut Context<Self>,
    ) {
        self.follow_then(title, started, |_, _| (), cx);
    }
    fn follow_then(
        &mut self,
        title: String,
        started: std::io::Result<(std::process::Child, PathBuf)>,
        then: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let (mut child, log) = match started {
            Ok(v) => v,
            Err(e) => return self.notify(Severity::Fail, title, e.to_string(), None, cx),
        };
        self.serial += 1;
        let id = self.serial;
        self.jobs.push(Job {
            id,
            title: title.clone(),
            started: now(),
            log: log.clone(),
        });
        cx.spawn(async move |this, cx| {
            let (done, ended) = async_channel::bounded(1);
            let path = log.clone();
            // One blocked thread per command, instead of asking repeatedly.
            std::thread::spawn(move || {
                let status = child.wait();
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                let last = text
                    .lines()
                    .rfind(|l| !l.trim().is_empty())
                    .map(journal::clean)
                    .unwrap_or_default();
                let _ = done.send_blocking((status, last));
            });
            let Ok((status, last)) = ended.recv().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.jobs.retain(|j| j.id != id);
                let ok = status.as_ref().is_ok_and(|s| s.success());
                let tone = if ok { Severity::Pass } else { Severity::Fail };
                let end = match status {
                    Ok(s) if s.success() => "finished".to_string(),
                    Ok(s) => s.to_string(),
                    Err(e) => e.to_string(),
                };
                let detail = if last.is_empty() {
                    end
                } else {
                    format!("{end} · {last}")
                };
                this.notify(tone, title, detail, Some(log), cx);
                this.acquire(cx);
                then(this, cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// Opens the plan of a measurement. Nothing runs before it is confirmed.
    pub fn plan_launch(&mut self, cx: &mut Context<Self>) {
        self.view.plan = Some(Plan {
            app: self.view.bench_app.clone().unwrap_or_default(),
            regimes: vec![aether_admin::sessions::Regime::QuickCore],
            samples: 5,
        });
        cx.notify();
    }

    /// Runs the regimes one after the other, so they never compete for the Mac.
    /// Closing Studio lets the current one finish and starts no other.
    pub fn measure(&mut self, plan: Plan, cx: &mut Context<Self>) {
        let mut rest = plan.regimes.into_iter();
        let Some(regime) = rest.next() else { return };
        let next = Plan {
            app: plan.app.clone(),
            regimes: rest.collect(),
            samples: plan.samples,
        };
        let title = format!(
            "Measure {} · {}",
            aether_admin::sessions::app_name(&plan.app),
            regime.title()
        );
        let started = actions::measure(&plan.app, regime, plan.samples);
        self.follow_then(title, started, move |this, cx| this.measure(next, cx), cx);
    }
    /// Copies a terminal log of `aether run --bench` into the store.
    pub fn import_bench(&mut self, app: String, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Import".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                for p in paths {
                    match aether_admin::bench::import(&p, &app) {
                        Ok(kept) => this.notify(
                            Severity::Pass,
                            "Measurement imported",
                            kept.display().to_string(),
                            Some(kept),
                            cx,
                        ),
                        Err(e) => this.notify(
                            Severity::Fail,
                            "Measurement not imported",
                            e.to_string(),
                            Some(p),
                            cx,
                        ),
                    }
                }
                this.acquire(cx);
            });
        })
        .detach();
    }

    pub fn open_app(&mut self, package: &str, cx: &mut Context<Self>) {
        let name = aether_admin::sessions::app_name(package);
        let started = actions::launch(package, self.prefs.record);
        self.follow(format!("Open {name}"), started, cx);
    }
    pub fn show_window(&mut self, session: &str, cx: &mut Context<Self>) {
        let shown = self.data.session(session).is_some_and(presenter::show);
        if !shown {
            self.notify(
                Severity::Warn,
                "No window to show",
                "The session has no presenter yet, or it already closed.",
                None,
                cx,
            );
        }
    }
    pub fn run_group(&mut self, group: &str, cx: &mut Context<Self>) {
        let started = actions::run_group(group);
        self.follow(format!("Test group {group}"), started, cx);
    }
    pub fn rerun(&mut self, names: Vec<String>, cx: &mut Context<Self>) {
        let title = format!(
            "Re-run {} {}",
            names.len(),
            if names.len() == 1 { "test" } else { "tests" }
        );
        cx.spawn(async move |this, cx| {
            let reply = cx
                .background_executor()
                .spawn(async move { actions::repeat(&names) })
                .await;
            let _ = this.update(cx, |this, cx| match reply {
                Ok(text) => {
                    this.view.batch = None;
                    this.notify(Severity::Info, title, text, None, cx);
                    this.acquire(cx);
                }
                Err(e) => this.notify(Severity::Fail, title, e.to_string(), None, cx),
            });
        })
        .detach();
    }

    pub fn choose_apk(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Inspect".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = picked.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| this.inspect(path, cx));
            }
        })
        .detach();
    }
    pub fn inspect(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        // Each request owns a distinct allocation. Keep it alive across
        // the await so reopening the same path cannot accept a stale answer.
        let path = Arc::new(path);
        self.overlay = Some(Overlay::Inspect(path.clone(), None));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let target = path.clone();
            let result = cx
                .background_executor()
                .spawn(async move { actions::inspect(&target).map_err(|e| e.to_string()) })
                .await;
            let _ = this.update(cx, |this, cx| {
                // The dialog may have been closed or reused meanwhile.
                if let Some(Overlay::Inspect(p, slot)) = &mut this.overlay
                    && Arc::ptr_eq(p, &path)
                {
                    *slot = Some(result);
                    cx.notify();
                }
            });
        })
        .detach();
    }
    pub fn install(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        self.overlay = None;
        let started = actions::install(&path);
        self.follow(format!("Install {name}"), started, cx);
    }
    pub fn choose_repository(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Use checkout".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = picked.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| match workspace::enter(&path) {
                    Ok(root) => {
                        this.prefs.repository = Some(root.clone());
                        this.root = Some(root);
                        this.data = Data::default();
                        this.view = View {
                            perf: 1,
                            ..View::default()
                        };
                        this.known = None;
                        this.collector = Arc::default();
                        if let Err(e) = this.prefs.save() {
                            this.notify(
                                Severity::Fail,
                                "Settings were not saved",
                                e.to_string(),
                                None,
                                cx,
                            );
                        }
                        this.acquire(cx);
                        cx.notify();
                    }
                    Err(e) => this.notify(
                        Severity::Fail,
                        "Repository not changed",
                        e.to_string(),
                        None,
                        cx,
                    ),
                });
            }
        })
        .detach();
    }

    /// Opens a workspace file in the editor, without blocking the window.
    pub fn edit(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let target = path.clone();
            let reply = cx
                .background_executor()
                .spawn(async move { actions::open(&target) })
                .await;
            if let Err(e) = reply {
                let _ = this.update(cx, |this, cx| {
                    this.notify(
                        Severity::Warn,
                        "File not opened",
                        e.to_string(),
                        Some(path),
                        cx,
                    )
                });
            }
        })
        .detach();
    }
    pub fn copy(&mut self, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }
    /// Asks where to save, then writes `text` there.
    pub fn export(&mut self, name: String, text: String, cx: &mut Context<Self>) {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        let picked = cx.prompt_for_new_path(&home.join("Downloads"), Some(&name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = picked.await else {
                return;
            };
            let done = std::fs::write(&path, text);
            let _ = this.update(cx, |this, cx| match done {
                Ok(()) => this.notify(
                    Severity::Pass,
                    "Exported",
                    path.display().to_string(),
                    None,
                    cx,
                ),
                Err(e) => this.notify(Severity::Fail, "Export failed", e.to_string(), None, cx),
            });
        })
        .detach();
    }
    pub fn confirm(
        &mut self,
        title: &str,
        text: String,
        action: &str,
        run: impl Fn(&mut Studio, &mut Context<Studio>) + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.prefs.confirm {
            self.overlay = Some(Overlay::Confirm {
                title: title.to_string().into(),
                text: text.into(),
                action: action.to_string().into(),
                run: std::rc::Rc::new(run),
            });
            cx.notify();
        } else {
            run(self, cx);
        }
    }
}

impl Render for Studio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let narrow =
            window.viewport_size().width < px(if self.prefs.sidebar { 1180. } else { 1030. });
        let page = if self.root.is_none() && self.page != Page::Settings {
            self.welcome(cx).into_any_element()
        } else {
            self.content(narrow, window, cx)
        };
        // Lists with their own scroll fill the page. The others scroll as one.
        let fills = self.page == Page::Logs;
        div()
            .named("studio")
            .key_context("Studio")
            .track_focus(&self.focus)
            .relative()
            .flex()
            .size_full()
            .bg(t().bg)
            .font_family(SANS)
            .text_size(px(13.))
            .text_color(t().text)
            .on_action(cx.listener(|this, _: &crate::Palette, w, cx| this.palette(w, cx)))
            .on_action(cx.listener(|this, _: &crate::Sidebar, w, cx| {
                this.prefs.sidebar = !this.prefs.sidebar;
                this.save(w, cx);
            }))
            .on_action(cx.listener(|this, _: &crate::Refresh, _, cx| this.refresh(cx)))
            .on_action(cx.listener(|this, _: &crate::Install, _, cx| this.choose_apk(cx)))
            .on_action(cx.listener(|this, _: &crate::Find, w, cx| this.find(w, cx)))
            .on_action(
                cx.listener(|this, _: &crate::Preferences, _, cx| this.go(Page::Settings, cx)),
            )
            .on_action(cx.listener(|this, _: &crate::Back, _, cx| this.back(cx)))
            .on_action(cx.listener(|this, _: &crate::Dismiss, w, cx| this.dismiss(w, cx)))
            .on_action(cx.listener(|this, _: &crate::Up, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &crate::Down, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &crate::Accept, w, cx| this.accept(w, cx)))
            .on_action(cx.listener(|this, _: &crate::Page1, _, cx| this.nth(0, cx)))
            .on_action(cx.listener(|this, _: &crate::Page2, _, cx| this.nth(1, cx)))
            .on_action(cx.listener(|this, _: &crate::Page3, _, cx| this.nth(2, cx)))
            .on_action(cx.listener(|this, _: &crate::Page4, _, cx| this.nth(3, cx)))
            .on_action(cx.listener(|this, _: &crate::Page5, _, cx| this.nth(4, cx)))
            .on_action(cx.listener(|this, _: &crate::Page6, _, cx| this.nth(5, cx)))
            .on_action(cx.listener(|this, _: &crate::Page7, _, cx| this.nth(6, cx)))
            .on_action(cx.listener(|this, _: &crate::Page8, _, cx| this.nth(7, cx)))
            .on_action(cx.listener(|this, _: &crate::Page9, _, cx| this.nth(8, cx)))
            .drag_over::<ExternalPaths>(|s, _, _, _| s.border_2().border_color(t().cyan))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                match paths
                    .paths()
                    .iter()
                    .find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("apk")))
                {
                    Some(p) => this.inspect(p.clone(), cx),
                    None => this.notify(
                        Severity::Warn,
                        "Nothing to inspect",
                        "Drop a single .apk file.",
                        None,
                        cx,
                    ),
                }
            }))
            .child(self.sidebar(cx))
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.header(narrow, cx))
                    .child(if fills {
                        col()
                            .flex_1()
                            .min_h_0()
                            .px(px(32.))
                            .pt(px(24.))
                            .child(page)
                            .into_any_element()
                    } else {
                        div()
                            .named("page")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .child(
                                div()
                                    .w_full()
                                    .px(px(32.))
                                    .pt(px(24.))
                                    .pb(px(48.))
                                    .child(page),
                            )
                            .into_any_element()
                    }),
            )
            .children(self.overlays(window, cx))
    }
}
