use super::{regime_tag, running};
use crate::{
    collect::Scope,
    presenter,
    studio::Studio,
    theme::{MONO, t},
    ui::*,
};
use aether_admin::{
    bench, format,
    sessions::Session,
    windows::{End, Layer, Move, Presentation, Scene},
};
use gpui::{AnyElement, Context, Div, SharedString, div, prelude::*, px, relative};

/// Longest intervals first survive when a chart has more points than pixels.
fn squeeze(values: &[f64], most: usize) -> Vec<(usize, f64)> {
    let step = values.len().div_ceil(most).max(1);
    values
        .chunks(step)
        .enumerate()
        .map(|(i, c)| (i * step, c.iter().copied().fold(0., f64::max)))
        .collect()
}
fn size(e: Option<(u32, u32)>) -> String {
    e.map_or("not recorded".into(), |(w, h)| format!("{w} × {h}"))
}
fn yes(v: Option<bool>, on: &str, off: &str) -> String {
    v.map_or("not recorded".into(), |v| if v { on } else { off }.into())
}

impl Studio {
    pub fn graphics(&mut self, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let Some(s) = self.default_session(&self.view.session).cloned() else {
            return empty("No session recorded", "Windows and frames are read from the logs of a session kept with -l, or while it runs.").into_any_element();
        };
        let (color, state) = running(&s);
        let window = s.id.clone();
        let logs = s.id.clone();
        let top = row()
            .flex_wrap()
            .gap(px(12.))
            .child(self.dropdown(
                picker("graphics-session", format!("{} · {}", s.app(), s.short())),
                self.session_choices(Some(&s.id), |this, id, cx| {
                    this.view.session = Some(id);
                    this.view.layer = None;
                    this.acquire(cx);
                }),
                cx,
            ))
            .child(
                row()
                    .gap(px(6.))
                    .text_color(color)
                    .child(dot(color, 6.))
                    .child(state),
            )
            .child(regime_tag(s.regime))
            .child(grow())
            .when(presenter::window(&s).is_some(), |d| {
                d.child(
                    button("graphics-window", "Show window", Look::Plain)
                        .on_click(cx.listener(move |this, _, _, cx| this.show_window(&window, cx))),
                )
            })
            .child(button("graphics-logs", "Logs", Look::Plain).on_click(
                cx.listener(move |this, _, _, cx| this.logs_of(Scope::Session(logs.clone()), cx)),
            ));
        let focus = self.data.focus.clone();
        if focus.id != s.id || focus.path != s.path {
            return col()
                .child(top)
                .child(empty("Reading the session", "Its logs are read once."))
                .into_any_element();
        }
        if focus.presentation.is_none() && focus.scene.is_none() {
            return col().child(top).child(empty("This session never opened a window", "The presenter left no record. The process ended before the first Activity, or the session ran without a screen.")).into_any_element();
        }
        let facts = focus
            .presentation
            .as_ref()
            .map(|p| self.presentation_facts(p));
        // The interval plot and note offsets share the same presentation clock.
        let sample = self.frames_of(&s);
        let frames = self.frame_chart(&sample);
        let scene = match &focus.scene {
            Some(scene) => self.layer_tree(scene, narrow, cx),
            None => col()
                .child(super::overview::heading("Windows and layers", ""))
                .child(body("This regime composes the app directly, without SurfaceFlinger. The app writes the size of its windows and the presenter writes the frames. Layer positions need a record the runtime does not publish yet (AET-165).").pt(px(8.)))
                .children(focus.presentation.iter().flat_map(|p| &p.windows).map(|w| {
                    row()
                        .h(tall(34.))
                        .gap(px(12.))
                        .border_b_1()
                        .border_color(t().line)
                        .child(icon("image", 11., t().cyan))
                        .child(grow().child(format!("Window {}", w.number)))
                        .child(mono(format!("source {}", w.source)).text_color(t().muted))
                        .child(mono(size(w.extent)))
                }))
                .into_any_element(),
        };
        let side = self.window_story(&s, sample.times.first().copied(), cx);
        col()
            .child(top)
            .children(facts)
            .child(div().pt(px(32.)).child(frames))
            .child(div().pt(px(36.)).child(split(scene, side, 380., narrow)))
            .into_any_element()
    }

    fn presentation_facts(&self, p: &Presentation) -> Div {
        let time = |v: Option<f64>| v.map_or("not recorded".into(), format::millis);
        let first = p.windows.first().and_then(|w| w.extent);
        let end = match &p.end {
            End::Open => "no withdrawal recorded".to_string(),
            End::Revoked => "withdrawn in order".into(),
            End::Failed(at) => format!("failed {at}"),
        };
        let seen = p.dropped - p.occluded;
        let input = bench::summary(&p.input);
        let cells = [
            ("Size", size(p.answered.or(first))),
            (
                "Scale",
                p.scale.map_or("not recorded".into(), |s| format!("{s}×")),
            ),
            ("Focus", yes(p.focused, "focused", "not focused")),
            ("Visibility", yes(p.visible, "visible", "covered or hidden")),
            ("Frames presented", p.presented.to_string()),
            (
                "Dropped",
                if p.occluded > 0 {
                    format!("{seen} · {} while covered", p.occluded)
                } else {
                    seen.to_string()
                },
            ),
            (
                "Panel receipts",
                if p.panel == 0 {
                    "not recorded".into()
                } else {
                    p.panel.to_string()
                },
            ),
            ("First frame", time(p.first_frame_ms)),
            ("Receipt to display", time(p.receipt_ms)),
            ("Buffer mapping", time(p.map_ms)),
            (
                "Input to app",
                input.map_or("not traced".into(), |s| {
                    format!(
                        "{} · P95 {} · n {}",
                        format::millis(s.median),
                        format::millis(s.p95),
                        s.n
                    )
                }),
            ),
            ("Presenter", end),
        ];
        div()
            .flex()
            .flex_wrap()
            .pt(px(24.))
            .gap_y(px(14.))
            .children(cells.into_iter().map(|(k, v)| {
                metric(k, v)
                    .w(relative(1. / 6.))
                    .min_w(px(150.))
                    .pr(px(12.))
            }))
    }

    fn frame_chart(&self, f: &aether_admin::sessions::Frames) -> Div {
        let gaps = f.intervals();
        let head = super::overview::heading("Interval between presented frames", "");
        let Some(st) = bench::summary(&gaps) else {
            return col().child(head).child(
                body("Fewer than two frames were presented, so there is no interval to show.")
                    .pt(px(8.)),
            );
        };
        let points = squeeze(&gaps, 180);
        // One long pause would flatten every other interval into a line.
        let limit = (st.p95 * 4.).max(50.);
        let cut = gaps.iter().filter(|g| **g > limit).count();
        let grouped = points.len() < gaps.len();
        col()
            .child(head)
            .child(
                mono(format!(
                    "median {} · P95 {} · max {} · n {}{}",
                    format::millis(st.median),
                    format::millis(st.p95),
                    format::millis(st.max),
                    st.n,
                    if grouped {
                        " · each point is the longest of its group"
                    } else {
                        ""
                    }
                ))
                .pt(px(2.))
                .pb(px(10.))
                .text_color(t().muted),
            )
            .child(plot(
                "frames",
                points
                    .into_iter()
                    .map(|(i, v)| {
                        (
                            v.min(limit) as f32,
                            format!("Frame {} · {} after the previous one", i + 2, format::millis(v))
                                .into(),
                        )
                    })
                    .collect(),
                vec![(16.67, "16.7 ms · 60 Hz".into())],
                t().cyan,
                110.,
            ))
            .when(cut > 0, |d| {
                d.child(
                    mono(format!(
                        "{} longer than {} drawn at the top edge",
                        super::diagnostics::plural(cut, "interval"),
                        format::millis(limit)
                    ))
                    .pt(px(6.))
                    .text_color(t().amber),
                )
            })
            .child(small("An app that draws nothing new presents nothing. A long interval is a stall only while something should be moving.").pt(px(8.)))
    }

    fn layer_tree(&self, scene: &Scene, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let all = self.view.layers_all;
        let tree = scene.tree(all);
        let gone = scene.layers.iter().filter(|l| l.destroyed).count();
        // Containers of the display hierarchy only add depth.
        let keeps = |l: &Layer| all || l.is_window() || l.title().starts_with("Task=");
        let mut above: Vec<usize> = Vec::new();
        let rows: Vec<(usize, &Layer)> = tree
            .into_iter()
            .filter(|(_, l)| keeps(l))
            .map(|(depth, l)| {
                above.retain(|d| *d < depth);
                above.push(depth);
                (above.len() - 1, l)
            })
            .collect();
        let current = self
            .view
            .layer
            .and_then(|id| scene.layers.iter().find(|l| l.id == id))
            .or_else(|| rows.iter().map(|r| r.1).find(|l| l.presented > 0))
            .or_else(|| rows.first().map(|r| r.1));
        let list = col()
            .child(
                row()
                    .child(
                        super::overview::heading(
                            "Windows and layers",
                            &format!("{} shown of {}", rows.len(), scene.layers.len()),
                        )
                        .flex_1(),
                    )
                    .child(
                        filter(
                            "layers-all",
                            if all {
                                "Hide containers".to_string()
                            } else {
                                format!("Show all · {gone} destroyed")
                            },
                            all,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.view.layers_all = !this.view.layers_all;
                            cx.notify();
                        })),
                    ),
            )
            .children(rows.iter().map(|(depth, l)| {
                let id = l.id;
                let shown = l.is_window();
                let state = if l.destroyed {
                    ("destroyed", t().sub)
                } else if l.by_policy {
                    ("hidden by policy", t().amber)
                } else if l.hidden {
                    ("hidden", t().sub)
                } else if shown {
                    ("visible", t().green)
                } else {
                    ("", t().sub)
                };
                row()
                    .named(("layer", id as usize))
                    .h(tall(28.))
                    .pl(px(8. + 12. * (*depth).min(10) as f32))
                    .pr(px(8.))
                    .gap(px(8.))
                    .rounded(px(4.))
                    .when(current.is_some_and(|c| c.id == id), |d| d.bg(t().raised))
                    .cursor_pointer()
                    .child(mono(format!("#{id}")).w(px(34.)).text_color(t().sub))
                    .child(
                        grow()
                            .truncate()
                            .text_size(px(12.5))
                            .text_color(if shown { t().text } else { t().muted })
                            .child(l.title().to_string()),
                    )
                    .when(l.queued > 0, |d| {
                        d.child(mono(format!("{} buffers", l.queued)).text_color(t().muted))
                    })
                    .child(mono(state.0).text_color(state.1))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.view.layer = Some(id);
                        cx.notify();
                    }))
            }));
        let detail = current.map(|l| layer_detail(l, scene));
        let refused = (scene.rejected > 0).then(|| {
            notice(format!(
                "SurfaceFlinger refused {} layer transactions in this session.",
                scene.rejected
            ))
            .pt(px(16.))
        });
        let list = list.children(refused);
        if narrow {
            col().gap(px(24.)).child(list).children(detail)
        } else {
            div()
                .flex()
                .gap(px(32.))
                .child(div().flex_1().min_w_0().child(list))
                .children(detail.map(|d| div().flex_none().w(px(270.)).child(d)))
        }
        .into_any_element()
    }

    fn window_story(
        &self,
        s: &Session,
        first: Option<f64>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let focus = self.data.focus.clone();
        let moves: Vec<(String, String, bool)> = match &focus.scene {
            Some(scene) if !scene.history.is_empty() => scene
                .history
                .iter()
                .map(|(m, name)| {
                    let (word, gone) = match m {
                        Move::Created => ("Created", false),
                        Move::Destroyed => ("Destroyed", true),
                    };
                    (word.into(), name.clone(), gone)
                })
                .collect(),
            _ => focus
                .lifecycle
                .iter()
                .map(|(step, name)| (step.clone(), name.clone(), step == "Destroyed"))
                .collect(),
        };
        let notes = focus.presentation.as_ref().map(|p| p.notes.clone());
        let id = s.id.clone();
        col()
            .child(label("Navigation").pb(px(6.)))
            .when(moves.is_empty(), |d| {
                d.child(body("No Activity change was recorded."))
            })
            .children(moves.iter().map(|(word, name, gone)| {
                row()
                    .h(px(26.))
                    .gap(px(10.))
                    .child(dot(if *gone { t().sub } else { t().cyan }, 6.))
                    .child(mono(word.clone()).flex_none().w(px(74.)).text_color(t().muted))
                    .child(grow().truncate().text_size(px(12.5)).child(name.clone()))
            }))
            .child(label("Window events").pt(px(24.)).pb(px(6.)))
            .children(notes.iter().flatten().take(40).map(|n| {
                row()
                    .min_h(px(24.))
                    .gap(px(10.))
                    .child(
                        mono(match (n.after, first) {
                            (Some(a), Some(f)) => format!("+{:.1} s", a - f),
                            _ => "start".into(),
                        })
                        .w(px(60.))
                        .text_color(t().sub),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .text_size(px(12.5))
                            .text_color(if n.warn { t().amber } else { t().text })
                            .child(n.text.clone()),
                    )
            }))
            .child(small("Window events carry no clock. The time is that of the last frame shown before each one.").pt(px(10.)))
            .child(
                link("graphics-faults", "Failures of this session")
                    .pt(px(14.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.view.fault = this
                            .data
                            .faults
                            .iter()
                            .find(|g| g.hits.iter().any(|h| h.session == id))
                            .map(|g| g.signature.clone());
                        this.go(crate::collect::Page::Diagnostics, cx);
                    })),
            )
    }
}

fn layer_detail(l: &Layer, scene: &Scene) -> Div {
    // The app display is the largest buffer of the session.
    let (w, h) = scene
        .layers
        .iter()
        .filter_map(|x| x.extent)
        .max_by_key(|e| u64::from(e.0) * u64::from(e.1))
        .unwrap_or((1080, 2400));
    let scale = (150. / w as f32).min(260. / h as f32);
    let place = l.extent.map(|(lw, lh)| {
        let (x, y) = l.position.unwrap_or((0., 0.));
        div()
            .absolute()
            .left(px(x as f32 * scale))
            .top(px(y as f32 * scale))
            .w(px(lw as f32 * scale))
            .h(px(lh as f32 * scale))
            .border_1()
            .border_color(t().cyan)
            .bg(t().cyan.opacity(0.18))
    });
    let cell = |k: &'static str, v: String| pair(k, v, 104.);
    col()
        .child(strong(l.title().to_string(), 13.).line_height(px(18.)))
        .child(
            mono(format!(
                "layer {}{}",
                l.id,
                l.parent.map_or(String::new(), |p| format!(" · inside {p}"))
            ))
            .pt(px(2.))
            .text_color(t().sub),
        )
        .children(place.map(|p| {
            col()
                .pt(px(14.))
                .child(
                    div()
                        .relative()
                        .overflow_hidden()
                        .w(px(w as f32 * scale))
                        .h(px(h as f32 * scale))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(t().line)
                        .bg(t().field)
                        .child(p),
                )
                .child(small(format!("Drawn to scale on {w} × {h}")).pt(px(4.)))
        }))
        .child(
            col()
                .pt(px(14.))
                .child(cell("Buffer", size(l.extent)))
                .child(cell(
                    "Position",
                    l.position
                        .map_or("not set".into(), |(x, y)| format!("{x}, {y}")),
                ))
                .child(cell(
                    "Crop",
                    match l.crop {
                        None => "not set".into(),
                        Some(c) if c[2] < c[0] => "none".into(),
                        Some([a, b, c, d]) => format!("{a}, {b} to {c}, {d}"),
                    },
                ))
                .child(cell(
                    "Order (z)",
                    l.z.map_or("not set".into(), |z| z.to_string()),
                ))
                .child(cell(
                    "Opacity",
                    l.alpha.map_or("not set".into(), |a| a.to_string()),
                )),
        )
        .child(label("Buffers").pt(px(14.)).pb(px(6.)))
        .child(if l.queued == 0 {
            body("This layer never received a buffer.")
        } else {
            let top = l.queued.max(1) as f32;
            col().gap(px(5.)).children(
                [
                    ("Queued by the app", l.queued, t().cyan),
                    ("Accepted", l.accepted, t().cyan),
                    ("Presented", l.presented, t().green),
                    ("Released", l.released, t().cyan),
                    ("Superseded", l.superseded, t().amber),
                    ("Still pending", l.pending(), t().amber),
                ]
                .map(|(name, n, color)| {
                    row()
                        .gap(px(10.))
                        .font_family(MONO)
                        .text_size(px(11.))
                        .child(div().w(px(118.)).text_color(t().muted).child(name))
                        .child(grow().child(progress(n as f32 / top, color, 5.)))
                        .child(
                            div()
                                .w(px(36.))
                                .text_right()
                                .child(SharedString::from(n.to_string())),
                        )
                }),
            )
        })
}
