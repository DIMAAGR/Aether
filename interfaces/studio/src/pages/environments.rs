use super::{age, applications::NO_REMOVE, running, when};
use crate::{
    collect::Page,
    studio::{Studio, now},
    theme::{MONO, t},
    ui::*,
};
use aether_admin::{
    catalog::{Environment, Kind},
    format, gates,
    sessions::{Session, State, app_name},
};
use gpui::{AnyElement, Context, div, prelude::*, px};

fn kind(k: Kind) -> &'static str {
    match k {
        Kind::Persistent => "persistent",
        Kind::Laboratory => "laboratory",
        Kind::Disposable => "disposable",
    }
}

impl Studio {
    /// Sessions of an installed environment. Laboratory volumes are reused by
    /// the executor, which records the session in its own batch.
    fn sessions_in(&self, e: &Environment) -> Vec<&Session> {
        self.data
            .sessions
            .iter()
            .filter(|s| {
                e.kind == Kind::Persistent
                    && s.origin.is_empty()
                    && !s.package.is_empty()
                    && s.package == e.package
            })
            .collect()
    }

    pub fn environments(&mut self, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let list = self.data.environments.clone();
        let top = row()
            .gap(px(16.))
            .child(grow().child(body(
                "An environment is an isolated place where an app's files and state live.",
            )))
            .child(
                marked("new", "plus", "New environment", Look::Primary)
                    .tooltip(tip("Installing an APK creates its persistent environment."))
                    .on_click(cx.listener(|this, _, _, cx| this.choose_apk(cx))),
            );
        let Some(e) = self
            .view
            .environment
            .as_ref()
            .and_then(|p| list.iter().find(|e| &e.path == p))
            .or_else(|| list.first())
        else {
            return col()
                .child(top)
                .child(empty(
                    "No environment",
                    "Installing an APK creates one. Nothing is created in advance.",
                ))
                .into_any_element();
        };
        let head = |text: &'static str, w: f32| label(text).flex_none().w(px(w));
        let main = col()
            .child(
                row()
                    .h(px(32.))
                    .px(px(12.))
                    .gap(px(12.))
                    .child(label("Environment").flex_1().min_w_0())
                    .child(head("Kind", 80.))
                    .child(head("App", 80.))
                    .child(head("State", 90.))
                    .child(head("Size", 64.))
                    .child(head("Used", 64.)),
            )
            .children(list.iter().enumerate().map(|(i, x)| {
                let path = x.path.clone();
                let live = self.sessions_in(x).into_iter().find(|s| s.is_live());
                let (color, state) = live.map_or((t().muted, "Stored"), running);
                let size = self.data.sizes.get(&x.path).map_or("…".into(), |s| format::bytes(s.0));
                row()
                    .named(("environment", i))
                    .h(tall(44.))
                    .px(px(12.))
                    .gap(px(12.))
                    .rounded(px(4.))
                    .when(x.path == e.path, |d| d.bg(t().raised))
                    .cursor_pointer()
                    .child(grow().truncate().font_family(MONO).text_size(px(12.)).child(x.name.trim_start_matches("installed-").to_string()))
                    .child(div().w(px(80.)).text_color(t().muted).child(kind(x.kind)))
                    .child(div().w(px(80.)).truncate().child(if x.package.is_empty() { "—".into() } else { app_name(&x.package) }))
                    .child(row().w(px(90.)).gap(px(5.)).text_color(color).when(live.is_some(), |d| d.child(dot(color, 5.))).child(state))
                    .child(mono(size).w(px(64.)).text_size(px(12.)).text_color(t().muted))
                    .child(mono(age(x.modified)).w(px(64.)).text_size(px(12.)).text_color(t().muted))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.view.environment = Some(path.clone());
                        cx.notify();
                    }))
            }))
            .child(label("Lifecycle").pt(px(36.)).pb(px(8.)))
            .child(self.lifecycle(e))
            .child(small("Disposable environments are removed when their last session ends. Persistent ones keep storage. Laboratory volumes belong to the test executor.").pt(px(8.)));
        let side = self.environment_detail(e, cx);
        col()
            .child(top)
            .child(div().pt(px(20.)).child(split(main, side, 458., narrow)))
            .into_any_element()
    }

    /// The step reached, taken from the session journal.
    fn lifecycle(&self, e: &Environment) -> impl IntoElement {
        let s = self.sessions_in(e).into_iter().find(|s| s.is_live());
        let at = match s {
            None => 1,
            Some(s) if s.at("storage.revoked").is_some() => 5,
            Some(s) if s.state == State::Closing || s.at("visual.preview.closed").is_some() => 4,
            Some(s) if s.at("environment.admitted").is_some() => 3,
            Some(_) => 2,
        };
        let steps = [
            "Created",
            "Stored",
            "Preparing",
            "Running",
            "Shutting down",
            "Released",
        ];
        row()
            .flex_wrap()
            .gap(px(8.))
            .children(steps.into_iter().enumerate().flat_map(move |(i, name)| {
                let on = i == at;
                let chip = mono(name)
                    .px(px(8.))
                    .py(px(4.))
                    .rounded(px(4.))
                    .bg(if on {
                        t().cyan.opacity(0.22)
                    } else {
                        t().raised
                    })
                    .text_color(if on { t().cyan } else { t().muted });
                let arrow = (i > 0).then(|| mono("→").text_color(t().sub).into_any_element());
                arrow.into_iter().chain([chip.into_any_element()])
            }))
    }

    fn environment_detail(&self, e: &Environment, cx: &mut Context<Self>) -> impl IntoElement {
        let sessions = self.sessions_in(e);
        let live = sessions.iter().find(|s| s.is_live()).copied();
        let (color, state) = live.map_or((t().muted, "Stored"), running);
        let app = self.data.apps.iter().find(|a| a.package == e.package);
        let size = self.data.sizes.get(&e.path);
        let last = sessions.first().and_then(|s| Some((s, s.events.last()?)));
        let generation = std::fs::read_dir(e.path.join("volume"))
            .into_iter()
            .flatten()
            .flatten()
            .count();
        let (package, folder, id) = (
            e.package.clone(),
            e.path.clone(),
            live.map(|s| s.id.clone()),
        );
        let volume = live.map(|s| {
            let g = gates::tree(s)
                .into_iter()
                .find(|g| g.definition.id == "storage.volume");
            g.map_or("not observed".into(), |g| g.state.name().to_lowercase())
        });
        col()
            .child(
                row()
                    .child(grow().truncate().font_family(MONO).child(strong(
                        e.name.trim_start_matches("installed-").to_string(),
                        15.,
                    )))
                    .child(mono(state.to_uppercase()).text_color(color)),
            )
            .child(div().text_color(t().muted).child(format!(
                "{} · created {}",
                kind(e.kind),
                when(e.created)
            )))
            .child(label("Application").pt(px(24.)).pb(px(8.)))
            .child(match app {
                Some(a) => row().gap(px(12.)).child(tile(&a.name, 32.)).child(
                    col()
                        .min_w_0()
                        .child(
                            div()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .line_height(px(17.))
                                .child(format!("{} {}", a.name, a.version)),
                        )
                        .child(mono(a.package.clone()).truncate().text_color(t().sub)),
                ),
                None => row().child(body(if e.package.is_empty() {
                    "Not identified by its files".into()
                } else {
                    e.package.clone()
                })),
            })
            .child(
                col()
                    .pt(px(20.))
                    .child(pair(
                        "Storage",
                        size.map_or("measuring".into(), |s| {
                            format!("{} · {} files", format::bytes(s.0), s.1)
                        }),
                        120.,
                    ))
                    .when_some(volume, |d, v| d.child(pair("Volume lease", v, 120.)))
                    .when(generation > 0, |d| {
                        d.child(pair("Volume entries", generation.to_string(), 120.))
                    })
                    .child(pair("Last change", when(e.modified), 120.))
                    .when_some(last, |d, (s, ev)| {
                        d.child(pair(
                            "Last event",
                            format!("{} · {}", when(s.started + (ev.ms / 1000.) as u64), ev.name),
                            120.,
                        ))
                    }),
            )
            .child(label("Sessions · history").pt(px(16.)).pb(px(6.)))
            .when(sessions.is_empty(), |d| {
                d.child(body(match e.kind {
                    Kind::Persistent => "No session kept its journal.",
                    _ => "The executor records these sessions inside its batch.",
                }))
            })
            .children(sessions.iter().take(8).map(|s| {
                let (c, text) = running(s);
                row()
                    .h(px(23.))
                    .gap(px(6.))
                    .font_family(MONO)
                    .text_size(px(11.))
                    .text_color(t().muted)
                    .when(s.is_live(), |d| d.child(dot(c, 6.)))
                    .child(format!("{} · ", s.short()))
                    .child(
                        grow()
                            .text_color(if s.state == State::Interrupted {
                                t().red
                            } else {
                                t().muted
                            })
                            .child(format!("{} {}", text.to_lowercase(), when(s.started))),
                    )
                    .child(format::clock(if s.is_live() {
                        now().saturating_sub(s.started)
                    } else {
                        (s.duration / 1000.) as u64
                    }))
            }))
            .child(
                row()
                    .flex_wrap()
                    .pt(px(20.))
                    .gap(px(8.))
                    .when(e.kind == Kind::Persistent, |d| {
                        d.child(
                            button(
                                "open",
                                if id.is_some() { "Open window" } else { "Open" },
                                Look::Plain,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| match &id {
                                    Some(id) => this.show_window(&id.clone(), cx),
                                    None => this.open_app(&package, cx),
                                },
                            )),
                        )
                    })
                    .child(
                        button("reveal", "Show in Finder", Look::Plain).on_click(cx.listener(
                            move |_, _, _, cx| {
                                cx.reveal_path(
                                    &std::env::current_dir().unwrap_or_default().join(&folder),
                                );
                            },
                        )),
                    )
                    .when(e.kind == Kind::Persistent, |d| {
                        d.child(unavailable("reset", "Reset…", NO_REMOVE))
                            .child(unavailable("delete", "Delete…", NO_REMOVE))
                    }),
            )
            .child(
                small("Reset and Delete arrive with the runtime contract that owns the volume.")
                    .pt(px(16.)),
            )
            .when(self.prefs.developer && live.is_some(), |d| {
                d.child(
                    link("runtime", "See the session")
                        .pt(px(8.))
                        .on_click(cx.listener(|this, _, _, cx| this.go(Page::Runtime, cx))),
                )
            })
    }
}
