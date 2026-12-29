//! Dialogs, menus and the command palette.
use crate::{
    collect::Page,
    studio::Studio,
    theme::{MONO, t},
    ui::*,
};
use aether_admin::{actions::Inspection, format, records::Severity};
use gpui::{
    AnyElement, Context, Hsla, MouseButton, Pixels, Point, SharedString, Window, anchored,
    deferred, div, prelude::*, px,
};
use std::{path::PathBuf, rc::Rc, sync::Arc};

pub type Run = Rc<dyn Fn(&mut Studio, &mut Context<Studio>)>;
type Command = Rc<dyn Fn(&mut Studio, &mut Window, &mut Context<Studio>)>;

pub enum Overlay {
    Palette,
    Notices,
    Inspect(Arc<PathBuf>, Option<Result<Inspection, String>>),
    Confirm {
        title: SharedString,
        text: SharedString,
        action: SharedString,
        run: Run,
    },
}

pub struct Menu {
    pub at: Point<Pixels>,
    pub items: Vec<(SharedString, bool, Run)>,
}

pub struct Entry {
    icon: &'static str,
    title: String,
    detail: String,
    run: Command,
}

pub fn severity(s: Severity) -> Hsla {
    match s {
        Severity::Info => t().muted,
        Severity::Pass => t().green,
        Severity::Warn => t().amber,
        Severity::Fail => t().red,
    }
}

impl Studio {
    pub fn menu(
        &mut self,
        at: Point<Pixels>,
        items: Vec<(SharedString, bool, Run)>,
        cx: &mut Context<Self>,
    ) {
        self.menu = Some(Menu { at, items });
        cx.notify();
    }

    fn entries(&self, cx: &Context<Self>) -> Vec<Entry> {
        let text = self.inputs.palette.read(cx).text().to_lowercase();
        let words: Vec<&str> = text.split_whitespace().collect();
        let mut all: Vec<Entry> = Vec::new();
        // Callers stop as soon as the ordered result is full. Later groups
        // can be large, and even building their commands captures owned data.
        let mut add = |icon, title: String, detail: String, run: Command| {
            if !words.is_empty() {
                let hay = format!("{title} {detail}").to_lowercase();
                if !words.iter().all(|w| hay.contains(w)) {
                    return false;
                }
            }
            all.push(Entry {
                icon,
                title,
                detail,
                run,
            });
            all.len() == 60
        };
        for (n, p) in self.pages().into_iter().enumerate() {
            let key = if n < 9 {
                format!("⌘{}", n + 1)
            } else {
                String::new()
            };
            if add(
                p.icon(),
                p.name().into(),
                key,
                Rc::new(move |s, _, cx| s.go(p, cx)),
            ) {
                return all;
            }
        }
        if add(
            "plus",
            "Install APK…".into(),
            "⌘O".into(),
            Rc::new(|s, _, cx| {
                s.overlay = None;
                s.choose_apk(cx);
            }),
        ) {
            return all;
        }
        if add(
            "rotate-right",
            "Refresh data".into(),
            "⌘R".into(),
            Rc::new(|s, _, cx| {
                s.overlay = None;
                s.refresh(cx);
            }),
        ) {
            return all;
        }
        let developer = self.prefs.developer;
        if add(
            "gear",
            format!(
                "Switch to {} mode",
                if developer { "User" } else { "Developer" }
            ),
            String::new(),
            Rc::new(move |s, w, cx| {
                s.overlay = None;
                s.set_developer(!developer, w, cx);
            }),
        ) {
            return all;
        }
        for a in self.data.apps.iter().filter(|a| a.installation.is_some()) {
            let package = a.package.clone();
            if add(
                "play",
                format!("Open {}", a.name),
                a.package.clone(),
                Rc::new(move |s, _, cx| {
                    s.overlay = None;
                    s.open_app(&package, cx);
                }),
            ) {
                return all;
            }
        }
        for a in self.data.apps.iter().filter(|_| !words.is_empty()) {
            let package = a.package.clone();
            if add(
                "table-cells-large",
                a.name.clone(),
                a.package.clone(),
                Rc::new(move |s, _, cx| {
                    s.view.app = Some(package.clone());
                    s.go(Page::Applications, cx);
                }),
            ) {
                return all;
            }
        }
        if developer {
            if add(
                "stopwatch",
                "Measure a launch…".into(),
                "aether run --bench".into(),
                Rc::new(|s, _, cx| {
                    s.overlay = None;
                    s.view.lab = false;
                    s.plan_launch(cx);
                    s.go(Page::Benchmarks, cx);
                }),
            ) {
                return all;
            }
        }
        if developer && !words.is_empty() {
            for g in self.data.faults.iter() {
                let cause = g.signature.clone();
                if add(
                    "triangle-exclamation",
                    crate::pages::diagnostics::title(g).to_string(),
                    format!("{} · {}", g.category, g.apps().join(", ")),
                    Rc::new(move |s, _, cx| {
                        s.view.fault = Some(cause.clone());
                        s.go(Page::Diagnostics, cx);
                    }),
                ) {
                    return all;
                }
            }
            for task in self.data.board.tasks.iter() {
                let id = task.id.clone();
                if add(
                    "list-check",
                    format!("{}  {}", task.id, task.label()),
                    task.stage.name().into(),
                    Rc::new(move |s, _, cx| {
                        s.view.task = Some(id.clone());
                        s.go(Page::Tasks, cx);
                    }),
                ) {
                    return all;
                }
            }
            for c in &self.data.batch.cases {
                let name = c.name.clone();
                if add(
                    "vials",
                    c.name.clone(),
                    c.component.clone(),
                    Rc::new(move |s, _, cx| {
                        s.view.case = Some(name.clone());
                        s.go(Page::Tests, cx);
                    }),
                ) {
                    return all;
                }
            }
            for d in self.data.docs.iter() {
                let key = (d.anchor.clone(), d.path.clone());
                if add(
                    "book",
                    d.title.clone(),
                    d.section.into(),
                    Rc::new(move |s, _, cx| {
                        s.read(key.clone(), cx);
                        s.go(Page::Documentation, cx);
                    }),
                ) {
                    return all;
                }
            }
        }
        all
    }

    /// Arrow keys move the palette first, then the list of the page.
    pub fn step(&mut self, by: i32, cx: &mut Context<Self>) {
        if matches!(self.overlay, Some(Overlay::Palette)) {
            let n = self.entries(cx).len().max(1) as i32;
            self.chosen = (self.chosen as i32 + by).rem_euclid(n) as usize;
        } else if self.overlay.is_none() {
            self.select(by, cx);
        }
        cx.notify();
    }
    pub fn accept(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.overlay {
            Some(Overlay::Palette) => {
                let run = self.entries(cx).get(self.chosen).map(|e| e.run.clone());
                if let Some(run) = run {
                    let focus = gpui::Focusable::focus_handle(self, cx);
                    window.focus(&focus, cx);
                    run(self, window, cx);
                }
            }
            Some(Overlay::Confirm { run, .. }) => {
                let run = run.clone();
                self.overlay = None;
                run(self, cx);
            }
            _ => (),
        }
        cx.notify();
    }

    fn sheet(
        &self,
        width: f32,
        top: f32,
        inside: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .named("veil")
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(top))
            .bg(gpui::black().opacity(0.45))
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.overlay = None;
                    cx.notify();
                }),
            )
            .child(
                col()
                    .named("sheet")
                    .w(px(width))
                    .max_w(gpui::relative(0.94))
                    .max_h(px(620.))
                    .rounded(px(10.))
                    .overflow_hidden()
                    .bg(t().sidebar)
                    .border_1()
                    .border_color(t().line)
                    .shadow_lg()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(inside),
            )
            .into_any_element()
    }

    pub fn overlays(&self, _window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut all = Vec::new();
        match &self.overlay {
            Some(Overlay::Palette) => {
                let inside = self.palette_list(cx);
                all.push(self.sheet(620., 96., inside, cx));
            }
            Some(Overlay::Notices) => {
                let inside = self.notice_list(cx);
                all.push(self.sheet(560., 64., inside, cx));
            }
            Some(Overlay::Inspect(path, result)) => {
                let inside = self.inspection(path, result.as_ref(), cx);
                all.push(self.sheet(640., 96., inside, cx));
            }
            Some(Overlay::Confirm {
                title,
                text,
                action,
                ..
            }) => {
                let inside =
                    col()
                        .p(px(20.))
                        .gap(px(12.))
                        .child(strong(title.clone(), 15.))
                        .child(body(text.clone()))
                        .child(
                            row()
                                .pt(px(8.))
                                .gap(px(8.))
                                .justify_end()
                                .child(button("cancel", "Cancel", Look::Plain).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.overlay = None;
                                        cx.notify();
                                    }),
                                ))
                                .child(
                                    button("accept", action.clone(), Look::Primary)
                                        .on_click(cx.listener(|this, _, w, cx| this.accept(w, cx))),
                                ),
                        )
                        .into_any_element();
                all.push(self.sheet(460., 180., inside, cx));
            }
            None => (),
        }
        if let Some(menu) = &self.menu {
            let items = menu.items.iter().enumerate().map(|(i, (text, on, run))| {
                let run = run.clone();
                row()
                    .named(("menu", i))
                    .h(px(28.))
                    .px(px(10.))
                    .gap(px(8.))
                    .rounded(px(4.))
                    .text_size(px(12.))
                    .text_color(if *on { t().text } else { t().muted })
                    .hover(|s| s.bg(t().raised).text_color(t().text))
                    .cursor_pointer()
                    .child(
                        div()
                            .w(px(10.))
                            .children(on.then(|| icon("check", 9., t().cyan))),
                    )
                    .child(text.clone())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.menu = None;
                        run(this, cx);
                        cx.notify();
                    }))
            });
            all.push(
                deferred(
                    anchored()
                        .position(menu.at)
                        .snap_to_window_with_margin(px(8.))
                        .child(
                            div()
                                .named("menu")
                                .occlude()
                                .min_w(px(180.))
                                .max_h(px(380.))
                                .overflow_y_scroll()
                                .p(px(4.))
                                .rounded(px(8.))
                                .bg(t().sidebar)
                                .border_1()
                                .border_color(t().line)
                                .shadow_lg()
                                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                                    this.menu = None;
                                    cx.notify();
                                }))
                                .children(items),
                        ),
                )
                .with_priority(1)
                .into_any_element(),
            );
        }
        all
    }

    fn palette_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let entries = self.entries(cx);
        let none = entries.is_empty();
        col()
            .min_h_0()
            .child(
                row()
                    .h(px(48.))
                    .flex_none()
                    .px(px(16.))
                    .gap(px(10.))
                    .border_b_1()
                    .border_color(t().line)
                    .text_size(px(14.))
                    .child(icon("magnifying-glass", 13., t().muted))
                    .child(self.inputs.palette.clone()),
            )
            .child(
                div()
                    .named("palette")
                    .max_h(px(440.))
                    .overflow_y_scroll()
                    .p(px(6.))
                    .children(entries.into_iter().enumerate().map(|(i, e)| {
                        let on = i == self.chosen;
                        let run = e.run.clone();
                        row()
                            .named(("entry", i))
                            .h(px(34.))
                            .px(px(10.))
                            .gap(px(10.))
                            .rounded(px(5.))
                            .when(on, |d| d.bg(t().raised))
                            .hover(|s| s.bg(t().raised))
                            .cursor_pointer()
                            .child(icon(e.icon, 12., if on { t().cyan } else { t().sub }))
                            .child(grow().truncate().child(e.title))
                            .child(
                                mono(e.detail)
                                    .max_w(px(230.))
                                    .truncate()
                                    .text_color(t().sub),
                            )
                            .on_click(cx.listener(move |this, _, w, cx| {
                                run(this, w, cx);
                                cx.notify();
                            }))
                    }))
                    .when(none, |d| {
                        d.child(empty(
                            "No match",
                            "Try a page, an application, a task number or a document.",
                        ))
                    }),
            )
            .into_any_element()
    }

    fn notice_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let at = crate::studio::now();
        col()
            .min_h_0()
            .child(
                row()
                    .h(px(48.))
                    .flex_none()
                    .px(px(18.))
                    .border_b_1()
                    .border_color(t().line)
                    .child(grow().child(strong("Activity of this window", 14.)))
                    .child(button("clear", "Clear", Look::Quiet).on_click(cx.listener(|this, _, _, cx| {
                        this.notices.clear();
                        cx.notify();
                    }))),
            )
            .child(
                div()
                    .named("notices")
                    .max_h(px(480.))
                    .overflow_y_scroll()
                    .px(px(18.))
                    .py(px(10.))
                    .children(self.jobs.iter().map(|j| {
                        let file = j.log.clone();
                        row()
                            .py(px(8.))
                            .gap(px(10.))
                            .child(icon("circle-notch", 12., t().cyan))
                            .child(grow().truncate().child(j.title.clone()))
                            .child(mono(format!("started {}", format::time(j.started))).text_color(t().sub))
                            .child(link(format!("job-{}", j.id), "Output").on_click(cx.listener(move |_, _, _, cx| {
                                cx.reveal_path(&std::env::current_dir().unwrap_or_default().join(&file));
                            })))
                    }))
                    .children(self.notices.iter().enumerate().map(|(i, n)| {
                        row()
                            .items_start()
                            .py(px(8.))
                            .gap(px(10.))
                            .child(div().pt(px(6.)).child(dot(severity(n.tone), 7.)))
                            .child(
                                col()
                                    .flex_1()
                                    .min_w_0()
                                    .child(n.title.clone())
                                    .child(small(n.detail.clone()))
                                    .children(n.file.clone().map(|f| {
                                        link(("notice", i).0.to_string() + &i.to_string(), "Show file").pt(px(2.)).on_click(
                                            cx.listener(move |_, _, _, cx| {
                                                cx.reveal_path(&std::env::current_dir().unwrap_or_default().join(&f));
                                            }),
                                        )
                                    })),
                            )
                            .child(mono(format::ago(at, n.at)).text_color(t().sub))
                    }))
                    .when(self.jobs.is_empty() && self.notices.is_empty(), |d| {
                        d.child(empty("Nothing happened yet", "Installs, launches and test runs requested here report their result in this list."))
                    }),
            )
            .into_any_element()
    }

    fn inspection(
        &self,
        path: &std::path::Path,
        result: Option<&Result<Inspection, String>>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let close =
            button("close", "Close", Look::Plain).on_click(cx.listener(|this, _, _, cx| {
                this.overlay = None;
                cx.notify();
            }));
        let head = col()
            .px(px(20.))
            .pt(px(18.))
            .pb(px(12.))
            .gap(px(2.))
            .child(strong(name, 15.))
            .child(small("Static analysis only. Nothing from this file runs."));
        let lines = |title: &str, list: &[String]| {
            col().gap(px(6.)).child(label(title.to_string())).child(
                col()
                    .p(px(10.))
                    .rounded(px(6.))
                    .bg(t().field)
                    .font_family(MONO)
                    .text_size(px(11.))
                    .line_height(px(17.))
                    .text_color(t().muted)
                    .children(list.iter().map(|l| div().child(l.clone()))),
            )
        };
        let (main, foot) = match result {
            None => (
                row()
                    .gap(px(10.))
                    .py(px(24.))
                    .child(icon("circle-notch", 13., t().cyan))
                    .child(body("Reading the package and its signature"))
                    .into_any_element(),
                row().child(close),
            ),
            Some(Err(e)) => (
                notice(e.clone()).py(px(16.)).into_any_element(),
                row().child(close),
            ),
            Some(Ok(i)) => {
                let target = i.path.clone();
                let admitted = i.admission.is_ok();
                let (color, title, text) = match &i.admission {
                    Ok(p) => (t().green, "Can be installed", p.clone()),
                    Err(e) => (t().amber, "Not admitted by the current profile", e.clone()),
                };
                (
                    col()
                        .gap(px(16.))
                        .child(
                            col()
                                .gap(px(4.))
                                .child(strong(title, 13.).text_color(color))
                                .child(body(text)),
                        )
                        .when(!i.package.is_empty(), |d| {
                            d.child(pair("Package", i.package.clone(), 90.))
                        })
                        .child(lines("Checks", &i.checks))
                        .child(lines("Signature", &i.signature))
                        .into_any_element(),
                    row().gap(px(8.)).child(close).when(admitted, |d| {
                        d.child(button("install-apk", "Install", Look::Primary).on_click(
                            cx.listener(move |this, _, _, cx| this.install(target.clone(), cx)),
                        ))
                    }),
                )
            }
        };
        col()
            .min_h_0()
            .child(head)
            .child(
                div()
                    .named("report")
                    .max_h(px(440.))
                    .overflow_y_scroll()
                    .px(px(20.))
                    .child(main),
            )
            .child(foot.p(px(20.)).justify_end())
            .into_any_element()
    }
}
