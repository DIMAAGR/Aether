mod comparison;
mod timeline;

use super::when;
use crate::{
    studio::Studio,
    theme::{MONO, t},
    ui::*,
};
use aether_admin::{
    format,
    series::{self, Series},
    sessions::{Frames, Sample, Session},
};
use gpui::{AnyElement, Context, Div, div, prelude::*, px};

const TABS: [&str; 9] = [
    "Summary", "Startup", "CPU", "Memory", "Graphics", "IPC", "Storage", "Power", "Compare",
];
pub const HEADLINE: &str = "local-codec/startup-time-to-application";

fn bars(title: &str, list: Vec<(String, f64, String)>) -> Div {
    let most = list
        .iter()
        .map(|l| l.1)
        .fold(0f64, f64::max)
        .max(f64::EPSILON);
    col()
        .child(strong(title.to_string(), 13.).pb(px(10.)))
        .children(list.into_iter().map(|(name, v, text)| {
            row()
                .h(px(26.))
                .gap(px(14.))
                .child(
                    mono(name)
                        .flex_none()
                        .w(px(150.))
                        .truncate()
                        .text_size(px(12.))
                        .text_color(t().muted),
                )
                .child(grow().child(progress((v / most) as f32, t().cyan, 8.)))
                .child(
                    mono(text)
                        .flex_none()
                        .w(px(86.))
                        .text_size(px(12.))
                        .text_right(),
                )
        }))
}

impl Studio {
    /// Graphics and Performance draw only a snapshot for this exact session.
    pub fn frames_of(&self, s: &Session) -> std::sync::Arc<Frames> {
        self.data.frames.as_ref()
            .filter(|(id, path, _)| *id == s.id && *path == s.path)
            .map(|(_, _, frames)| frames.clone())
            .unwrap_or_default()
    }

    pub fn performance(&mut self, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let tab = self.view.perf.min(TABS.len() - 1);
        let tabs = row()
            .border_b_1()
            .border_color(t().line)
            .children(TABS.iter().enumerate().map(|(i, name)| {
                div()
                    .named(("perf", i))
                    .px(px(12.))
                    .py(px(8.))
                    .border_b_2()
                    .border_color(if i == tab {
                        t().cyan
                    } else {
                        gpui::transparent_black()
                    })
                    .text_color(if i == tab { t().text } else { t().muted })
                    .cursor_pointer()
                    .child(*name)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let previous = this.view.perf;
                        this.view.perf = i;
                        if previous != i && (previous == 4 || i == 4) {
                            this.acquire(cx);
                        }
                        cx.notify();
                    }))
            }));
        // Detail handlers borrow Studio mutably. Keep their source list alive
        // independently for this draw, without copying any session journals.
        let sessions = (tab != 0).then(|| self.data.sessions.clone());
        let session = sessions
            .as_ref()
            .and_then(|all| crate::collect::default(all, self.view.startup.as_deref()));
        let page = match (tab, session) {
            (0, _) => self.summary(cx),
            (_, None) => empty(
                "No session to measure",
                "Open an app with session records on, then come back.",
            )
            .into_any_element(),
            (1, Some(s)) => self.startup(s, narrow, cx),
            (8, Some(s)) => self.compare(s, cx),
            (n, Some(s)) => self.resource(n, s, narrow, cx),
        };
        col()
            .child(tabs)
            .child(div().pt(px(22.)).child(page))
            .into_any_element()
    }

    fn session_picker(
        &self,
        id: &'static str,
        s: &Session,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        self.dropdown(
            picker(id, format!("{} · {}", s.app(), s.short()))
                .font_family(MONO)
                .text_size(px(12.)),
            self.session_choices(Some(&s.id), |this, id, cx| {
                this.view.startup = Some(id);
                if this.view.perf == 4 {
                    this.acquire(cx);
                }
            }),
            cx,
        )
    }

    fn summary(&self, _: &mut Context<Self>) -> AnyElement {
        let list = &self.data.series;
        if list.is_empty() {
            return empty(
                "No measurement",
                "The laboratory journals are not in this checkout.",
            )
            .into_any_element();
        }
        let card = |s: &Series| {
            let st = s.stats()?;
            Some(
                col()
                    .w(px(250.))
                    .p(px(14.))
                    .gap(px(4.))
                    .rounded(px(8.))
                    .bg(t().field)
                    .child(mono(s.id.clone()).truncate().text_color(t().sub))
                    .child(strong(format::value(st.median, s.unit), 20.))
                    .child(
                        mono(format!(
                            "P95 {} · n {}",
                            format::value(st.p95, s.unit),
                            st.n
                        ))
                        .text_color(t().muted),
                    )
                    .when_some(s.versus(), |d, v| {
                        d.child(
                            mono(format!(
                                "{:+.1}% vs {}",
                                v * 100.,
                                s.control.as_ref().map_or("", |c| &c.0)
                            ))
                            .truncate()
                            .text_color(if v <= 0. {
                                t().green
                            } else {
                                t().red
                            }),
                        )
                    })
                    .when_some(s.goal, |d, g| {
                        d.child(
                            mono(format!("goal {}", format::value(g, s.unit)))
                                .text_color(t().violet),
                        )
                    }),
            )
        };
        col()
            .children(series::Kind::ALL.into_iter().filter_map(|k| {
                let some: Vec<_> = list.iter().filter(|s| s.kind == k).filter_map(card).collect();
                (!some.is_empty()).then(|| {
                    col()
                        .pb(px(28.))
                        .child(strong(k.name(), 13.).pb(px(10.)))
                        .child(div().flex().flex_wrap().gap(px(12.)).children(some))
                })
            }))
            .child(small("Each number keeps its own scope. Results of different scopes are not added or compared."))
            .into_any_element()
    }

    fn resource(
        &mut self,
        tab: usize,
        s: &Session,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let sampled = s.totals();
        if sampled.is_none() && tab != 4 {
            return col()
                .child(row().justify_end().child(self.session_picker("resource", s, cx)))
                .child(empty(
                    "The runtime sampled no worker of this session",
                    "Only the SystemServer and Hybrid regimes publish worker samples (AET-165). Launch measurements of every regime are on the Benchmarks page.",
                ))
                .into_any_element();
        }
        let t0 = sampled.unwrap_or_default();
        let by = |f: &dyn Fn(&Sample) -> f64,
                  text: &dyn Fn(f64) -> String|
         -> Vec<(String, f64, String)> {
            let mut l: Vec<_> = s
                .workers
                .iter()
                .filter_map(|w| Some((w.name.clone(), f(w.last.as_ref()?))))
                .filter(|w| w.1 > 0.)
                .map(|(n, v)| (n, v, text(v)))
                .collect();
            l.sort_by(|a, b| b.1.total_cmp(&a.1));
            l
        };
        let count = |v: f64| format!("{v:.0}");
        let bytes = |v: f64| format::bytes(v as u64);
        type Facts = Vec<(&'static str, String)>;
        let (charts, facts, ids, note): (Vec<Div>, Facts, &[&str], &str) = match tab {
            2 => (
                vec![
                    bars(
                        "Processor time by worker",
                        by(&|x| x.cpu_ms, &format::millis),
                    ),
                    bars("Threads by worker", by(&|x| f64::from(x.threads), &count)),
                ],
                vec![
                    ("total", format::millis(t0.cpu_ms)),
                    ("threads", t0.threads.to_string()),
                    ("switches", t0.switches.to_string()),
                ],
                &["cpu/", "counter/sampled-cpu"],
                "User and system time from the last sample of each worker.",
            ),
            3 => (
                vec![
                    bars(
                        "Physical footprint by worker",
                        by(&|x| x.footprint as f64, &bytes),
                    ),
                    bars("Resident by worker", by(&|x| x.resident as f64, &bytes)),
                ],
                vec![
                    ("footprint", format::bytes(t0.footprint)),
                    ("resident", format::bytes(t0.resident)),
                    ("page-ins", t0.pageins.to_string()),
                ],
                &["memory/"],
                "Samples of different workers are not simultaneous. Resident pages can be shared and counted twice.",
            ),
            4 => {
                let frames = self.frames_of(s);
                let gaps = frames.intervals();
                let chart = col()
                    .child(strong("Interval between presentation receipts", 13.).pb(px(10.)))
                    .child(if gaps.is_empty() {
                        body("This session has no presentation receipt.")
                    } else {
                        line(
                            gaps.iter().map(|g| *g as f32).collect(),
                            vec![(16.7, "16.7 ms".into())],
                            t().cyan,
                            140.,
                        )
                    });
                let opt = |v: Option<f64>| v.map_or("—".into(), format::millis);
                (
                    vec![chart],
                    vec![
                        ("window prepared", opt(frames.window_prepare_ms)),
                        ("first receipt to display", opt(frames.first_frame_ms)),
                        ("mean receipt to display", opt(frames.receipt_ms)),
                        ("presented", frames.times.len().to_string()),
                        ("dropped", frames.dropped.to_string()),
                    ],
                    &["counter/window"],
                    "An app that is not animating presents only when it changes, so an interval is not a frame rate. Input latency has no measurement yet.",
                )
            }
            5 => (
                vec![
                    bars(
                        "Mach messages and traps by worker",
                        by(&|x| x.mach_calls as f64, &count),
                    ),
                    bars(
                        "Unix system calls by worker",
                        by(&|x| x.unix_calls as f64, &count),
                    ),
                ],
                vec![
                    ("Mach calls", t0.mach_calls.to_string()),
                    ("Unix calls", t0.unix_calls.to_string()),
                    ("switches", t0.switches.to_string()),
                ],
                &["host/readiness"],
                "The broker does not publish Binder transactions yet. These are host calls of each worker.",
            ),
            6 => (
                vec![
                    bars("Written by worker", by(&|x| x.disk_write as f64, &bytes)),
                    bars("Read by worker", by(&|x| x.disk_read as f64, &bytes)),
                ],
                vec![
                    ("read", format::bytes(t0.disk_read)),
                    ("written", format::bytes(t0.disk_write)),
                    ("page-ins", t0.pageins.to_string()),
                ],
                &["counter/package-scan", "host/inode"],
                "Bytes that reached the disk. Pages served from the cache do not appear.",
            ),
            _ => (
                vec![
                    bars(
                        "Interrupt wakeups by worker",
                        by(&|x| x.interrupt_wakeups as f64, &count),
                    ),
                    bars(
                        "Idle wakeups by worker",
                        by(&|x| x.idle_wakeups as f64, &count),
                    ),
                ],
                vec![
                    ("interrupt", t0.interrupt_wakeups.to_string()),
                    ("idle", t0.idle_wakeups.to_string()),
                    (
                        "per second",
                        format!(
                            "{:.0}",
                            (t0.interrupt_wakeups + t0.idle_wakeups) as f64
                                / (s.elapsed() / 1000.).max(0.1)
                        ),
                    ),
                ],
                &["power/"],
                "Wakeups accumulate from the start of each worker to its last sample.",
            ),
        };
        let related: Vec<_> = self
            .data
            .series
            .iter()
            .filter(|x| ids.iter().any(|i| x.id.starts_with(i)))
            .cloned()
            .collect();
        let main = col()
            .child(
                row()
                    .flex_wrap()
                    .gap(px(24.))
                    .children(facts.into_iter().map(|(k, v)| metric(k, v)))
                    .child(grow())
                    .child(self.session_picker("resource", s, cx)),
            )
            .children(charts.into_iter().map(|c| c.pt(px(28.))))
            .child(small(note).pt(px(20.)));
        let side = col()
            .child(label("Session").pb(px(6.)))
            .child(pair("App", s.app(), 90.))
            .child(pair("Started", when(s.started), 90.))
            .child(pair("Lasted", format::seconds(s.elapsed() / 1000.), 90.))
            .when(!s.origin.is_empty(), |d| {
                d.child(pair("Origin", s.origin.clone(), 90.))
            })
            .child(label("Recorded measurements").pt(px(20.)).pb(px(6.)))
            .when(related.is_empty(), |d| {
                d.child(body("No laboratory series covers this resource."))
            })
            .children(related.iter().filter_map(|x| {
                let st = x.stats()?;
                Some(
                    col()
                        .py(px(8.))
                        .border_b_1()
                        .border_color(t().line)
                        .child(mono(x.id.clone()).truncate().text_size(px(12.)))
                        .child(
                            mono(format!(
                                "median {} · P95 {} · n {}",
                                format::value(st.median, x.unit),
                                format::value(st.p95, x.unit),
                                st.n
                            ))
                            .text_color(t().muted),
                        ),
                )
            }));
        split(main, side, 360., narrow).into_any_element()
    }
}
