use super::{age, applications::NO_STOP, gate, running, when};
use crate::{
    collect::{Page, Scope, SessionChoice},
    presenter,
    studio::{Studio, now},
    theme::{MONO, t},
    ui::*,
};
use aether_admin::{
    format, gates,
    meter::Live,
    sessions::{APP, Session},
};
use gpui::{AnyElement, Context, Div, SharedString, div, prelude::*, px};

fn percent(v: f32) -> String {
    format!("{v:.1}%")
}
/// Part of the system a worker belongs to.
fn component(worker: &str) -> &'static str {
    match worker {
        APP => "App and ART",
        "aether" => "Aether Core",
        "managed" => "SystemServer",
        "renderer" | "preview" | "aether-preview" | "graphics-allocator" => "Graphics",
        "manager" | "servicemanager" => "Binder manager",
        _ => "Native services",
    }
}
/// `(component, CPU, physical memory, processes)`, largest first.
fn components(l: &Live) -> Vec<(&'static str, f32, u64, usize)> {
    let mut all: Vec<(&'static str, f32, u64, usize)> = Vec::new();
    for p in &l.processes {
        let name = component(&p.name);
        let at = all.iter().position(|c| c.0 == name).unwrap_or_else(|| {
            all.push((name, 0., 0, 0));
            all.len() - 1
        });
        all[at].1 += p.cpu.unwrap_or(0.);
        all[at].2 += p.usage.footprint;
        all[at].3 += 1;
    }
    all.sort_by_key(|c| std::cmp::Reverse(c.2));
    all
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
        // Rendering borrows the same snapshot throughout. Only IDs captured
        // by a later click need to outlive it, not the sessions' journals.
        let live: Vec<&Session> = d.live().collect();
        let usage = d.usage.values();
        let (mut cpu, mut memory, mut threads, mut files) = (0., 0, 0, 0);
        for l in usage {
            cpu += l.now().unwrap_or(0.);
            memory += l.footprint();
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
                    .child(metric("Physical", format::bytes(memory)))
                    .child(metric("Threads", threads.to_string()))
                    .child(metric("Descriptors", files.to_string()))
            })
            .when_some(d.pressure, |el, p| {
                el.child(metric("Memory pressure of the Mac", p.name()))
            })
            .child(grow())
            .child(small("Closing Studio never stops the runtime or its apps."));
        let Some(current) = self.default_session(&self.view.session) else {
            return col().child(head).child(empty("No session recorded", "Open an installed app. Its session appears here while it runs and stays in the list when its journal is kept.")).into_any_element();
        };
        let mut rows: Vec<AnyElement> = Vec::new();
        // A private run is listed by what the host shows and nothing else.
        for x in &self.data.runs {
            rows.push(
                row()
                    .named(SharedString::from(format!("run-{}", x.pid)))
                    .h(tall(34.))
                    .px(px(8.))
                    .gap(px(8.))
                    .child(div().w(px(18.)))
                    .child(dot(t().cyan, 6.))
                    .child(div().child(x.title()))
                    .child(super::regime_tag(Some(x.regime)))
                    .child(grow())
                    .child(
                        mono(format!(
                            "{} · pid {} · up {}",
                            super::diagnostics::plural(x.processes.len(), "process").replace("processs", "processes"),
                            x.pid,
                            format::clock(now().saturating_sub(x.at))
                        ))
                        .text_color(t().muted),
                    )
                    .when(x.private, |d| {
                        d.tooltip(tip("Started with --no-evidence. Studio counts its processes and reads nothing else."))
                    })
                    .into_any_element(),
            );
        }
        for &s in &live {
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
                            mono(format::bytes(p.usage.footprint))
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
        let ended = self
            .data
            .sessions
            .iter()
            .filter(|s| !s.is_live())
            .take(14);
        let main = col()
            .child(
                row()
                    .h(px(28.))
                    .px(px(8.))
                    .child(label("Session · process · thread").flex_1().pl(px(16.)))
                    .child(label("CPU").w(px(60.)).text_right())
                    .child(label("Physical").w(px(80.)).text_right()),
            )
            .when(live.is_empty() && self.data.runs.is_empty(), |d| d.child(body("Nothing is running. No process stays behind between sessions.").px(px(24.)).py(px(12.))))
            .children(rows)
            .child(label("Recent sessions").pt(px(28.)).pb(px(6.)).pl(px(24.)))
            .children(ended.map(|s| self.session_row(s, current.id == s.id, cx)))
            .child(small("Ended sessions show what their workers last reported. The runtime samples workers in the SystemServer and Hybrid regimes only (AET-165).").pl(px(24.)).pt(px(12.)));
        let side = self.session_detail(current, cx);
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
                format::bytes(u.footprint()),
            ),
            _ => totals.map_or(("not sampled".into(), String::new()), |t| {
                (format::millis(t.cpu_ms), format::bytes(t.footprint))
            }),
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
            .when(s.regime.is_some(), |d| d.child(super::regime_tag(s.regime)))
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
                    .flex_none()
                    .min_w(px(64.))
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

    /// Heap of each runtime of the session, as ART logged it.
    fn art(&self, s: &Session) -> Option<Div> {
        let (id, all) = &*self.data.art;
        if *id != s.id || all.is_empty() {
            return None;
        }
        Some(
            col()
                .pt(px(8.))
                .pb(px(12.))
                .child(label("ART runtimes").pb(px(4.)))
                .children(all.iter().map(|r| {
                    let state = match r.heap {
                        Some((used, limit)) => {
                            format!("{} of {}", format::bytes(used), format::bytes(limit))
                        }
                        None => "no collection reported".into(),
                    };
                    col()
                        .py(px(5.))
                        .child(
                            row()
                                .gap(px(12.))
                                .child(
                                    grow()
                                        .truncate()
                                        .font_family(MONO)
                                        .text_size(px(12.5))
                                        .child(r.process.clone()),
                                )
                                .child(mono(state).text_color(if r.heap.is_some() {
                                    t().text
                                } else {
                                    t().sub
                                })),
                        )
                        .child(
                            mono(if r.reported == 0 {
                                format!("pid {} · collector {}", r.pid, r.collector)
                            } else {
                                format!(
                                    "pid {} · collector {} · {} · {} freed · longest pause {}",
                                    r.pid,
                                    if r.collector.is_empty() {
                                        "not recorded"
                                    } else {
                                        &r.collector
                                    },
                                    super::diagnostics::plural(r.reported, "collection"),
                                    format::bytes(r.freed),
                                    format::millis(r.longest_ms)
                                )
                            })
                            .truncate()
                            .text_size(px(11.))
                            .text_color(t().sub),
                        )
                }))
                .child(
                    small("ART logs only slow or requested collections. Heap is the size after the last one it logged.")
                        .pt(px(4.)),
                ),
        )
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
                let mut parts: Vec<(&str, f64)> = s
                    .workers
                    .iter()
                    .filter_map(|w| Some((w.name.as_str(), w.last.as_ref()?.cpu_ms)))
                    .filter(|w| w.1 > 0.)
                    .collect();
                parts.sort_by(|a, b| b.1.total_cmp(&a.1));
                let most = parts.first().map_or(1., |w| w.1);
                let none = parts.is_empty();
                col().child(label("Processor time by worker")).child(
                    col()
                        .pt(px(8.))
                        .gap(px(6.))
                        .when(none, |d| {
                            d.child(body("The runtime sampled no worker of this session. That is missing data, not an idle session."))
                        })
                        .children(parts.into_iter().take(6).map(|(name, ms)| {
                            row()
                                .gap(px(12.))
                                .child(
                                    mono(name.to_string())
                                        .w(px(130.))
                                        .truncate()
                                        .text_color(t().muted),
                                )
                                .child(grow().child(progress((ms / most) as f32, t().cyan, 5.)))
                                .child(mono(format::millis(ms)).w(px(64.)).text_right())
                        })),
                )
            }
        };
        let parts = usage.map(|u| {
            let all = components(u);
            let most = all.first().map_or(1, |c| c.2).max(1);
            col()
                .pt(px(20.))
                .child(label("Physical memory by component").pb(px(6.)))
                .children(all.into_iter().map(|(name, cpu, bytes, n)| {
                    row()
                        .h(px(24.))
                        .gap(px(12.))
                        .child(
                            div()
                                .w(px(130.))
                                .truncate()
                                .text_color(t().muted)
                                .child(name),
                        )
                        .child(grow().child(progress(bytes as f32 / most as f32, t().cyan, 5.)))
                        .child(mono(format::bytes(bytes)).w(px(76.)).text_right())
                        .child(
                            mono(percent(cpu))
                                .w(px(52.))
                                .text_right()
                                .text_color(t().muted),
                        )
                        .child(
                            mono(format!("{n}×"))
                                .w(px(24.))
                                .text_right()
                                .text_color(t().sub),
                        )
                }))
        });
        let absent = || "not sampled".to_string();
        let sampled = |f: &dyn Fn(&aether_admin::sessions::Sample) -> String| {
            totals.as_ref().map_or_else(absent, f)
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
                ("Processor time", sampled(&|t| format::millis(t.cpu_ms))),
                ("Physical", sampled(&|t| format::bytes(t.footprint))),
                ("Resident", sampled(&|t| format::bytes(t.resident))),
                ("Processes", s.workers.len().to_string()),
                ("Disk read", sampled(&|t| format::bytes(t.disk_read))),
                ("Disk written", sampled(&|t| format::bytes(t.disk_write))),
                ("Lasted", format::seconds(s.duration / 1000.)),
                ("Started", when(s.started)),
                (
                    "Shutdown",
                    if s.at("session.stop.requested").is_some() || s.at("activity.reaped").is_some()
                    {
                        "in order".into()
                    } else {
                        "not recorded".into()
                    },
                ),
            ],
        };
        let held: Vec<_> = gates::tree(s)
            .into_iter()
            .filter(|g| !matches!(g.state, gates::State::NotObserved))
            .collect();
        let logs = Scope::Session(s.id.clone()).at(&s.path);
        let inspect = SessionChoice::from_session(s);
        let window = s.id.clone();
        let graphics = s.id.clone();
        col()
            .child(
                row()
                    .child(grow().truncate().child(strong(format!("{} · {}", s.short(), s.app()), 16.)))
                    .child(mono(state.to_uppercase()).text_color(color)),
            )
            .child(mono([s.package.as_str(), s.origin.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")).truncate().text_color(t().sub))
            .children(s.failure.clone().map(|f| notice(f).pt(px(12.))))
            .child(div().pt(px(24.)).child(chart))
            .children(parts)
            .child(div().flex().flex_wrap().pt(px(24.)).children(cells.into_iter().map(|(k, v)| metric(k, v).w(gpui::relative(0.333)).pb(px(14.)))))
            .children(self.art(s))
            .when(!held.is_empty(), |d| d.child(label("Resources of this session").pt(px(8.)).pb(px(4.))))
            .children(held.iter().take(8).map(|g| {
                row()
                    .h(px(25.))
                    .child(grow().truncate().font_family(MONO).text_size(px(12.5)).child(g.definition.id))
                    .child(mono(g.state.name()).text_color(gate(g.state)))
            }))
            .child(link("inspector", "Services and gates").pt(px(8.)).on_click(cx.listener(move |this, _, _, cx| {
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
                    .child(button("to-graphics", "Windows and frames", Look::Plain).on_click(cx.listener(move |this, _, _, cx| {
                        this.view.session = Some(graphics.clone());
                        this.go(Page::Graphics, cx);
                    })))
                    .child(button("logs", "Logs", Look::Plain).on_click(cx.listener(move |this, _, _, cx| this.logs_of(logs.clone(), cx)))),
            )
            .child(small("Actions use authorized runtime contracts. Studio never signals host processes directly.").pt(px(20.)))
    }
}
