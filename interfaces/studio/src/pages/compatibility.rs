use super::{choice, short, verdict};
use crate::{
    collect::Page,
    studio::Studio,
    theme::{MONO, t},
    ui::*,
};
use aether_admin::{
    catalog::{self, App, Outcome, Verdict},
    faults::Kind as Fault,
    format, history,
};
use gpui::{AnyElement, Context, ObjectFit, Window, div, img, prelude::*, px};

impl Studio {
    pub fn compatibility(
        &mut self,
        narrow: bool,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let apps = self.data.apps.clone();
        let chosen = self.view.verdict;
        let numbers = div().flex().flex_wrap().gap_y(px(12.)).children(
            Verdict::ALL.into_iter().enumerate().map(|(i, v)| {
                let n = catalog::count(&apps, v);
                col()
                    .named(("verdict", i))
                    .w(gpui::relative(0.125))
                    .min_w(px(108.))
                    .cursor_pointer()
                    .child(strong(n.to_string(), 22.).text_color(if n == 0 {
                        t().sub
                    } else if v == Verdict::Inspected {
                        t().text
                    } else {
                        verdict(v)
                    }))
                    .child(mono(v.name()).text_color(if chosen == Some(v) {
                        t().text
                    } else {
                        t().sub
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.view.verdict = (this.view.verdict != Some(v)).then_some(v);
                        cx.notify();
                    }))
            }),
        );
        let list: Vec<&App> = apps
            .iter()
            .filter(|a| match chosen {
                None => true,
                Some(Verdict::Inspected) => a.inspected,
                Some(v) => a.verdict == v,
            })
            .collect();
        let selected = self
            .view
            .package
            .as_ref()
            .and_then(|p| list.iter().find(|a| &a.package == p))
            .or_else(|| list.first())
            .copied()
            .cloned();
        let head = |text: &'static str, w: f32| label(text).flex_none().w(px(w));
        let build = self.data.build.installed.clone().unwrap_or("—".into());
        let main = col()
            .child(
                row()
                    .h(px(30.))
                    .px(px(12.))
                    .gap(px(12.))
                    .child(label("Application").flex_1().min_w_0())
                    .child(head("State", 130.))
                    .child(head("APK", 84.))
                    .child(head("Scenarios", 72.))
                    .child(head("Evidence", 110.)),
            )
            .when(list.is_empty(), |d| {
                d.child(empty(
                    "No application in this state",
                    "Click the number again to see every application.",
                ))
            })
            .children(list.iter().enumerate().map(|(i, a)| {
                let key = a.package.clone();
                let on = selected
                    .as_ref()
                    .is_some_and(|s| s.package == a.package && s.name == a.name);
                let evidence = if a.own {
                    format!(
                        "{} cases",
                        a.scenarios.iter().filter(|s| !s.case.is_empty()).count()
                    )
                } else if a.inspected {
                    "static report".into()
                } else {
                    "—".into()
                };
                row()
                    .named(("compat", i))
                    .h(tall(44.))
                    .px(px(12.))
                    .gap(px(12.))
                    .rounded(px(4.))
                    .when(on, |d| d.bg(t().raised))
                    .cursor_pointer()
                    .child(grow().truncate().child(format!("{} {}", a.name, a.version)))
                    .child(
                        div()
                            .w(px(130.))
                            .truncate()
                            .text_color(verdict(a.verdict))
                            .child(if a.verdict == Verdict::Blocked {
                                "Blocked · AET-062".to_string()
                            } else {
                                a.verdict.name().into()
                            }),
                    )
                    .child(
                        mono(if a.digest.is_empty() {
                            "—".into()
                        } else {
                            short(&a.digest)
                        })
                        .w(px(84.))
                        .text_size(px(12.))
                        .text_color(t().muted),
                    )
                    .child(
                        mono(if a.scenarios.is_empty() {
                            "—".into()
                        } else {
                            format!("{} / {}", a.passed(), a.scenarios.len())
                        })
                        .w(px(72.))
                        .text_size(px(12.))
                        .text_color(t().muted),
                    )
                    .child(
                        div()
                            .w(px(110.))
                            .truncate()
                            .text_color(t().muted)
                            .child(evidence),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.view.package = Some(key.clone());
                        cx.notify();
                    }))
            }));
        let body = match &selected {
            Some(a) => {
                let side = self.evidence_of(a, &build, cx).into_any_element();
                split(main, side, 458., narrow).into_any_element()
            }
            None => main.into_any_element(),
        };
        col()
            .child(numbers)
            .child(small("Installing or showing a first frame is never enough for “functional”. That state needs demonstrated scenarios with evidence.").text_size(px(12.)).pt(px(16.)))
            .child(div().pt(px(24.)).child(body))
            .into_any_element()
    }

    fn evidence_of(&self, a: &App, build: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let cases: Vec<String> = a
            .scenarios
            .iter()
            .map(|s| s.case.clone())
            .filter(|c| !c.is_empty())
            .collect();
        let root = std::env::current_dir().unwrap_or_default();
        // Result of the app's own cases in each recent batch.
        let h = &self.data.history;
        let past: Vec<_> = h
            .batches
            .iter()
            .filter_map(|b| {
                let found: Vec<_> = cases
                    .iter()
                    .filter_map(|c| h.cases.get(c)?.iter().find(|e| e.batch == b.name))
                    .collect();
                let bad = found.iter().filter(|e| e.status == "FAILED").count();
                let good = found.iter().filter(|e| e.status == "APPROVED").count();
                (good + bad > 0).then_some((b, good, bad))
            })
            .take(5)
            .collect();
        col()
            .child(
                row()
                    .child(grow().truncate().child(strong(format!("{} {}", a.name, a.version), 16.)))
                    .child(mono(a.verdict.name().to_uppercase()).text_color(verdict(a.verdict))),
            )
            .child(
                mono(if a.digest.is_empty() { super::host().into() } else { format!("sha256 {} · {} · Aether {build}", short(&a.digest), super::host()) })
                    .line_height(px(16.))
                    .text_color(t().sub),
            )
            .when(!a.scenarios.is_empty(), |d| {
                d.child(label(format!("Scenarios · {} of {} passed", a.passed(), a.scenarios.len())).pt(px(24.)).pb(px(4.))).children(a.scenarios.iter().enumerate().map(|(i, s)| {
                    let (name, color) = match s.outcome {
                        Outcome::Passed => ("check", t().green),
                        Outcome::Failed => ("xmark", t().red),
                        Outcome::Pending => ("circle-outline", t().sub),
                    };
                    let case = s.case.clone();
                    row()
                        .named(("scenario", i))
                        .h(px(25.5))
                        .gap(px(10.))
                        .child(icon(name, 11., color))
                        .child(div().text_color(if s.outcome == Outcome::Pending { t().sub } else { t().text }).child(s.name))
                        .child(mono(if case.is_empty() { "no case yet".into() } else { case.clone() }).text_size(px(10.)).text_color(t().sub))
                        .when(!case.is_empty() && self.prefs.developer, |d| {
                            d.cursor_pointer().on_click(cx.listener(move |this, _, _, cx| {
                                // The case may live in an older batch.
                                this.view.batch = this.data.history.cases.get(&case).and_then(|l| l.first()).map(|e| e.batch.clone());
                                this.view.case = Some(case.clone());
                                this.go(Page::Tests, cx);
                            }))
                        })
                }))
            })
            .children({
                let found: Vec<_> = self
                    .data
                    .faults
                    .iter()
                    .filter(|g| matches!(g.kind, Fault::Fatal | Fault::Supervision))
                    .filter_map(|g| {
                        let n = g.hits.iter().filter(|h| h.app == aether_admin::sessions::app_name(&a.package)).count();
                        (n > 0).then_some((g, n))
                    })
                    .take(5)
                    .collect();
                (!found.is_empty() && self.prefs.developer).then(|| {
                    col().child(label("Failures in recent sessions").pt(px(24.)).pb(px(4.))).children(found.into_iter().enumerate().map(|(i, (g, n))| {
                        let key = g.signature.clone();
                        row()
                            .named(("app-fault", i))
                            .h(px(26.))
                            .gap(px(10.))
                            .cursor_pointer()
                            .child(dot(super::diagnostics::tint(g.kind), 6.))
                            .child(grow().truncate().text_size(px(12.5)).child(super::diagnostics::title(g)))
                            .child(mono(super::diagnostics::plural(n, "session")).text_color(t().muted))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.view.fault = Some(key.clone());
                                this.go(Page::Diagnostics, cx);
                            }))
                    }))
                })
            })
            .child(label("Known limitations").pt(px(24.)).pb(px(6.)))
            .child(body(a.limitation.clone()))
            .when(!a.screens.is_empty(), |d| {
                d.child(label("Evidence").pt(px(24.)).pb(px(8.))).child(row().flex_wrap().gap(px(8.)).children(a.screens.iter().enumerate().map(|(i, p)| {
                    let path = root.join(p);
                    div()
                        .named(("screen", i))
                        .w(px(64.))
                        .h(px(112.))
                        .rounded(px(4.))
                        .overflow_hidden()
                        .bg(t().field)
                        .border_1()
                        .border_color(t().line)
                        .cursor_pointer()
                        .tooltip(tip(p.file_stem().unwrap_or_default().to_string_lossy().into_owned()))
                        .child(img(path.clone()).size_full().object_fit(ObjectFit::Contain))
                        .on_click(cx.listener(move |_, _, _, cx| cx.open_with_system(&path)))
                })))
            })
            .when(!past.is_empty(), |d| {
                d.child(label("History").pt(px(24.)).pb(px(4.))).children(past.into_iter().map(|(b, good, bad)| {
                    row()
                        .h(px(23.))
                        .justify_between()
                        .font_family(MONO)
                        .text_size(px(11.))
                        .child(div().text_color(t().muted).child(format!("batch {} · {}", history::short(&b.name), super::when(b.started))))
                        .child(if bad > 0 { div().text_color(t().red).child(format!("{bad} failed, {good} approved")) } else { div().text_color(t().green).child(format!("{good} approved")) })
                }))
            })
            .when(!cases.is_empty() && self.prefs.developer, |d| {
                let count = cases.len();
                let list = cases.clone();
                d.child(
                    row()
                        .pt(px(24.))
                        .gap(px(8.))
                        .child(button("scenarios", "Re-run scenarios", Look::Plain).on_click(cx.listener(move |this, _, _, cx| {
                            let names = list.clone();
                            this.confirm(
                                "Run the scenarios again?",
                                format!("The executor runs {count} cases and their dependencies. Real sessions open windows on this Mac and can take several minutes."),
                                "Run",
                                move |s, cx| s.rerun(names.clone(), cx),
                                cx,
                            );
                        })))
                        .child(self.dropdown(picker("report", "Copy report"), self.reports(a), cx)),
                )
            })
    }

    /// The public database has no upload contract, so the report is copied.
    fn reports(&self, a: &App) -> Vec<(gpui::SharedString, bool, crate::overlay::Run)> {
        let value = serde_json::json!({
            "application": a.name, "package": a.package, "version": a.version, "sha256": a.digest,
            "abi": a.abi, "verdict": a.verdict.name(), "limitations": a.limitation,
            "aether": self.data.build.installed, "revision": self.data.build.revision, "host": super::host(),
            "recorded": format::date(crate::studio::now()),
            "scenarios": a.scenarios.iter().map(|s| serde_json::json!({
                "name": s.name, "case": s.case,
                "result": match s.outcome { Outcome::Passed => "approved", Outcome::Failed => "failed", Outcome::Pending => "pending" },
            })).collect::<Vec<_>>(),
        });
        let text = format!("{value:#}");
        let mut table = format!(
            "**{} {}** · {}\n\n| Scenario | Result | Case |\n|---|---|---|\n",
            a.name,
            a.version,
            a.verdict.name()
        );
        for s in &a.scenarios {
            let r = match s.outcome {
                Outcome::Passed => "approved",
                Outcome::Failed => "failed",
                Outcome::Pending => "pending",
            };
            table += &format!("| {} | {r} | `{}` |\n", s.name, s.case);
        }
        vec![
            choice("As JSON", false, move |s, cx| s.copy(text.clone(), cx)),
            choice("As Markdown", false, move |s, cx| s.copy(table.clone(), cx)),
        ]
    }
}
