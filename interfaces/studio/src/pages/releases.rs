use super::{choice, short, when};
use crate::{
    studio::Studio,
    theme::{MONO, t},
    ui::*,
};
use aether_admin::{format, history, release, workspace::Commit};
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};
use std::collections::BTreeMap;

impl Studio {
    pub fn releases(&mut self, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let d = &self.data;
        let b = &d.build;
        let installed = b.installed_parts();
        let (version, build) = installed
            .clone()
            .unwrap_or(("not built".into(), String::new()));
        let source = b.source.split('+').next().unwrap_or("").to_string();
        let build_of = |v: &str| {
            v.split_once('+')
                .map_or(String::new(), |(_, n)| format!("build {n}"))
        };
        let stale = b.ahead > 0
            || installed
                .as_ref()
                .is_some_and(|(v, n)| format!("{v}+{n}") != b.source);
        let fact = |title: String, number: String, note: String, color, under: String| {
            col()
                .flex_1()
                .min_w(px(280.))
                .gap(px(4.))
                .child(small(title))
                .child(
                    row()
                        .items_end()
                        .gap(px(6.))
                        .child(strong(number, 18.))
                        .child(
                            mono(note)
                                .under(18., 12.)
                                .text_size(px(12.))
                                .text_color(color),
                        ),
                )
                .child(mono(under).text_color(t().muted))
        };
        let top = div()
            .flex()
            .flex_wrap()
            .gap(px(24.))
            .child(fact(
                "Installed in this checkout".into(),
                version.clone(),
                if build.is_empty() {
                    String::new()
                } else {
                    format!("build {build}")
                },
                t().muted,
                b.installed_at
                    .map_or("aether has no local build".into(), |at| {
                        format!(
                            "built {} {} · local build",
                            format::date(at),
                            format::time(at)
                        )
                    }),
            ))
            .child(fact(
                format!("Current source · {}", b.branch),
                source,
                format!(
                    "{} · {}{}",
                    build_of(&b.source),
                    b.revision,
                    if b.ahead > 0 {
                        format!(" · +{} commits", b.ahead)
                    } else {
                        String::new()
                    }
                ),
                if stale { t().amber } else { t().muted },
                if stale {
                    "Rebuild to run what you see in the repository".into()
                } else if b.modified > 0 {
                    format!("{} files modified", b.modified)
                } else {
                    "The build matches the repository".into()
                },
            ));
        // The installed or current version can precede its first commit.
        let mut versions: Vec<(String, String, u64)> = d
            .releases
            .iter()
            .map(|r| (r.version.clone(), r.hash.clone(), r.at))
            .collect();
        if !b.source.is_empty() && !versions.iter().any(|v| v.0 == b.source) {
            versions.insert(
                0,
                (
                    b.source.clone(),
                    "not committed".into(),
                    b.installed_at.unwrap_or(0),
                ),
            );
        }
        let is_installed = |v: &str| {
            installed
                .as_ref()
                .is_some_and(|(a, n)| format!("{a}+{n}") == v)
        };
        let current = self
            .view
            .release
            .as_ref()
            .and_then(|r| versions.iter().position(|v| &v.0 == r))
            .unwrap_or(0);
        // A batch belongs to the newest version that already existed.
        let of_version = |i: usize| -> Vec<&history::Batch> {
            let from = versions[i].2;
            let until = if i == 0 { u64::MAX } else { versions[i - 1].2 };
            d.history
                .batches
                .iter()
                .filter(|b| b.started >= from && b.started < until)
                .collect()
        };
        let list = col()
            .child(strong("Versions", 13.).pb(px(10.)))
            .when(versions.is_empty(), |d| {
                d.child(body("Versions appear once git can read the root manifest."))
            })
            .children(versions.iter().enumerate().map(|(i, (v, hash, at))| {
                let batches = of_version(i);
                let bad: usize = batches.first().map_or(0, |b| b.get("FAILED"));
                let (text, color) = if batches.is_empty() {
                    ("no batch".into(), t().sub)
                } else if bad > 0 {
                    (format!("{bad} failing"), t().red)
                } else {
                    ("last batch passing".to_string(), t().green)
                };
                let key = v.clone();
                row()
                    .named(("version", i))
                    .h(tall(48.))
                    .px(px(8.))
                    .gap(px(12.))
                    .border_b_1()
                    .border_color(t().line)
                    .when(i == current, |d| d.bg(t().raised))
                    .cursor_pointer()
                    .child(dot(if is_installed(v) { t().cyan } else { t().sub }, 8.))
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                row()
                                    .items_end()
                                    .gap(px(5.))
                                    .child(
                                        strong(v.split('+').next().unwrap_or("").to_string(), 13.)
                                            .line_height(px(17.)),
                                    )
                                    .child(
                                        mono(build_of(v))
                                            .line_height(px(17.))
                                            .text_color(t().muted),
                                    ),
                            )
                            .child(
                                mono(format!(
                                    "{hash} · {}",
                                    if *at > 0 { when(*at) } else { "—".into() }
                                ))
                                .line_height(px(15.))
                                .text_color(t().sub),
                            ),
                    )
                    .child(mono(text).text_color(color))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.view.release = Some(key.clone());
                        cx.notify();
                    }))
            }))
            .child(
                small("There is no public installer yet. These are local builds from source.")
                    .pt(px(20.)),
            );
        let side = versions.get(current).cloned().map(|(v, hash, at)| {
            let until = if current == 0 {
                u64::MAX
            } else {
                versions[current - 1].2
            };
            let changes: Vec<&Commit> = d
                .commits
                .iter()
                .filter(|c| {
                    c.at >= at.min(until) && c.at <= until
                        || current == 0 && hash == "not committed"
                })
                .take(12)
                .collect();
            let mut groups: BTreeMap<String, Vec<&Commit>> = BTreeMap::new();
            for c in changes {
                let task = c
                    .subject
                    .find("AET-")
                    .and_then(|i| c.subject.get(i..i + 7))
                    .and_then(|id| d.board.task(id));
                groups
                    .entry(task.map_or("Repository".into(), |t| t.group.clone()))
                    .or_default()
                    .push(c);
            }
            let batches = of_version(current);
            let total = |s: &str| batches.first().map_or(0, |b| b.get(s));
            let others: Vec<_> = d
                .history
                .batches
                .iter()
                .take(20)
                .map(|b| {
                    let name = b.name.clone();
                    choice(
                        format!("{} {}", history::suite(&b.name), b.short()),
                        false,
                        move |s, cx| {
                            s.view.compare = Some(name.clone());
                            s.view.batch = None;
                            s.go(crate::collect::Page::Tests, cx);
                        },
                    )
                })
                .collect();
            let digest = d.digest.clone().filter(|_| is_installed(&v));
            col()
                .child(
                    row()
                        .child(
                            col()
                                .flex_1()
                                .min_w_0()
                                .child(strong(release::label(&v), 16.))
                                .child(
                                    mono(format!(
                                        "{hash} · {}{}",
                                        if at > 0 {
                                            format::date(at)
                                        } else {
                                            "—".into()
                                        },
                                        if is_installed(&v) {
                                            " · installed"
                                        } else {
                                            ""
                                        }
                                    ))
                                    .text_color(t().sub),
                                ),
                        )
                        .child(self.dropdown(
                            picker("compare-build", "Compare results with"),
                            others,
                            cx,
                        )),
                )
                .child(label("Changes").pt(px(24.)))
                .when(groups.is_empty(), |d| {
                    d.child(
                        body("No commit in the recent history belongs to this version.").pt(px(4.)),
                    )
                })
                .children(groups.into_iter().map(|(g, list)| {
                    col()
                        .pt(px(8.))
                        .child(mono(g.to_uppercase()).text_color(t().cyan))
                        .children(list.into_iter().map(|c| {
                            row()
                                .h(px(22.))
                                .gap(px(8.))
                                .text_size(px(12.5))
                                .child(grow().truncate().child(c.subject.clone()))
                                .child(mono(c.hash.clone()).text_color(t().sub))
                        }))
                }))
                .child(
                    label(batches.first().map_or("Results".into(), |b| {
                        format!("Results · last batch {}", b.short())
                    }))
                    .pt(px(24.))
                    .pb(px(4.)),
                )
                .when(batches.is_empty(), |d| {
                    d.child(body("No batch ran while this was the current version."))
                })
                .when(!batches.is_empty(), |d| {
                    d.children(
                        [
                            ("check", "approved", "APPROVED", t().green),
                            ("xmark", "failed", "FAILED", t().red),
                            ("pause", "blocked", "BLOCKED", t().amber),
                        ]
                        .map(|(i, name, s, c)| {
                            row()
                                .h(px(22.))
                                .gap(px(8.))
                                .font_family(MONO)
                                .text_size(px(12.))
                                .child(icon(i, 10., c))
                                .child(grow().child(name))
                                .child(total(s).to_string())
                        }),
                    )
                })
                .child(label("Artifacts").pt(px(24.)).pb(px(8.)))
                .child(
                    col()
                        .px(px(12.))
                        .py(px(8.))
                        .rounded(px(6.))
                        .bg(t().field)
                        .font_family(MONO)
                        .text_size(px(11.))
                        .child(match digest {
                            Some((size, hash)) => {
                                let full = hash.clone();
                                row()
                                    .h(px(25.))
                                    .gap(px(8.))
                                    .child(grow().truncate().child(format!(
                                        "target/release/aether · {}",
                                        format::bytes(size)
                                    )))
                                    .child(
                                        div()
                                            .text_color(t().muted)
                                            .child(format!("sha256 {}", short(&hash))),
                                    )
                                    .child(
                                        div()
                                            .named("copy-digest")
                                            .cursor_pointer()
                                            .tooltip(tip("Copy the digest"))
                                            .child(icon("copy", 11., t().muted))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.copy(full.clone(), cx)
                                            })),
                                    )
                            }
                            None => row().h(px(25.)).child(
                                grow()
                                    .text_color(t().sub)
                                    .child("no local artifact of this version"),
                            ),
                        })
                        .child(
                            row()
                                .h(px(25.))
                                .text_color(t().sub)
                                .child(grow().child(format!(
                                    "Aether-{}.pkg",
                                    v.split('+').next().unwrap_or("")
                                )))
                                .child("not released"),
                        ),
                )
                .into_any_element()
        });
        col()
            .child(top)
            .child(div().pt(px(36.)).child(match side {
                Some(side) => split(list, side, 653., narrow).into_any_element(),
                None => list.into_any_element(),
            }))
            .child(div().named(SharedString::from("releases-end")))
            .into_any_element()
    }
}
