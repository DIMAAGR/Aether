//! Present one recorded startup. The chart scale never overwrites the measured span.
use super::super::overview::heading;
use super::*;
use aether_admin::timeline;
use gpui::{SharedString, relative};
use std::{fmt::Write as _, rc::Rc};

impl Studio {
    pub(super) fn startup(&mut self, s: &Session, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let stages = timeline::stages(s, None);
        let observed = timeline::total(&stages);
        // Only the chart needs a nonzero span. Exports keep the journal value.
        let total = observed.max(1.);
        let series = self.data.series.iter().find(|s| s.id == HEADLINE);
        let head = series
            .and_then(|x| Some((x, x.stats()?)))
            .map(|(x, st)| {
                let base = x.control.as_ref().and_then(|c| series::stats(&c.1));
                row()
                    .flex_wrap()
                    .gap(px(28.))
                    .items_end()
                    .child(
                        col()
                            .child(small("Time to Application · Activity Probe fixture"))
                            .child(
                                row()
                                    .items_end()
                                    .gap(px(6.))
                                    .child(strong(format!("{:.2}", st.median / 1000.), 30.))
                                    .child(
                                        div()
                                            .text_size(px(16.))
                                            .text_color(t().muted)
                                            .under(30., 16.)
                                            .child("s"),
                                    )
                                    .when_some(base, |d, b| {
                                        let delta = (st.median - b.median) / 1000.;
                                        d.child(
                                            mono(format!("{delta:+.2} s vs baseline"))
                                                .under(30., 12.)
                                                .text_size(px(12.))
                                                .text_color(if delta <= 0. {
                                                    t().green
                                                } else {
                                                    t().red
                                                }),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        row()
                            .gap(px(24.))
                            .pb(px(4.))
                            .child(metric("median", format::millis(st.median)))
                            .child(metric("P95", format::millis(st.p95)))
                            .child(metric("best", format::millis(st.best)))
                            .child(metric("last", format::millis(st.last)))
                            .child(metric("spread", format!("±{}", format::millis(st.spread))))
                            .child(metric("n", st.n.to_string())),
                    )
            });
        // Each row repeats the axis. Four equal sections keep very long
        // sessions bounded and the final tick finite even at f64::MAX.
        let step = [500., 1000., 2000., 3000., 5000., 10000., 20000., 30000.]
            .into_iter()
            .find(|s| total / s <= 6.)
            .unwrap_or(total / 4.);
        let lines = (total / step) as usize;
        let track = || {
            div().absolute().inset_0().children((0..=lines).map(|i| {
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(relative((i as f64 * step / total) as f32))
                    .w(px(1.))
                    .bg(t().line)
            }))
        };
        let rows = stages.iter().map(|x| {
            let color = if x.critical { t().cyan } else { t().raised };
            row()
                .h(px(28.))
                .child(
                    div()
                        .flex_none()
                        .w(px(170.))
                        .truncate()
                        .pl(px(if x.nested { 16. } else { 0. }))
                        .text_size(px(12.))
                        .text_color(if x.nested { t().muted } else { t().text })
                        .child(x.name),
                )
                .child(
                    div().relative().flex_1().h_full().child(track()).child(
                        div()
                            .named(SharedString::from(x.name))
                            .absolute()
                            .top(px(6.))
                            .h(px(16.))
                            .rounded(px(2.))
                            .left(relative((x.start / total) as f32))
                            .w(relative(((x.length() / total) as f32).max(0.003)))
                            .bg(color)
                            .when(!x.critical, |d| {
                                d.border_1().border_color(t().line)
                            })
                            .tooltip(tip(format!(
                                "{} · {} from {}",
                                x.name,
                                format::millis(x.length()),
                                format::millis(x.start)
                            ))),
                    ),
                )
        });
        let legend = |color, text: &'static str| {
            row()
                .gap(px(5.))
                .child(div().size(px(10.)).rounded(px(2.)).bg(color))
                .child(mono(text).text_color(t().muted))
        };
        let axis = row().child(div().flex_none().w(px(170.))).child(
            div()
                .relative()
                .flex_1()
                .h(px(18.))
                .children((0..=lines).map(|i| {
                    mono(if i == 0 {
                        "0".into()
                    } else {
                        format::millis(i as f64 * step)
                    })
                    .absolute()
                    .left(relative((i as f64 * step / total) as f32))
                    .whitespace_nowrap()
                    // The last mark can sit on the edge of the chart.
                    .when(i as f64 * step / total > 0.94, |d| d.ml(px(-38.)))
                    .text_size(px(10.))
                    .text_color(t().sub)
                })),
        );
        let main = col()
            .child(
                row()
                    .gap(px(14.))
                    .pb(px(8.))
                    .child(
                        heading("Startup timeline", &format!("{} {}", s.app(), s.short()))
                            .flex_1()
                            .min_w_0(),
                    )
                    .child(legend(t().cyan, "Inferred from timestamps"))
                    .child(legend(t().raised, "Other stages"))
                    .child(self.session_picker("startup", s, cx)),
            )
            .when(stages.is_empty(), |d| {
                d.child(empty(
                    "No stage in this journal",
                    "The session ended before any stage was complete.",
                ))
            })
            .children(rows)
            .when(!stages.is_empty(), |d| d.child(axis))
            .when_some(series, |d, x| {
                d.child(
                    heading("Distribution", &format!("{} launches", x.samples.len()))
                        .mt(px(28.))
                        .mb(px(8.)),
                )
                .child(histogram(&x.samples, x.unit))
            });
        let shares = timeline::shares(&stages);
        // Both listeners own the displayed stages, even if selection changes.
        // A repaint builds neither payload and a click serializes one format.
        let session = s.id.clone();
        let application = s.package.clone();
        let stages = Rc::new(stages);
        let csv_stages = Rc::clone(&stages);
        let json = move || serde_json::json!({
            "session": session, "application": application, "total_ms": observed,
            "critical_basis": "timestamps_only",
            "stages": stages.iter().map(|x| serde_json::json!({"name": x.name, "start_ms": x.start, "end_ms": x.end, "critical": x.critical})).collect::<Vec<_>>(),
        });
        let csv = move || {
            let mut csv = String::from("stage,nested,start_ms,end_ms,critical\n");
            for x in csv_stages.iter() {
                writeln!(
                    csv, "\"{}\",{},{:.3},{:.3},{}",
                    x.name, x.nested, x.start, x.end, x.critical
                )
                .expect("writing into a String cannot fail");
            }
            csv
        };
        let name = format!("startup-{}", s.short());
        let (a, b) = (name.clone(), name);
        let side = col()
            .child(label("Inferred stages · share of observed time").pb(px(8.)))
            .children(shares.into_iter().take(6).map(|(name, r)| {
                col()
                    .gap(px(5.))
                    .pb(px(11.))
                    .child(row().font_family(MONO).text_size(px(12.)).child(grow().truncate().child(name)).child(div().text_color(t().muted).child(format!("{:.0}%", r * 100.))))
                    .child(progress(r as f32, t().cyan, 4.))
            }))
            .child(small("Inferred from the times in the journal: the stage that finished last before the next one began."))
            .when_some(series, |d, x| d.child(label("Scope of the headline").pt(px(22.)).pb(px(6.))).child(body(x.scope.clone())).child(small(x.conditions.clone()).pt(px(6.))))
            .child(label("Targets · not results").pt(px(22.)).pb(px(4.)))
            .children(["Cold open < 500 ms", "Warm open < 100 ms"].map(|g| {
                row().h(px(22.)).font_family(MONO).text_size(px(12.)).child(grow().child(g)).child(div().text_color(t().violet).child("target"))
            }))
            .child(
                row()
                    .pt(px(20.))
                    .gap(px(8.))
                    .child(button("json", "Export JSON", Look::Plain).on_click(cx.listener(move |this, _, _, cx| this.export(format!("{a}.json"), format!("{:#}\n", json()), cx))))
                    .child(button("csv", "Export CSV", Look::Plain).on_click(cx.listener(move |this, _, _, cx| this.export(format!("{b}.csv"), csv(), cx)))),
            );
        col()
            .children(head)
            .child(div().pt(px(24.)).child(split(main, side, 360., narrow)))
            .into_any_element()
    }
}
