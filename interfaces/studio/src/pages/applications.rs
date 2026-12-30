use super::{age, choice, running, short, verdict};
use crate::{
    collect::Page,
    studio::{Studio, now},
    theme::{MONO, t},
    ui::*,
};
use aether_admin::{
    catalog::{App, Outcome},
    format,
};
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};

const SORTS: [&str; 3] = ["Last run", "Name", "Compatibility"];
pub const NO_STOP: &str = "A session ends when its own window closes. The runtime has no request to stop it from outside yet (AET-164).";
pub const NO_REMOVE: &str = "The aether command can install an app but has no uninstall or reset yet (AET-163). Studio never deletes an environment by itself.";

impl Studio {
    pub fn listed(&self, cx: &Context<Self>) -> Vec<App> {
        let d = &self.data;
        let needle = self.inputs.apps.read(cx).text().to_lowercase();
        let live = |a: &App| {
            d.live()
                .any(|s| s.package == a.package && !a.package.is_empty())
        };
        let mut list: Vec<App> = d
            .apps
            .iter()
            .filter(|a| match self.view.app_tab {
                1 => live(a),
                2 => a.installation.is_some(),
                3 => a.installation.is_none() && a.inspected,
                _ => true,
            })
            .filter(|a| {
                needle.is_empty()
                    || format!("{} {}", a.name, a.package)
                        .to_lowercase()
                        .contains(&needle)
            })
            .cloned()
            .collect();
        match self.view.app_sort {
            0 => list.sort_by_cached_key(|a| {
                let last = if a.package.is_empty() {
                    0
                } else {
                    a.last(&d.sessions).map_or(0, |s| s.started)
                };
                std::cmp::Reverse((last, a.installation.is_some()))
            }),
            1 => list.sort_by_cached_key(|a| a.name.to_lowercase()),
            _ => list.sort_by_cached_key(|a| {
                (
                    a.verdict == aether_admin::catalog::Verdict::NotTested,
                    !a.own,
                    std::cmp::Reverse(a.passed()),
                )
            }),
        }
        list
    }

    fn app_key(a: &App) -> String {
        if a.package.is_empty() {
            a.name.clone()
        } else {
            a.package.clone()
        }
    }

    pub fn applications(&mut self, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let list = self.listed(cx);
        let d = &self.data;
        let selected = self
            .view
            .app
            .as_ref()
            .and_then(|k| d.apps.iter().find(|a| &Self::app_key(a) == k))
            .or_else(|| list.first())
            .cloned();
        let key = selected.as_ref().map(Self::app_key);
        let live = d.live().filter(|s| !s.package.is_empty()).count();
        let tabs = [
            format!("All {}", d.apps.len()),
            format!("Running {live}"),
            format!(
                "Installed {}",
                d.apps.iter().filter(|a| a.installation.is_some()).count()
            ),
            format!(
                "Inspected only {}",
                d.apps
                    .iter()
                    .filter(|a| a.installation.is_none() && a.inspected)
                    .count()
            ),
        ];
        let sort = self.view.app_sort;
        let grid = self.view.app_grid;
        let bar = row()
            .flex_wrap()
            .gap(px(8.))
            .child(field(&self.inputs.apps, 260.))
            .child(
                row()
                    .gap(px(4.))
                    .children(tabs.into_iter().enumerate().map(|(i, text)| {
                        filter(
                            SharedString::from(format!("tab-{i}")),
                            text,
                            self.view.app_tab == i,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.view.app_tab = i;
                            cx.notify();
                        }))
                    })),
            )
            .child(grow())
            .child(
                self.dropdown(
                    filter("sort", format!("Sort: {}", SORTS[sort]), false),
                    SORTS
                        .iter()
                        .enumerate()
                        .map(|(i, s)| choice(*s, i == sort, move |this, _| this.view.app_sort = i))
                        .collect(),
                    cx,
                ),
            )
            .child(
                segments()
                    .child(
                        segment("as-list", "", !grid)
                            .px(px(9.))
                            .child(icon("list", 12., t().text))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.view.app_grid = false;
                                cx.notify();
                            })),
                    )
                    .child(
                        segment("as-grid", "", grid)
                            .px(px(9.))
                            .child(icon("grip", 12., t().text))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.view.app_grid = true;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                marked("install", "plus", "Install APK", Look::Primary)
                    .on_click(cx.listener(|this, _, _, cx| this.choose_apk(cx))),
            );
        let main = col()
            .child(if list.is_empty() {
                empty(
                    "No application here",
                    "Change the filter, or drop an APK on this window.",
                )
                .into_any_element()
            } else if grid {
                self.app_grid(&list, key.as_deref(), cx)
            } else {
                self.app_table(&list, key.as_deref(), narrow, cx)
            })
            .child(
                row()
                    .mt(px(20.))
                    .h(px(80.))
                    .justify_center()
                    .gap(px(10.))
                    .rounded(px(8.))
                    .border_1()
                    .border_dashed()
                    .border_color(t().line)
                    .text_color(t().muted)
                    .child(icon("circle-question", 13., t().cyan))
                    .child("Drop an APK anywhere in this window to inspect it, then install"),
            )
            .child(
                small("“Inspected” means static analysis only. The app has not been run.")
                    .pt(px(12.)),
            );
        col()
            .child(bar)
            .when(self.data.unlisted, |d| {
                d.child(
                    notice("The aether command of this checkout does not list applications. Installed state comes from files alone, and opening or installing may be refused. A build without the keystore feature has this limit.")
                        .named("unlisted")
                        .pt(px(16.)),
                )
            })
            .child(div().pt(px(20.)).child(match selected {
                Some(a) => split(main, self.app_detail(&a, cx), 360., narrow).into_any_element(),
                None => main.into_any_element(),
            }))
            .into_any_element()
    }

    fn app_state(&self, a: &App) -> (gpui::Hsla, String, Option<String>) {
        let session = self
            .data
            .live()
            .find(|s| s.package == a.package && !a.package.is_empty());
        match session {
            Some(s) => {
                let (c, text) = running(s);
                (c, text.into(), Some(s.id.clone()))
            }
            None if a.installation.is_some() => (t().sub, "Stopped".into(), None),
            None => (t().muted, "—".into(), None),
        }
    }

    fn app_table(
        &self,
        list: &[App],
        key: Option<&str>,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let head = |text: &'static str, w: f32| label(text).flex_none().w(px(w)).truncate();
        let cell = |text: String, w: f32, color| {
            div()
                .flex_none()
                .w(px(w))
                .truncate()
                .font_family(MONO)
                .text_size(px(12.))
                .text_color(color)
                .child(text)
        };
        let wide = !narrow;
        col()
            .child(
                row()
                    .h(px(32.))
                    .px(px(12.))
                    .gap(px(14.))
                    .child(label("Application").flex_1().min_w(px(170.)))
                    .child(head("Version", 76.))
                    .child(head("Install", 66.))
                    .child(head("State", 80.))
                    .when(wide, |d| d.child(head("Resources", 110.)))
                    .child(head("Last run", 62.)),
            )
            .children(list.iter().enumerate().map(|(i, a)| {
                let k = Self::app_key(a);
                let on = key == Some(k.as_str());
                let (color, state, session) = self.app_state(a);
                let usage = session.as_ref().and_then(|s| self.data.usage.get(s));
                let last = a
                    .last(&self.data.sessions)
                    .filter(|_| !a.package.is_empty());
                row()
                    .named(("app", i))
                    .h(tall(48.))
                    .px(px(12.))
                    .gap(px(14.))
                    .rounded(px(4.))
                    .when(on, |d| d.bg(t().raised))
                    .cursor_pointer()
                    .child(
                        row()
                            .flex_1()
                            .min_w(px(170.))
                            .gap(px(12.))
                            .child(tile(&a.name, 32.))
                            .child(
                                col()
                                    .min_w_0()
                                    .flex_1()
                                    .child(
                                        div()
                                            .truncate()
                                            .line_height(px(17.))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .child(a.name.clone()),
                                    )
                                    .child(
                                        mono(if a.package.is_empty() {
                                            a.source.clone()
                                        } else {
                                            a.package.clone()
                                        })
                                        .line_height(px(14.))
                                        .text_size(px(10.5))
                                        .truncate()
                                        .text_color(t().sub),
                                    ),
                            ),
                    )
                    .child(cell(
                        if a.version.is_empty() {
                            "—".into()
                        } else {
                            a.version.clone()
                        },
                        76.,
                        t().muted,
                    ))
                    .child(
                        div()
                            .flex_none()
                            .w(px(66.))
                            .truncate()
                            .text_size(px(12.))
                            .text_color(if a.installation.is_some() {
                                t().text
                            } else {
                                t().muted
                            })
                            .child(if a.installation.is_some() {
                                "Installed"
                            } else if a.pending {
                                "Pending"
                            } else if a.inspected {
                                "Inspected"
                            } else {
                                "—"
                            }),
                    )
                    .child(
                        row()
                            .flex_none()
                            .w(px(80.))
                            .gap(px(5.))
                            .text_size(px(12.5))
                            .text_color(color)
                            .when(session.is_some(), |d| d.child(dot(color, 5.)))
                            .child(state),
                    )
                    .when(wide, |d| {
                        d.child(cell(
                            usage.map_or("—".into(), |u| match u.now() {
                                Some(cpu) => {
                                    format!("{} · {cpu:.0}%", format::bytes(u.footprint()))
                                }
                                None => format::bytes(u.footprint()),
                            }),
                            110.,
                            t().muted,
                        ))
                    })
                    .child(
                        div()
                            .flex_none()
                            .w(px(62.))
                            .truncate()
                            .text_size(px(12.5))
                            .text_color(if last.is_some() { t().muted } else { t().sub })
                            .child(last.map_or("never".into(), |s| age(s.started))),
                    )
                    .on_click(cx.listener(move |this, e: &gpui::ClickEvent, _, cx| {
                        this.view.app = Some(k.clone());
                        if e.click_count() == 2 {
                            this.launch_or_show(cx);
                        }
                        cx.notify();
                    }))
            }))
            .into_any_element()
    }

    /// Double click opens what is installed and shows what is running.
    fn launch_or_show(&mut self, cx: &mut Context<Self>) {
        let Some(a) = self
            .data
            .apps
            .iter()
            .find(|a| Some(&a.package) == self.view.app.as_ref())
            .cloned()
        else {
            return;
        };
        match self.app_state(&a).2 {
            Some(id) => self.show_window(&id, cx),
            None if a.installation.is_some() => self.open_app(&a.package, cx),
            None => (),
        }
    }

    fn app_grid(&self, list: &[App], key: Option<&str>, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_wrap()
            .gap(px(12.))
            .children(list.iter().enumerate().map(|(i, a)| {
                let k = Self::app_key(a);
                let on = key == Some(k.as_str());
                let (color, state, session) = self.app_state(a);
                col()
                    .named(("card", i))
                    .w(px(148.))
                    .p(px(14.))
                    .gap(px(8.))
                    .rounded(px(8.))
                    .bg(if on { t().raised } else { t().field })
                    .cursor_pointer()
                    .child(tile(&a.name, 44.))
                    .child(
                        div()
                            .truncate()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .child(a.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(if session.is_some() {
                                color
                            } else {
                                verdict(a.verdict)
                            })
                            .child(if session.is_some() {
                                state
                            } else {
                                a.verdict.name().into()
                            }),
                    )
                    .on_click(cx.listener(move |this, e: &gpui::ClickEvent, _, cx| {
                        this.view.app = Some(k.clone());
                        if e.click_count() == 2 {
                            this.launch_or_show(cx);
                        }
                        cx.notify();
                    }))
            }))
            .into_any_element()
    }

    fn app_detail(&self, a: &App, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.data;
        let (color, state, session) = self.app_state(a);
        let total = d
            .sessions
            .iter()
            .filter(|s| s.package == a.package && !a.package.is_empty())
            .count();
        let started = session
            .as_ref()
            .and_then(|id| d.session(id))
            .map(|s| s.started);
        let mut actions = row().flex_wrap().gap(px(8.));
        if let Some(id) = session.clone() {
            actions = actions
                .child(
                    button("window", "Open window", Look::Primary)
                        .on_click(cx.listener(move |this, _, _, cx| this.show_window(&id, cx))),
                )
                .child(unavailable("stop", "Stop", NO_STOP));
        } else if a.installation.is_some() {
            let package = a.package.clone();
            actions = actions.child(
                button("open", "Open", Look::Primary)
                    .on_click(cx.listener(move |this, _, _, cx| this.open_app(&package, cx))),
            );
        }
        if a.installation.is_some() {
            actions = actions.child(unavailable("uninstall", "Uninstall…", NO_REMOVE));
        }
        let package = a.package.clone();
        let text = if a.own {
            format!(
                "{} of {} scenarios have an approved case. {}",
                a.passed(),
                a.scenarios.len(),
                a.limitation
            )
        } else {
            a.limitation.clone()
        };
        col()
            .child(
                row().gap(px(12.)).child(tile(&a.name, 48.)).child(
                    col()
                        .min_w_0()
                        .child(strong(a.name.clone(), 16.))
                        .child(mono(a.package.clone()).truncate().text_color(t().sub)),
                ),
            )
            .child(actions.pt(px(16.)))
            .child(
                col()
                    .pt(px(20.))
                    .when(session.is_some(), |d| {
                        d.child(pair("State", state, 102.).text_color(color))
                    })
                    .when(!a.version.is_empty(), |d| {
                        d.child(pair("Version", a.version.clone(), 102.))
                    })
                    .when(!a.digest.is_empty(), |d| {
                        d.child(pair("APK hash", short(&a.digest), 102.))
                    })
                    .when(!a.abi.is_empty(), |d| {
                        d.child(pair("ABI", a.abi.clone(), 102.))
                    })
                    .when(!a.sdk.is_empty(), |d| {
                        d.child(pair("Android SDK", a.sdk.clone(), 102.))
                    })
                    .when_some(a.installation.as_ref(), |el, i| {
                        el.child(pair("Environment", "own · persistent", 102.))
                            .child(pair("Installed", super::when(i.at), 102.))
                    })
                    .child(pair("Source", a.source.clone(), 102.))
                    .when(total > 0, |el| {
                        el.child(pair(
                            "Sessions",
                            format!(
                                "{} active · {total} recorded",
                                usize::from(session.is_some())
                            ),
                            102.,
                        ))
                    })
                    .when_some(started, |el, at| {
                        el.child(pair(
                            "Uptime",
                            format::clock(now().saturating_sub(at)),
                            102.,
                        ))
                    }),
            )
            .child(label("Known compatibility").pt(px(20.)))
            .child(
                div()
                    .pt(px(8.))
                    .text_color(verdict(a.verdict))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child(a.verdict.name()),
            )
            .child(body(text).pt(px(4.)))
            .when(a.own, |el| {
                el.child(
                    link("evidence", "Open evidence")
                        .pt(px(6.))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.view.package = Some(package.clone());
                            this.go(Page::Compatibility, cx);
                        })),
                )
            })
            .when(!a.scenarios.is_empty(), |el| {
                el.child(label("Demonstrated scenarios").pt(px(24.)).pb(px(4.)))
                    .children(a.scenarios.iter().take(6).map(|s| {
                        let (c, text) = match s.outcome {
                            Outcome::Passed => (t().green, "approved"),
                            Outcome::Failed => (t().red, "failed"),
                            Outcome::Pending if s.case.is_empty() => (t().sub, "no case yet"),
                            Outcome::Pending => (t().amber, "pending"),
                        };
                        row()
                            .h(px(26.))
                            .gap(px(8.))
                            .child(grow().truncate().child(s.name))
                            .child(mono(text).text_color(c))
                    }))
            })
            .when(!a.permissions.is_empty(), |el| {
                el.child(
                    label(format!("Permissions requested · {}", a.permissions.len()))
                        .pt(px(24.))
                        .pb(px(6.)),
                )
                .child(div().flex().flex_wrap().gap(px(6.)).children(
                    a.permissions.iter().take(14).map(|p| {
                        mono(p.clone())
                            .max_w(px(300.))
                            .truncate()
                            .px(px(7.))
                            .py(px(2.))
                            .rounded(px(4.))
                            .bg(t().raised)
                            .text_size(px(10.))
                            .text_color(t().muted)
                    }),
                ))
            })
    }
}
