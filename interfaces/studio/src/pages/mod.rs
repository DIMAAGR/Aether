mod applications;
mod benchmarks;
mod compatibility;
pub mod diagnostics;
mod documentation;
mod environments;
mod graphics;
mod launches;
mod logs;
mod overview;
mod performance;
mod qgk;
mod releases;
mod roadmap;
mod runtime;
mod services;
mod settings;
mod tasks;
mod tests;

use crate::{
    collect::Page,
    overlay::Run,
    studio::{Studio, now},
    theme::t,
    ui::*,
};
use aether_admin::{
    catalog::Verdict,
    format,
    gates::State as Gate,
    sessions::{Regime, Session, State},
};
use gpui::{
    AnyElement, ClickEvent, Context, Div, Hsla, SharedString, Stateful, Window, prelude::*, px,
};
use std::rc::Rc;

/// One choice of a menu.
pub fn choice(
    text: impl Into<SharedString>,
    on: bool,
    run: impl Fn(&mut Studio, &mut Context<Studio>) + 'static,
) -> (SharedString, bool, Run) {
    (text.into(), on, Rc::new(run))
}

pub fn verdict(v: Verdict) -> Hsla {
    match v {
        Verdict::Functional => t().green,
        Verdict::Boots => t().cyan,
        Verdict::Partial | Verdict::Blocked => t().amber,
        Verdict::Failed => t().red,
        Verdict::Installs => t().text,
        Verdict::Inspected => t().muted,
        Verdict::NotTested => t().sub,
    }
}
pub fn gate(s: Gate) -> Hsla {
    match s {
        Gate::Acquired => t().green,
        Gate::Dormant => t().cyan,
        Gate::Preparing => t().violet,
        Gate::Retained | Gate::Draining | Gate::Unknown => t().amber,
        Gate::Released => t().muted,
        Gate::NotObserved => t().sub,
    }
}
pub fn regime(r: Regime) -> Hsla {
    t().regimes[Regime::ALL.iter().position(|x| *x == r).unwrap_or(0)]
}
/// Name of a regime with its mark. Older records did not choose one.
pub fn regime_tag(r: Option<Regime>) -> Div {
    row()
        .flex_none()
        .gap(px(5.))
        .child(dot(r.map_or(t().sub, regime), 6.))
        .child(mono(r.map_or("regime not recorded", Regime::title)).text_color(t().muted))
}
pub fn running(s: &Session) -> (Hsla, &'static str) {
    match s.state {
        State::Live if s.at("visual.preview.closed").is_some() => (t().amber, "Closing"),
        State::Live
            if s.at("core.visual.attached").is_some()
                || s.at("activity.spawn").is_some()
                || s.package.is_empty() && s.at("managed.after.shell").is_some() =>
        {
            (t().green, "Running")
        }
        State::Live => (t().cyan, "Starting"),
        State::Closing => (t().amber, "Closing"),
        State::Ended if s.failure.is_some() => (t().red, "Failed"),
        State::Ended => (t().muted, "Ended"),
        State::Interrupted => (t().red, "Interrupted"),
    }
}
/// Short form of a digest, as shown next to an artifact.
pub fn short(digest: &str) -> String {
    if digest.len() < 12 || !digest.is_ascii() {
        return digest.into();
    }
    format!("{}…{}", &digest[..4], &digest[digest.len() - 4..])
}
pub fn age(at: u64) -> String {
    if at == 0 {
        "—".into()
    } else {
        format::ago(now(), at)
    }
}
/// `12:17:31` today, `Dec 16` before that.
pub fn when(at: u64) -> String {
    if format::date(at) == format::date(now()) {
        format::time(at)
    } else {
        format::date(at)
    }
}
pub fn host() -> &'static str {
    static HOST: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    HOST.get_or_init(|| {
        let ask = |cmd: &str, args: &[&str]| {
            std::process::Command::new(cmd)
                .args(args)
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .filter(|s| !s.is_empty())
        };
        let version = ask("/usr/bin/sw_vers", &["-productVersion"]).unwrap_or_default();
        let chip = ask("/usr/sbin/sysctl", &["-n", "machdep.cpu.brand_string"]).unwrap_or_default();
        format!(
            "macOS {version} · {} · {chip}",
            std::env::consts::ARCH.replace("aarch64", "arm64")
        )
    })
}

impl Studio {
    pub fn subtitle(&self) -> String {
        let d = &self.data;
        match self.page {
            Page::Overview => host().into(),
            Page::Applications => format!(
                "{} apps · {} running",
                d.apps.len(),
                d.live().filter(|s| !s.package.is_empty()).count()
            ),
            Page::Runtime => match d.live().count() {
                0 => "no active session".into(),
                1 => "1 active session".into(),
                n => format!("{n} active sessions"),
            },
            Page::Environments => format!("{} on this Mac", d.environments.len()),
            Page::Compatibility => "verdicts come from recorded evidence".into(),
            Page::Tests => {
                if d.batch.name.is_empty() {
                    "no batch recorded".into()
                } else {
                    format!(
                        "{} batch {}",
                        aether_admin::history::suite(&d.batch.name),
                        aether_admin::history::short(&d.batch.name)
                    )
                }
            }
            Page::Performance => "recorded measurements, nothing is sampled here".into(),
            Page::Benchmarks => "performance lab".into(),
            Page::Graphics => "windows, layers and frames of one session".into(),
            Page::Qgk => "who owns, offers and uses each capability".into(),
            Page::Diagnostics => "failures of the sessions kept in this checkout".into(),
            Page::Logs => {
                if self.view.paused.is_some() {
                    "view paused".into()
                } else {
                    "collector attached while this page is open".into()
                }
            }
            Page::Roadmap => self.synced("read from MARCOS.md"),
            Page::Tasks => self.synced("read from tasks/README.md"),
            Page::Releases => "local builds and their history".into(),
            Page::Documentation => "rendered from the repository".into(),
            Page::Settings => String::new(),
        }
    }
    fn synced(&self, owner: &str) -> String {
        match &self.data.issues {
            _ if !self.prefs.github => owner.into(),
            Some(Ok(i)) => format!("{owner} · GitHub compared {}", age(i.at)),
            Some(Err(_)) => format!("{owner} · GitHub unavailable"),
            None => format!("{owner} · reading GitHub"),
        }
    }

    pub fn content(
        &mut self,
        narrow: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.page != Page::Settings && self.data.pending(&self.feeds()) {
            return empty(
                "Reading the checkout",
                "Sessions, tests and documents are read once, then only when their files change.",
            )
            .named("reading")
            .into_any_element();
        }
        match self.page {
            Page::Overview => self.overview(narrow, cx),
            Page::Applications => self.applications(narrow, cx),
            Page::Runtime => self.runtime(narrow, cx),
            Page::Environments => self.environments(narrow, cx),
            Page::Compatibility => self.compatibility(narrow, window, cx),
            Page::Tests => self.tests(narrow, cx),
            Page::Performance => self.performance(narrow, cx),
            Page::Benchmarks => self.benchmarks(narrow, cx),
            Page::Graphics => self.graphics(narrow, cx),
            Page::Qgk => self.qgk(narrow, window, cx),
            Page::Diagnostics => self.diagnostics(narrow, cx),
            Page::Logs => self.logs(narrow, cx),
            Page::Roadmap => self.roadmap(narrow, cx),
            Page::Tasks => self.tasks(narrow, cx),
            Page::Releases => self.releases(narrow, cx),
            Page::Documentation => self.documentation(narrow, cx),
            Page::Settings => self.settings(narrow, cx),
        }
    }

    pub fn welcome(&self, cx: &mut Context<Self>) -> impl IntoElement {
        col()
            .items_center()
            .pt(px(120.))
            .gap(px(16.))
            .child(gpui::img(crate::assets::MARK).w(px(64.)).h(px(67.)))
            .child(empty(
                "Choose an Aether checkout",
                "Studio reads sessions, tests, tasks and documents from a local checkout, and asks its aether command to act.",
            ).py_0())
            .child(button("choose", "Choose folder…", Look::Primary).on_click(cx.listener(|this, _, _, cx| this.choose_repository(cx))))
    }

    /// Opens a menu below the pointer.
    pub fn dropdown(
        &self,
        element: Stateful<Div>,
        items: Vec<(SharedString, bool, Run)>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        element.on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
            this.menu(e.position(), items.clone(), cx);
        }))
    }

    pub fn default_session(&self, chosen: &Option<String>) -> Option<&Session> {
        crate::collect::default(&self.data.sessions, chosen.as_deref())
    }
    /// Sessions as menu choices.
    pub fn session_choices(
        &self,
        current: Option<&str>,
        set: impl Fn(&mut Studio, String, &mut Context<Studio>) + Clone + 'static,
    ) -> Vec<(SharedString, bool, Run)> {
        self.data
            .sessions
            .iter()
            .take(24)
            .map(|s| {
                let (id, set) = (s.id.clone(), set.clone());
                choice(
                    format!(
                        "{} · {} · {}{}",
                        s.app(),
                        s.short(),
                        when(s.started),
                        s.regime
                            .map_or(String::new(), |r| format!(" · {}", r.title()))
                    ),
                    current == Some(s.id.as_str()),
                    move |this, cx| set(this, id.clone(), cx),
                )
            })
            .collect()
    }

    /// Moves the selection of the list on screen.
    pub fn select(&mut self, by: i32, cx: &mut Context<Self>) {
        fn next(list: &[String], current: Option<&String>, by: i32) -> Option<String> {
            if list.is_empty() {
                return None;
            }
            let at = current.and_then(|c| list.iter().position(|x| x == c));
            let to = at.map_or(0, |i| {
                (i as i32 + by).clamp(0, list.len() as i32 - 1) as usize
            });
            Some(list[to].clone())
        }
        match self.page {
            Page::Applications => {
                let list: Vec<_> = self
                    .listed(cx)
                    .iter()
                    .map(|a| a.name.clone() + "\0" + &a.package)
                    .collect();
                let current = self.view.app.as_ref().and_then(|p| {
                    list.iter()
                        .find(|x| x.ends_with(&format!("\0{p}")))
                        .cloned()
                });
                self.view.app = next(&list, current.as_ref(), by)
                    .and_then(|x| x.split('\0').next_back().map(Into::into));
            }
            Page::Tests => {
                let list: Vec<_> = self.cases(cx).iter().map(|c| c.name.clone()).collect();
                self.view.case = next(&list, self.view.case.as_ref(), by);
            }
            Page::Logs => self.move_record(by, cx),
            _ => (),
        }
    }
}
