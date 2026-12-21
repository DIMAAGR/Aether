//! Uses the interface without a screen: real views, real files, a checkout
//! with known data and a stand-in for the `aether` command. See
//! `tests/fixture.py`. `tests/gui.py` covers the same paths on the desktop.
use crate::{Launch, collect::Page, overlay::Overlay, prefs::Appearance, studio::Studio};
use aether_admin::{runs::Run, sessions::Regime};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use serde_json::Value;
use std::{
    path::PathBuf,
    process::Command,
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};

/// The workspace is the process directory, so one test owns it at a time.
static ALONE: Mutex<()> = Mutex::new(());
const PACKAGE: &str = "dev.aether.probes.counter";

struct Desk {
    root: PathBuf,
    _alone: MutexGuard<'static, ()>,
}
impl Desk {
    fn new() -> Self {
        let alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("aether-studio-{}", std::process::id()));
        std::env::set_current_dir("/").unwrap();
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_file(root.with_extension("json"));
        std::fs::create_dir(&root).unwrap();
        let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixture.py");
        let made = Command::new("python3")
            .args([fixture, "build"])
            .arg(&root)
            .status();
        assert!(made.unwrap().success());
        Self {
            root: root.canonicalize().unwrap(),
            _alone: alone,
        }
    }
    fn launch(&self, page: Page) -> Launch {
        Launch {
            workspace: Some(self.root.clone()),
            page: Some(page),
            appearance: Some(Appearance::Dark),
            ..Launch::default()
        }
    }
    /// Requests the interface made, without the read-only questions.
    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.root.join("calls.jsonl"))
            .unwrap_or_default()
            .lines()
            .map(|l| {
                let v: Vec<String> = serde_json::from_str(l).unwrap();
                v.join(" ")
            })
            .filter(|c| {
                !matches!(
                    c.as_str(),
                    "--version" | "test m06 --list" | "list apps --json"
                )
            })
            .collect()
    }
    fn settings(&self) -> Value {
        let file = std::env::temp_dir().join(format!("aether-studio-{}.json", std::process::id()));
        serde_json::from_str(&std::fs::read_to_string(file).unwrap_or_default()).unwrap_or_default()
    }
}
impl Drop for Desk {
    fn drop(&mut self) {
        let _ = std::fs::write(self.root.join("stop"), "");
        std::thread::sleep(Duration::from_millis(150));
        let _ = std::env::set_current_dir("/");
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

struct Seat<'a> {
    studio: Entity<Studio>,
    cx: &'a mut VisualTestContext,
}
impl<'a> Seat<'a> {
    fn open(launch: Launch, cx: &'a mut TestAppContext) -> Self {
        cx.executor().allow_parking();
        cx.update(|cx| {
            crate::input::bind(cx);
            crate::keys(cx);
        });
        let (studio, cx) = cx.add_window_view(|window, cx| Studio::new(launch, window, cx));
        cx.simulate_resize(size(px(1440.), px(1024.)));
        let mut seat = Self { studio, cx };
        seat.host(Vec::new);
        seat
    }
    /// Launches of this Mac, which may belong to another checkout.
    fn host(&mut self, runs: fn() -> Vec<Run>) {
        self.studio.update(self.cx, |s, cx| {
            s.collector.lock().unwrap().scan(runs);
            s.refresh(cx);
        });
    }
    fn read<T>(&mut self, f: impl Fn(&Studio) -> T) -> T {
        self.cx.run_until_parked();
        self.studio.read_with(self.cx, |s, _| f(s))
    }
    /// Files and processes are real, so the test waits for them.
    #[track_caller]
    fn until(&mut self, what: &str, f: impl Fn(&Studio) -> bool) {
        let end = Instant::now() + Duration::from_secs(15);
        while !self.read(&f) {
            assert!(Instant::now() < end, "never happened: {what}");
            std::thread::sleep(Duration::from_millis(20));
            self.cx.executor().advance_clock(Duration::from_millis(100));
        }
    }
    fn shows(&mut self, name: &str) -> bool {
        self.cx.run_until_parked();
        self.cx.update(|window, _| window.refresh());
        self.cx.run_until_parked();
        self.cx
            .debug_bounds(Box::leak(name.to_string().into_boxed_str()))
            .is_some()
    }
    #[track_caller]
    fn click(&mut self, name: &str) {
        assert!(self.shows(name), "nothing on screen is named {name}");
        let name = Box::leak(name.to_string().into_boxed_str());
        let at = self.cx.debug_bounds(name).unwrap().center();
        self.cx.simulate_click(at, Modifiers::none());
        self.cx.run_until_parked();
    }
    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }
    fn page(&mut self) -> Page {
        self.read(|s| s.page)
    }
}

#[gpui::test]
fn every_page_draws_at_every_size_and_mode(cx: &mut TestAppContext) {
    let desk = Desk::new();
    let mut seat = Seat::open(desk.launch(Page::Overview), cx);
    for developer in [true, false] {
        seat.click(if developer { "developer" } else { "user" });
        for (w, h) in [(1440., 1024.), (820., 560.), (1100., 700.), (2400., 1300.)] {
            seat.cx.simulate_resize(size(px(w), px(h)));
            for page in seat.read(|s| s.pages()) {
                seat.studio.update(seat.cx, |s, cx| s.go(page, cx));
                seat.until(page.name(), |s| s.updated > 0);
                assert!(
                    seat.shows("page") || page == Page::Logs,
                    "{} at {w}x{h}",
                    page.name()
                );
            }
        }
    }
    assert_eq!(desk.calls(), [""; 0], "looking requested something");
}

#[gpui::test]
fn moves_by_mouse_keyboard_palette_and_history(cx: &mut TestAppContext) {
    let desk = Desk::new();
    let mut seat = Seat::open(desk.launch(Page::Overview), cx);
    seat.click("nav-Roadmap");
    assert_eq!(seat.page(), Page::Roadmap);
    seat.keys("cmd-3");
    assert_eq!(seat.page(), Page::Runtime);
    seat.keys("cmd-[");
    assert_eq!(seat.page(), Page::Roadmap);
    seat.click("search");
    seat.cx.simulate_input("qgk");
    seat.keys("enter");
    assert_eq!(seat.page(), Page::Qgk);
    seat.keys("cmd-k");
    assert!(seat.shows("palette"));
    seat.keys("escape");
    assert!(!seat.shows("palette"));
    assert_eq!(seat.page(), Page::Qgk);
    seat.keys("cmd-k");
    seat.cx.simulate_input("measure");
    seat.keys("enter");
    assert_eq!(seat.page(), Page::Benchmarks);
    assert!(seat.read(|s| s.view.plan.is_some()));
    assert_eq!(desk.calls(), [""; 0], "the palette measured by itself");
}

#[gpui::test]
fn mode_sidebar_and_theme_are_saved(cx: &mut TestAppContext) {
    let desk = Desk::new();
    let mut seat = Seat::open(desk.launch(Page::Tests), cx);
    seat.click("user");
    assert_eq!(seat.page(), Page::Overview, "a developer page stayed open");
    assert!(!seat.shows("nav-Benchmarks") && seat.shows("nav-Applications"));
    seat.keys("cmd-,");
    seat.click("a-light");
    seat.keys("cmd-\\");
    let saved = desk.settings();
    assert_eq!(saved["developer"], false);
    assert_eq!(saved["appearance"], "light");
    assert_eq!(saved["sidebar"], false);
}

#[gpui::test]
fn a_test_is_repeated_only_after_the_confirmation(cx: &mut TestAppContext) {
    let desk = Desk::new();
    let mut seat = Seat::open(desk.launch(Page::Tests), cx);
    seat.until("the batch", |s| s.data.batch.cases.len() == 3);
    assert!(seat.shows("case-v6-build"));
    seat.click("state-2");
    assert!(!seat.shows("case-v6-build") && seat.shows("case-v6-public"));
    assert!(!seat.shows("rerun"), "nothing is selected yet");
    seat.click("check-v6-public");
    seat.click("rerun");
    assert!(seat.read(|s| matches!(s.overlay, Some(Overlay::Confirm { .. }))));
    seat.click("cancel");
    assert_eq!(desk.calls(), [""; 0]);
    seat.click("rerun");
    seat.click("accept");
    let end = Instant::now() + Duration::from_secs(10);
    while desk.calls().is_empty() && Instant::now() < end {
        seat.read(|_| ());
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(desk.calls(), ["request v6-public"]);
}

#[gpui::test]
fn a_session_outlives_the_window_that_opened_it(cx: &mut TestAppContext) {
    let desk = Desk::new();
    let mut seat = Seat::open(desk.launch(Page::Applications), cx);
    seat.until("the app", |s| {
        s.data.apps.iter().any(|a| a.installation.is_some())
    });
    seat.click("open");
    seat.keys("cmd-3");
    seat.until("a live session", |s| s.data.live().count() == 1);
    assert_eq!(desk.calls(), [format!("run {PACKAGE} -l")]);
    let worker = seat.read(|s| s.data.live().next().unwrap().workers[0].clone());
    seat.until("its name and load", |s| {
        s.data.live().next().is_some_and(|l| l.app() == "Counter")
            && s.data
                .usage
                .values()
                .any(|u| u.now().is_some_and(|v| v > 0.))
    });
    // Nothing can stop a session yet, so the control requests nothing.
    seat.click("stop");
    assert_eq!(desk.calls().len(), 1);
    seat.keys("cmd-9");
    let gates = seat.read(|s| {
        let l = s.data.live().next().unwrap();
        aether_admin::gates::tree(l)
    });
    assert!(
        gates
            .iter()
            .any(|g| g.definition.id == "app.process" && g.state.name() == "Acquired")
    );
    seat.cx.update(|window, _| window.remove_window());
    seat.cx.run_until_parked();
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        aether_admin::host::alive(worker.pid, worker.start),
        "closing the window stopped the session"
    );
}

#[gpui::test]
fn the_end_of_a_session_is_noticed_by_its_files(cx: &mut TestAppContext) {
    let desk = Desk::new();
    let mut seat = Seat::open(desk.launch(Page::Applications), cx);
    seat.until("the app", |s| {
        s.data.apps.iter().any(|a| a.installation.is_some())
    });
    seat.click("open");
    seat.keys("cmd-3");
    seat.until("a live session", |s| s.data.live().count() == 1);
    std::fs::write(desk.root.join("stop"), "").unwrap();
    seat.until("the end", |s| {
        s.data.live().count() == 0 && s.data.sessions.len() == 2
    });
    seat.until("the notice", |s| {
        s.notices.iter().any(|n| n.title == "Counter closed")
    });
    seat.until("the last job", |s| s.jobs.is_empty());
}

#[gpui::test]
fn logs_follow_a_journal_created_later_and_pause(cx: &mut TestAppContext) {
    let desk = Desk::new();
    let mut seat = Seat::open(desk.launch(Page::Logs), cx);
    seat.until("the batch", |s| {
        s.data
            .logs
            .iter()
            .any(|r| r.text == "batch ended with exit 1")
    });
    let say = |text: &str| {
        use std::io::Write;
        let dir = desk.root.join("target/dashboard");
        std::fs::create_dir_all(&dir).unwrap();
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("tasks.jsonl"))
            .unwrap();
        let at = aether_admin::workspace::unix(std::time::SystemTime::now());
        writeln!(
            f,
            r#"{{"task":"AET-148","at":{at},"event":"progress","agent":"test","message":"{text}"}}"#
        )
        .unwrap();
    };
    let told =
        |text: &'static str| move |s: &Studio| s.data.logs.iter().any(|r| r.text.contains(text));
    say("first");
    seat.until("a record of a new journal", told("first"));
    seat.click("pause");
    say("second");
    seat.until("collection while paused", told("second"));
    assert!(seat.read(|s| {
        s.view
            .paused
            .as_ref()
            .is_some_and(|l| !l.iter().any(|r| r.text.contains("second")))
    }));
    seat.click("pause");
    assert!(seat.read(|s| s.view.paused.is_none()));
}

#[gpui::test]
fn a_refused_apk_is_only_inspected(cx: &mut TestAppContext) {
    let desk = Desk::new();
    let mut launch = desk.launch(Page::Applications);
    launch.state = vec![format!(
        "inspect={}",
        desk.root.join("refused.apk").display()
    )];
    let mut seat = Seat::open(launch, cx);
    seat.until("the refusal", |s| {
        matches!(&s.overlay, Some(Overlay::Inspect(_, Some(Ok(i))))
            if i.package == "org.example.refused" && i.admission.as_ref().is_err_and(|e| e.contains("APK fora do perfil")))
    });
    assert!(
        !seat.shows("install-apk"),
        "a refused package offered an install"
    );
    seat.keys("escape");
    assert!(seat.read(|s| s.overlay.is_none()));
    assert!(
        desk.calls()
            .iter()
            .all(|c| c.starts_with("doctor") || c.contains("--signature") || c.contains("--check"))
    );
}

#[gpui::test]
fn controls_without_a_contract_request_nothing(cx: &mut TestAppContext) {
    let desk = Desk::new();
    let mut seat = Seat::open(desk.launch(Page::Applications), cx);
    seat.until("the app", |s| {
        s.data.apps.iter().any(|a| a.installation.is_some())
    });
    seat.click("uninstall");
    seat.keys("cmd-8");
    seat.until("the series", |s| !s.data.series.is_empty());
    seat.click("laboratory");
    seat.click("run");
    seat.keys("cmd-4");
    seat.until("the environment", |s| !s.data.environments.is_empty());
    seat.click("reset");
    assert_eq!(desk.calls(), [""; 0]);
}

#[gpui::test]
fn launches_are_measured_one_regime_at_a_time_after_the_confirmation(cx: &mut TestAppContext) {
    let desk = Desk::new();
    let mut seat = Seat::open(desk.launch(Page::Benchmarks), cx);
    seat.until("the app", |s| {
        s.data.apps.iter().any(|a| a.installation.is_some())
    });
    seat.click("bench-measure");
    assert!(seat.read(|s| s.view.plan.is_some()));
    seat.studio.update(seat.cx, |s, _| {
        let p = s.view.plan.as_mut().unwrap();
        p.app = PACKAGE.into();
        p.samples = 5;
        p.regimes = vec![Regime::Hybrid, Regime::QuickCore];
    });
    // Any launch on this Mac would share the processor with the measurement.
    seat.host(|| {
        vec![Run {
            pid: 1,
            start: 1,
            at: 1,
            target: "other".into(),
            regime: Regime::Hybrid,
            bench: false,
            private: false,
            processes: vec![],
        }]
    });
    seat.until("the other launch", |s| !s.data.runs.is_empty());
    seat.click("plan-start");
    assert!(!seat.shows("cancel"));
    seat.host(Vec::new);
    seat.until("a free Mac", |s| s.data.runs.is_empty());
    seat.click("plan-start");
    seat.click("cancel");
    assert_eq!(desk.calls(), [""; 0], "measured without the confirmation");
    seat.click("plan-start");
    seat.click("accept");
    seat.until("both reports", |s| s.data.reports.len() == 2);
    assert_eq!(
        desk.calls(),
        ["hybrid", "quickcore"].map(|r| format!("run {PACKAGE} --bench --regime {r} --repeat 5"))
    );
    // The refused sample stays with its reason, outside the statistics.
    let kept = seat.read(|s| {
        aether_admin::bench::groups(&s.data.reports)
            .iter()
            .map(|g| (g.launches.len(), g.invalid.values().sum::<usize>()))
            .collect::<Vec<_>>()
    });
    assert_eq!(kept, [(4, 1); 2]);
}

#[gpui::test]
fn a_kept_session_explains_its_failure_services_and_layers(cx: &mut TestAppContext) {
    let desk = Desk::new();
    let mut seat = Seat::open(desk.launch(Page::Diagnostics), cx);
    seat.until("the failure", |s| !s.data.faults.is_empty());
    assert_eq!(
        seat.read(|s| s.data.faults[0].signature.clone()),
        "main · IllegalStateException: fixture cause"
    );
    seat.click("fault-0");
    for page in [Page::Qgk, Page::Graphics] {
        seat.studio.update(seat.cx, |s, cx| s.go(page, cx));
        seat.until("the session", |s| !s.data.focus.id.is_empty());
    }
    seat.read(|s| {
        assert_eq!(s.data.focus.services.items.len(), 2);
        assert_eq!(s.data.focus.scene.as_ref().unwrap().layers.len(), 2);
    });
    seat.studio.update(seat.cx, |s, cx| s.go(Page::Runtime, cx));
    seat.until("the heap", |s| !s.data.art.1.is_empty());
    assert_eq!(
        seat.read(|s| s.data.art.1[0].heap),
        Some((2 << 20, 4 << 20))
    );
    seat.cx.simulate_resize(size(px(820.), px(560.)));
    assert!(seat.shows("page"));
}

#[gpui::test]
fn an_app_waiting_for_admission_is_not_offered_to_open(cx: &mut TestAppContext) {
    let desk = Desk::new();
    let mut seat = Seat::open(desk.launch(Page::Applications), cx);
    seat.until("the registry", |s| s.data.apps.iter().any(|a| a.pending));
    seat.studio.update(seat.cx, |s, cx| {
        s.view.app = Some("org.example.waiting".into());
        cx.notify();
    });
    assert!(!seat.shows("open") && !seat.shows("uninstall"));
}

#[gpui::test]
fn a_command_that_cannot_list_applications_is_reported(cx: &mut TestAppContext) {
    let desk = Desk::new();
    std::fs::write(
        desk.root.join("target/release/aether"),
        "#!/bin/sh\nexit 2\n",
    )
    .unwrap();
    let mut seat = Seat::open(desk.launch(Page::Applications), cx);
    seat.until("the files", |s| !s.data.apps.is_empty());
    assert!(seat.shows("unlisted") && seat.read(|s| s.data.unlisted));
}

#[gpui::test]
fn a_folder_that_is_not_a_checkout_is_not_used(cx: &mut TestAppContext) {
    let desk = Desk::new();
    std::fs::remove_file(desk.root.join("MARCOS.md")).unwrap();
    let mut seat = Seat::open(desk.launch(Page::Overview), cx);
    assert!(seat.read(|s| s.root.is_none() && s.updated == 0));
    for page in Page::all() {
        seat.studio.update(seat.cx, |s, cx| s.go(page, cx));
        seat.read(|_| ());
    }
    assert!(seat.read(|s| s.data.loaded.is_empty()));
}

#[gpui::test]
fn a_page_holds_only_what_it_shows(cx: &mut TestAppContext) {
    let desk = Desk::new();
    let mut seat = Seat::open(desk.launch(Page::Logs), cx);
    seat.until("the logs", |s| !s.data.logs.is_empty());
    seat.keys("cmd-7");
    seat.until("the next page", |s| s.data.logs.is_empty());
}

#[gpui::test]
fn the_first_reading_is_not_shown_as_absence(cx: &mut TestAppContext) {
    let desk = Desk::new();
    let mut seat = Seat::open(desk.launch(Page::Overview), cx);
    seat.until("the first reading", |s| !s.data.pending(&s.feeds()));
    assert!(!seat.shows("reading"));
    seat.studio.update(seat.cx, |s, _| s.data.seen.clear());
    assert!(seat.shows("reading"), "an unread page claimed to be empty");
}
