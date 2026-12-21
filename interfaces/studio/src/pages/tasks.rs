use super::{age, choice, overview::mark, when};
use crate::{
    studio::Studio,
    theme::{MONO, t},
    ui::*,
};
use aether_admin::board::{Claim, Detail, Item, Progress, Stage, Task};
use gpui::{AnyElement, Context, Hsla, SharedString, div, prelude::*, px};

fn tint(s: Stage) -> Hsla {
    match s {
        Stage::Active => t().cyan,
        Stage::Blocked => t().red,
        Stage::Done => t().green,
        _ => t().sub,
    }
}

/// One bar per claim. Implementation, validation and acceptance never merge.
pub fn claims(d: &Detail) -> Vec<gpui::AnyElement> {
    Claim::ALL
        .into_iter()
        .map(|c| (c, d.tally(Some(c))))
        .filter(|(_, x)| x.total() > 0)
        .map(|(c, x)| {
            row()
                .h(px(24.))
                .gap(px(12.))
                .child(
                    div()
                        .w(px(104.))
                        .flex_none()
                        .text_color(t().muted)
                        .child(c.name()),
                )
                .child(grow().child(tally(x, 5.)))
                .child(mono(counted(x)).flex_none().text_color(t().muted))
                .into_any_element()
        })
        .collect()
}
/// A subtask with its identifier, its depth and what is missing from it.
pub fn item(i: &Item) -> gpui::AnyElement {
    let (name, color, text) = match i.progress {
        Progress::Done => ("check", t().green, t().muted),
        Progress::Partial => ("circle-notch", t().amber, t().text),
        Progress::Pending => ("circle-outline", t().sub, t().text),
    };
    let shown: String = i.text.chars().take(220).collect();
    let cut = shown.len() < i.text.len();
    div()
        .flex()
        .gap(px(10.))
        .py(px(4.))
        .pl(px(16. * i.depth.min(4) as f32))
        .child(div().pt(px(4.)).child(icon(name, 11., color)))
        .child(
            col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .line_height(px(18.))
                        .text_size(px(12.5))
                        .text_color(text)
                        .child(format!(
                            "{}{}{shown}{}",
                            i.key,
                            if i.key.is_empty() { "" } else { " · " },
                            if cut { "…" } else { "" }
                        )),
                )
                .when(!i.missing.is_empty(), |d| {
                    d.child(small(format!("Partial: {}", i.missing)).text_color(t().amber))
                }),
        )
        .into_any_element()
}

impl Studio {
    fn filtered(&self) -> Vec<Task> {
        let v = &self.view;
        self.data
            .board
            .tasks
            .iter()
            .filter(|t| v.stage.is_none_or(|s| t.stage == s))
            .filter(|t| v.priority.as_ref().is_none_or(|p| &t.priority == p))
            .filter(|t| v.area.as_ref().is_none_or(|g| &t.group == g))
            .cloned()
            .collect()
    }

    pub fn tasks(&mut self, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let board = self.data.board.clone();
        if board.tasks.is_empty() {
            return empty("No task", "tasks/README.md was not found in this checkout.")
                .into_any_element();
        }
        let list = self.filtered();
        let mode = self.view.task_view;
        let mut areas: Vec<String> = board.tasks.iter().map(|t| t.group.clone()).collect();
        areas.dedup();
        let mut priorities: Vec<String> = board
            .tasks
            .iter()
            .map(|t| t.priority.clone())
            .filter(|p| !p.is_empty())
            .collect();
        priorities.sort();
        priorities.dedup();
        let v = &self.view;
        let stages = std::iter::once(choice("All", v.stage.is_none(), |s, _| s.view.stage = None))
            .chain(
                [
                    Stage::Active,
                    Stage::Blocked,
                    Stage::Next,
                    Stage::Later,
                    Stage::Done,
                ]
                .map(|x| {
                    choice(x.name(), v.stage == Some(x), move |s, _| {
                        s.view.stage = Some(x)
                    })
                }),
            )
            .collect();
        let of =
            |all: &[String], current: &Option<String>, set: fn(&mut Studio, Option<String>)| {
                std::iter::once(choice("All", current.is_none(), move |s, _| set(s, None)))
                    .chain(all.iter().map(|x| {
                        let k = x.clone();
                        choice(x.clone(), current.as_ref() == Some(x), move |s, _| {
                            set(s, Some(k.clone()))
                        })
                    }))
                    .collect::<Vec<_>>()
            };
        let levels = of(&priorities, &v.priority, |s, x| s.view.priority = x);
        let groups = of(&areas, &v.area, |s, x| s.view.area = x);
        let text = |s: &Option<String>| s.clone().unwrap_or("all".into());
        let bar = row()
            .flex_wrap()
            .gap(px(6.))
            .child(
                segments().children(
                    [(2, "Milestones"), (1, "List"), (0, "Board")]
                        .into_iter()
                        .map(|(i, name)| {
                            segment(name, name, i == mode).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.view.task_view = i;
                                    cx.notify();
                                },
                            ))
                        }),
                ),
            )
            .child(self.dropdown(
                filter(
                    "stage",
                    format!("State: {}", v.stage.map_or("all", |s| s.name())),
                    v.stage.is_some(),
                ),
                stages,
                cx,
            ))
            .when(!priorities.is_empty(), |d| {
                d.child(self.dropdown(
                    filter(
                        "priority",
                        format!("Priority: {}", text(&v.priority)),
                        v.priority.is_some(),
                    ),
                    levels,
                    cx,
                ))
            })
            .child(
                self.dropdown(
                    filter(
                        "area",
                        format!("Group: {}", text(&v.area)),
                        v.area.is_some(),
                    )
                    .max_w(px(260.)),
                    groups,
                    cx,
                ),
            )
            .child(grow())
            .child(
                mono(format!("{} of {} tasks", list.len(), board.tasks.len())).text_color(t().sub),
            );
        let current = v
            .task
            .as_ref()
            .and_then(|id| board.task(id))
            .or_else(|| {
                list.iter()
                    .find(|t| t.stage == Stage::Active)
                    .and_then(|x| board.task(&x.id))
            })
            .or_else(|| list.first().and_then(|x| board.task(&x.id)))
            .cloned();
        let key = current.as_ref().map(|t| t.id.clone());
        let main = match mode {
            0 => self.kanban(&list, key.as_deref(), cx),
            1 => self.task_list(&[("All tasks".to_string(), list)], key.as_deref(), cx),
            _ => {
                let mut groups: Vec<(String, Vec<Task>)> = board
                    .milestones
                    .iter()
                    .map(|m| {
                        (
                            format!("{} · {}", m.code, m.title),
                            m.tasks
                                .iter()
                                .filter_map(|id| list.iter().find(|t| &t.id == id).cloned())
                                .collect::<Vec<_>>(),
                        )
                    })
                    .filter(|g| !g.1.is_empty())
                    .collect();
                let loose: Vec<_> = list
                    .iter()
                    .filter(|t| t.milestone.is_empty())
                    .cloned()
                    .collect();
                if !loose.is_empty() {
                    groups.push(("Without milestone".into(), loose));
                }
                self.task_list(&groups, key.as_deref(), cx)
            }
        };
        let side = match current {
            Some(task) => self.task_detail(&task, cx),
            None => empty("No task matches", "Change a filter above.").into_any_element(),
        };
        col()
            .child(bar)
            .child(div().pt(px(20.)).child(split(main, side, 420., narrow)))
            .into_any_element()
    }

    fn pick_task(
        &self,
        id: String,
        cx: &mut Context<Self>,
    ) -> impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static {
        cx.listener(move |this, _, _, cx| {
            this.view.task = Some(id.clone());
            cx.notify();
        })
    }

    fn kanban(&self, list: &[Task], key: Option<&str>, cx: &mut Context<Self>) -> AnyElement {
        let columns = [
            (Stage::Active, "In progress"),
            (Stage::Blocked, "Blocked"),
            (Stage::Next, "Up next"),
            (Stage::Done, "Done"),
        ];
        div()
            .flex()
            .gap(px(16.))
            .children(columns.into_iter().map(|(stage, name)| {
                let mut of: Vec<&Task> = list
                    .iter()
                    .filter(|t| t.stage == stage || stage == Stage::Next && t.stage == Stage::Later)
                    .collect();
                if stage == Stage::Done {
                    of.sort_by_key(|t| std::cmp::Reverse(t.id.clone()));
                } else if stage == Stage::Next {
                    of.sort_by_key(|t| {
                        (
                            t.stage,
                            !self
                                .data
                                .board
                                .current()
                                .is_some_and(|m| m.tasks.contains(&t.id)),
                            t.id.clone(),
                        )
                    });
                }
                let total = of.len();
                col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(8.))
                    .child(
                        row()
                            .h(px(20.))
                            .gap(px(8.))
                            .child(dot(tint(stage), 8.))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .child(name),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(t().sub)
                                    .child(total.to_string()),
                            ),
                    )
                    .children(
                        of.into_iter()
                            .take(12)
                            .map(|task| self.card(task, key == Some(task.id.as_str()), cx)),
                    )
                    .when(total > 12, |d| {
                        d.child(
                            button(
                                SharedString::from(format!("more-{name}")),
                                format!("{} more", total - 12),
                                Look::Quiet,
                            )
                            .text_size(px(12.))
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.view.task_view = 1;
                                    this.view.stage = (stage != Stage::Next).then_some(stage);
                                    cx.notify();
                                },
                            )),
                        )
                    })
            }))
            .into_any_element()
    }

    fn card(&self, task: &Task, on: bool, cx: &mut Context<Self>) -> AnyElement {
        let waits = self.data.board.open_dependencies(task);
        let detail = self
            .data
            .details
            .get(&task.id)
            .filter(|d| !d.items.is_empty());
        let agent = self
            .data
            .agents
            .iter()
            .find(|p| p.task == task.id && !p.finished);
        let foot = match (task.stage, waits.first()) {
            (Stage::Blocked, Some(d)) => (format!("needs {d}"), t().red),
            (Stage::Active, _) => (
                agent.map_or(task.group.clone(), |p| {
                    format!("{} · {}", task.group, p.agent)
                }),
                t().sub,
            ),
            _ => (task.group.clone(), t().sub),
        };
        col()
            .named(SharedString::from(format!("card-{}", task.id)))
            .p(px(12.))
            .gap(px(6.))
            .rounded(px(8.))
            .bg(if on { t().raised } else { t().field })
            .cursor_pointer()
            .child(
                row()
                    .child(mono(task.id.clone()).flex_1().text_color(t().cyan))
                    .child(mono(task.priority.clone()).text_color(t().sub)),
            )
            .child(
                div()
                    .line_height(px(18.))
                    .line_clamp(3)
                    .text_ellipsis()
                    .child(task.label().to_string()),
            )
            .when(task.stage == Stage::Active, |d| {
                d.when_some(detail, |d, x| d.child(tally(x.tally(None), 4.)))
            })
            .child(small(foot.0).truncate().text_color(foot.1))
            .on_click(self.pick_task(task.id.clone(), cx))
            .into_any_element()
    }

    fn task_list(
        &self,
        groups: &[(String, Vec<Task>)],
        key: Option<&str>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        col()
            .gap(px(18.))
            .children(groups.iter().map(|(name, tasks)| {
                col()
                    .child(
                        row()
                            .h(px(30.))
                            .border_b_1()
                            .border_color(t().line)
                            .child(grow().truncate().child(strong(name.clone(), 13.)))
                            .child(mono(tasks.len().to_string()).text_color(t().muted)),
                    )
                    .children(tasks.iter().map(|task| {
                        let (name, color, _) = mark(task.stage);
                        let waits = self.data.board.open_dependencies(task);
                        row()
                            .named(SharedString::from(format!("row-{}", task.id)))
                            .h(tall(32.))
                            .px(px(8.))
                            .gap(px(12.))
                            .rounded(px(4.))
                            .when(key == Some(task.id.as_str()), |d| d.bg(t().raised))
                            .cursor_pointer()
                            .child(icon(name, 11., color))
                            .child(
                                mono(task.id.clone())
                                    .flex_none()
                                    .text_size(px(12.))
                                    .text_color(t().cyan),
                            )
                            .child(grow().truncate().child(task.label().to_string()))
                            .when(!waits.is_empty() && task.stage != Stage::Done, |d| {
                                d.child(
                                    mono(format!("after {}", waits.join(", ")))
                                        .max_w(px(170.))
                                        .truncate()
                                        .text_color(t().amber),
                                )
                            })
                            .child(mono(task.priority.clone()).w(px(24.)).text_color(t().sub))
                            .child(
                                mono(task.milestone.clone())
                                    .w(px(56.))
                                    .text_right()
                                    .text_color(t().sub),
                            )
                            .on_click(self.pick_task(task.id.clone(), cx))
                    }))
            }))
            .into_any_element()
    }

    fn task_detail(&mut self, task: &Task, cx: &mut Context<Self>) -> AnyElement {
        let detail = self.criteria(task);
        let board = self.data.board.clone();
        let agent = self.data.agents.iter().find(|p| p.task == task.id).cloned();
        let commits: Vec<_> = self
            .data
            .commits
            .iter()
            .filter(|c| c.subject.contains(&task.id))
            .take(4)
            .cloned()
            .collect();
        let mismatch = matches!(&self.data.issues, Some(Ok(i)) if i.diverges(task));
        let all = detail.tally(None);
        let open_only = self.view.open_only;
        // A finished group with open children stays, so the children keep
        // their place.
        let boxes: Vec<_> = detail
            .items
            .iter()
            .filter(|i| !open_only || i.progress != Progress::Done || i.parent && i.depth == 0)
            .take(120)
            .map(item)
            .collect();
        let unblocks = board.unblocks(&task.id);
        let file = task.file.clone();
        let edit = task.file.clone();
        let who = agent.map(|p| {
            format!(
                "{} · {} · {}",
                p.agent,
                if p.finished { "finished" } else { "updated" },
                age(p.at)
            )
        });
        let line = [who, task.issue.map(|n| format!("issue #{n}"))]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
        let mut dependency = |id: &String, word: &'static str, last: bool| {
            let x = board.task(id);
            let (name, color, _) = mark(x.map_or(Stage::Later, |x| x.stage));
            let key = id.clone();
            row()
                .named(SharedString::from(format!("{word}-{id}")))
                .h(px(23.))
                .gap(px(7.))
                .cursor_pointer()
                .font_family(MONO)
                .text_size(px(12.))
                .text_color(t().muted)
                .child(
                    div()
                        .text_color(t().sub)
                        .child(if last { "└─" } else { "├─" }),
                )
                .when(!word.is_empty(), |d| d.child(word))
                .child(icon(name, 10., color))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(format!("{id} {}", x.map_or("", |x| x.label()))),
                )
                .on_click(self.pick_task(key, cx))
        };
        let deps: Vec<_> = task
            .depends
            .iter()
            .enumerate()
            .map(|(i, d)| dependency(d, "", i + 1 == task.depends.len() && unblocks.is_empty()))
            .collect();
        let next: Vec<_> = unblocks
            .iter()
            .take(6)
            .enumerate()
            .map(|(i, d)| dependency(d, "unblocks", i + 1 == unblocks.len().min(6)))
            .collect();
        col()
            .child(
                row()
                    .child(mono(task.id.clone()).flex_1().text_size(px(13.)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(t().cyan))
                    .child(mono(task.stage.name().to_lowercase()).text_color(tint(task.stage))),
            )
            .child(div().pt(px(4.)).font_weight(gpui::FontWeight::MEDIUM).line_height(px(19.)).child(task.label().to_string()))
            .when(!task.english.is_empty(), |d| d.child(small(task.title.clone()).pt(px(2.))))
            .when(!line.is_empty(), |d| d.child(div().text_size(px(12.)).text_color(t().muted).child(line)))
            .when(mismatch, |d| d.child(notice("GitHub disagrees with the repository about this task. The repository owns the state.").pt(px(8.))))
            .child(body(task.state.clone()).pt(px(10.)).text_size(px(12.5)))
            .child(
                row()
                    .pt(px(20.))
                    .pb(px(6.))
                    .child(label("Subtasks").flex_1())
                    .when(all.total() > 0, |d| {
                        d.child(
                            filter("open-only", if open_only { "Open only" } else { "All" }, open_only)
                                .h(px(24.))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.view.open_only = !this.view.open_only;
                                    cx.notify();
                                })),
                        )
                        .child(mono(counted(all)).text_color(t().muted))
                    }),
            )
            .children(claims(&detail))
            .child(div().h(px(8.)))
            .when(all.total() == 0, |d| d.child(body("The task file has no checkbox. Its progress is described as text.")))
            .children(boxes)
            .when(!deps.is_empty() || !next.is_empty(), |d| d.child(label("Dependencies").pt(px(20.)).pb(px(4.))).children(deps).children(next))
            .when(!detail.links.is_empty() || !commits.is_empty(), |d| d.child(label("Related").pt(px(20.)).pb(px(4.))))
            .children(detail.links.iter().take(8).enumerate().map(|(i, (name, path))| {
                let path = path.clone();
                row()
                    .named(("link", i))
                    .h(px(24.))
                    .cursor_pointer()
                    .text_size(px(12.))
                    .child(grow().truncate().child(name.clone()))
                    .child(icon("arrow-up-right-from-square", 10., t().muted))
                    .on_click(cx.listener(move |this, _, _, cx| this.open_path(path.clone(), cx)))
            }))
            .children(commits.into_iter().map(|c| row().h(px(24.)).font_family(MONO).text_size(px(12.)).child(grow().truncate().child(format!("{} · {}", c.hash, c.subject))).child(div().text_color(t().sub).child(when(c.at)))))
            .child(
                row()
                    .pt(px(18.))
                    .gap(px(8.))
                    .child(button("read-task", "Read task", Look::Plain).on_click(cx.listener(move |this, _, _, cx| this.open_path(file.clone(), cx))))
                    .child(button("edit-task", "Open in editor", Look::Plain).on_click(cx.listener(move |this, _, _, cx| this.edit(edit.clone(), cx)))),
            )
            .into_any_element()
    }
}
