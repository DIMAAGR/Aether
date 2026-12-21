use super::{choice, regime, regime_tag, when};
use crate::{
    studio::{Plan, Studio},
    theme::{MONO, t},
    ui::*,
};
use aether_admin::{
    bench::{self, Group, PHASES, Summary, Verdict},
    format,
    sessions::{Regime, app_name},
};
use gpui::{AnyElement, Context, Div, SharedString, div, prelude::*, px, relative};

const SAMPLES: [u32; 4] = [1, 5, 10, 20];

fn ms(v: f64) -> String {
    format!("{v:.0} ms")
}
fn mib(v: u64) -> String {
    format::bytes(v)
}
/// Every sample as a mark on one axis, with the range and the median.
fn strip(id: SharedString, values: &[f64], s: &Summary, top: f64, color: gpui::Hsla) -> Div {
    let at = |v: f64| relative((v / top.max(1.)) as f32);
    div()
        .relative()
        .w_full()
        .h(px(22.))
        .child(
            div()
                .absolute()
                .left_0()
                .top(px(10.5))
                .w_full()
                .h(px(1.))
                .bg(t().line),
        )
        .child(
            div()
                .absolute()
                .left(at(s.min))
                .w(relative(((s.max - s.min) / top.max(1.)) as f32))
                .top(px(9.))
                .h(px(4.))
                .rounded(px(2.))
                .bg(color.opacity(0.35)),
        )
        .children(values.iter().enumerate().map(|(i, v)| {
            div()
                .id(SharedString::from(format!("{id}-{i}")))
                .absolute()
                .left(at(*v))
                .ml(px(-7.))
                .top(px(4.))
                .size(px(14.))
                .flex()
                .items_center()
                .justify_center()
                .tooltip(tip(format!("Sample {} · {v:.1} ms", i + 1)))
                .child(
                    div()
                        .size(px(8.))
                        .rounded_full()
                        .bg(color)
                        .border_1()
                        .border_color(t().bg),
                )
        }))
        .child(
            div()
                .absolute()
                .left(at(s.median))
                .ml(px(-1.))
                .top(px(1.))
                .w(px(2.))
                .h(px(20.))
                .bg(t().text),
        )
}

/// The nine phases as one bar. Steps of one color, because they are parts of
/// the same launch and the table below names them.
fn phases(id: SharedString, g: &Group, top: f64, color: gpui::Hsla) -> Div {
    let list: Vec<f64> = (0..9)
        .map(|n| g.phase(n).map_or(0., |s| s.median))
        .collect();
    let sum: f64 = list.iter().sum();
    div()
        .flex()
        .gap(px(2.))
        .h(px(12.))
        .w(relative((sum / top.max(1.)).clamp(0.01, 1.) as f32))
        .children(list.into_iter().enumerate().map(|(n, v)| {
            div()
                .id(SharedString::from(format!("{id}-{n}")))
                .h_full()
                .min_w(px(2.))
                .flex_grow(v.max(0.1) as f32)
                .flex_basis(px(0.))
                .bg(color.opacity(if n % 2 == 0 { 0.95 } else { 0.55 }))
                .hover(|s| s.opacity(0.7))
                .tooltip(tip(format!("{} · median {v:.1} ms", PHASES[n].1)))
        }))
}

impl Studio {
    /// Apps with samples, then the ones that could be measured.
    fn measured(&self) -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        for r in self.data.reports.iter() {
            if !all.contains(&r.app) {
                all.push(r.app.clone());
            }
        }
        all
    }
    fn named_app(&self, package: &str) -> String {
        if package.is_empty() {
            return "Unnamed log".into();
        }
        self.data
            .apps
            .iter()
            .find(|a| a.package == package || a.name == package)
            .map_or_else(|| app_name(package), |a| a.name.clone())
    }

    pub fn launches(&mut self, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let measured = self.measured();
        let app = self
            .view
            .bench_app
            .clone()
            .or_else(|| measured.first().cloned());
        let all = bench::groups(&self.data.reports);
        let groups: Vec<Group> = all
            .into_iter()
            .filter(|g| app.as_ref().is_none_or(|a| &g.key.app == a))
            .filter(|g| {
                self.view
                    .bench_regime
                    .is_none_or(|r| g.key.regime == Some(r))
            })
            .collect();
        let apps: Vec<_> = measured
            .iter()
            .map(|a| {
                let key = a.clone();
                choice(self.named_app(a), app.as_ref() == Some(a), move |s, _| {
                    s.view.bench_app = Some(key.clone());
                    s.view.bench_group = None;
                    s.view.bench_against = None;
                })
            })
            .collect();
        let picked = self.view.bench_regime;
        let import = app.clone().unwrap_or_default();
        let bar = row()
            .flex_wrap()
            .gap(px(10.))
            .when(!apps.is_empty(), |d| {
                d.child(self.dropdown(
                    picker(
                        "bench-app",
                        self.named_app(app.as_deref().unwrap_or_default()),
                    ),
                    apps,
                    cx,
                ))
            })
            .when(!self.data.reports.is_empty(), |d| {
                d.child(
                    segments()
                        .child(
                            segment("regime-all", "All regimes", picked.is_none()).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.view.bench_regime = None;
                                    cx.notify();
                                }),
                            ),
                        )
                        .children(Regime::ALL.map(|r| {
                            segment(
                                SharedString::from(format!("regime-{}", r.name())),
                                r.title(),
                                picked == Some(r),
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.view.bench_regime = Some(r);
                                    cx.notify();
                                },
                            ))
                        })),
                )
            })
            .child(grow())
            .child(
                row()
                    .flex_none()
                    .gap(px(8.))
                    .child(
                        button("bench-import", "Import log…", Look::Plain)
                            .tooltip(tip("Copies the terminal output of aether run --bench"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.import_bench(import.clone(), cx)
                            })),
                    )
                    .child(
                        button("bench-measure", "Measure launch…", Look::Primary).on_click(
                            cx.listener(|this, _, _, cx| match this.view.plan {
                                Some(_) => {
                                    this.view.plan = None;
                                    cx.notify();
                                }
                                None => this.plan_launch(cx),
                            }),
                        ),
                    ),
            );
        let body_ = if groups.is_empty() {
            empty(
                "No launch measured in this checkout",
                "Measure a launch here, or import the terminal output of aether run <app> --bench. The command prints its result and keeps nothing by itself.",
            )
            .into_any_element()
        } else {
            self.launch_results(&groups, narrow, cx)
        };
        col()
            .child(bar)
            .children(self.view.plan.clone().map(|p| self.launch_plan(p, cx)))
            .child(div().pt(px(24.)).child(body_))
            .into_any_element()
    }

    fn launch_plan(&self, plan: Plan, cx: &mut Context<Self>) -> impl IntoElement {
        let ready: Vec<_> = self
            .data
            .apps
            .iter()
            .filter(|a| a.installation.is_some())
            .collect();
        let choices: Vec<_> = ready
            .iter()
            .map(|a| {
                let key = a.package.clone();
                choice(a.name.clone(), a.package == plan.app, move |s, _| {
                    if let Some(p) = &mut s.view.plan {
                        p.app = key.clone();
                    }
                })
            })
            .collect();
        let known = ready.iter().any(|a| a.package == plan.app);
        let launches = plan.samples * plan.regimes.len() as u32;
        let busy = !self.data.runs.is_empty() || self.data.live().next().is_some();
        let start = known && launches > 0 && !busy;
        let ask = plan.clone();
        let name = self.named_app(&plan.app);
        let field = |text: &'static str| label(text).w(px(90.)).flex_none();
        col()
            .mt(px(16.))
            .p(px(16.))
            .gap(px(12.))
            .rounded(px(8.))
            .bg(t().field)
            .child(
                row().gap(px(12.)).child(field("App")).child(self.dropdown(
                    picker(
                        "plan-app",
                        if known {
                            name.clone()
                        } else {
                            "Choose an installed app".into()
                        },
                    ),
                    choices,
                    cx,
                )),
            )
            .child(
                row()
                    .gap(px(12.))
                    .child(field("Regimes"))
                    .children(Regime::ALL.map(|r| {
                        let on = plan.regimes.contains(&r);
                        row()
                            .gap(px(8.))
                            .pr(px(12.))
                            .child(
                                checkbox(SharedString::from(format!("plan-{}", r.name())), on)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(p) = &mut this.view.plan {
                                            if on {
                                                p.regimes.retain(|x| *x != r);
                                            } else {
                                                p.regimes.push(r);
                                                p.regimes.sort();
                                            }
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(regime_tag(Some(r)))
                    })),
            )
            .child(
                row()
                    .gap(px(12.))
                    .child(field("Samples"))
                    .child(segments().bg(t().bg).children(SAMPLES.map(|n| {
                        segment(
                            SharedString::from(format!("plan-n-{n}")),
                            n.to_string(),
                            plan.samples == n,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(p) = &mut this.view.plan {
                                p.samples = n;
                            }
                            cx.notify();
                        }))
                    })))
                    .child(small("Fewer than five samples never support a comparison.")),
            )
            .child(
                row()
                    .pt(px(4.))
                    .gap(px(12.))
                    .child(if start {
                        button("plan-start", format!("Start {launches} launches"), Look::Primary)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let plan = ask.clone();
                                this.confirm(
                                    "Measure these launches?",
                                    format!("{name} opens {launches} times, one at a time. Each window comes to the front, rests ten seconds and closes. Touching the window makes a sample invalid. The original output is kept in target/dashboard/bench."),
                                    "Start",
                                    move |s, cx| {
                                        s.view.plan = None;
                                        s.view.bench_app = Some(plan.app.clone());
                                        s.measure(plan.clone(), cx);
                                    },
                                    cx,
                                );
                            }))
                            .into_any_element()
                    } else {
                        unavailable(
                            "plan-start",
                            "Start",
                            if busy {
                                "A session is running. A measurement needs the Mac to itself."
                            } else {
                                "Choose an app and at least one regime."
                            },
                        )
                        .into_any_element()
                    })
                    .child(small(if busy {
                        "A session is running now. It would share the processor with the measurement."
                    } else {
                        "Nothing is measured until you confirm."
                    })),
            )
    }

    fn launch_results(
        &mut self,
        groups: &[Group],
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // The newest group of each regime, for the comparison at the top.
        let latest: Vec<(usize, &Group)> = Regime::ALL
            .iter()
            .filter_map(|r| {
                groups
                    .iter()
                    .enumerate()
                    .find(|(_, g)| g.key.regime == Some(*r) && !g.launches.is_empty())
            })
            .collect();
        let top = latest
            .iter()
            .filter_map(|(_, g)| Some(g.startup()?.max))
            .fold(0., f64::max)
            * 1.04;
        let same = latest.windows(2).all(|w| {
            w[0].1.key.conditions() == w[1].1.key.conditions()
                && w[0].1.key.version == w[1].1.key.version
        });
        let compare = col()
            .child(super::overview::heading("CLI to Metal", "newest samples of each regime · P99 from 100 samples"))
            .when(!same, |d| {
                d.child(notice("These groups differ in build, power or memory pressure. The difference between them is not only the regime.").py(px(6.)))
            })
            .when(latest.is_empty(), |d| {
                d.child(body("No valid sample yet. The refused ones are listed below with their reasons.").pt(px(8.)))
            })
            .children(latest.iter().filter_map(|(n, g)| {
                let s = g.startup()?;
                let r = g.key.regime?;
                let values = g.values(|l| l.startup_ns as f64 / 1e6);
                Some(
                    div()
                        .flex()
                        .gap(px(20.))
                        .py(px(14.))
                        .border_b_1()
                        .border_color(t().line)
                        .child(
                            col()
                                .flex_none()
                                .w(px(170.))
                                .gap(px(2.))
                                .child(regime_tag(Some(r)))
                                .child(
                                    row()
                                        .items_end()
                                        .gap(px(5.))
                                        .child(strong(format!("{:.0}", s.median), 24.))
                                        .child(small("ms median").under(24., 11.)),
                                )
                                .child(mono(g.key.version.clone()).text_color(t().sub)),
                        )
                        .child(
                            col()
                                .flex_1()
                                .min_w_0()
                                .gap(px(6.))
                                .child(strip(format!("strip-{n}").into(), &values, &s, top, regime(r)))
                                .child(phases(format!("phase-{n}").into(), g, top, regime(r)))
                                .child(
                                    row()
                                        .flex_wrap()
                                        .gap_x(px(16.))
                                        .gap_y(px(2.))
                                        .font_family(MONO)
                                        .text_size(px(11.))
                                        .text_color(t().muted)
                                        .child(format!("n {}", s.n))
                                        .child(format!("min {}", ms(s.min)))
                                        .child(format!("mean {}", ms(s.mean)))
                                        .child(format!("P95 {}", ms(s.p95)))
                                        .children(s.p99.map(|v| format!("P99 {}", ms(v))))
                                        .child(format!("max {}", ms(s.max)))
                                        .when(g.rejected() > 0, |d| {
                                            d.child(div().text_color(t().red).child(format!("{} invalid", g.rejected())))
                                        }),
                                ),
                        ),
                )
            }));
        let table = self.phase_table(&latest);
        let history = self.launch_history(groups);
        let list = self.group_list(groups, cx).into_any_element();
        let detail = self.group_compare(groups, cx).into_any_element();
        col()
            .gap(px(36.))
            .child(if narrow {
                col().gap(px(28.)).child(compare).child(table)
            } else {
                div()
                    .flex()
                    .gap(px(40.))
                    .child(div().flex_1().min_w_0().child(compare))
                    .child(div().flex_none().w(px(480.)).child(table))
            })
            .children(history)
            .child(if narrow {
                col().gap(px(28.)).child(list).child(detail)
            } else {
                div()
                    .flex()
                    .gap(px(40.))
                    .child(div().flex_1().min_w_0().child(list))
                    .child(div().flex_none().w(px(480.)).child(detail))
            })
            .into_any_element()
    }

    fn phase_table(&self, latest: &[(usize, &Group)]) -> impl IntoElement {
        let cell = |text: String| {
            mono(text)
                .flex_none()
                .w(px(96.))
                .text_right()
                .text_size(px(12.))
        };
        let memory = |name: &'static str,
                      f: &dyn Fn(&bench::Launch) -> Option<f64>,
                      text: &dyn Fn(f64) -> String| {
            row()
                .h(px(26.))
                .child(grow().truncate().text_color(t().muted).child(name))
                .children(latest.iter().map(|(_, g)| {
                    let v: Vec<f64> = g.launches.iter().filter_map(f).collect();
                    cell(bench::summary(&v).map_or("not measured".into(), |s| text(s.median)))
                }))
        };
        let size = |v: f64| mib(v as u64);
        let count = |v: f64| format!("{v:.0}");
        col()
            .child(super::overview::heading("Phases", "median of each"))
            .child(
                row()
                    .h(px(28.))
                    .border_b_1()
                    .border_color(t().line)
                    .child(grow())
                    .children(latest.iter().map(|(_, g)| {
                        div()
                            .w(px(96.))
                            .flex()
                            .justify_end()
                            .child(regime_tag(g.key.regime))
                    })),
            )
            .children(PHASES.iter().enumerate().map(|(n, (_, name))| {
                row()
                    .h(px(26.))
                    .child(grow().truncate().child(*name))
                    .children(latest.iter().map(|(_, g)| {
                        cell(
                            g.phase(n)
                                .map_or("—".into(), |s| format!("{:.1} ms", s.median)),
                        )
                    }))
            }))
            .child(rule().my(px(6.)))
            .child(memory(
                "Physical memory at peak",
                &|l| Some(l.memory.peak as f64),
                &size,
            ))
            .child(memory(
                "Physical memory at rest",
                &|l| Some(l.memory.idle as f64),
                &size,
            ))
            .child(memory(
                "Shared at rest, estimated",
                &|l| l.memory.shared.map(|v| v as f64),
                &size,
            ))
            .child(memory(
                "Processes at rest",
                &|l| Some(l.memory.idle_processes as f64),
                &count,
            ))
            .child(memory(
                "Threads at rest",
                &|l| Some(l.memory.idle_threads as f64),
                &count,
            ))
            .child(memory(
                "Shutdown",
                &|l| Some(l.shutdown_ns as f64 / 1e6),
                &|v| ms(v),
            ))
            .child(
                small("Shared memory is an estimate and is never added to the physical total.")
                    .pt(px(8.)),
            )
    }

    /// Median per build, one line per regime. Conditions are in the tooltip.
    fn launch_history(&self, groups: &[Group]) -> Option<AnyElement> {
        let lines: Vec<_> = Regime::ALL
            .iter()
            .filter_map(|r| {
                let mut points: Vec<_> = groups
                    .iter()
                    .filter(|g| g.key.regime == Some(*r))
                    .filter_map(|g| Some((g.key.build()?, g.at, g.startup()?, g)))
                    .collect();
                points.sort_by_key(|p| (p.0, p.1));
                (points.len() > 1).then_some((*r, points))
            })
            .collect();
        if lines.is_empty() {
            return None;
        }
        Some(
            col()
                .child(super::overview::heading(
                    "Across builds",
                    "median of each group of samples",
                ))
                .child(div().flex().flex_wrap().gap(px(32.)).pt(px(8.)).children(
                    lines.into_iter().map(|(r, points)| {
                        let id = [
                            "history-systemserver",
                            "history-hybrid",
                            "history-quickcore",
                        ][Regime::ALL.iter().position(|x| *x == r).unwrap_or(0)];
                        let (first, last) = (points[0].0, points[points.len() - 1].0);
                        col()
                            .flex_1()
                            .min_w(px(280.))
                            .child(regime_tag(Some(r)))
                            .child(
                                div().pt(px(8.)).child(plot(
                                    id,
                                    points
                                        .iter()
                                        .map(|(b, at, s, g)| {
                                            (
                                                s.median as f32,
                                                format!(
                                                    "Build {b} · median {} · n {} · {} · {} · {}",
                                                    ms(s.median),
                                                    s.n,
                                                    g.key.pressure,
                                                    g.key.power,
                                                    when(*at)
                                                )
                                                .into(),
                                            )
                                        })
                                        .collect(),
                                    vec![],
                                    regime(r),
                                    96.,
                                )),
                            )
                            .child(
                                row()
                                    .pt(px(4.))
                                    .justify_between()
                                    .child(mono(format!("build {first}")).text_color(t().sub))
                                    .child(mono(format!("build {last}")).text_color(t().sub)),
                            )
                    }),
                ))
                .into_any_element(),
        )
    }

    fn group_list(&self, groups: &[Group], cx: &mut Context<Self>) -> impl IntoElement {
        let chosen = self.view.bench_group.unwrap_or(0);
        let base = self.view.bench_against;
        col()
            .child(super::overview::heading(
                "Groups of samples",
                "same app, regime, build and conditions",
            ))
            .children(groups.iter().enumerate().map(|(n, g)| {
                let s = g.startup();
                row()
                    .named(("bench-group", n))
                    .h(tall(44.))
                    .px(px(8.))
                    .gap(px(12.))
                    .rounded(px(4.))
                    .border_b_1()
                    .border_color(t().line)
                    .when(n == chosen, |d| d.bg(t().raised))
                    .cursor_pointer()
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(
                                row().gap(px(10.)).child(regime_tag(g.key.regime)).child(
                                    mono(g.key.version.clone()).truncate().text_color(t().text),
                                ),
                            )
                            .child(
                                small(
                                    [
                                        when(g.at),
                                        if g.key.pressure.is_empty() {
                                            "conditions not printed".into()
                                        } else {
                                            format!("pressure {}", g.key.pressure)
                                        },
                                        g.key.power.clone(),
                                    ]
                                    .into_iter()
                                    .filter(|x| !x.is_empty())
                                    .collect::<Vec<_>>()
                                    .join(" · "),
                                )
                                .truncate(),
                            ),
                    )
                    .when(Some(n) == base, |d| {
                        d.child(mono("reference").text_color(t().violet))
                    })
                    .child(mono(format!("n {}", g.launches.len())).text_color(t().muted))
                    .when(g.rejected() > 0, |d| {
                        d.child(mono(format!("{} invalid", g.rejected())).text_color(t().red))
                    })
                    .child(
                        mono(s.map_or("no result".into(), |s| ms(s.median)))
                            .w(px(80.))
                            .text_right()
                            .text_size(px(13.)),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.view.bench_group = Some(n);
                        cx.notify();
                    }))
            }))
    }

    fn group_compare(&self, groups: &[Group], cx: &mut Context<Self>) -> impl IntoElement {
        let n = self.view.bench_group.unwrap_or(0).min(groups.len() - 1);
        let g = &groups[n];
        let set = self.view.bench_against == Some(n);
        let base = self
            .view
            .bench_against
            .and_then(|b| groups.get(b))
            .filter(|_| !set);
        let file = self
            .data
            .reports
            .iter()
            .find(|r| r.at == g.at && r.app == g.key.app)
            .map(|r| r.file.clone());
        let old = base.map(|b| b.values(|l| l.startup_ns as f64 / 1e6));
        let new = g.values(|l| l.startup_ns as f64 / 1e6);
        col()
            .child(
                row()
                    .child(super::overview::heading("Selected group", "").flex_1())
                    .child(
                        button(
                            "bench-reference",
                            if set { "Reference" } else { "Use as reference" },
                            Look::Plain,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.view.bench_against = Some(n);
                            cx.notify();
                        })),
                    ),
            )
            .children(base.zip(old).map(|(b, old)| {
                let (change, verdict) = bench::compare(&old, &new);
                let (text, color) = match verdict {
                    Verdict::TooFew => (
                        format!("Not enough samples. Each side needs {}.", bench::ENOUGH),
                        t().amber,
                    ),
                    Verdict::Same => (
                        "No separation. The middle halves of both groups overlap.".into(),
                        t().muted,
                    ),
                    Verdict::Faster => (
                        "Faster. The middle halves do not overlap.".to_string(),
                        t().green,
                    ),
                    Verdict::Slower => (
                        "Slower. The middle halves do not overlap.".to_string(),
                        t().red,
                    ),
                };
                let mut differ = Vec::new();
                for (name, a, c) in [
                    ("build", &b.key.version, &g.key.version),
                    ("memory pressure", &b.key.pressure, &g.key.pressure),
                    ("power", &b.key.power, &g.key.power),
                ] {
                    if a != c {
                        differ.push(format!("{name}: {a} → {c}"));
                    }
                }
                if b.key.regime != g.key.regime {
                    differ.insert(
                        0,
                        format!(
                            "regime: {} → {}",
                            b.key.regime.map_or("—", Regime::title),
                            g.key.regime.map_or("—", Regime::title)
                        ),
                    );
                }
                col()
                    .pt(px(10.))
                    .gap(px(4.))
                    .child(
                        row()
                            .items_end()
                            .gap(px(8.))
                            .child(strong(
                                change.map_or("—".into(), |c| format!("{:+.1}%", c * 100.)),
                                24.,
                            ))
                            .child(small("median against the reference").under(24., 11.)),
                    )
                    .child(div().text_color(color).child(text))
                    .children(differ.into_iter().map(|d| mono(d).text_color(t().muted)))
            }))
            .child(label("Refused samples").pt(px(20.)).pb(px(4.)))
            .when(g.invalid.is_empty(), |d| {
                d.child(body("Every sample of this group was valid."))
            })
            .children(g.invalid.iter().map(|(why, count)| {
                div()
                    .flex()
                    .gap(px(10.))
                    .py(px(4.))
                    .child(mono(format!("{count}×")).text_color(t().red))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .child(why.clone()),
                    )
            }))
            .when_some(g.launches.last(), |d, l| {
                let top = l.processes.iter().map(|p| p.1).max().unwrap_or(1) as f32;
                d.child(
                    label("Physical memory at rest, last sample")
                        .pt(px(20.))
                        .pb(px(4.)),
                )
                .children(l.processes.iter().map(|(name, bytes)| {
                    row()
                        .h(px(24.))
                        .gap(px(12.))
                        .child(
                            mono(name.clone())
                                .w(px(180.))
                                .truncate()
                                .text_color(t().muted),
                        )
                        .child(grow().child(progress(*bytes as f32 / top, t().cyan, 5.)))
                        .child(mono(mib(*bytes)).w(px(76.)).text_right())
                }))
            })
            .when_some(file, |d, file| {
                d.child(
                    link("bench-file", "Open the original output")
                        .pt(px(16.))
                        .on_click(cx.listener(move |this, _, _, cx| this.edit(file.clone(), cx))),
                )
            })
    }
}
