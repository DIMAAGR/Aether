//! Launch selection and explicit measurement requests. Drawing previous
//! results must never trigger a measurement or import.
mod comparison;

use super::{choice, regime_tag};
use crate::{
    studio::{Plan, Studio},
    theme::t,
    ui::*,
};
use aether_admin::{
    bench::{self, Group},
    sessions::{Regime, app_name},
};
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};

const SAMPLES: [u32; 4] = [1, 5, 10, 20];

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
}
