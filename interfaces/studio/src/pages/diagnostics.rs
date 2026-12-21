use super::{choice, regime_tag, when};
use crate::{
    collect::Scope,
    studio::Studio,
    theme::{MONO, t},
    ui::*,
};
use aether_admin::{
    builds,
    faults::{Group, Kind},
    format,
    sessions::Regime,
};
use gpui::{AnyElement, Context, Hsla, SharedString, div, prelude::*, px};

pub fn tint(k: Kind) -> Hsla {
    match k {
        Kind::Fatal | Kind::Supervision => t().red,
        Kind::Graphics => t().amber,
        Kind::Policy => t().sub,
    }
}

impl Studio {
    /// Groups that match the filters, with only the matching sessions.
    fn failures(&self, cx: &Context<Self>) -> Vec<Group> {
        let v = &self.view;
        let needle = self.inputs.faults.read(cx).text().to_lowercase();
        self.data
            .faults
            .iter()
            .filter(|g| v.fault_kind.is_none_or(|k| g.kind == k))
            .filter(|g| {
                format!(
                    "{} {} {}",
                    g.signature,
                    g.category,
                    g.last().fault.frames.join(" ")
                )
                .to_lowercase()
                .contains(&needle)
            })
            .filter_map(|g| {
                let mut g = g.clone();
                g.hits.retain(|h| {
                    v.fault_app.as_ref().is_none_or(|a| &h.app == a)
                        && v.fault_regime.is_none_or(|r| h.regime == Some(r))
                });
                (!g.hits.is_empty()).then_some(g)
            })
            .collect()
    }

    pub fn diagnostics(&mut self, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let list = self.failures(cx);
        let v = &self.view;
        let mut apps: Vec<String> = self
            .data
            .faults
            .iter()
            .flat_map(|g| g.hits.iter().map(|h| h.app.clone()))
            .collect();
        apps.sort();
        apps.dedup();
        let app_menu = std::iter::once(choice("All apps", v.fault_app.is_none(), |s, _| {
            s.view.fault_app = None
        }))
        .chain(apps.into_iter().map(|a| {
            choice(a.clone(), v.fault_app.as_ref() == Some(&a), move |s, _| {
                s.view.fault_app = Some(a.clone())
            })
        }))
        .collect();
        let regimes = std::iter::once(choice("All regimes", v.fault_regime.is_none(), |s, _| {
            s.view.fault_regime = None
        }))
        .chain(Regime::ALL.map(|r| {
            choice(r.title(), v.fault_regime == Some(r), move |s, _| {
                s.view.fault_regime = Some(r)
            })
        }))
        .collect();
        let sessions = self.data.sessions.len();
        let report = report(&list, &self.data.evolution);
        let markdown = report.clone();
        let bar =
            row()
                .flex_wrap()
                .gap(px(8.))
                .child(field(&self.inputs.faults, 220.))
                .child(
                    segments()
                        .child(
                            segment("fault-all", "All", v.fault_kind.is_none()).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.view.fault_kind = None;
                                    cx.notify();
                                }),
                            ),
                        )
                        .children(Kind::ALL.map(|k| {
                            segment(k.name(), k.name(), v.fault_kind == Some(k)).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.view.fault_kind = Some(k);
                                    cx.notify();
                                }),
                            )
                        })),
                )
                .child(self.dropdown(
                    filter(
                        "fault-app",
                        v.fault_app.clone().unwrap_or("All apps".into()),
                        v.fault_app.is_some(),
                    ),
                    app_menu,
                    cx,
                ))
                .child(self.dropdown(
                    filter(
                        "fault-regime",
                        v.fault_regime.map_or("All regimes", Regime::title),
                        v.fault_regime.is_some(),
                    ),
                    regimes,
                    cx,
                ))
                .child(grow())
                .when(!list.is_empty(), |d| {
                    d.child(button("fault-copy", "Copy report", Look::Plain).on_click(
                        cx.listener(move |this, _, _, cx| this.copy(markdown.clone(), cx)),
                    ))
                    .child(
                        button("fault-export", "Export report", Look::Plain).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.export("aether-failures.md".into(), report.clone(), cx)
                            },
                        )),
                    )
                });
        if list.is_empty() {
            let none = self.data.faults.is_empty();
            return col()
                .child(bar)
                .child(if none {
                    empty("No failure recorded", format!("The logs of the last {sessions} sessions have no fatal line, refusal or denial. Sessions that were not kept leave no log to read."))
                } else {
                    empty("No failure matches", "Change the filters above.")
                })
                .into_any_element();
        }
        let current = v
            .fault
            .as_ref()
            .and_then(|f| list.iter().find(|g| &g.signature == f))
            .unwrap_or(&list[0])
            .clone();
        let mut kind = None;
        let mut rows: Vec<AnyElement> = Vec::new();
        for (n, g) in list.iter().enumerate() {
            if kind != Some(g.kind) {
                kind = Some(g.kind);
                let of = list.iter().filter(|x| x.kind == g.kind).count();
                rows.push(
                    row()
                        .h(px(30.))
                        .pt(px(if n > 0 { 12. } else { 0. }))
                        .gap(px(8.))
                        .child(dot(tint(g.kind), 7.))
                        .child(strong(g.kind.name(), 13.))
                        .child(mono(format!("{of} causes")).text_color(t().sub))
                        .into_any_element(),
                );
            }
            let key = g.signature.clone();
            let last = g.last();
            rows.push(
                row()
                    .named(("fault", n))
                    .h(tall(46.))
                    .px(px(8.))
                    .gap(px(12.))
                    .rounded(px(4.))
                    .border_b_1()
                    .border_color(t().line)
                    .when(
                        g.signature == current.signature && g.kind == current.kind,
                        |d| d.bg(t().raised),
                    )
                    .cursor_pointer()
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(1.))
                            .child(div().truncate().child(title(g)))
                            .child(
                                small(format!(
                                    "{} · {} · last {}",
                                    g.category,
                                    g.apps().join(", "),
                                    when(last.at)
                                ))
                                .truncate(),
                            ),
                    )
                    .child(
                        col()
                            .flex_none()
                            .items_end()
                            .child(mono(plural(g.hits.len(), "session")).text_size(px(12.)))
                            .when(g.times() > g.hits.len(), |d| {
                                d.child(small(format!("{} times", g.times())))
                            }),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.view.fault = Some(key.clone());
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        let main = col()
            .child(small(format!("From the logs of the last {sessions} sessions. A fatal line refuses the run even when the process exits with zero (ADR 084).")).pb(px(12.)))
            .children(rows);
        let side = self.fault_detail(&current, cx);
        col()
            .child(bar)
            .child(div().pt(px(18.)).child(split(main, side, 460., narrow)))
            .into_any_element()
    }

    fn fault_detail(&self, g: &Group, cx: &mut Context<Self>) -> impl IntoElement {
        let hit = g.last();
        let f = &hit.fault;
        let build = |at| {
            builds::current(&self.data.evolution, at).map_or("before numbered builds".into(), |b| {
                format!("build {}", b.number)
            })
        };
        let (first, last) = (build(g.first().at), build(hit.at));
        let file = f.file.clone();
        // The oldest fatal line of the same log explains the later ones.
        let earlier = self
            .data
            .faults
            .iter()
            .filter(|o| o.kind == Kind::Fatal && g.kind == Kind::Fatal)
            .flat_map(|o| o.hits.iter().map(move |h| (o, h)))
            .filter(|(_, h)| h.session == hit.session && h.fault.file == f.file)
            .min_by_key(|(_, h)| h.fault.line)
            .filter(|(_, h)| h.fault.line < f.line)
            .map(|(o, _)| o.clone());
        col()
            .child(row().gap(px(8.)).child(dot(tint(g.kind), 7.)).child(small(g.category)))
            .child(strong(title(g), 15.).pt(px(4.)).line_height(px(21.)))
            .children(earlier.map(|o| {
                let key = o.signature.clone();
                col()
                    .pt(px(10.))
                    .child(notice("Another fatal line comes before this one in the same log."))
                    .child(link("fault-first", title(&o)).pt(px(4.)).on_click(cx.listener(move |this, _, _, cx| {
                        this.view.fault = Some(key.clone());
                        cx.notify();
                    })))
            }))
            .child(
                col()
                    .pt(px(14.))
                    .child(pair("Worker", if f.thread.is_empty() { f.worker.clone() } else { format!("{} · thread {}", f.worker, f.thread) }, 96.))
                    .child(pair("First seen", format!("{} · {first}", when(g.first().at)), 96.))
                    .child(pair("Last seen", format!("{} · {last}", when(hit.at)), 96.))
                    .child(small("Builds are estimated from the date. Sessions do not record theirs yet (AET-165).")),
            )
            .when(!f.causes.is_empty() || !f.frames.is_empty(), |d| {
                d.child(label("Trace of the last occurrence").pt(px(20.)).pb(px(6.))).child(
                    col()
                        .p(px(12.))
                        .rounded(px(6.))
                        .bg(t().field)
                        .font_family(MONO)
                        .text_size(px(11.))
                        .line_height(px(17.))
                        .child(div().child(f.text.clone()))
                        .children(f.causes.iter().map(|c| div().text_color(t().red).child(format!("caused by {c}"))))
                        .children(f.frames.iter().take(14).map(|l| div().truncate().text_color(t().muted).child(l.clone())))
                        .when(f.frames.len() > 14, |d| d.child(div().text_color(t().sub).child(format!("{} more frames", f.frames.len() - 14)))),
                )
            })
            .child(label("Sessions").pt(px(20.)).pb(px(4.)))
            .children(g.hits.iter().take(12).enumerate().map(|(n, h)| {
                let id = h.session.clone();
                row()
                    .named(("fault-hit", n))
                    .h(px(28.))
                    .gap(px(10.))
                    .cursor_pointer()
                    .hover(|s| s.bg(t().field))
                    .child(mono(h.session.get(..8).unwrap_or(&h.session).to_string()).text_color(t().cyan))
                    .child(grow().truncate().child(h.app.clone()))
                    .child(regime_tag(h.regime))
                    .child(mono(when(h.at)).text_color(t().sub))
                    .on_click(cx.listener(move |this, _, _, cx| this.logs_of(Scope::Session(id.clone()), cx)))
            }))
            .when(g.hits.len() > 12, |d| d.child(small(format!("{} older", g.hits.len() - 12)).pt(px(4.))))
            .child(
                row()
                    .pt(px(16.))
                    .gap(px(8.))
                    .child(button("fault-open", format!("Open log · line {}", f.line), Look::Plain).on_click(cx.listener(move |this, _, _, cx| this.edit(file.clone(), cx)))),
            )
    }
}

pub fn plural(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// Signature without the thread, which the detail shows apart.
pub fn title(g: &Group) -> SharedString {
    g.signature
        .split_once(" · ")
        .filter(|_| g.category.contains("Java"))
        .map_or(g.signature.clone(), |(_, t)| t.into())
        .into()
}

/// A report another person can check: every claim names its log and line.
fn report(list: &[Group], evolution: &[builds::Build]) -> String {
    let mut out = format!(
        "# Failures recorded by Aether sessions\n\nGenerated {} from local logs. Builds are estimated from dates.\n",
        format::date(crate::studio::now())
    );
    for g in list {
        let f = &g.last().fault;
        out += &format!(
            "\n## {} · {}\n\n`{}`\n\n",
            g.kind.name(),
            g.category,
            g.signature
        );
        for c in &f.causes {
            out += &format!("- caused by `{c}`\n");
        }
        out += "\n| Session | App | Regime | When | Build | Log |\n|---|---|---|---|---|---|\n";
        for h in &g.hits {
            out += &format!(
                "| {} | {} | {} | {} {} | {} | {}:{} |\n",
                h.session,
                h.app,
                h.regime.map_or("not recorded", Regime::title),
                format::date(h.at),
                format::time(h.at),
                builds::current(evolution, h.at).map_or("—".into(), |b| b.number.to_string()),
                h.fault.file.display(),
                h.fault.line
            );
        }
    }
    out
}
