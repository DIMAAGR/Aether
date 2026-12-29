use super::{gate as tone, running};
use crate::{
    collect::{self, Page, Scope},
    studio::Studio,
    theme::{MONO, t},
    ui::*,
};
use aether_admin::{
    format,
    gates::{self, Gate, State, Step},
    sessions::Session,
};
use gpui::{
    AnyElement, Context, Hsla, PathBuilder, SharedString, Window, canvas, div, point, prelude::*,
    px, relative, uniform_list,
};

const NO_TRIM: &str = "Only the gate owner can decide a Trim request. Studio provides read-only inspection.";

fn step_color(s: Step) -> Hsla {
    match s {
        Step::In | Step::Execute | Step::Out => t().cyan,
        Step::Couple => t().violet,
        Step::Await => t().muted,
        Step::Free => t().green,
    }
}
fn holding(g: &Gate) -> bool {
    matches!(
        g.state,
        State::Acquired | State::Preparing | State::Retained | State::Draining
    )
}

// Admin has already validated the series and computed the totals. Move
// its ordered rows into this frame's list rather than rereading the session.
fn suspend_detail(
    g: &Gate,
    s: &Session,
    header: gpui::Div,
    summary: gates::SuspendSummary,
) -> AnyElement {
    let panel = col()
        .gap(px(12.))
        .child(header)
        .child(label("SuspendBlockers · broker journal"))
        .child(metric("Provider", g.definition.provider))
        .child(metric("Resource", g.definition.resource))
        .child(metric("Sharing scope", g.definition.scope))
        .child(metric("Depends on", g.definition.parent.unwrap_or("nothing")));
    if summary.state == State::NotObserved {
        return panel
            .child(body("No valid SuspendBlockers report in this session."))
            .into_any_element();
    }
    let panel = panel
        .child(body("Last report retained for each broker launch and endpoint. Current ownership is unconfirmed."))
        .when(summary.partial, |d| {
            d.child(notice("Partial history. Totals include only endpoints with complete records."))
        })
        .when(summary.endpoints.iter().any(|e| e.complete), |d| {
            d.child(
                div().flex().flex_wrap().children([
                    metric("Consumers", summary.consumers.to_string()).pr(px(16.)),
                    metric("Assertions", summary.resources.to_string()).pr(px(16.)),
                    metric("Activations", summary.activations.to_string()),
                ]),
            )
        });
    let count = summary.endpoints.len();
    let Some(report) = summary.endpoints.first() else {
        return panel
            .child(body("No valid report available."))
            .into_any_element();
    };
    let panel = panel
        .child(metric("Reported policy", report.policy()))
        .child(metric("Reported resource", report.resource()));
    const ROW_HEIGHT: f32 = 204.;
    let rows = uniform_list(
        SharedString::from(format!("suspend-{}", s.id)),
        count,
        move |range: std::ops::Range<usize>, _, _| {
            range.map(|i| {
                let endpoint = &summary.endpoints[i];
                let completeness = if endpoint.complete {
                    "Complete"
                } else {
                    "Incomplete"
                };
                let status = if endpoint.closed {
                    "Closed"
                } else {
                    "No closure reported"
                };
                col()
                    .h(px(ROW_HEIGHT))
                    .pt(px(8.))
                    .child(strong(
                        format!("Launch {} · Endpoint {}", endpoint.launch, endpoint.endpoint),
                        12.,
                    ))
                    .child(small(format!("{completeness} · {status}")))
                    .child(small(format!("Last report · {}", endpoint.state.name())))
                    .child(small(format!("Reason · {}", endpoint.reason)))
                    .child(small(format!(
                        "Consumers {} · Assertions {}",
                        endpoint.consumers, endpoint.resources
                    )))
                    .child(small(format!("Broker PID {}", endpoint.pid)))
                    .child(small(format!("Sequence {}", endpoint.sequence)))
                    .child(small(format!("Generation {}", endpoint.generation)))
                    .child(small(format!("Monotonic time {} ns", endpoint.monotonic_ns)))
            }).collect::<Vec<_>>()
        },
    )
    .w_full()
    .h(px(ROW_HEIGHT * count.min(3) as f32));
    panel.child(rows).into_any_element()
}

impl Studio {
    pub fn qgk(&mut self, narrow: bool, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        // Keep the published list alive across service_map's mutable borrow
        // without copying the selected session's journal.
        let sessions = std::sync::Arc::clone(&self.data.sessions);
        let Some(s) = collect::inspector(&sessions, self.view.gate_session.as_ref()) else {
            if self.view.gate_session.is_none() {
                return empty("No session recorded", "Gates are derived from the journal a session publishes. Open an app to create one.").into_any_element();
            }
            return empty("Session unavailable", "The selected session is missing or ambiguous. Choose a session to inspect.")
                .child(self.inspector_picker(None, cx))
                .into_any_element();
        };
        let needle = self.inputs.gates.read(cx).text().to_lowercase();
        let mode = self.view.gates;
        let top = row()
            .flex_wrap()
            .gap(px(12.))
            .child(field(&self.inputs.gates, 240.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(t().muted)
                    .child("Session"),
            )
            .child(self.inspector_picker(Some(s), cx))
            .child(super::regime_tag(s.regime))
            .child({
                let (c, text) = running(s);
                row()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .text_color(c)
                    .child(dot(c, 6.))
                    .child(text)
            })
            .child(grow())
            .child(
                segments().children(
                    ["Services", "Gates", "Timeline", "Graph"]
                        .into_iter()
                        .enumerate()
                        .map(|(i, name)| {
                            segment(name, name, i == mode).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.view.gates = i;
                                    cx.notify();
                                },
                            ))
                        }),
                ),
            );
        if mode == 0 {
            let map = self.service_map(s, &needle, narrow, cx);
            return col()
                .child(top)
                .child(div().pt(px(18.)).child(map))
                .into_any_element();
        }
        // A refreshed session may reuse its ID. Keep the tree and detail
        // together even if filtering hides the selected row.
        let (tree, suspend) = if self.view.gate.as_deref() == Some(gates::SUSPEND_ID) {
            let (tree, summary) = gates::tree_with_suspend(s);
            (tree, Some(summary))
        } else {
            (gates::tree(&s), None)
        };
        let shown: Vec<&Gate> = tree
            .iter()
            .filter(|g| {
                needle.is_empty()
                    || format!("{} {}", g.definition.id, g.definition.provider)
                        .to_lowercase()
                        .contains(&needle)
            })
            .collect();
        // Filtering hides rows but keeps the detail of the selected gate.
        let chosen = self.view.gate.as_deref().unwrap_or("display.buffers");
        let current = tree
            .iter()
            .find(|g| g.definition.id == chosen)
            .or_else(|| tree.first());
        let main = match mode {
            2 => self.gate_timeline(&shown, s, cx),
            3 => self.gate_graph(&shown, cx),
            _ => self.gate_tree(&shown, &tree, cx),
        };
        let page = match current {
            None => main,
            Some(g) if mode == 1 && !narrow => div()
                .flex()
                .gap(px(32.))
                .child(div().flex_none().w(px(372.)).child(main))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .pl(px(32.))
                        .border_l_1()
                        .border_color(t().line)
                        .child(self.gate_detail(g, s, suspend)),
                )
                .child(
                    div()
                        .flex_none()
                        .w(px(262.))
                        .pl(px(32.))
                        .border_l_1()
                        .border_color(t().line)
                        .child(self.gate_side(g, &tree, s, cx)),
                )
                .into_any_element(),
            Some(g) => col()
                .gap(px(32.))
                .child(main)
                .child(split(
                    self.gate_detail(g, s, suspend),
                    self.gate_side(g, &tree, s, cx),
                    300.,
                    narrow,
                ))
                .into_any_element(),
        };
        let warning = notice(
            "The session journal records owner snapshots and lifecycle events. Dormant is a reported state. Not observed means the session has no evidence for that gate.",
        );
        col()
            .child(top)
            .child(warning.pt(px(14.)))
            .child(div().pt(px(20.)).child(page))
            .into_any_element()
    }

    fn inspector_picker(
        &self,
        selected: Option<&Session>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let label = selected.map_or_else(
            || "Choose session".to_owned(),
            |s| format!("{} · {}", s.app(), s.short()),
        );
        let mut items = vec![super::choice(
            "Automatic",
            self.view.gate_session.is_none(),
            |this, cx| {
                this.view.gate_session = None;
                this.acquire(cx);
            },
        )];
        items.extend(self.data.sessions.iter().take(24).map(|s| {
            let target = collect::SessionChoice::from_session(s);
            let mut name = format!("{} · {} · {}", s.app(), s.short(), super::when(s.started));
            if let Some(regime) = s.regime {
                name.push_str(" · ");
                name.push_str(regime.title());
            }
            if !s.origin.is_empty() {
                name.push_str(" · ");
                name.push_str(&s.origin);
            }
            super::choice(
                name,
                self.view.gate_session.as_ref() == Some(&target),
                move |this, cx| {
                    this.view.gate_session = Some(target.clone());
                    this.acquire(cx);
                },
            )
        }));
        self.dropdown(picker("gate-session", label), items, cx)
    }

    fn gate_row(&self, id: &'static str, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let on = self.view.gate.as_deref().unwrap_or("display.buffers") == id;
        row()
            .named(SharedString::from(format!("gate-{id}")))
            .tooltip(tip(id))
            .rounded(px(4.))
            .when(on, |d| d.bg(t().raised))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.view.gate = Some(id.into());
                cx.notify();
            }))
    }

    fn gate_tree(&self, shown: &[&Gate], tree: &[Gate], cx: &mut Context<Self>) -> AnyElement {
        let observed = tree
            .iter()
            .filter(|g| g.state != State::NotObserved)
            .count();
        col()
            .child(
                row()
                    .gap(px(4.))
                    .pb(px(8.))
                    .child(strong("Capabilities", 13.))
                    .child(
                        div()
                            .text_color(t().muted)
                            .child(format!("· {observed} of {} observed", tree.len())),
                    ),
            )
            .child(
                row()
                    .h(px(28.))
                    .px(px(10.))
                    .child(label("Gate").flex_1())
                    .child(label("State").w(px(92.)))
                    .child(label("Users").w(px(50.)).text_right()),
            )
            .when(shown.is_empty(), |d| {
                d.child(body("No gate matches the filter.").p(px(10.)))
            })
            .children(shown.iter().map(|g| {
                let depth = g.depth();
                let users = g.snapshot.map(|snapshot| snapshot.consumers.to_string());
                let quiet = g.state == State::NotObserved;
                self.gate_row(g.definition.id, cx)
                    .h(tall(32.))
                    .px(px(10.))
                    .child(
                        row()
                            .flex_1()
                            .min_w_0()
                            .font_family(MONO)
                            .text_size(px(12.5))
                            .pl(px(depth.saturating_sub(1) as f32 * 14.))
                            .when(depth > 0, |d| {
                                d.child(div().w(px(14.)).text_color(t().sub).child("└"))
                            })
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(if quiet { t().sub } else { t().text })
                                    .child(g.definition.id),
                            ),
                    )
                    .child(mono(g.state.name()).w(px(92.)).text_color(tone(g.state)))
                    .child(
                        mono(users.unwrap_or_else(|| "—".into()))
                        .w(px(50.))
                        .truncate()
                        .text_right()
                        .text_color(t().muted),
                    )
            }))
            .child(
                small(
                    "Users shows a single owner's last reported consumer count. Select SuspendBlockers for counts by endpoint. Indentation shows dependencies.",
                )
                .pt(px(16.)),
            )
            .into_any_element()
    }

    fn gate_timeline(&self, shown: &[&Gate], s: &Session, cx: &mut Context<Self>) -> AnyElement {
        let end = s.elapsed().max(1.);
        let at = |ms: f64| relative((ms / end) as f32);
        col()
            .child(
                row()
                    .pb(px(6.))
                    .child(div().w(px(230.)))
                    .children((0..5).map(|i| {
                        mono(if i == 0 {
                            "0".into()
                        } else {
                            format::millis(end * f64::from(i) / 5.)
                        })
                        .flex_1()
                        .text_size(px(10.))
                        .text_color(t().sub)
                    })),
            )
            .children(shown.iter().map(|g| {
                let from = g.at(Step::In);
                let until = g.at(Step::Free).unwrap_or(end);
                let ready = g.at(Step::Couple);
                let out = g.at(Step::Out);
                let mut track = div().relative().flex_1().h_full();
                if let Some(snapshot) = g.snapshot {
                    track = track.child(
                        mono(format!("Owner snapshot · {}", snapshot.state.name()))
                            .text_color(tone(snapshot.state)),
                    );
                } else if g.definition.id == gates::SUSPEND_ID {
                    track = track.child(
                        mono(format!("Broker reports · {}", g.state.name()))
                            .text_color(tone(g.state)),
                    );
                } else if let Some(a) = from {
                    let held = out.unwrap_or(until).max(a);
                    let part = |x: f64, y: f64, c: Hsla| {
                        div()
                            .absolute()
                            .top(px(8.))
                            .h(px(10.))
                            .left(at(x))
                            .w(relative((((y - x) / end) as f32).max(0.002)))
                            .bg(c)
                    };
                    let start = ready.unwrap_or(a).clamp(a, held);
                    track = track
                        .child(part(a, start, t().violet.opacity(0.7)))
                        .child(part(start, held, t().cyan.opacity(0.8)))
                        .when(until > held, |d| {
                            d.child(part(held, until, t().amber.opacity(0.8)))
                        });
                }
                self.gate_row(g.definition.id, cx)
                    .h(px(26.))
                    .child(
                        mono(g.definition.id)
                            .flex_none()
                            .w(px(230.))
                            .truncate()
                            .pl(px(8. + g.depth() as f32 * 12.))
                            .text_size(px(12.))
                            .text_color(if from.is_some() || g.snapshot.is_some() || g.definition.id == gates::SUSPEND_ID {
                                t().text
                            } else {
                                t().sub
                            }),
                    )
                    .child(track)
            }))
            .child(
                row().pt(px(12.)).gap(px(18.)).children(
                    [
                        ("preparing", t().violet),
                        ("acquired", t().cyan),
                        ("releasing", t().amber),
                    ]
                    .map(|(n, c)| {
                        row()
                            .gap(px(6.))
                            .child(div().size(px(8.)).bg(c))
                            .child(mono(n).text_color(t().muted))
                    }),
                ),
            )
            .into_any_element()
    }

    fn gate_graph(&self, shown: &[&Gate], cx: &mut Context<Self>) -> AnyElement {
        const W: f32 = 188.;
        const H: f32 = 44.;
        const X: f32 = 237.;
        const Y: f32 = 56.;
        // Leaves take one line each and a parent sits beside its children.
        let mut place: Vec<(f32, f32)> = vec![(0., 0.); shown.len()];
        let mut line = 0.;
        for i in (0..shown.len()).rev() {
            let kids: Vec<f32> = (0..shown.len())
                .filter(|k| shown[*k].definition.parent == Some(shown[i].definition.id))
                .map(|k| place[k].1 / Y)
                .collect();
            let y = if kids.is_empty() {
                line += 1.;
                line - 1.
            } else {
                kids.iter().sum::<f32>() / kids.len() as f32
            };
            place[i] = (shown[i].depth() as f32 * X, y * Y);
        }
        let top = place.iter().map(|p| p.1).fold(0f32, f32::max);
        for p in &mut place {
            p.1 = top - p.1;
        }
        let edges: Vec<_> = (0..shown.len())
            .filter_map(|i| {
                let p = shown
                    .iter()
                    .position(|g| Some(g.definition.id) == shown[i].definition.parent)?;
                Some((place[p], place[i], holding(shown[i])))
            })
            .collect();
        let wide = place.iter().map(|p| p.0).fold(0f32, f32::max) + W;
        div()
            .named("graph")
            .w_full()
            .overflow_x_scroll()
            .child(
                div()
                    .relative()
                    .w(px(wide + 8.))
                    .h(px(top + H + 8.))
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |b, _, window, _| {
                                for (a, z, live) in &edges {
                                    let from =
                                        point(b.left() + px(a.0 + W), b.top() + px(a.1 + H / 2.));
                                    let to = point(b.left() + px(z.0), b.top() + px(z.1 + H / 2.));
                                    let mid = from.x + (to.x - from.x) / 2.;
                                    let mut p = PathBuilder::stroke(px(1.5));
                                    p.move_to(from);
                                    p.line_to(point(mid, from.y));
                                    p.line_to(point(mid, to.y));
                                    p.line_to(to);
                                    if let Ok(p) = p.build() {
                                        window
                                            .paint_path(p, if *live { t().cyan } else { t().sub });
                                    }
                                }
                            },
                        )
                        .absolute()
                        .size_full(),
                    )
                    .children(shown.iter().zip(place).map(|(&g, (x, y))| {
                        self.gate_row(g.definition.id, cx)
                            .absolute()
                            .left(px(x))
                            .top(px(y))
                            .w(px(W))
                            .h(px(H))
                            .px(px(10.))
                            .border_1()
                            .border_color(if holding(g) { t().cyan } else { t().line })
                            .bg(if self.view.gate.as_deref() == Some(g.definition.id) {
                                t().raised
                            } else {
                                t().field
                            })
                            .child(
                                col()
                                    .min_w_0()
                                    .child(mono(g.definition.id).truncate().text_size(px(12.)))
                                    .child(
                                        mono(g.state.name())
                                            .text_size(px(10.))
                                            .text_color(tone(g.state)),
                                    ),
                            )
                    })),
            )
            .into_any_element()
    }

    fn gate_detail(
        &self,
        g: &Gate,
        s: &Session,
        suspend: Option<gates::SuspendSummary>,
    ) -> AnyElement {
        let d = g.definition;
        let header = row()
            .child(grow().truncate().font_family(MONO).child(strong(d.id, 16.)))
            .child(mono(g.state.name()).text_color(tone(g.state)));
        if let Some(summary) = suspend.filter(|_| d.id == gates::SUSPEND_ID) {
            return suspend_detail(g, s, header, summary);
        }
        let explanation = body(gates::explain(g, s));
        if let Some(snapshot) = g.snapshot {
            // The last published state can differ from the session verdict.
            // A monotonic timestamp is not a lifecycle interval.
            let cells = [
                ("Reported state", snapshot.state.name().to_string()),
                ("Generation", snapshot.generation.to_string()),
                ("Owner PID", snapshot.pid.to_string()),
                ("Consumers", snapshot.consumers.to_string()),
                ("Resources", snapshot.resources.to_string()),
                ("Activations for PID", g.activations.to_string()),
            ];
            return col()
                .gap(px(12.))
                .child(header)
                .child(label("Owner snapshot · session journal"))
                .child(explanation)
                .child(
                    div().flex().flex_wrap().children(
                        cells.into_iter().map(|(key, value)| {
                            metric(key, value).w(relative(0.5)).pr(px(8.)).pb(px(12.))
                        }),
                    ),
                )
                .child(metric("Monotonic time (ns)", snapshot.monotonic_ns.to_string()))
                .child(metric("Resource", snapshot.resource))
                .child(metric("Retention policy", snapshot.policy))
                .child(metric("Owner reason", snapshot.reason))
                .child(metric("Provider", d.provider))
                .child(metric("Sharing scope", d.scope))
                .child(metric("Depends on", d.parent.unwrap_or("nothing")))
                .into_any_element();
        }
        if g.state == State::NotObserved {
            return col()
                .gap(px(12.))
                .child(header)
                .child(label("No observation in this session"))
                .child(explanation)
                .child(metric("Provider", d.provider))
                .child(metric("Catalog resource", d.resource))
                .child(metric("Depends on", d.parent.unwrap_or("nothing")))
                .into_any_element();
        }
        let end = s.elapsed().max(1.);
        let kept = holding(g);
        let steps: Vec<_> = Step::ALL
            .into_iter()
            .filter_map(|x| Some((x, g.at(x)?)))
            .collect();
        // Gates can live for milliseconds in a long session, so the axis is
        // the life of the gate itself.
        let from = steps.first().map_or(0., |x| x.1);
        let until = g.at(Step::Free).unwrap_or(end).max(from + 0.1);
        let at = |ms: f64| relative((((ms - from) / (until - from)) as f32).clamp(0., 1.));
        let out = g.at(Step::Out);
        // Steps can fall on the same pixel. Push their names to the right, then
        // back from the edge.
        let wide = |x: Step| (x.name().len() as f32 * 6.4 + 8.) / 410.;
        let mut free = 0f32;
        let mut labels: Vec<(Step, f32)> = steps
            .iter()
            .map(|(x, ms)| {
                let left = free.max(((ms - from) / (until - from)) as f32);
                free = left + wide(*x);
                (*x, left)
            })
            .collect();
        let mut edge = 1.02;
        for (x, left) in labels.iter_mut().rev() {
            *left = left.min(edge - wide(*x));
            edge = *left;
        }
        let text = |v: Option<f64>| v.map_or("—".into(), format::millis);
        let memory = g.last.as_ref().map(|s| format::bytes(s.footprint));
        let cells = [
            ("Provider", d.provider.to_string()),
            ("Sharing scope", d.scope.to_string()),
            (
                "Resource",
                memory.map_or(d.resource.to_string(), |m| format!("{} · {m}", d.resource)),
            ),
            ("Held for", text(g.held(end))),
            ("Activations", g.activations.to_string()),
            ("Prepared in", text(g.preparation())),
            ("Released in", text(g.retention())),
            (
                "Process",
                g.pid
                    .map_or_else(|| "—".into(), |p| format!("pid {p}")),
            ),
            ("Depends on", d.parent.unwrap_or("nothing").to_string()),
        ];
        col()
            .child(header)
            .child(
                col()
                    .mt(px(14.))
                    .p(px(14.))
                    .gap(px(4.))
                    .rounded(px(6.))
                    .border_1()
                    .when(kept, |d| d.bg(t().note).border_color(t().note_line))
                    .when(!kept, |d| d.bg(t().field).border_color(t().line))
                    .child(
                        strong("Session journal events", 13.).text_color(if kept {
                            t().amber
                        } else {
                            t().muted
                        }),
                    )
                    .child(explanation),
            )
            .when(!steps.is_empty(), |d| {
                d.child(
                    label(format!(
                        "Lifecycle · {} of session",
                        format::millis(until - from)
                    ))
                    .pt(px(28.)),
                )
            })
            .child(if steps.is_empty() {
                body("No step was published.")
                    .py(px(16.))
                    .into_any_element()
            } else {
                col()
                    .pt(px(16.))
                    .child(div().relative().h(px(18.)).children(labels.into_iter().map(
                        |(x, p)| {
                            mono(x.name())
                                .absolute()
                                .left(relative(p))
                                .text_size(px(10.5))
                                .text_color(step_color(x))
                        },
                    )))
                    .child(
                        div()
                            .relative()
                            .h(px(24.))
                            .child(
                                div()
                                    .absolute()
                                    .top(px(8.))
                                    .w_full()
                                    .h(px(8.))
                                    .rounded(px(4.))
                                    .bg(t().raised),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top(px(8.))
                                    .h(px(8.))
                                    .rounded(px(4.))
                                    .left_0()
                                    .w(at(out.unwrap_or(until)))
                                    .bg(t().cyan.opacity(0.8)),
                            )
                            .when_some(out, |d, o| {
                                d.child(
                                    div()
                                        .absolute()
                                        .top(px(8.))
                                        .h(px(8.))
                                        .rounded(px(4.))
                                        .left(at(o))
                                        .right_0()
                                        .bg(t().amber.opacity(0.45)),
                                )
                            })
                            .children(steps.iter().map(|(x, ms)| {
                                div()
                                    .absolute()
                                    .top_0()
                                    .h(px(18.))
                                    .w(px(1.))
                                    .left(at(*ms))
                                    .bg(step_color(*x))
                            })),
                    )
                    .child(row().justify_between().children(
                        [from, (from + until) / 2., until].map(|ms| {
                            mono(format!("+{}", format::millis(ms)))
                                .text_size(px(10.))
                                .text_color(t().sub)
                        }),
                    ))
                    .into_any_element()
            })
            .child(
                div().flex().flex_wrap().pt(px(28.)).children(
                    cells
                        .into_iter()
                        .map(|(k, v)| metric(k, v).w(relative(0.333)).pr(px(10.)).pb(px(18.))),
                ),
            )
            .into_any_element()
    }

    fn gate_side(
        &self,
        g: &Gate,
        tree: &[Gate],
        s: &Session,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let children: Vec<_> = tree
            .iter()
            .filter(|c| c.definition.parent == Some(g.definition.id))
            .collect();
        let base = s.started as f64;
        let scope = Scope::Session(s.id.clone()).at(&s.path);
        // Search by the owner ID attached by Admin, even when the
        // provider has no dedicated worker.
        let word = if g.snapshot.is_some() || g.definition.id == gates::SUSPEND_ID {
            g.definition.id
        } else {
            g.definition.worker.unwrap_or("")
        };
        col()
            .child(label("Dependent gates").pb(px(4.)))
            .when(children.is_empty(), |d| {
                d.child(small("No dependent gates in the catalog."))
            })
            .children(children.into_iter().map(|c| {
                row()
                    .h(px(27.))
                    .child(
                        grow()
                            .truncate()
                            .font_family(MONO)
                            .text_size(px(12.))
                            .child(c.definition.id),
                    )
                    .child(mono(c.state.name().to_lowercase()).text_color(tone(c.state)))
            }))
            .when(!g.marks.is_empty(), |d| {
                d.child(label("Steps · latest first").pt(px(20.)).pb(px(4.)))
            })
            .children(g.marks.iter().rev().take(10).enumerate().map(|(i, m)| {
                row()
                    .named(("mark", i))
                    .h(px(22.5))
                    .gap(px(7.))
                    .font_family(MONO)
                    .text_size(px(11.))
                    .tooltip(tip(m.event.clone()))
                    .child(
                        div()
                            .flex_none()
                            .text_color(t().sub)
                            .child(format::time((base + m.ms / 1000.) as u64)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_color(step_color(m.step))
                            .child(m.step.name()),
                    )
                    .child(
                        grow()
                            .truncate()
                            .text_color(t().muted)
                            .child(m.event.clone()),
                    )
            }))
            .child(
                row()
                    .pt(px(18.))
                    .gap(px(8.))
                    .child(
                        button("provider-log", "Provider log", Look::Plain).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.inputs.logs.update(cx, |i, cx| i.set(word, cx));
                                this.logs_of(scope.clone(), cx);
                            },
                        )),
                    )
                    .child(unavailable("trim", "Trim…", NO_TRIM)),
            )
            .child(small("Studio holds no gate of its own and cannot release one.").pt(px(16.)))
            .when(s.is_live(), |d| {
                d.child(
                    link("to-runtime", "See the session")
                        .pt(px(8.))
                        .on_click(cx.listener(|this, _, _, cx| this.go(Page::Runtime, cx))),
                )
            })
    }
}
