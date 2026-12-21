use crate::{
    collect::Page,
    studio::Studio,
    theme::{MONO, t},
    ui::*,
};
use aether_admin::{
    format, history,
    series::{self, Kind, Series},
};
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};

const NO_RUN: &str = "Laboratory series are collected by their own scripts with a controlled host. The executor has no request to run one series yet (AET-166). Test groups run on the Tests page.";

impl Studio {
    pub fn benchmarks(&mut self, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let lab = self.view.lab;
        let choose = |id: &'static str, text: &'static str, on: bool| {
            segment(id, text, on == lab).on_click(cx.listener(move |this, _, _, cx| {
                this.view.lab = on;
                cx.notify();
            }))
        };
        let tabs = row().pb(px(20.)).child(
            segments()
                .child(choose("launches", "App launches", false))
                .child(choose("laboratory", "Laboratory series", true)),
        );
        let page = if lab {
            self.laboratory(narrow, cx)
        } else {
            self.launches(narrow, cx)
        };
        col().child(tabs).child(page).into_any_element()
    }

    fn laboratory(&mut self, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let all = self.data.series.clone();
        let kind = Kind::ALL[self.view.kind.min(Kind::ALL.len() - 1)];
        let needle = self.inputs.benchmarks.read(cx).text().to_lowercase();
        let list: Vec<&Series> = all
            .iter()
            .filter(|s| !needle.is_empty() || s.kind == kind)
            .filter(|s| {
                !needle.is_empty() || self.view.group.as_deref().is_none_or(|g| s.group() == g)
            })
            .filter(|s| s.id.to_lowercase().contains(&needle))
            .collect();
        let current = self
            .view
            .series
            .as_ref()
            .and_then(|id| list.iter().find(|s| &s.id == id))
            .or_else(|| list.first())
            .copied();
        let mut lab = col().child(strong("Lab", 13.).pb(px(10.)));
        for (i, k) in Kind::ALL.into_iter().enumerate() {
            let of: Vec<_> = all.iter().filter(|s| s.kind == k).collect();
            let on = k == kind;
            lab = lab.child(
                row()
                    .named(("kind", i))
                    .h(px(32.))
                    .px(px(8.))
                    .gap(px(8.))
                    .rounded(px(4.))
                    .when(on, |d| d.bg(t().raised))
                    .cursor_pointer()
                    .child(icon(
                        if on { "chevron-down" } else { "chevron-right" },
                        10.,
                        t().muted,
                    ))
                    .child(grow().truncate().child(k.name()))
                    .child(mono(of.len().to_string()).text_color(t().muted))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.view.kind = i;
                        this.view.group = None;
                        cx.notify();
                    })),
            );
            if on {
                let mut names: Vec<&str> = vec![];
                for s in &of {
                    if !names.contains(&s.group()) {
                        names.push(s.group());
                    }
                }
                for name in names {
                    let n = of.iter().filter(|s| s.group() == name).count();
                    let picked = self.view.group.as_deref() == Some(name);
                    let key = name.to_string();
                    lab = lab.child(
                        row()
                            .named(SharedString::from(format!("series-{name}")))
                            .h(px(30.))
                            .pl(px(28.))
                            .pr(px(8.))
                            .cursor_pointer()
                            .text_color(if picked { t().cyan } else { t().muted })
                            .child(grow().truncate().child(name.to_string()))
                            .child(mono(n.to_string()))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.view.group =
                                    (this.view.group.as_ref() != Some(&key)).then(|| key.clone());
                                cx.notify();
                            })),
                    );
                }
            }
        }
        let b = &self.data.batch;
        if b.running {
            let total = b.cases.len().max(1);
            lab = lab
                .child(label("Executor busy").pt(px(28.)).pb(px(8.)))
                .child(mono(format!("batch {}", history::short(&b.name))).text_size(px(12.)))
                .child(div().py(px(8.)).child(progress(
                    b.settled() as f32 / total as f32,
                    t().cyan,
                    6.,
                )))
                .child(
                    mono(format!(
                        "{} / {total} · {} elapsed",
                        b.settled(),
                        format::seconds(b.elapsed)
                    ))
                    .text_color(t().muted),
                )
                .child(
                    link("busy", "Tests")
                        .pt(px(8.))
                        .on_click(cx.listener(|this, _, _, cx| this.go(Page::Tests, cx))),
                );
        }
        let shown: Vec<Series> = list.iter().map(|s| (*s).clone()).collect();
        let other = shown.clone();
        let profiling = kind == Kind::Profiling;
        let head = |text: &'static str, w: f32| label(text).flex_none().w(px(w));
        let table = col()
            .child(
                row()
                    .h(px(32.))
                    .px(px(8.))
                    .child(label("Benchmark").flex_1().min_w_0())
                    .child(head("Median", 92.))
                    .child(head("P95", 92.))
                    .child(head("N", 56.))
                    .child(head("Best", 92.))
                    .child(head("Spread", 92.))
                    .child(head("vs baseline", 100.)),
            )
            .when(list.is_empty(), |d| {
                d.child(empty(
                    "No series",
                    "No recorded journal matches this choice.",
                ))
            })
            .children(list.iter().enumerate().filter_map(|(i, s)| {
                let st = s.stats()?;
                let on = current.is_some_and(|c| c.id == s.id);
                let key = s.id.clone();
                let (text, color) = match s.versus() {
                    Some(v) if v.abs() < 0.02 => (format!("±{:.1}%", v.abs() * 100.), t().sub),
                    Some(v) => (
                        format!("{:+.1}%", v * 100.),
                        if v < 0. { t().green } else { t().red },
                    ),
                    None => ("—".into(), t().sub),
                };
                let cell =
                    |text: String, w: f32| mono(text).flex_none().w(px(w)).text_size(px(12.));
                let one = st.n < 2;
                Some(
                    row()
                        .named(("bench", i))
                        .h(tall(36.))
                        .px(px(8.))
                        .rounded(px(4.))
                        .when(on, |d| d.bg(t().raised))
                        .cursor_pointer()
                        .child(grow().truncate().child(s.id.clone()))
                        .child(cell(format::value(st.median, s.unit), 92.))
                        .child(cell(
                            if one {
                                "—".into()
                            } else {
                                format::value(st.p95, s.unit)
                            },
                            92.,
                        ))
                        .child(cell(st.n.to_string(), 56.))
                        .child(cell(
                            if one {
                                "—".into()
                            } else {
                                format::value(st.best, s.unit)
                            },
                            92.,
                        ))
                        .child(cell(
                            if one {
                                "—".into()
                            } else {
                                format!("±{}", format::value(st.spread, s.unit))
                            },
                            92.,
                        ))
                        .child(cell(text, 100.).text_color(color))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.view.series = Some(key.clone());
                            cx.notify();
                        })),
                )
            }));
        let detail = current.map(|s| {
            let base = s.control.as_ref().and_then(|c| {
                series::stats(&c.1).map(|b| {
                    (
                        b.median as f32,
                        SharedString::from(format!("{} {}", c.0, format::value(b.median, s.unit))),
                    )
                })
            });
            let points: Vec<f32> = s.samples.iter().map(|v| *v as f32).collect();
            let file = s.file.clone();
            col()
                .pt(px(36.))
                .gap(px(28.))
                .child(
                    div()
                        .flex()
                        .when(narrow, |d| d.flex_col())
                        .gap(px(40.))
                        .child(
                            col()
                                .flex_1()
                                .min_w_0()
                                .child(label("Samples"))
                                .child(div().pt(px(12.)).child(if points.len() > 1 {
                                    line(points, base.into_iter().collect(), t().cyan, 110.)
                                } else {
                                    body("One profiled launch. A single sample has no history.")
                                }))
                                .child(
                                    mono(format!(
                                        "{} · {} samples in recorded order",
                                        s.id,
                                        s.samples.len()
                                    ))
                                    .pt(px(10.))
                                    .text_color(t().sub),
                                ),
                        )
                        .child(
                            col()
                                .flex_1()
                                .min_w_0()
                                .child(label(
                                    "Where the time goes · exclusive, SystemServer main thread",
                                ))
                                .child(self.where_time_goes()),
                        ),
                )
                .child(
                    col()
                        .child(label("Scope and conditions").pb(px(6.)))
                        .child(body(s.scope.clone()))
                        .child(
                            mono(s.conditions.clone())
                                .pt(px(4.))
                                .line_height(px(17.))
                                .text_color(t().muted),
                        )
                        .child(link("source", "Open the journal").pt(px(10.)).on_click(
                            cx.listener(move |this, _, _, cx| this.edit(file.clone(), cx)),
                        )),
                )
        });
        let right =
            col()
                .child(
                    row()
                        .flex_wrap()
                        .gap(px(12.))
                        .child(field(&self.inputs.benchmarks, 220.))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(12.))
                                .text_color(t().muted)
                                .child(super::host()),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(t().muted)
                                .child(format!(
                                    "Build: {}",
                                    self.data.build.installed.clone().unwrap_or("—".into())
                                )),
                        ),
                )
                .child(
                    row()
                        .py(px(12.))
                        .gap(px(8.))
                        .justify_end()
                        .child(button("bench-json", "Export JSON", Look::Plain).on_click(
                            cx.listener(move |this, _, _, cx| {
                                let refs: Vec<_> = shown.iter().collect();
                                this.export(
                                    "benchmarks.json".into(),
                                    format!("{:#}\n", series::export(&refs)),
                                    cx,
                                );
                            }),
                        ))
                        .child(button("bench-csv", "Export CSV", Look::Plain).on_click(
                            cx.listener(move |this, _, _, cx| {
                                let refs: Vec<_> = other.iter().collect();
                                this.export("benchmarks.csv".into(), series::csv(&refs), cx);
                            }),
                        ))
                        .child(unavailable("run", "Run selected", NO_RUN)),
                )
                .child(table)
                .when(profiling, |d| {
                    d.child(
                    small(
                        "Values are exclusive time. Inclusive time is in the scope of each span.",
                    )
                    .pt(px(8.)),
                )
                })
                .children(detail);
        if narrow {
            return col()
                .gap(px(28.))
                .child(lab)
                .child(right)
                .into_any_element();
        }
        div()
            .flex()
            .gap(px(32.))
            .child(div().flex_none().w(px(262.)).child(lab))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pl(px(32.))
                    .border_l_1()
                    .border_color(t().line)
                    .child(right),
            )
            .into_any_element()
    }

    fn where_time_goes(&self) -> impl IntoElement {
        let mut spans: Vec<(&str, f64)> = self
            .data
            .series
            .iter()
            .filter(|s| s.kind == Kind::Profiling)
            .filter_map(|s| Some((s.id.split_once('/')?.1, *s.samples.first()?)))
            .collect();
        spans.sort_by(|a, b| b.1.total_cmp(&a.1));
        let total: f64 = spans.iter().map(|s| s.1).sum::<f64>().max(1.);
        let colors = [
            t().cyan,
            t().violet,
            t().green.opacity(0.7),
            t().amber.opacity(0.8),
        ];
        let top: Vec<_> = spans.iter().take(4).zip(colors).collect();
        let rest = total - top.iter().map(|s| s.0.1).sum::<f64>();
        col()
            .pt(px(14.))
            .child(
                div()
                    .flex()
                    .w_full()
                    .h(px(20.))
                    .gap(px(1.))
                    .children(top.iter().map(|((_, v), c)| {
                        div().h_full().w(gpui::relative((v / total) as f32)).bg(*c)
                    }))
                    .child(div().h_full().flex_1().bg(t().raised)),
            )
            .child(
                row()
                    .flex_wrap()
                    .gap_x(px(12.))
                    .gap_y(px(4.))
                    .pt(px(10.))
                    .children(top.iter().map(|((n, v), c)| {
                        row().gap(px(5.)).child(div().size(px(7.)).bg(*c)).child(
                            mono(format!("{n} {}", format::millis(*v))).text_color(t().muted),
                        )
                    }))
                    .child(
                        row()
                            .gap(px(5.))
                            .child(div().size(px(7.)).bg(t().raised))
                            .child(
                                mono(format!("other {}", format::millis(rest)))
                                    .text_color(t().muted),
                            ),
                    ),
            )
            .when(spans.is_empty(), |d| {
                d.child(body("No profiled launch is recorded.").font_family(MONO))
            })
            .child(
                small("One profiled launch with the trace enabled, spans above 50 ms.").pt(px(10.)),
            )
    }
}
