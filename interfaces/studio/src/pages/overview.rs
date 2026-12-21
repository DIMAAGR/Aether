use super::{age, regime_tag, running, when};
use crate::{
    collect::Page,
    studio::{Studio, now},
    theme::t,
    ui::*,
};
use aether_admin::{
    bench,
    board::{Detail, Stage},
    faults::Kind,
    format, history,
    records::{self, Tone},
    sessions::Regime,
};
use gpui::{AnyElement, Context, Div, SharedString, div, prelude::*, px};

/// Title with the link that leads to the full page.
pub fn heading(title: &str, note: &str) -> Div {
    row()
        .gap(px(6.))
        .h(px(24.))
        .child(strong(title.to_string(), 13.))
        .when(!note.is_empty(), |d| {
            d.child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(t().sub)
                    .child(format!("· {note}")),
            )
        })
        .child(grow())
}

impl Studio {
    fn to(
        &self,
        id: &'static str,
        text: &'static str,
        page: Page,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        link(id, text).on_click(cx.listener(move |this, _, _, cx| this.go(page, cx)))
    }

    pub fn overview(&mut self, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let developer = self.prefs.developer;
        let d = &self.data;
        let b = &d.build;
        let plural = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
        let source = if b.installed.is_none() {
            (
                "",
                "aether is not built in this checkout".to_string(),
                t().amber,
            )
        } else if b.ahead > 0 {
            (
                "source is ",
                format!("{} ahead", plural(b.ahead, "commit")),
                t().amber,
            )
        } else if b.modified > 0 {
            (
                "source has ",
                format!("{} modified", plural(b.modified, "file")),
                t().amber,
            )
        } else {
            ("", "source matches".into(), t().muted)
        };
        let (version, build) = b
            .installed_parts()
            .unwrap_or(("not built".into(), String::new()));
        let live: Vec<_> = d.live().collect();
        let newest = live.iter().map(|s| s.started).min();
        let (cpu, memory) = d.usage.values().fold((0f32, 0u64), |a, l| {
            (a.0 + l.now().unwrap_or(0.), a.1 + l.footprint())
        });
        let installed = d.apps.iter().filter(|a| a.installation.is_some()).count();
        let waiting = d.apps.iter().filter(|a| a.pending).count();

        let caption = |text: &'static str| small(text);
        let top = div()
            .flex()
            .flex_wrap()
            .gap(px(40.))
            .child(
                col()
                    .gap(px(4.))
                    .child(caption("Build in this checkout"))
                    .child(
                        row()
                            .items_end()
                            .gap(px(6.))
                            .child(strong(format!("Aether {version}"), 18.))
                            .when(!build.is_empty(), |d| {
                                d.child(
                                    mono(format!("build {build}"))
                                        .under(18., 12.)
                                        .text_size(px(12.))
                                        .text_color(t().muted),
                                )
                            }),
                    )
                    .child(
                        row()
                            .font_family(crate::theme::MONO)
                            .text_size(px(11.))
                            .text_color(t().muted)
                            .child(format!("{} · {} · {}", b.revision, b.branch, source.0))
                            .child(div().text_color(source.2).child(source.1)),
                    ),
            )
            .child(div().w(px(1.)).h(px(44.)).mt(px(12.)).bg(t().line))
            .child(
                col()
                    .gap(px(4.))
                    .child(caption("Runtime"))
                    .child(
                        row()
                            .gap(px(8.))
                            .child(dot(if live.is_empty() { t().sub } else { t().green }, 8.))
                            .child(strong(
                                if live.is_empty() { "Idle" } else { "Running" },
                                18.,
                            ))
                            .when_some(newest, |d, at| {
                                d.child(
                                    mono(format!("up {}", format::clock(now().saturating_sub(at))))
                                        .text_size(px(12.))
                                        .text_color(t().muted),
                                )
                            }),
                    )
                    .child(mono("closing Studio stops nothing").text_color(t().muted)),
            );
        let count = |name: &str, value: String, unit: String| {
            col()
                .min_w(px(68.))
                .gap(px(4.))
                .child(small(name.to_string()))
                .child(
                    row()
                        .items_end()
                        .gap(px(4.))
                        .child(strong(value, 18.))
                        .when(!unit.is_empty(), |d| {
                            d.child(
                                div()
                                    .whitespace_nowrap()
                                    .under(18., 12.)
                                    .text_size(px(12.))
                                    .text_color(t().muted)
                                    .child(unit),
                            )
                        }),
                )
        };
        let used = format::bytes(memory);
        let (amount, unit) = used.split_once(' ').unwrap_or((&used, ""));
        let counts = div()
            .flex()
            .flex_wrap()
            .gap(px(16.))
            .child(count(
                "Installed",
                if d.apps.is_empty() {
                    "—".into()
                } else {
                    installed.to_string()
                },
                if d.unlisted {
                    "from files only".into()
                } else if waiting > 0 {
                    format!("{waiting} pending")
                } else {
                    String::new()
                },
            ))
            .child(count(
                "Running",
                live.iter()
                    .filter(|s| !s.package.is_empty())
                    .count()
                    .to_string(),
                String::new(),
            ))
            .child(count("Sessions", live.len().to_string(), String::new()))
            .child(if live.is_empty() {
                count("Physical memory", "—".into(), "nothing running".into())
            } else {
                count(
                    "Physical memory",
                    amount.into(),
                    format!("{unit} · {cpu:.0}% CPU"),
                )
            });
        let (left, right) = if developer {
            (
                col()
                    .gap(px(40.))
                    .child(self.launch_card(cx))
                    .child(self.failure_card(cx))
                    .child(self.last_batch(cx))
                    .child(self.regressions(cx))
                    .into_any_element(),
                col()
                    .gap(px(40.))
                    .child(self.milestone(cx))
                    .child(self.in_progress(cx))
                    .child(self.evolution_card(cx))
                    .child(self.activity(cx))
                    .into_any_element(),
            )
        } else {
            (
                col().gap(px(40.)).child(self.shelf(cx)).into_any_element(),
                col()
                    .gap(px(40.))
                    .child(self.activity(cx))
                    .into_any_element(),
            )
        };
        let columns = if narrow {
            col().gap(px(40.)).child(left).child(right)
        } else {
            div()
                .flex()
                .gap(px(40.))
                .child(div().flex_1().min_w_0().child(left))
                .child(div().flex_none().w(gpui::relative(0.396)).child(right))
        };
        col()
            .child(
                row()
                    .items_start()
                    .flex_wrap()
                    .justify_between()
                    .gap(px(24.))
                    .child(top)
                    .child(counts),
            )
            .child(columns.pt(px(32.)))
            .child(rule().mt(px(48.)))
            .child(
                row()
                    .pt(px(16.))
                    .justify_between()
                    .flex_wrap()
                    .font_family(crate::theme::MONO)
                    .text_size(px(11.))
                    .text_color(t().sub)
                    .child(
                        "Every value comes from a file in this checkout or from a process it names",
                    )
                    .child("⌘K command palette · ⌘1–9 pages · ⌘\\ sidebar"),
            )
            .into_any_element()
    }

    fn last_batch(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let b = &self.data.batch;
        let head = row()
            .child(heading("Last test batch", "").flex_1())
            .child(self.to("tests", "Tests", Page::Tests, cx));
        if b.name.is_empty() {
            return col().child(head).child(empty(
                "No batch recorded",
                "Run a test group on the Tests page or with aether test.",
            ));
        }
        let total = b.cases.len().max(1) as f32;
        let part = |s: &str| (b.count(s) as f32 / total, tone(s));
        let state = match b.exit {
            _ if b.running => "running".to_string(),
            Some(0) => format!("finished in {}", format::seconds(b.elapsed)),
            Some(code) => format!("ended with exit {code}"),
            None => "no exit recorded".into(),
        };
        let legend = ["APPROVED", "FAILED", "RUNNING", "PENDING", "BLOCKED"].map(|s| {
            row()
                .gap(px(6.))
                .child(dot(tone(s), 6.))
                .child(mono(format!("{s} {}", b.count(s))))
        });
        let mut list: Vec<_> = b
            .cases
            .iter()
            .filter(|c| matches!(c.status.as_str(), "FAILED" | "BLOCKED"))
            .collect();
        list.sort_by_key(|c| c.status != "FAILED");
        let rows = list.iter().take(4).enumerate().map(|(i, c)| {
            let name = c.name.clone();
            let h = &self.data.history;
            let note = if c.status == "BLOCKED" {
                (c.reason.clone(), t().amber)
            } else if let Some((bad, all)) = h.flaky(&c.name, &c.contract) {
                (format!("flaky · {bad} of {all}"), t().amber)
            } else if h
                .comparable(&c.name, &c.contract)
                .get(1)
                .is_some_and(|e| e.status == "APPROVED")
            {
                ("new regression".into(), t().red)
            } else {
                ("failed".into(), t().red)
            };
            row()
                .named(("failed", i))
                .h(tall(36.))
                .gap(px(12.))
                .border_b_1()
                .border_color(t().line)
                .cursor_pointer()
                .child(dot(tone(&c.status), 6.))
                .child(
                    grow()
                        .truncate()
                        .font_family(crate::theme::MONO)
                        .child(c.name.clone()),
                )
                .child(div().text_color(t().muted).child(if c.seconds > 0. {
                    format::seconds(c.seconds)
                } else {
                    "—".into()
                }))
                .child(
                    div()
                        .max_w(px(260.))
                        .truncate()
                        .text_size(px(11.))
                        .text_color(note.1)
                        .child(note.0),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.view.batch = None;
                    this.view.case = Some(name.clone());
                    this.go(Page::Tests, cx);
                }))
        });
        col()
            .child(head)
            .child(
                row()
                    .items_end()
                    .gap(px(6.))
                    .pt(px(10.))
                    .child(strong(b.settled().to_string(), 24.))
                    .child(div().text_size(px(16.)).under(24., 16.).text_color(t().muted).child(format!("/ {}", b.cases.len())))
                    .child(
                        mono(format!("batch {} · started {} · {state}", history::short(&b.name), when(b.started)))
                            .pl(px(6.))
                            .under(24., 11.)
                            .truncate()
                            .text_color(t().muted),
                    ),
            )
            .child(div().pt(px(12.)).child(bar(&[part("APPROVED"), part("FAILED"), part("BLOCKED"), part("RUNNING")], 8.)))
            .child(row().flex_wrap().gap(px(22.)).pt(px(12.)).children(legend))
            .child(col().pt(px(20.)).children(rows))
            .child(small(if list.len() > 4 {
                format!("{} more on the Tests page. Earlier failures stay in history when a retry is approved.", list.len() - 4)
            } else {
                "Earlier failures stay in history when a retry is approved.".into()
            }).pt(px(12.)))
    }

    /// Newest launch measurements, one line per regime.
    fn launch_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let groups = bench::groups(&self.data.reports);
        let head = row()
            .child(
                heading("Launch", "CLI to Metal, newest samples")
                    .flex_1()
                    .min_w_0(),
            )
            .child(self.to("benchmarks", "Benchmarks", Page::Benchmarks, cx));
        let app = groups
            .first()
            .map(|g| g.key.app.clone())
            .unwrap_or_default();
        let rows: Vec<_> = Regime::ALL
            .iter()
            .filter_map(|r| {
                groups.iter().find(|g| {
                    g.key.app == app && g.key.regime == Some(*r) && !g.launches.is_empty()
                })
            })
            .filter_map(|g| Some((g, g.startup()?)))
            .collect();
        if rows.is_empty() {
            return col().child(head).child(
                body(if groups.is_empty() {
                    "No launch is measured in this checkout. Benchmarks can measure one, or import the output of aether run --bench."
                } else {
                    "Every recorded sample was refused. Benchmarks lists the reasons."
                })
                .pt(px(8.)),
            );
        }
        let top = rows.iter().map(|r| r.1.median).fold(0., f64::max);
        col()
            .child(head)
            .child(small(format!(
                "{} · median, n and build of each regime",
                aether_admin::sessions::app_name(&app)
            )))
            .children(rows.into_iter().map(|(g, s)| {
                row()
                    .h(px(40.))
                    .gap(px(14.))
                    .border_b_1()
                    .border_color(t().line)
                    .child(
                        div()
                            .flex_none()
                            .w(px(112.))
                            .child(regime_tag(g.key.regime)),
                    )
                    .child(grow().child(progress(
                        (s.median / top) as f32,
                        g.key.regime.map_or(t().cyan, super::regime),
                        8.,
                    )))
                    .child(
                        strong(format!("{:.0} ms", s.median), 15.)
                            .flex_none()
                            .w(px(84.))
                            .text_right(),
                    )
                    .child(
                        mono(format!(
                            "n {} · {}",
                            s.n,
                            g.key
                                .build()
                                .map_or("build unknown".into(), |b| format!("build {b}"))
                        ))
                        .flex_none()
                        .text_color(t().muted),
                    )
            }))
    }

    /// Fatal causes of the recent sessions, the most repeated first.
    fn failure_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let list: Vec<_> = self
            .data
            .faults
            .iter()
            .filter(|g| matches!(g.kind, Kind::Fatal | Kind::Supervision))
            .collect();
        let n = self.data.sessions.len();
        col()
            .child(
                row()
                    .child(
                        heading(
                            "Failures",
                            &format!("last {}", super::diagnostics::plural(n, "session")),
                        )
                        .flex_1()
                        .min_w_0(),
                    )
                    .child(self.to("diagnostics", "Diagnostics", Page::Diagnostics, cx)),
            )
            .when(list.is_empty(), |d| {
                d.child(body("No fatal line in the logs that were kept.").pt(px(8.)))
            })
            .children(list.iter().take(4).enumerate().map(|(i, g)| {
                let key = g.signature.clone();
                row()
                    .named(("overview-fault", i))
                    .h(tall(40.))
                    .gap(px(12.))
                    .border_b_1()
                    .border_color(t().line)
                    .cursor_pointer()
                    .child(dot(super::diagnostics::tint(g.kind), 6.))
                    .child(grow().truncate().child(super::diagnostics::title(g)))
                    .child(
                        mono(super::diagnostics::plural(g.hits.len(), "session"))
                            .flex_none()
                            .text_color(t().muted),
                    )
                    .child(
                        mono(when(g.last().at))
                            .flex_none()
                            .w(px(64.))
                            .text_right()
                            .text_color(t().sub),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.view.fault = Some(key.clone());
                        this.go(Page::Diagnostics, cx);
                    }))
            }))
            .when(list.len() > 4, |d| {
                d.child(small(format!("{} more causes", list.len() - 4)).pt(px(8.)))
            })
    }

    fn evolution_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        col()
            .child(
                row()
                    .child(
                        heading("Evolution", "subtasks closed in each build")
                            .flex_1()
                            .min_w_0(),
                    )
                    .child(self.to("releases", "Releases", Page::Releases, cx)),
            )
            .child(
                div()
                    .pt(px(12.))
                    .child(self.closed_per_build("overview-builds", 30, 64.)),
            )
    }

    fn regressions(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let h = &self.data.history;
        let mut found: Vec<(String, String, String, String, bool)> = Vec::new();
        for (case, list) in &h.cases {
            let Some(now) = list.first() else { continue };
            let same: Vec<_> = list
                .iter()
                .skip(1)
                .filter(|e| e.contract == now.contract)
                .collect();
            let Some(before) = same.iter().find(|e| e.status == "APPROVED") else {
                continue;
            };
            if now.status == "FAILED" {
                found.push((
                    case.clone(),
                    format!("batch {}", history::short(&now.batch)),
                    "failed".into(),
                    format!("approved in {}", history::short(&before.batch)),
                    true,
                ));
            } else if now.status == "APPROVED"
                && before.seconds > 1.
                && now.seconds > before.seconds * 1.25
            {
                found.push((
                    case.clone(),
                    format!("batch {}", history::short(&now.batch)),
                    format!("{:+.1} s", now.seconds - before.seconds),
                    format!(
                        "{} vs {}",
                        format::seconds(now.seconds),
                        format::seconds(before.seconds)
                    ),
                    false,
                ));
            }
        }
        found.sort_by(|a, b| b.4.cmp(&a.4).then(a.0.cmp(&b.0)));
        col()
            .child(
                row()
                    .child(heading("Relevant regressions", "").flex_1())
                    .child(link("compare", "Compare batches").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.view.compare = this.data.batches.get(1).cloned();
                            this.go(Page::Tests, cx);
                        },
                    ))),
            )
            .when(found.is_empty(), |d| {
                d.child(
                    body("No case got worse than its previous run of the same contract.")
                        .pt(px(10.)),
                )
            })
            .child(
                col()
                    .pt(px(8.))
                    .children(found.into_iter().take(4).enumerate().map(
                        |(i, (case, batch, delta, detail, hard))| {
                            let name = case.clone();
                            row()
                                .named(("regression", i))
                                .h(tall(40.))
                                .gap(px(12.))
                                .border_b_1()
                                .border_color(t().line)
                                .cursor_pointer()
                                .child(div().min_w_0().truncate().child(case))
                                .child(grow().child(
                                    mono(format!("· {batch}")).truncate().text_color(t().sub),
                                ))
                                .child(mono(delta).text_size(px(13.)).text_color(if hard {
                                    t().red
                                } else {
                                    t().amber
                                }))
                                .child(mono(detail).text_color(t().muted))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.view.case = Some(name.clone());
                                    this.go(Page::Tests, cx);
                                }))
                        },
                    )),
            )
    }

    fn milestone(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let b = &self.data.board;
        let head = row()
            .child(heading("Milestone", "").flex_1())
            .child(self.to("roadmap", "Roadmap", Page::Roadmap, cx));
        let Some(m) = b.current() else {
            return col().child(head).child(empty(
                "No current milestone",
                "MARCOS.md names the current one.",
            ));
        };
        let (done, all) = b.progress(m);
        let mut tasks: Vec<_> = m.tasks.iter().filter_map(|id| b.task(id)).collect();
        tasks.sort_by_key(|t| match t.stage {
            Stage::Done => 0,
            Stage::Active => 1,
            Stage::Blocked => 2,
            _ => 3,
        });
        col()
            .child(head)
            .child(
                row()
                    .items_end()
                    .gap(px(8.))
                    .pt(px(8.))
                    .child(strong(m.code.clone(), 18.).flex_none())
                    .child(
                        grow()
                            .truncate()
                            .text_size(px(14.))
                            .under(18., 14.)
                            .text_color(t().muted)
                            .child(m.title.clone()),
                    )
                    .child(mono("underway").under(18., 11.).text_color(t().cyan)),
            )
            .child(
                row()
                    .gap(px(12.))
                    .pt(px(14.))
                    .child(grow().child(progress(done as f32 / all.max(1) as f32, t().cyan, 6.)))
                    .child(mono(format!("{done} / {all} tasks")).text_color(t().muted)),
            )
            .children({
                let mut sum = Detail::default();
                for x in &tasks {
                    if let Some(d) = self.data.details.get(&x.id) {
                        sum.items.extend(d.items.iter().cloned());
                    }
                }
                (sum.tally(None).total() > 0).then(|| {
                    col()
                        .pt(px(14.))
                        .child(small("Subtasks of the open tasks").pb(px(2.)))
                        .children(super::tasks::claims(&sum))
                })
            })
            .child(
                col().pt(px(16.)).children(
                    tasks
                        .iter()
                        .filter(|x| x.stage == Stage::Blocked)
                        .take(3)
                        .map(|task| {
                            let (name, color, text) = mark(task.stage);
                            row()
                                .h(px(24.))
                                .gap(px(10.))
                                .child(icon(name, 11., color))
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_color(text)
                                        .child(task.label().to_string()),
                                )
                        }),
                ),
            )
    }

    fn in_progress(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let b = &self.data.board;
        let mut tasks: Vec<_> = b
            .tasks
            .iter()
            .filter(|t| t.stage == Stage::Active)
            .collect();
        let seen = |id: &str| {
            self.data
                .agents
                .iter()
                .find(|p| p.task == id && !p.finished)
        };
        // The task somebody worked on last comes first, by note or by commit.
        let commit = |id: &str| {
            self.data
                .commits
                .iter()
                .find(|c| c.subject.contains(id))
                .map_or(0, |c| c.at)
        };
        tasks
            .sort_by_key(|t| std::cmp::Reverse(seen(&t.id).map_or(0, |p| p.at).max(commit(&t.id))));
        col()
            .child(
                row()
                    .child(heading("In progress", "").flex_1())
                    .child(self.to("tasks", "Tasks", Page::Tasks, cx)),
            )
            .when(tasks.is_empty(), |d| {
                d.child(body("No task is marked as in progress.").pt(px(8.)))
            })
            .child(
                col()
                    .pt(px(8.))
                    .children(tasks.into_iter().take(6).map(|task| {
                        let id = task.id.clone();
                        let detail = self.data.details.get(&task.id);
                        let counts = detail.map(|d| d.tally(None)).filter(|x| x.total() > 0);
                        let worked = commit(&task.id);
                        let who = match seen(&task.id) {
                            Some(p) if p.at >= worked => format!("{} · {}", p.agent, age(p.at)),
                            _ if worked > 0 => format!("commit {}", age(worked)),
                            _ => "no recent commit".to_string(),
                        };
                        col()
                            .named(SharedString::from(format!("active-{}", task.id)))
                            .py(px(9.))
                            .gap(px(7.))
                            .border_b_1()
                            .border_color(t().line)
                            .cursor_pointer()
                            .child(
                                row()
                                    .gap(px(12.))
                                    .child(
                                        mono(task.id.clone())
                                            .flex_none()
                                            .text_size(px(12.5))
                                            .text_color(t().cyan),
                                    )
                                    .child(grow().truncate().child(task.label().to_string()))
                                    .child(mono(who).flex_none().text_color(t().muted)),
                            )
                            .when_some(counts, |d, x| {
                                d.child(
                                    row()
                                        .gap(px(12.))
                                        .child(grow().child(tally(x, 4.)))
                                        .child(mono(counted(x)).flex_none().text_color(t().muted)),
                                )
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.view.task = Some(id.clone());
                                this.go(Page::Tasks, cx);
                            }))
                    })),
            )
    }

    fn activity(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.data;
        let developer = self.prefs.developer;
        let batches: &[_] = if developer { &d.history.batches } else { &[] };
        let commits: &[_] = if developer { &d.commits } else { &[] };
        let agents: &[_] = if developer { &d.agents } else { &[] };
        // Sessions of the laboratory have no app and say nothing to a user.
        let sessions = d
            .sessions
            .iter()
            .filter(|s| developer || !s.package.is_empty());
        let all = records::recent(batches, sessions, commits, agents);
        let mut day = String::new();
        let mut rows: Vec<AnyElement> = Vec::new();
        for a in all.into_iter().take(if developer { 7 } else { 12 }) {
            let date = format::date(a.at);
            if date != day {
                let name = if date == format::date(now()) {
                    "Today".into()
                } else {
                    date.clone()
                };
                rows.push(
                    small(name)
                        .pt(px(if day.is_empty() { 0. } else { 8. }))
                        .pb(px(8.))
                        .into_any_element(),
                );
                day = date;
            }
            let color = match a.tone {
                Tone::Good => t().green,
                Tone::Bad => t().red,
                Tone::Active => t().cyan,
                Tone::Neutral => t().sub,
            };
            rows.push(
                div()
                    .flex()
                    .gap(px(16.))
                    .child(
                        col()
                            .flex_none()
                            .w(px(8.))
                            .items_center()
                            .child(div().pt(px(6.)).child(dot(color, 8.)))
                            .child(div().flex_1().w(px(1.)).bg(t().line)),
                    )
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .pb(px(12.))
                            .child(
                                row()
                                    .gap(px(6.))
                                    .child(div().min_w_0().truncate().child(a.title))
                                    .child(
                                        mono(format!("· {}", &format::time(a.at)[..5]))
                                            .flex_none()
                                            .text_color(t().sub),
                                    ),
                            )
                            .child(small(a.detail)),
                    )
                    .into_any_element(),
            );
        }
        col()
            .child(
                row()
                    .child(heading("Recent activity", "").flex_1())
                    .when(developer, |d| {
                        d.child(self.to("logs", "Logs", Page::Logs, cx))
                    }),
            )
            .when(rows.is_empty(), |d| {
                d.child(body("Nothing recorded yet.").pt(px(8.)))
            })
            .child(col().pt(px(8.)).children(rows))
    }

    /// User mode: what can be opened now.
    fn shelf(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.data;
        let ready: Vec<_> = d.apps.iter().filter(|a| a.installation.is_some()).collect();
        col()
            .child(row().child(heading("Your apps", "").flex_1()).child(self.to("apps", "Applications", Page::Applications, cx)))
            .when(ready.is_empty(), |d| {
                d.child(empty("No app installed", "Drop an APK on this window to inspect it. Only apps admitted by the current profile can be installed."))
            })
            .child(col().pt(px(8.)).children(ready.into_iter().map(|a| {
                let live = d.live().find(|s| s.package == a.package);
                let (package, session) = (a.package.clone(), live.map(|s| s.id.clone()));
                row()
                    .h(px(64.))
                    .gap(px(14.))
                    .border_b_1()
                    .border_color(t().line)
                    .child(tile(&a.name, 40.))
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .child(strong(a.name.clone(), 14.))
                            .child(small(match live {
                                Some(s) => running(s).1.to_string(),
                                None => a.last(&d.sessions).map_or("never opened".into(), |s| format!("last opened {}", age(s.started))),
                            })),
                    )
                    .child(button(SharedString::from(format!("open-{}", a.package)), if live.is_some() { "Show window" } else { "Open" }, if live.is_some() { Look::Plain } else { Look::Primary }).on_click(
                        cx.listener(move |this, _, _, cx| match &session {
                            Some(id) => this.show_window(&id.clone(), cx),
                            None => this.open_app(&package, cx),
                        }),
                    ))
            })))
            .when(d.live().next().is_some(), |el| {
                el.child(
                    col().pt(px(32.)).child(heading("Running now", "")).children(d.live().map(|s| {
                        let (color, text) = running(s);
                        row()
                            .h(px(36.))
                            .gap(px(8.))
                            .child(dot(color, 7.))
                            .child(grow().child(s.app()))
                            .child(div().text_color(color).child(text))
                            .child(mono(format::clock(now().saturating_sub(s.started))).text_color(t().muted))
                    })),
                )
            })
    }
}

/// Icon, icon color and text color of a task stage.
pub fn mark(stage: Stage) -> (&'static str, gpui::Hsla, gpui::Hsla) {
    match stage {
        Stage::Done => ("check", t().green, t().text),
        Stage::Active => ("circle-notch", t().cyan, t().text),
        Stage::Blocked => ("xmark", t().red, t().text),
        _ => ("circle-outline", t().sub, t().sub),
    }
}
