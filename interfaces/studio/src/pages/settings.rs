use super::age;
use crate::{
    collect::Feed,
    prefs::Appearance,
    studio::Studio,
    theme::{MONO, t},
    ui::*,
};
use aether_admin::{format, release};
use gpui::{AnyElement, Context, Div, SharedString, div, prelude::*, px};

const SECTIONS: [&str; 8] = [
    "General",
    "Layout",
    "Data sources",
    "Resource budget",
    "Notifications",
    "Shortcuts",
    "Safety",
    "About",
];

fn option(title: &str, text: impl Into<SharedString>, control: impl IntoElement) -> Div {
    row()
        .py(px(11.))
        .gap(px(24.))
        .border_b_1()
        .border_color(t().line)
        .child(
            col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(title.to_string()),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(17.))
                        .text_color(t().muted)
                        .child(text.into()),
                ),
        )
        .child(control)
}

impl Studio {
    fn switch(
        &self,
        id: &'static str,
        on: bool,
        set: fn(&mut Studio, bool),
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        toggle(id, on).on_click(cx.listener(move |this, _, w, cx| {
            set(this, !on);
            this.save(w, cx);
        }))
    }

    pub fn settings(&mut self, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = self.prefs.clone();
        let here = self.view.section;
        let nav = col()
            .gap(px(2.))
            .children(SECTIONS.iter().enumerate().map(|(i, name)| {
                row()
                    .named(("section", i))
                    .h(px(32.))
                    .px(px(12.))
                    .rounded(px(6.))
                    .text_color(if i == here { t().text } else { t().muted })
                    .when(i == here, |d| d.bg(t().raised))
                    .cursor_pointer()
                    .child(*name)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.view.section = i;
                        cx.notify();
                    }))
            }));
        let pick = |id: &'static str,
                    text: &'static str,
                    on: bool,
                    set: fn(&mut Studio),
                    cx: &mut Context<Self>| {
            segment(id, text, on).on_click(cx.listener(move |this, _, w, cx| {
                set(this);
                this.save(w, cx);
            }))
        };
        let title = |text: &'static str| strong(text, 13.).pb(px(6.));
        let shortcuts = [
            ("Command palette", "⌘K"),
            ("Toggle sidebar", "⌘\\"),
            ("Go to page", "⌘1–9"),
            ("Go back", "⌘["),
            ("Find on this page", "⌘F"),
            ("Refresh data", "⌘R"),
            ("Install APK", "⌘O"),
            ("Move in a list", "↑ ↓"),
            ("Settings", "⌘,"),
        ];
        let general = |cx: &mut Context<Self>| {
            col()
                .child(title("General"))
                .child(option(
                    "Mode",
                    "User mode hides diagnostics. Developer mode shows the full engineering tools.",
                    segments()
                        .child(segment("m-user", "User", !p.developer).on_click(
                            cx.listener(|this, _, w, cx| this.set_developer(false, w, cx)),
                        ))
                        .child(segment("m-dev", "Developer", p.developer).on_click(
                            cx.listener(|this, _, w, cx| this.set_developer(true, w, cx)),
                        )),
                ))
                .child(option(
                    "Appearance",
                    "Follows macOS when set to Auto.",
                    segments()
                        .child(pick(
                            "a-auto",
                            "Auto",
                            p.appearance == Appearance::Auto,
                            |s| s.prefs.appearance = Appearance::Auto,
                            cx,
                        ))
                        .child(pick(
                            "a-light",
                            "Light",
                            p.appearance == Appearance::Light,
                            |s| s.prefs.appearance = Appearance::Light,
                            cx,
                        ))
                        .child(pick(
                            "a-dark",
                            "Dark",
                            p.appearance == Appearance::Dark,
                            |s| s.prefs.appearance = Appearance::Dark,
                            cx,
                        )),
                ))
                .child(option(
                    "Density",
                    "Row height in lists and tables.",
                    segments()
                        .child(pick(
                            "d-roomy",
                            "Comfortable",
                            p.roomy,
                            |s| s.prefs.roomy = true,
                            cx,
                        ))
                        .child(pick(
                            "d-compact",
                            "Compact",
                            !p.roomy,
                            |s| s.prefs.roomy = false,
                            cx,
                        )),
                ))
        };
        let layout = |this: &Self, cx: &mut Context<Self>| {
            col().child(title("Layout")).child(option(
                "Sidebar",
                "Shows the names of the pages. Off, only their icons stay.",
                this.switch("sidebar", p.sidebar, |s, v| s.prefs.sidebar = v, cx),
            ))
        };
        let sources = |this: &Self, cx: &mut Context<Self>| {
            let root = this.root.as_ref().map_or("not selected".into(), |r| {
                let home = std::env::var("HOME").unwrap_or_default();
                let path = r.display().to_string();
                path.strip_prefix(&home)
                    .filter(|_| !home.is_empty())
                    .map(|x| format!("~{x}"))
                    .unwrap_or(path)
            });
            let github = match &this.data.issues {
                Some(Ok(i)) => format!("Read-only comparison. Last read {}.", age(i.at)),
                Some(Err(e)) => format!("Unavailable: {e}"),
                None => {
                    "Read-only comparison through the GitHub CLI, on the Roadmap and Tasks pages."
                        .into()
                }
            };
            let live = this.data.live().count();
            let (color, text) = if live > 0 {
                (t().green, format!("{live} live"))
            } else {
                (t().muted, "idle".into())
            };
            col()
                .child(title("Data sources"))
                .child(option("Repository", root, button("repository", "Change…", Look::Plain).on_click(cx.listener(|this, _, _, cx| this.choose_repository(cx)))))
                .child(option("GitHub issues", github, this.switch("github", p.github, |s, v| s.prefs.github = v, cx)))
                .child(option("Runtime", "Studio observes sessions and never starts one on its own.", row().gap(px(6.)).child(dot(color, 6.)).child(mono(text).text_color(color))))
                .child(option("Keep session records", "Sessions opened here keep their journal and logs for the Runtime, QGK and Performance pages.", this.switch("record", p.record, |s, v| s.prefs.record = v, cx)))
        };
        let budget = |this: &Self| {
            let feeds = this.feeds();
            col()
                .child(title("Resource budget"))
                .child(body("A page acquires its collectors when it opens and releases them when it closes. Files wake them. A timer runs only while a live session is on screen, or on this page, which measures Studio itself."))
                .child(label("Acquired for this page").pt(px(14.)).pb(px(4.)))
                .children(feeds.iter().map(|f| {
                    let at = this.data.loaded.get(f).map_or("waiting".into(), |at| format!("read {}", format::time(*at)));
                    row().h(px(26.)).border_b_1().border_color(t().line).child(grow().child(f.name())).child(mono(if *f == Feed::Own { "every 2 s".into() } else { at }).text_color(t().muted))
                }))
        };
        let notes = |this: &Self, cx: &mut Context<Self>| {
            col()
                .child(title("Notifications"))
                .child(option(
                    "Test batches",
                    "When a batch that was running ends.",
                    this.switch(
                        "n-tests",
                        p.notify_tests,
                        |s, v| s.prefs.notify_tests = v,
                        cx,
                    ),
                ))
                .child(option(
                    "Sessions",
                    "When an app closes or its session is interrupted.",
                    this.switch(
                        "n-sessions",
                        p.notify_sessions,
                        |s, v| s.prefs.notify_sessions = v,
                        cx,
                    ),
                ))
                .child(
                    small(
                        "They stay in this window. Requests made here always report their result.",
                    )
                    .pt(px(10.)),
                )
        };
        let safety = |this: &Self, cx: &mut Context<Self>| {
            col()
                .child(title("Safety"))
                .child(option("Confirm test runs", "Asks before the executor opens sessions or repeats cases.", this.switch("confirm", p.confirm, |s, v| s.prefs.confirm = v, cx)))
                .child(option("Uninstall, reset and delete", "Not offered until the runtime has a contract for them (AET-163). They will always ask first.", mono("unavailable").text_color(t().sub)))
        };
        let keys = || {
            col()
                .child(title("Shortcuts"))
                .children(shortcuts.iter().map(|(a, b)| {
                    row()
                        .h(px(32.))
                        .border_b_1()
                        .border_color(t().line)
                        .child(grow().child(*a))
                        .child(mono(*b).text_size(px(12.)).text_color(t().muted))
                }))
        };
        let main = match here {
            0 => col()
                .gap(px(40.))
                .child(general(cx))
                .child(sources(self, cx))
                .child(safety(self, cx)),
            1 => layout(self, cx),
            2 => sources(self, cx),
            3 => budget(self),
            4 => notes(self, cx),
            5 => keys(),
            6 => safety(self, cx),
            _ => col()
                .child(title("About"))
                .child(pair("Studio", release::label(release::CURRENT), 120.))
                .child(pair("Aether", self.data.build.installed.clone().unwrap_or("open Overview to read it".into()), 120.))
                .child(pair("Interface", "GPUI 0.3 · Metal", 120.))
                .child(pair("Fonts", "Geist, JetBrains Mono (OFL 1.1)", 120.))
                .child(pair("Icons", "Font Awesome Free 6.7.2 (CC BY 4.0)", 120.))
                .child(body("Studio is an administrative interface. It has no authority over the runtime, and quitting it stops nothing.").pt(px(12.))),
        };
        let own = &self.data.own;
        let fact = |k: &str, v: String, color| {
            row()
                .h(px(24.))
                .font_family(MONO)
                .text_size(px(12.))
                .child(grow().child(k.to_string()))
                .child(div().text_color(color).child(v))
        };
        let feeds = self.feeds().len();
        let side = col()
            .child(label("Resource budget").pb(px(6.)))
            .child(body("Collectors start when a page opens and stop when it closes. Quitting Studio frees everything and never touches the runtime.").text_size(px(12.)).line_height(px(19.)))
            .child(label("Active now · Settings").pt(px(20.)).pb(px(4.)))
            .child(fact("Collectors", feeds.to_string(), t().text))
            .child(fact("Files watched", self.data.watched.to_string(), t().text))
            .child(fact("Studio memory", format::bytes(own.memory), t().text))
            .child(fact("CPU", format!("{:.1}%", own.cpu), t().text))
            .child(fact("Wakeups / s", format!("{:.0}", own.wakeups), t().text))
            .child(fact("Threads", own.threads.to_string(), t().text))
            .child(label("Sampling").pt(px(20.)).pb(px(6.)))
            .child(mono("Event-driven · 1 s with a live session, paused when hidden").text_size(px(12.)).line_height(px(18.)).text_color(t().muted))
            .child(label("Shortcuts").pt(px(20.)).pb(px(4.)))
            .children(shortcuts.iter().take(3).map(|(a, b)| fact(a, b.to_string(), t().muted)));
        if narrow {
            return col()
                .gap(px(24.))
                .child(div().flex().flex_wrap().child(nav))
                .child(main)
                .child(side)
                .into_any_element();
        }
        div()
            .flex()
            .gap(px(32.))
            .child(div().flex_none().w(px(164.)).child(nav))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pl(px(32.))
                    .border_l_1()
                    .border_color(t().line)
                    .child(main),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(262.))
                    .pl(px(32.))
                    .border_l_1()
                    .border_color(t().line)
                    .child(side),
            )
            .into_any_element()
    }
}
