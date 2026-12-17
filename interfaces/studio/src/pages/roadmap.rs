use super::overview::mark;
use crate::{
    collect::Page,
    studio::Studio,
    theme::{MONO, t},
    ui::*,
};
use aether_admin::board::{Detail, Milestone, Stage, Task, detail};
use gpui::{AnyElement, Context, Hsla, SharedString, div, prelude::*, px};

impl Studio {
    /// Criteria of a task. Finished tasks are read only when shown.
    pub fn criteria(&mut self, task: &Task) -> Detail {
        if let Some(d) = self.data.details.get(&task.id) {
            return d.clone();
        }
        if self
            .view
            .detail
            .as_ref()
            .is_none_or(|(id, _)| *id != task.id)
        {
            self.view.detail = Some((task.id.clone(), detail(&task.file)));
        }
        self.view
            .detail
            .as_ref()
            .map(|d| d.1.clone())
            .unwrap_or_default()
    }

    /// `(color, progress, text)` of a milestone.
    fn standing(&self, m: &Milestone) -> (Hsla, f32, String) {
        let (done, all) = self.data.board.progress(m);
        let ratio = done as f32 / all.max(1) as f32;
        if all > 0 && done == all {
            (t().green, 1., "passed".into())
        } else if m.current || done > 0 {
            (t().cyan, ratio, format!("{done} / {all}"))
        } else {
            (
                t().sub,
                0.,
                if all == 0 {
                    "no task yet".into()
                } else {
                    "planned".into()
                },
            )
        }
    }

    pub fn roadmap(&mut self, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let board = self.data.board.clone();
        let Some(m) = self
            .view
            .milestone
            .as_ref()
            .and_then(|c| board.milestones.iter().find(|m| &m.code == c))
            .or_else(|| board.current())
            .or_else(|| board.milestones.first())
        else {
            return empty("No milestone", "MARCOS.md was not found in this checkout.")
                .into_any_element();
        };
        let mut list = col().mx(px(-8.)).gap(px(4.));
        for x in &board.milestones {
            let on = x.code == m.code;
            let (color, ratio, text) = self.standing(x);
            let code = x.code.clone();
            let muted = color == t().sub;
            let mut block = col().rounded(px(8.)).when(on, |d| d.bg(t().field)).child(
                row()
                    .named(SharedString::from(format!("milestone-{}", x.code)))
                    .h(tall(44.))
                    .px(px(8.))
                    .gap(px(12.))
                    .cursor_pointer()
                    .child(icon(
                        if on { "chevron-down" } else { "chevron-right" },
                        10.,
                        t().muted,
                    ))
                    .child(if ratio >= 1. {
                        dot(color, 10.)
                    } else {
                        div()
                            .flex_none()
                            .size(px(10.))
                            .rounded_full()
                            .border_2()
                            .border_color(color)
                            .when(x.current, |d| d.bg(color))
                    })
                    .child(
                        strong(x.code.clone(), 13.)
                            .flex_none()
                            .min_w(px(44.))
                            .text_color(if muted { t().muted } else { t().text }),
                    )
                    .child(
                        grow()
                            .truncate()
                            .text_color(if muted { t().muted } else { t().text })
                            .child(x.title.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(128.))
                            .child(progress(ratio, color, 6.)),
                    )
                    .child(
                        mono(text)
                            .flex_none()
                            .w(px(76.))
                            .text_right()
                            .text_color(if muted { t().muted } else { color }),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.view.milestone = Some(code.clone());
                        cx.notify();
                    })),
            );
            if on {
                let mut tasks: Vec<&Task> =
                    x.tasks.iter().filter_map(|id| board.task(id)).collect();
                tasks.sort_by_key(|t| {
                    (
                        t.stage != Stage::Active,
                        t.stage != Stage::Blocked,
                        t.stage == Stage::Done,
                    )
                });
                block = block.pb(px(8.)).children(tasks.into_iter().map(|task| {
                    let (name, color, _) = mark(task.stage);
                    let waits = board.open_dependencies(task);
                    let criteria = self
                        .data
                        .details
                        .get(&task.id)
                        .filter(|d| !d.criteria.is_empty());
                    let (text, tint) = match task.stage {
                        Stage::Done => ("done".to_string(), t().sub),
                        Stage::Blocked => (
                            waits
                                .first()
                                .map_or("blocked".into(), |d| format!("blocked · {d}")),
                            t().red,
                        ),
                        Stage::Active => (
                            criteria.map_or("in progress".into(), |d| {
                                format!(
                                    "{} / {}",
                                    d.criteria.iter().filter(|c| c.0).count(),
                                    d.criteria.len()
                                )
                            }),
                            t().cyan,
                        ),
                        s => (
                            waits
                                .first()
                                .map_or(s.name().to_lowercase(), |d| format!("after {d}")),
                            t().sub,
                        ),
                    };
                    let id = task.id.clone();
                    row()
                        .named(SharedString::from(format!("item-{}", task.id)))
                        .h(tall(34.))
                        .pl(px(44.))
                        .pr(px(8.))
                        .gap(px(14.))
                        .cursor_pointer()
                        .child(icon(name, 11., color))
                        .child(
                            mono(task.id.clone())
                                .flex_none()
                                .text_size(px(12.))
                                .text_color(t().cyan),
                        )
                        .child(
                            grow()
                                .truncate()
                                .text_size(px(12.5))
                                .child(task.label().to_string()),
                        )
                        .child(mono(text).flex_none().text_color(tint))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.view.task = Some(id.clone());
                            this.go(Page::Tasks, cx);
                        }))
                }));
            }
            list = list.child(block);
        }
        let (done, all) = board.progress(m);
        let tasks: Vec<&Task> = m.tasks.iter().filter_map(|id| board.task(id)).collect();
        let blocked: Vec<_> = tasks
            .iter()
            .filter(|t| t.stage != Stage::Done)
            .filter_map(|t| Some((t.id.clone(), board.open_dependencies(t).first()?.clone())))
            .collect();
        let focus = tasks
            .iter()
            .find(|t| t.stage == Stage::Active)
            .copied()
            .cloned();
        let found = focus.as_ref().map(|t| self.criteria(t)).unwrap_or_default();
        let commits: Vec<_> = self
            .data
            .commits
            .iter()
            .filter(|c| m.tasks.iter().any(|t| c.subject.contains(t.as_str())))
            .take(4)
            .cloned()
            .collect();
        let side = col()
            .child(strong(format!("{} · {}", m.code, m.title), 15.).line_height(px(21.)))
            .child(div().text_color(t().muted).child(format!("{} · {done} of {all} tasks done", if m.current { "underway" } else if done == all && all > 0 { "passed" } else { "planned" })))
            .when_some(focus.clone(), |d, task| {
                let mut criteria = found.criteria.clone();
                criteria.sort_by_key(|c| !c.0);
                let total = criteria.len();
                d.child(label(format!("Acceptance criteria · {}", task.id)).pt(px(24.)).pb(px(6.)))
                    .when(criteria.is_empty(), |d| d.child(body("The task file lists its criteria as text.")))
                    .children(criteria.into_iter().take(9).map(|(ok, text)| {
                        div()
                            .flex()
                            .gap(px(10.))
                            .py(px(4.))
                            .child(div().pt(px(4.)).child(icon(if ok { "check" } else { "circle-outline" }, 11., if ok { t().green } else { t().sub })))
                            .child(div().flex_1().min_w_0().line_height(px(18.)).text_size(px(12.5)).text_color(if ok { t().text } else { t().muted }).child(text))
                    }))
                    .when(total > 9, |d| d.child(small(format!("{} more in the task", total - 9)).pt(px(4.))))
            })
            .when(!blocked.is_empty(), |d| {
                d.child(label("Waiting on other tasks").pt(px(22.)).pb(px(4.))).children(blocked.into_iter().take(6).map(|(a, b)| {
                    row().h(px(23.)).gap(px(8.)).font_family(MONO).text_size(px(12.)).child(div().size(px(6.)).bg(t().red)).child(format!("{a} waits for {b}"))
                }))
            })
            .child(label("Related").pt(px(22.)).pb(px(4.)))
            .children(found.links.iter().take(5).enumerate().map(|(i, (name, path))| {
                let path = path.clone();
                row()
                    .named(("related", i))
                    .h(px(24.))
                    .cursor_pointer()
                    .text_size(px(12.))
                    .child(grow().truncate().child(name.clone()))
                    .child(icon("arrow-up-right-from-square", 10., t().muted))
                    .on_click(cx.listener(move |this, _, _, cx| this.open_path(path.clone(), cx)))
            }))
            .children(commits.into_iter().map(|c| {
                row().h(px(24.)).text_size(px(12.)).font_family(MONO).child(grow().truncate().child(format!("{} · {}", c.hash, c.subject)))
            }))
            .child(
                row()
                    .named("owner")
                    .h(px(24.))
                    .cursor_pointer()
                    .text_size(px(12.))
                    .child(grow().child("MARCOS.md"))
                    .child(icon("arrow-up-right-from-square", 10., t().muted))
                    .on_click(cx.listener(|this, _, _, cx| this.open_path("MARCOS.md".into(), cx))),
            )
            .child(small("Studio reads the repository and compares it with GitHub when asked. It does not keep a separate task system.").pt(px(18.)));
        split(list, side, 458., narrow).into_any_element()
    }

    /// Markdown opens on the Documentation page, anything else in the editor.
    pub fn open_path(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        if path.extension().is_some_and(|e| e == "md") {
            self.read((None, path), cx);
            self.go(Page::Documentation, cx);
        } else {
            self.edit(path, cx);
        }
    }
}
