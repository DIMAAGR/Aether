use super::{age, applications::NO_STOP, gate, running, when};
use crate::{
    collect::{Page, Scope},
    presenter,
    studio::{Studio, now},
    theme::{MONO, t},
    ui::*,
};
use aether_admin::{format, gates, sessions::Session};
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};

fn percent(v: f32) -> String {
    format!("{v:.1}%")
}

impl Studio {
    fn expand(&self, key: String, open: bool, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .named(SharedString::from(format!("expand-{key}")))
            .flex_none()
            .w(px(18.))
            .h(px(20.))
            .flex()
            .items_center()
            .justify_center()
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
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                if !this.view.open.remove(&key) {
                    this.view.open.insert(key.clone());
                }
                this.acquire(cx);
                cx.notify();
            }))
    }

    pub fn runtime(&mut self, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let d = &self.data;
        let live: Vec<Session> = d.live().cloned().collect();
        let usage = d.usage.values();
        let (mut cpu, mut memory, mut threads, mut files) = (0., 0, 0, 0);
        for l in usage {
            cpu += l.now().unwrap_or(0.);
            memory += l.resident();
            threads += l.threads();
            files += l.descriptors();
        }
        let first = live.iter().map(|s| s.started).min();
        let head = row()
            .flex_wrap()
            .gap(px(24.))
            .child(
                row()
                    .gap(px(8.))
                    .child(dot(if live.is_empty() { t().sub } else { t().green }, 8.))
                    .child(strong(
                        if live.is_empty() {
                            "Runtime idle"
                        } else {
                            "Runtime running"
                        },
                        18.,
                    ))
                    .when_some(first, |d, at| {
                        d.child(
                            mono(format!("up {}", format::clock(now().saturating_sub(at))))
                                .text_size(px(12.))
                                .text_color(t().muted),
                        )
                    }),
            )
            .when(!live.is_empty(), |d| {
                d.child(metric("CPU", percent(cpu)))
                    .child(metric("Resident", format::bytes(memory)))
                    .child(metric("Threads", threads.to_string()))
                    .child(metric("Descriptors", files.to_string()))
            })
            .child(grow())
            .child(small("Closing Studio never stops the runtime or its apps."));
        let Some(current) = self.default_session(&self.view.session).cloned() else {
            return col().child(head).child(empty("No session recorded", "Open an installed app. Its session appears here while it runs and stays in the list when its journal is kept.")).into_any_element();
        };
        let mut rows: Vec<AnyElement> = Vec::new();
        for s in &live {
            rows.push(self.session_row(s, current.id == s.id, cx));
            // The selected live session opens by itself.
            let key = format!("session:{}", s.id);
            let toggled = self.view.open.contains(&key);
            if (current.id == s.id) == toggled {
                continue;
            }
            let Some(l) = self.data.usage.get(&s.id) else {
                continue;
            };
            for p in &l.processes {
                let key = format!("pid:{}", p.pid);
                let open = self.view.open.contains(&key);
                rows.push(
                    row()
                        .h(px(30.))
                        .pl(px(24.))
                        .pr(px(8.))
                        .gap(px(6.))
                        .child(self.expand(key, open, cx))
                        .child(
                            grow()
                                .truncate()
                                .font_family(MONO)
                                .text_size(px(12.5))
                                .child(format!("pid {} · {}", p.pid, p.name)),
                        )
                        .child(
                            mono(p.cpu.map_or("—".into(), percent))
                                .w(px(60.))
                                .text_size(px(12.5))
                                .text_color(t().muted)
                                .text_right(),
                        )
                        .child(
                            mono(format::bytes(p.usage.resident))
                                .w(px(80.))
                                .text_size(px(12.5))
                                .text_color(t().muted)
                                .text_right(),
                        )
                        .into_any_element(),
                );
                if open {
                    for th in &p.threads {
                        rows.push(
                            row()
                                .h(px(26.))
                                .pl(px(56.))
                                .pr(px(8.))
                                .child(
                                    grow()
                                        .truncate()
                                        .font_family(MONO)
                                        .text_size(px(12.))
                                        .text_color(t().muted)
                                        .child(format!(
                                            "tid {:x} · {}",
                                            th.id & 0xff_ffff,
                                            if th.name.is_empty() {
                                                "unnamed"
                                            } else {
                                                &th.name
                                            }
                                        )),
                                )
                                .child(
                                    mono(percent(th.cpu))
                                        .w(px(60.))
                                        .text_size(px(12.))
                                        .text_color(t().muted)
                                        .text_right(),
                                )
                                .child(div().w(px(80.)))
                                .into_any_element(),
                        );
                    }
                }
            }
        }
        let ended: Vec<Session> = self
            .data
            .sessions
            .iter()
            .filter(|s| !s.is_live())
            .take(14)
            .cloned()
            .collect();
        let main = col()
            .child(
                row()
                    .h(px(28.))
                    .px(px(8.))
                    .child(label("Session · process · thread").flex_1().pl(px(16.)))
                    .child(label("CPU").w(px(60.)).text_right())
                    .child(label("Resident").w(px(80.)).text_right()),
            )
            .when(live.is_empty(), |d| d.child(body("Nothing is running. No process stays behind between sessions.").px(px(24.)).py(px(12.))))
            .children(rows)
            .child(label("Recent sessions").pt(px(28.)).pb(px(6.)).pl(px(24.)))
            .children(ended.iter().map(|s| self.session_row(s, current.id == s.id, cx)))
            .child(small("Ended sessions show the processor time and the footprint their workers last reported.").pl(px(24.)).pt(px(12.)));
        let side = self.session_detail(&current, cx);
        col()
            .child(head)
            .child(div().pt(px(20.)).child(split(main, side, 556., narrow)))
            .into_any_element()
    }

    fn session_row(&self, s: &Session, on: bool, cx: &mut Context<Self>) -> AnyElement {
        let (color, state) = running(s);
        let live = s.is_live();
        let usage = self.data.usage.get(&s.id);
        let id = s.id.clone();
        let key = format!("session:{}", s.id);
        let totals = s.totals();
        let (cpu, memory) = match usage {
            Some(u) if live => (
                u.now().map_or("—".into(), percent),
                format::bytes(u.resident()),
            ),
            _ => (
                format::millis(totals.cpu_ms),
                format::bytes(totals.footprint),
            ),
        };
        row()
            .named(SharedString::from(format!("session-{}", s.id)))
            .h(tall(34.))
            .px(px(8.))
            .gap(px(8.))
            .rounded(px(4.))
            .when(on, |d| d.bg(t().raised))
            .cursor_pointer()
            .child(if live {
                self.expand(key.clone(), on != self.view.open.contains(&key), cx)
                    .into_any_element()
            } else {
                div().w(px(10.)).into_any_element()
            })
            .child(dot(color, 6.))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child(format!("{} · {}", s.short(), s.app())),
            )
            .when(state != "Running" && state != "Ended", |d| {
                d.child(mono(state.to_lowercase()).text_color(color))
            })
            .child(
                grow().child(
                    mono(if live { String::new() } else { age(s.started) })
                        .truncate()
                        .text_color(t().sub),
                ),
            )
            .child(
                mono(cpu)
                    .w(px(64.))
                    .text_size(px(12.5))
                    .text_color(t().muted)
                    .text_right(),
            )
            .child(
                mono(memory)
                    .w(px(76.))
                    .text_size(px(12.5))
                    .text_color(t().muted)
                    .text_right(),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.view.session = Some(id.clone());
                cx.notify();
            }))
            .into_any_element()
    }

    fn session_detail(&self, s: &Session, cx: &mut Context<Self>) -> impl IntoElement {
        let (color, state) = running(s);
        let usage = self.data.usage.get(&s.id).filter(|_| s.is_live());
        let totals = s.totals();
        let last = s.events.last();
        let chart = match usage {
            Some(u) if u.cpu.len() > 1 => {
                col()
                    .child(label("CPU · last 60 s"))
                    .child(div().pt(px(8.)).child(line(
                        u.cpu.iter().copied().collect(),
                        vec![],
                        t().cyan,
                        72.,
                    )))
            }
            Some(_) => col()
                .child(label("CPU · last 60 s"))
                .child(body("Collecting the first samples").py(px(26.))),
            None => {
                let mut parts: Vec<_> = s.workers.iter().filter(|w| w.last.cpu_ms > 0.).collect();
                parts.sort_by(|a, b| b.last.cpu_ms.total_cmp(&a.last.cpu_ms));
                let most = parts.first().map_or(1., |w| w.last.cpu_ms);
                col().child(label("Processor time by worker")).child(
                    col()
                        .pt(px(8.))
                        .gap(px(6.))
                        .children(parts.into_iter().take(5).map(|w| {
                            row()
                                .gap(px(12.))
                                .child(
                                    mono(w.name.clone())
                                        .w(px(130.))
                                        .truncate()
                                        .text_color(t().muted),
                                )
                                .child(grow().child(progress(
                                    (w.last.cpu_ms / most) as f32,
                                    t().cyan,
                                    5.,
                                )))
                                .child(mono(format::millis(w.last.cpu_ms)).w(px(64.)).text_right())
                        })),
                )
            }
        };
        let cells: Vec<(&str, String)> = match usage {
            Some(u) => vec![
                ("CPU", u.now().map_or("—".into(), percent)),
                ("Physical", format::bytes(u.footprint())),
                ("Resident", format::bytes(u.resident())),
                ("Descriptors", u.descriptors().to_string()),
                ("I/O", format!("{}/s", format::bytes(u.io as u64))),
                ("Threads", u.threads().to_string()),
                ("Uptime", format::clock(now().saturating_sub(s.started))),
                (
                    "Last event",
                    last.map_or("—".into(), |e| {
                        format::time(s.started + (e.ms / 1000.) as u64)
                    }),
                ),
                (
                    "Shutdown",
                    if s.at("session.stop.requested").is_some() {
                        "requested".into()
                    } else {
                        "not requested".into()
                    },
                ),
            ],
            None => vec![
                ("Processor time", format::millis(totals.cpu_ms)),
                ("Physical", format::bytes(totals.footprint)),
                ("Resident", format::bytes(totals.resident)),
                ("Processes", s.workers.len().to_string()),
                ("Disk read", format::bytes(totals.disk_read)),
                ("Disk written", format::bytes(totals.disk_write)),
                ("Lasted", format::seconds(s.duration / 1000.)),
                ("Started", when(s.started)),
                (
                    "Shutdown",
                    s.at("session.stop.requested")
                        .map_or("not recorded".into(), |_| "confirmed".into()),
                ),
            ],
        };
        let held: Vec<_> = gates::tree(s)
            .into_iter()
            .filter(|g| !matches!(g.state, gates::State::NotObserved))
            .collect();
        let (logs, inspect, window) = (s.id.clone(), s.id.clone(), s.id.clone());
        col()
            .child(
                row()
                    .child(grow().truncate().child(strong(format!("{} · {}", s.short(), s.app()), 16.)))
                    .child(mono(state.to_uppercase()).text_color(color)),
            )
            .child(mono([s.package.as_str(), s.origin.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")).truncate().text_color(t().sub))
            .child(div().pt(px(24.)).child(chart))
            .child(div().flex().flex_wrap().pt(px(24.)).children(cells.into_iter().map(|(k, v)| metric(k, v).w(gpui::relative(0.333)).pb(px(14.)))))
            .child(label("Resources of this session").pt(px(8.)).pb(px(4.)))
            .children(held.iter().take(8).map(|g| {
                row()
                    .h(px(25.))
                    .child(grow().truncate().font_family(MONO).text_size(px(12.5)).child(g.definition.id))
                    .child(mono(g.state.name()).text_color(gate(g.state)))
            }))
            .child(link("inspector", "Open in QGK Inspector").pt(px(8.)).on_click(cx.listener(move |this, _, _, cx| {
                this.view.gate_session = Some(inspect.clone());
                this.go(Page::Qgk, cx);
            })))
            .child(
                row()
                    .pt(px(20.))
                    .gap(px(8.))
                    .when(s.is_live(), |d| d.child(unavailable("stop", "Request stop", NO_STOP)))
                    .when(presenter::window(s).is_some(), |d| {
                        d.child(button("window", "Open window", Look::Plain).on_click(cx.listener(move |this, _, _, cx| this.show_window(&window, cx))))
                    })
                    .child(button("logs", "Logs", Look::Plain).on_click(cx.listener(move |this, _, _, cx| this.logs_of(Scope::Session(logs.clone()), cx)))),
            )
            .child(small("Actions use authorized runtime contracts. Studio never signals host processes directly.").pt(px(20.)))
    }
}
