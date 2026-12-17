use super::{age, choice};
use crate::{
    collect::{Case, Scope},
    studio::Studio,
    theme::{MONO, t},
    ui::*,
};
use aether_admin::{actions, format, history};
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};
use std::collections::BTreeMap;

const STATES: [&str; 5] = ["APPROVED", "FAILED", "RUNNING", "BLOCKED", "PENDING"];

impl Studio {
    /// Cases after the text and status filters.
    pub fn cases(&self, cx: &Context<Self>) -> Vec<Case> {
        let needle = self.inputs.tests.read(cx).text().to_lowercase();
        let mut list: Vec<Case> = self
            .data
            .batch
            .cases
            .iter()
            .filter(|c| self.view.status.is_none_or(|s| c.status == s))
            .filter(|c| {
                format!("{} {} {}", c.name, c.component, c.contract)
                    .to_lowercase()
                    .contains(&needle)
            })
            .cloned()
            .collect();
        list.sort_by(|a, b| a.component.cmp(&b.component));
        list
    }

    pub fn tests(&mut self, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let list = self.cases(cx);
        let b = self.data.batch.clone();
        let total = b.cases.len();
        let checked: Vec<String> = self.view.checked.iter().cloned().collect();
        let filters = std::iter::once((None, format!("ALL {total}")))
            .chain(
                STATES
                    .iter()
                    .map(|s| (Some(*s), format!("{s} {}", b.count(s)))),
            )
            .enumerate()
            .map(|(i, (s, text))| {
                filter(
                    SharedString::from(format!("state-{i}")),
                    text,
                    self.view.status == s,
                )
                .px(px(8.))
                .font_family(MONO)
                .text_size(px(11.))
                .when_some(s, |d, s| d.text_color(tone(s)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.view.status = s;
                    cx.notify();
                }))
            });
        let groups = actions::GROUPS
            .iter()
            .chain(["m06"].iter())
            .map(|g| {
                choice(if *g == "m06" { "M06 suite".to_string() } else { format!("M05 {g}") }, false, move |this, cx| {
                    this.confirm(
                        "Run this group?",
                        format!("The existing executor runs “{g}”. Groups that open sessions take minutes and show windows on this Mac."),
                        "Run",
                        move |s, cx| {
                            s.view.batch = None;
                            s.run_group(g, cx)
                        },
                        cx,
                    )
                })
            })
            .collect();
        let batches: Vec<_> = self
            .data
            .batches
            .iter()
            .take(30)
            .map(|n| {
                let name = n.clone();
                choice(
                    format!(
                        "{} {} · {}",
                        history::suite(n),
                        history::short(n),
                        age(history::batch_started(n))
                    ),
                    *n == b.name,
                    move |this, cx| {
                        this.view.batch = Some(name.clone());
                        this.view.checked.clear();
                        this.acquire(cx);
                    },
                )
            })
            .collect();
        let compare: Vec<_> = std::iter::once(choice("Stop comparing", false, |s, _| {
            s.view.compare = None
        }))
        .chain(
            self.data
                .batches
                .iter()
                .filter(|n| **n != b.name)
                .take(30)
                .map(|n| {
                    let name = n.clone();
                    choice(
                        format!(
                            "{} {} · {}",
                            history::suite(n),
                            history::short(n),
                            age(history::batch_started(n))
                        ),
                        self.view.compare.as_ref() == Some(n),
                        move |this, _| {
                            this.view.compare = Some(name.clone());
                        },
                    )
                }),
        )
        .collect();
        let n = checked.len();
        let bar = row()
            .flex_wrap()
            .gap(px(8.))
            .child(field(&self.inputs.tests, 220.))
            .child(row().flex_wrap().gap(px(2.)).children(filters))
            .child(grow())
            .child(self.dropdown(picker("batches", "Batch"), batches, cx))
            .child(self.dropdown(picker("compare", "Compare"), compare, cx))
            .child(self.dropdown(picker("groups", "Run group"), groups, cx))
            .when(n > 0, |d| {
                d.child(
                    marked("rerun", "rotate-right", format!("Re-run selected ({n})"), Look::Primary)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let names = checked.clone();
                            this.confirm(
                                "Run the selected tests again?",
                                format!("The executor runs {n} of them with their dependencies. Earlier results stay in history."),
                                "Run",
                                move |s, cx| {
                                    s.view.checked.clear();
                                    s.rerun(names.clone(), cx)
                                },
                                cx,
                            );
                        })),
                )
            });
        if b.name.is_empty() {
            return col().child(bar).child(empty("No batch recorded", "Run a group above, or use aether test in a terminal. Results appear here as the executor publishes them.")).into_any_element();
        }
        let part = |s: &str| (b.count(s) as f32 / total.max(1) as f32, tone(s));
        let state = match b.exit {
            _ if b.running => format!("running · {}", format::seconds(b.elapsed)),
            Some(0) => format!("finished in {}", format::seconds(b.elapsed)),
            Some(c) => format!("exit {c} after {}", format::seconds(b.elapsed)),
            None => "no exit recorded".into(),
        };
        let summary = row()
            .gap(px(12.))
            .child(
                row()
                    .items_end()
                    .gap(px(5.))
                    .child(strong(b.settled().to_string(), 20.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .under(20., 14.)
                            .text_color(t().muted)
                            .child(format!("/ {total}")),
                    ),
            )
            .child(grow().child(bar_of(&[
                part("APPROVED"),
                part("FAILED"),
                part("BLOCKED"),
                part("RUNNING"),
            ])))
            .child(mono(state).text_color(t().muted));
        let main = match self.view.compare.clone() {
            Some(other) => self.comparison(&other, cx),
            None => self.groups(&list, cx),
        };
        let current = self
            .view
            .case
            .as_ref()
            .and_then(|n| b.cases.iter().find(|c| &c.name == n))
            .or_else(|| list.iter().find(|c| c.status == "FAILED"))
            .or_else(|| list.first())
            .cloned();
        let side = match current {
            Some(c) => self.case_detail(&c, cx),
            None => {
                empty("No test matches", "Change the text or the state filter.").into_any_element()
            }
        };
        col()
            .child(bar)
            .child(summary.pt(px(16.)))
            .child(div().pt(px(24.)).child(split(main, side, 458., narrow)))
            .into_any_element()
    }

    fn groups(&self, list: &[Case], cx: &mut Context<Self>) -> AnyElement {
        let mut groups: BTreeMap<&str, Vec<&Case>> = BTreeMap::new();
        for c in list {
            groups.entry(&c.component).or_default().push(c);
        }
        // A group with nothing to look at starts closed when there are many.
        let many = list.len() > 24;
        col()
            .gap(px(8.))
            .children(groups.into_iter().map(|(name, cases)| {
                let bad = cases.iter().filter(|c| c.status == "FAILED").count();
                let quiet = many && cases.iter().all(|c| c.status == "APPROVED");
                let open = quiet == self.view.closed.contains(name);
                let key = name.to_string();
                let n = cases.len() as f32;
                let part = |s: &str| {
                    (
                        cases.iter().filter(|c| c.status == s).count() as f32 / n,
                        tone(s),
                    )
                };
                let done = cases.iter().filter(|c| c.status == "APPROVED").count();
                col()
                    .child(
                        row()
                            .named(SharedString::from(format!("group-{name}")))
                            .h(tall(36.))
                            .gap(px(12.))
                            .border_b_1()
                            .border_color(t().line)
                            .cursor_pointer()
                            .child(icon(
                                if open {
                                    "chevron-down"
                                } else {
                                    "chevron-right"
                                },
                                10.,
                                t().muted,
                            ))
                            .child(
                                grow()
                                    .truncate()
                                    .font_family(MONO)
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .child(name.to_string()),
                            )
                            .child(div().flex_none().w(px(110.)).child(bar(
                                &[
                                    part("APPROVED"),
                                    part("FAILED"),
                                    part("BLOCKED"),
                                    part("RUNNING"),
                                ],
                                6.,
                            )))
                            .child(
                                mono(format!("{done}/{}", cases.len()))
                                    .w(px(46.))
                                    .text_color(t().muted),
                            )
                            .child(
                                mono(if bad > 0 {
                                    format!("{bad} failed")
                                } else {
                                    String::new()
                                })
                                .w(px(60.))
                                .text_color(t().red),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.view.closed.remove(&key) {
                                    this.view.closed.insert(key.clone());
                                }
                                cx.notify();
                            })),
                    )
                    .when(open, |d| {
                        d.children(cases.into_iter().map(|c| self.case_row(c, cx)))
                    })
            }))
            .into_any_element()
    }

    fn case_row(&self, c: &Case, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let on = self.view.case.as_ref() == Some(&c.name);
        let (name, tick) = (c.name.clone(), c.name.clone());
        let checked = self.view.checked.contains(&c.name);
        let base = self.data.history.baseline(&c.name, &c.contract);
        let (note, color) = match c.status.as_str() {
            "BLOCKED" | "SKIPPED" | "CANCELLED" => (c.reason.clone(), t().sub),
            "PENDING" => (String::new(), t().sub),
            _ if c.seconds > 0. => match base {
                Some(b) if (c.seconds - b).abs() < 0.05 => ("±0".into(), t().sub),
                Some(b) => (
                    format!("{:+.1} s", c.seconds - b),
                    if c.seconds > b * 1.25 {
                        t().red
                    } else if c.seconds < b * 0.8 {
                        t().green
                    } else {
                        t().muted
                    },
                ),
                None => ("new".into(), t().muted),
            },
            _ => (String::new(), t().sub),
        };
        row()
            .named(SharedString::from(format!("case-{}", c.name)))
            .h(tall(32.))
            .pl(px(32.))
            .pr(px(4.))
            .gap(px(12.))
            .rounded(px(4.))
            .when(on, |d| d.bg(t().raised))
            .cursor_pointer()
            .child(
                checkbox(SharedString::from(format!("check-{}", c.name)), checked).on_click(
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        if !this.view.checked.remove(&tick) {
                            this.view.checked.insert(tick.clone());
                        }
                        cx.notify();
                    }),
                ),
            )
            .child(
                mono(c.status.clone())
                    .flex_none()
                    .w(px(72.))
                    .text_color(tone(&c.status)),
            )
            .child(
                grow()
                    .truncate()
                    .font_family(MONO)
                    .text_size(px(12.5))
                    .child(c.name.clone()),
            )
            .child(
                mono(if c.seconds > 0. {
                    format::seconds(c.seconds)
                } else if c.status == "RUNNING" {
                    "…".into()
                } else {
                    String::new()
                })
                .flex_none()
                .text_size(px(12.5))
                .text_color(t().muted),
            )
            .child(
                mono(note)
                    .flex_none()
                    .min_w(px(56.))
                    .max_w(px(190.))
                    .truncate()
                    .text_right()
                    .text_color(color),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.view.case = Some(name.clone());
                cx.notify();
            }))
    }

    fn comparison(&self, other: &str, cx: &mut Context<Self>) -> AnyElement {
        let changes = history::compare(&self.data.history, other, &self.data.batch.name);
        let moved = changes
            .iter()
            .filter(|c| c.before.status != c.after.status)
            .count();
        col()
            .child(
                row()
                    .h(px(36.))
                    .gap(px(8.))
                    .border_b_1()
                    .border_color(t().line)
                    .child(grow().truncate().child(strong(
                        format!(
                            "{} to {}",
                            history::short(other),
                            history::short(&self.data.batch.name)
                        ),
                        13.,
                    )))
                    .child(
                        mono(format!(
                            "{} in common · {moved} changed result",
                            changes.len()
                        ))
                        .text_color(t().muted),
                    ),
            )
            .when(changes.is_empty(), |d| {
                d.child(empty(
                    "No case in common",
                    "Batches of different suites cannot be compared.",
                ))
            })
            .children(changes.into_iter().take(80).enumerate().map(|(i, c)| {
                let same = c.before.contract == c.after.contract;
                let delta = c.after.seconds - c.before.seconds;
                let name = c.case.clone();
                row()
                    .named(("change", i))
                    .h(tall(32.))
                    .gap(px(12.))
                    .cursor_pointer()
                    .font_family(MONO)
                    .text_size(px(12.))
                    .child(grow().truncate().child(c.case.clone()))
                    .child(
                        div()
                            .text_color(tone(&c.before.status))
                            .child(c.before.status.to_lowercase()),
                    )
                    .child(icon("arrow-right", 9., t().sub))
                    .child(
                        div()
                            .text_color(tone(&c.after.status))
                            .child(c.after.status.to_lowercase()),
                    )
                    .child(
                        div()
                            .w(px(96.))
                            .text_right()
                            .text_color(if !same {
                                t().sub
                            } else if delta > 1. {
                                t().red
                            } else if delta < -1. {
                                t().green
                            } else {
                                t().muted
                            })
                            .child(if same {
                                format!("{delta:+.1} s")
                            } else {
                                "new contract".into()
                            }),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.view.case = Some(name.clone());
                        cx.notify();
                    }))
            }))
            .into_any_element()
    }

    fn case_detail(&mut self, c: &Case, cx: &mut Context<Self>) -> AnyElement {
        let key = (
            self.data.batch.name.clone(),
            c.name.clone(),
            c.status.clone(),
        );
        if self.view.evidence.as_ref().is_none_or(|(k, _)| *k != key) {
            let e = history::evidence(&key.0, &key.1);
            self.view.evidence = Some((key, e));
        }
        let e = self
            .view
            .evidence
            .as_ref()
            .map(|e| e.1.clone())
            .unwrap_or_default();
        let h = &self.data.history;
        let runs = h.comparable(&c.name, &c.contract);
        let base = h.baseline(&c.name, &c.contract);
        let planned = self.data.plan.iter().find(|p| p.name == c.name).cloned();
        let log = e
            .files
            .iter()
            .find(|f| {
                f.file_name()
                    .is_some_and(|n| n == format!("{}.log", c.name).as_str())
            })
            .cloned();
        let code = actions_source(&c.name, &self.data.batch.name);
        let files: Vec<_> = e
            .files
            .iter()
            .chain(&e.images)
            .map(|f| {
                let path = f.clone();
                choice(
                    f.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    false,
                    move |this, cx| this.edit(path.clone(), cx),
                )
            })
            .collect();
        let widest = base.unwrap_or(0.).max(c.seconds).max(0.001);
        let scope = Scope::Batch(self.data.batch.name.clone());
        col()
            .child(
                row()
                    .child(grow().truncate().font_family(MONO).child(strong(c.name.clone(), 13.)))
                    .child(mono(c.status.clone()).text_color(tone(&c.status))),
            )
            .child(
                row()
                    .flex_wrap()
                    .gap(px(4.))
                    .text_color(t().muted)
                    .child(c.component.clone())
                    .when_some(h.flaky(&c.name, &c.contract), |d, (bad, all)| {
                        d.child(div().text_color(t().amber).child(format!("· flaky · {bad} of last {all} failed")))
                    }),
            )
            .child(label("Contract").pt(px(22.)))
            .child(body(c.contract.clone()))
            .when(!c.reason.is_empty(), |d| d.child(div().pt(px(8.)).line_height(px(19.)).text_color(tone(&c.status)).child(c.reason.clone())))
            .when(!e.expected.is_empty() || !e.observed.is_empty(), |d| {
                let side = |k: &'static str, v: &str, color| {
                    div()
                        .flex()
                        .gap(px(10.))
                        .pt(px(6.))
                        .font_family(MONO)
                        .text_size(px(11.5))
                        .line_height(px(17.))
                        .child(div().flex_none().w(px(62.)).text_color(t().sub).child(k))
                        .child(div().flex_1().min_w_0().text_color(color).child(v.to_string()))
                };
                d.child(label("Expected vs observed").pt(px(20.)))
                    .when(!e.expected.is_empty(), |d| d.child(side("expected", &e.expected, t().text)))
                    .when(!e.observed.is_empty(), |d| d.child(side("observed", &e.observed, if c.status == "FAILED" { t().red } else { t().text })))
            })
            .when_some(planned.filter(|p| !p.needs.is_empty()), |d, p| {
                d.child(label("Needs").pt(px(20.)).pb(px(4.))).children(p.needs.iter().take(8).map(|n| {
                    let status = self.data.batch.cases.iter().find(|x| &x.name == n).map_or("not in this batch".into(), |x| x.status.clone());
                    let name = n.clone();
                    row()
                        .named(SharedString::from(format!("need-{n}")))
                        .h(px(23.))
                        .cursor_pointer()
                        .font_family(MONO)
                        .text_size(px(11.5))
                        .child(grow().truncate().child(n.clone()))
                        .child(div().text_color(tone(&status)).child(status.to_lowercase()))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.view.case = Some(name.clone());
                            cx.notify();
                        }))
                }))
            })
            .child(label("History · latest first").pt(px(22.)).pb(px(8.)))
            .child(if runs.is_empty() {
                small("First run of this contract.").into_any_element()
            } else {
                row()
                    .flex_wrap()
                    .gap(px(6.))
                    .children(runs.iter().enumerate().map(|(i, r)| {
                        let (name, color) = match r.status.as_str() {
                            "APPROVED" => ("check", t().green),
                            "FAILED" => ("xmark", t().red),
                            _ => ("circle-outline", t().sub),
                        };
                        let batch = r.batch.clone();
                        row()
                            .named(("run", i))
                            .justify_center()
                            .size(px(24.))
                            .rounded(px(4.))
                            .bg(color.opacity(0.2))
                            .cursor_pointer()
                            .tooltip(tip(format!("batch {} · {} · {}", history::short(&r.batch), r.status.to_lowercase(), format::seconds(r.seconds))))
                            .child(icon(name, 10., color))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.view.batch = Some(batch.clone());
                                this.acquire(cx);
                                cx.notify();
                            }))
                    }))
                    .into_any_element()
            })
            .child(small("Earlier failures stay when a retry is approved. A changed contract starts a new history.").pt(px(8.)))
            .when(c.seconds > 0., |d| {
                let span = |k: &'static str, v: f64, color| {
                    row()
                        .h(px(23.))
                        .gap(px(12.))
                        .font_family(MONO)
                        .text_size(px(11.))
                        .child(div().flex_none().w(px(64.)).text_color(t().sub).child(k))
                        .child(grow().child(progress((v / widest) as f32, color, 6.)))
                        .child(div().w(px(56.)).text_right().child(format::seconds(v)))
                };
                let slow = base.is_some_and(|b| c.seconds > b * 1.25);
                d.child(label("Duration").pt(px(22.)).pb(px(4.)))
                    .when_some(base, |d, b| d.child(span("baseline", b, t().sub)))
                    .child(span("now", c.seconds, if slow { t().red } else { t().cyan }))
            })
            .child(
                row()
                    .flex_wrap()
                    .pt(px(20.))
                    .gap(px(8.))
                    .when_some(log, |d, f| d.child(button("log", "Open log", Look::Plain).on_click(cx.listener(move |this, _, _, cx| this.edit(f.clone(), cx)))))
                    .when(!files.is_empty(), |d| {
                        let n = files.len();
                        d.child(self.dropdown(picker("evidence", format!("Evidence · {n}")), files, cx))
                    })
                    .child(button("code", "Open code", Look::Plain).on_click(cx.listener(move |this, _, _, cx| this.edit(code.into(), cx))))
                    .child(button("batch-log", "Batch log", Look::Plain).on_click(cx.listener(move |this, _, _, cx| this.logs_of(scope.clone(), cx)))),
            )
            .child(label("Recent batches").pt(px(28.)).pb(px(4.)))
            .children(h.batches.iter().take(6).enumerate().map(|(i, b)| {
                let bad = b.get("FAILED");
                let name = b.name.clone();
                let on = self.data.batch.name == b.name;
                row()
                    .named(("recent", i))
                    .h(px(22.5))
                    .gap(px(8.))
                    .cursor_pointer()
                    .font_family(MONO)
                    .text_size(px(11.))
                    .child(icon(if bad > 0 { "xmark" } else { "check" }, 9., if bad > 0 { t().red } else { t().green }))
                    .child(grow().truncate().text_color(if on { t().text } else { t().muted }).child(format!("{} {} · {}", history::suite(&b.name), b.short(), age(b.started))))
                    .child(div().text_color(t().muted).child(format!("{}/{}", b.get("APPROVED"), b.total)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.view.batch = Some(name.clone());
                        this.acquire(cx);
                        cx.notify();
                    }))
            }))
            .into_any_element()
    }
}

fn bar_of(parts: &[(f32, gpui::Hsla)]) -> gpui::Div {
    bar(parts, 8.)
}

/// The executor that declares the case.
fn actions_source(_: &str, batch: &str) -> &'static str {
    if history::suite(batch) == "M06" {
        "tests/differential/m06_suite.py"
    } else {
        "tests/differential/m05_suite.py"
    }
}
