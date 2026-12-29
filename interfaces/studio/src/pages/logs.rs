use super::{choice, when};
use crate::{
    collect::{Page, Scope, SessionChoice},
    overlay::severity,
    studio::{LogsCache, RecordKey, Studio},
    theme::{MONO, t},
    ui::*,
};
use aether_admin::{
    history,
    records::{Record, Severity, Source},
};
use gpui::{
    AnyElement, Context, Hsla, ScrollStrategy, SharedString, div, prelude::*, px, uniform_list,
};
use std::sync::Arc;

fn color(s: Source) -> Hsla {
    match s {
        Source::Executor => t().cyan,
        Source::Runtime => t().violet,
        Source::Application => t().muted,
        Source::Administrative => t().amber,
    }
}
fn key(r: &Record) -> RecordKey {
    match r.task_agent() {
        Some(agent) => RecordKey::Task(r.scope.clone(), agent.to_owned()),
        None => RecordKey::File(r.file.clone(), r.number, r.at),
    }
}

// Compare borrowed fields. Only a persistent selection needs an owned key.
fn selected(r: &Record, k: &RecordKey) -> bool {
    match k {
        RecordKey::File(path, n, at) => r.number == *n && r.at == *at && r.file == *path,
        RecordKey::Task(task, agent) => r.scope == *task && r.task_agent() == Some(agent.as_str()),
    }
}

impl LogsCache {
    fn len(&self) -> usize {
        self.positions.as_ref().map_or(self.base.len(), Vec::len)
    }

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn get(&self, at: usize) -> Option<&Record> {
        let index = match &self.positions {
            None => at,
            Some(positions) => *positions.get(at)?,
        };
        self.base.get(index)
    }

    fn iter(&self) -> impl Iterator<Item = &Record> {
        (0..self.len()).filter_map(|at| self.get(at))
    }

    fn position(&self, selection: Option<&RecordKey>) -> Option<usize> {
        let k = selection?;
        self.iter().position(|r| selected(r, k))
    }
}

impl Studio {
    fn lines(&mut self, cx: &Context<Self>) -> Arc<LogsCache> {
        let needle = self.inputs.logs.read(cx).text().to_lowercase();
        let all = self.view.paused.as_ref().unwrap_or(&self.data.logs);
        let key = (self.view.source, self.view.severity, needle);
        if let Some(list) = &self.shown_logs
            && Arc::ptr_eq(&list.base, all)
            && list.filter == key
        {
            return list.clone();
        }
        // With no active filter, visible positions already index the base.
        let positions = (key.0.is_some() || key.1 != 0 || !key.2.is_empty()).then(|| {
            all.iter()
                .enumerate()
                .filter(|(_, r)| key.0.is_none_or(|s| r.source == s))
                .filter(|(_, r)| r.severity.rank() >= key.1)
                .filter(|(_, r)| r.matches(&key.2))
                .map(|(i, _)| i)
                .collect()
        });
        let list = Arc::new(LogsCache {
            base: Arc::clone(all),
            filter: key,
            positions,
        });
        self.shown_logs = Some(Arc::clone(&list));
        list
    }

    pub fn move_record(&mut self, by: i32, cx: &mut Context<Self>) {
        let list = self.lines(cx);
        if list.is_empty() {
            return;
        }
        let last = list.len() as i32 - 1;
        let at = list
            .position(self.view.record.as_ref())
            .map_or(last, |i| i as i32);
        let to = (at + by).clamp(0, last) as usize;
        self.view.record = list.get(to).map(key);
        self.lines.scroll_to_item(to, ScrollStrategy::Center);
    }

    pub fn logs(&mut self, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let list = self.lines(cx);
        let at = list.position(self.view.record.as_ref());
        let shown = at.unwrap_or(list.len().saturating_sub(1));
        let paused = self.view.paused.is_some();
        // Follow the end of the list until a record is chosen.
        // A reader who scrolled up stays where they are.
        let below = {
            let state = self.lines.0.borrow();
            state.base_handle.max_offset().y + state.base_handle.offset().y
        };
        if at.is_none() && !list.is_empty() && self.tail != list.len() && below < px(40.) {
            self.lines
                .scroll_to_item(list.len() - 1, ScrollStrategy::Bottom);
        }
        self.tail = list.len();
        let scope = match &self.view.scope {
            Scope::Any => "any".to_string(),
            Scope::Session(id) | Scope::Exact { id, .. } => {
                format!("session {}", id.chars().take(8).collect::<String>())
            }
            Scope::Batch(b) => format!("batch {}", history::short(b)),
        };
        let set = |s: Scope| {
            move |this: &mut Studio, cx: &mut Context<Studio>| {
                this.view.scope = s.clone();
                this.view.paused = None;
                this.view.record = None;
                this.acquire(cx);
            }
        };
        let mut scopes = vec![choice(
            "Any · two newest sessions and batches",
            self.view.scope == Scope::Any,
            set(Scope::Any),
        )];
        scopes.extend(self.data.sessions.iter().take(14).map(|s| {
            let x = Scope::Session(s.id.clone()).at(&s.path);
            choice(
                format!("{} · {} · {}", s.app(), s.short(), when(s.started)),
                self.view.scope == x,
                set(x.clone()),
            )
        }));
        scopes.extend(self.data.batches.iter().take(14).map(|b| {
            let x = Scope::Batch(b.clone());
            choice(
                format!("{} batch {}", history::suite(b), history::short(b)),
                self.view.scope == x,
                set(x.clone()),
            )
        }));
        let sources = std::iter::once((None, "All"))
            .chain([
                (Some(Source::Executor), "Executor"),
                (Some(Source::Runtime), "Runtime"),
                (Some(Source::Application), "Applications"),
                (Some(Source::Administrative), "Administrative"),
            ])
            .enumerate()
            .map(|(i, (s, name))| {
                filter(
                    SharedString::from(format!("source-{i}")),
                    name,
                    self.view.source == s,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.view.source = s;
                    cx.notify();
                }))
            });
        let level = self.view.severity;
        let names = ["any", "warnings", "failures"];
        let copy = list.clone();
        let file = list.get(shown).map(|r| r.file.clone());
        let bar = row()
            .flex_none()
            .flex_wrap()
            .gap(px(8.))
            .child(
                field(&self.inputs.logs, 260.).child(
                    mono(if at.is_some() {
                        format!("{} / {}", shown + 1, list.len())
                    } else {
                        list.len().to_string()
                    })
                    .text_color(t().muted),
                ),
            )
            .child(row().gap(px(2.)).children(sources))
            .child(
                self.dropdown(
                    filter(
                        "severity",
                        format!("Severity: {}", names[level.min(2) as usize]),
                        level > 0,
                    ),
                    names
                        .iter()
                        .enumerate()
                        .map(|(i, n)| {
                            choice(*n, i == level as usize, move |this, _| {
                                this.view.severity = i as u8
                            })
                        })
                        .collect(),
                    cx,
                ),
            )
            .child(self.dropdown(
                filter(
                    "scope",
                    format!("Scope: {scope}"),
                    self.view.scope != Scope::Any,
                ),
                scopes,
                cx,
            ))
            .child(grow())
            .child(
                marked(
                    "pause",
                    if paused { "play" } else { "pause" },
                    if paused { "Resume" } else { "Pause view" },
                    Look::Plain,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.view.paused = if this.view.paused.is_some() {
                        None
                    } else {
                        Some(this.data.logs.clone())
                    };
                    cx.notify();
                })),
            )
            .child(
                button("export", "Export", Look::Plain).on_click(cx.listener(
                    move |this, _, _, cx| {
                        let text: String = copy.iter().map(|r| r.line() + "\n").collect();
                        this.export("aether.log".into(), text, cx);
                    },
                )),
            )
            .when_some(file, |d, f| {
                d.child(
                    button("file", "Open file", Look::Plain)
                        .on_click(cx.listener(move |this, _, _, cx| this.edit(f.clone(), cx))),
                )
            });
        let head = |text: &'static str, w: f32| {
            label(text)
                .font_family(MONO)
                .text_size(px(10.5))
                .flex_none()
                .w(px(w))
        };
        let body_rows = if list.is_empty() {
            // A paused view may outlive multiple publications by the collector.
            let (title, text) = if list.base.is_empty() {
                (
                    "No record yet",
                    "Sessions, test batches and task updates appear here as their files grow.",
                )
            } else {
                (
                    "No record matches",
                    "Change the text, the source, the severity or the scope.",
                )
            };
            empty(title, text).into_any_element()
        } else {
            let rows = list.clone();
            let chosen = at;
            uniform_list(
                "records",
                list.len(),
                cx.processor(move |_, range: std::ops::Range<usize>, _, cx| {
                    range
                        .filter_map(|i| {
                            let r = rows.get(i)?;
                            let k = key(r);
                            Some(
                                row()
                                    .named(i)
                                    .w_full()
                                    .h(px(28.))
                                    .font_family(MONO)
                                    .text_size(px(12.))
                                    .when(chosen == Some(i), |d| d.bg(t().raised))
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .flex_none()
                                            .w(px(82.))
                                            .text_color(t().muted)
                                            .child(r.time.chars().take(8).collect::<String>()),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .w(px(56.))
                                            .text_color(severity(r.severity))
                                            .child(r.severity.name()),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .w(px(86.))
                                            .text_color(color(r.source))
                                            .child(r.source.name()),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .w(px(140.))
                                            .pr(px(10.))
                                            .truncate()
                                            .text_color(t().sub)
                                            .child(r.scope.clone()),
                                    )
                                    .child(div().flex_1().min_w_0().truncate().child(
                                        if r.tag.is_empty() {
                                            r.text.clone()
                                        } else {
                                            format!("{}: {}", r.tag, r.text)
                                        },
                                    ))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.view.record = Some(k.clone());
                                        cx.notify();
                                    })),
                            )
                        })
                        .collect()
                }),
            )
            .flex_1()
            .min_h_0()
            .track_scroll(&self.lines)
            .into_any_element()
        };
        let table = col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .child(
                row()
                    .flex_none()
                    .h(px(26.))
                    .child(head("Time", 82.))
                    .child(head("Level", 56.))
                    .child(head("Source", 86.))
                    .child(head("Scope", 140.))
                    .child(head("Message", 100.)),
            )
            .child(body_rows);
        let detail = list.get(shown).map(|r| self.record(r, &list, cx));
        col()
            .size_full()
            .min_h_0()
            .child(bar)
            .child(small("Pausing freezes the view only. Collection continues in the background. Sensitive values are redacted before display.").flex_none().py(px(10.)))
            .child(
                div()
                    .flex()
                    .when(narrow, |d| d.flex_col())
                    .flex_1()
                    .min_h_0()
                    .gap(px(32.))
                    .pb(px(16.))
                    .child(table)
                    .children(detail.map(|d| {
                        div()
                            .named("record")
                            .flex_none()
                            .overflow_y_scroll()
                            .when(!narrow, |x| x.w(px(360.)).h_full().pl(px(32.)).border_l_1())
                            .when(narrow, |x| x.max_h(px(220.)).pt(px(12.)).border_t_1())
                            .border_color(t().line)
                            .child(d)
                    })),
            )
            .into_any_element()
    }

    fn record(&self, r: &Record, list: &LogsCache, cx: &mut Context<Self>) -> AnyElement {
        let mut facts = vec![
            (
                "time",
                format!("{} {}", aether_admin::format::date(r.at), r.time),
            ),
            ("source", r.source.name().to_string()),
            ("scope", r.scope.clone()),
        ];
        for (k, v) in [
            ("app", &r.app),
            ("tag", &r.tag),
            ("process", &r.pid),
            ("thread", &r.tid),
        ] {
            if !v.is_empty() {
                facts.push((k, v.clone()));
            }
        }
        if let Some(s) = &r.session {
            facts.push(("session", s.chars().take(12).collect()));
        }
        if let Some(b) = &r.batch {
            facts.push(("batch", history::short(b).into()));
        }
        let gate = r.gate();
        if let Some(g) = gate {
            facts.push(("gate", g.into()));
        }
        let name = r.file.file_name().unwrap_or_default().to_string_lossy();
        facts.push((
            "file",
            if r.number > 0 {
                format!("{name}:{}", r.number)
            } else {
                name.into_owned()
            },
        ));
        // Warnings and failures around the same moment, whatever the source.
        let near: Vec<&Record> = list
            .iter()
            .filter(|o| {
                o.severity.rank() > 0
                    && o.at.abs_diff(r.at) <= 2
                    && (o.number != r.number || o.at != r.at || o.file != r.file)
            })
            .take(5)
            .collect();
        let past = (r.severity == Severity::Fail && r.source == Source::Executor)
            .then(|| self.data.history.cases.get(&r.scope))
            .flatten()
            .map(|l| {
                l.iter()
                    .filter(|e| e.status == "FAILED")
                    .map(|e| history::short(&e.batch).to_string())
                    .collect::<Vec<_>>()
            })
            .filter(|l| l.len() > 1);
        let (text, case, batch, session) = (
            r.line(),
            r.scope.clone(),
            r.batch.clone(),
            r.session.as_ref().and_then(|id| {
                r.file.parent().map(|path| SessionChoice::Exact {
                    id: id.clone(),
                    path: path.to_owned(),
                })
            }),
        );
        col()
            .child(
                row()
                    .child(grow().child(strong("Record", 13.)))
                    .child(mono(r.severity.name()).text_color(severity(r.severity))),
            )
            .child(
                div()
                    .py(px(12.))
                    .font_family(MONO)
                    .text_size(px(12.))
                    .line_height(px(19.))
                    .child(r.text.clone()),
            )
            .children(facts.into_iter().map(|(k, v)| {
                row()
                    .items_start()
                    .min_h(px(25.))
                    .font_family(MONO)
                    .text_size(px(12.))
                    .child(div().flex_none().w(px(84.)).text_color(t().sub).child(k))
                    .child(div().flex_1().min_w_0().child(v))
            }))
            .when(!near.is_empty() || past.is_some(), |d| {
                d.child(label("Correlated").pt(px(16.)).pb(px(6.)))
            })
            .children(near.into_iter().enumerate().map(|(i, o)| {
                let k = key(o);
                row()
                    .named(("near", i))
                    .h(px(24.))
                    .gap(px(8.))
                    .cursor_pointer()
                    .text_size(px(12.))
                    .child(dot(severity(o.severity), 5.))
                    .child(grow().truncate().child(o.text.clone()))
                    .child(mono(o.time.chars().take(8).collect::<String>()).text_color(t().sub))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.view.record = Some(k.clone());
                        cx.notify();
                    }))
            }))
            .children(past.map(|l| {
                row().h(px(24.)).text_size(px(12.)).child(
                    grow()
                        .truncate()
                        .child(format!("Same failure in batches {}", l.join(", "))),
                )
            }))
            .child(
                row()
                    .flex_wrap()
                    .pt(px(14.))
                    .gap(px(8.))
                    .when(batch.is_some(), |d| {
                        d.child(
                            button("to-test", "Open test", Look::Plain).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.view.batch = batch.clone();
                                    this.view.case = Some(case.clone());
                                    this.go(Page::Tests, cx);
                                },
                            )),
                        )
                    })
                    .when_some(session, |d, target| {
                        d.child(
                            button("to-timeline", "Open Inspector", Look::Plain).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.view.gate_session = Some(target.clone());
                                    // A log line must not inherit another session's
                                    // selection or hide its owner behind a stale filter.
                                    this.view.gate = gate.map(Into::into);
                                    this.inputs.gates.update(cx, |i, cx| i.set("", cx));
                                    this.view.gates = 1;
                                    this.go(Page::Qgk, cx);
                                }),
                            ),
                        )
                    })
                    .child(
                        button("copy", "Copy", Look::Plain).on_click(
                            cx.listener(move |this, _, _, cx| this.copy(text.clone(), cx)),
                        ),
                    ),
            )
            .into_any_element()
    }
}
