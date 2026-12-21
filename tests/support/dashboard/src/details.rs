use crate::{
    journal::{ROOT, Tail, field, id, read},
    sources::Row,
    theme::*,
    widgets::row,
};
use ratatui::{prelude::*, widgets::*};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

const LIMIT: usize = 8192;
#[derive(Default)]
pub struct Details {
    case: PathBuf,
    tests: Tail,
    numbers: HashMap<u64, usize>,
    sessions: Vec<(PathBuf, Tail, Vec<Row>)>,
    pub items: Vec<Row>,
    pub cursor: usize,
    offset: usize,
    area: Rect,
    capped: bool,
}

// Only direct files in the selected tree. Never interpret a test name as a path.
fn local(path: &Path) -> bool {
    path.is_relative()
        && path.starts_with(ROOT)
        && path.canonicalize().is_ok_and(|p| {
            std::env::current_dir().is_ok_and(|cwd| p == cwd.join(path)) && p.is_file()
        })
}

impl Details {
    pub fn select(&mut self, root: &Path, r: &Row) {
        let case = if !r.group && id(&r.key) {
            root.join(&r.key)
        } else {
            PathBuf::new()
        };
        if case != self.case {
            *self = Self {
                case,
                ..Self::default()
            };
            self.poll();
        }
    }
    /// Files that tell what happens inside the selected case.
    pub fn watched(&self) -> Vec<PathBuf> {
        if self.case.as_os_str().is_empty() {
            return vec![];
        }
        let mut all = vec![
            self.case.parent().unwrap_or(Path::new("")).to_path_buf(),
            self.case.clone(),
            self.case.join("tests.jsonl"),
            self.case.join("stdout.log"),
        ];
        for (name, ..) in &self.sessions {
            let file = name.join("activation.jsonl");
            all.extend([self.case.join(&file), Path::new(ROOT).join(file)]);
        }
        all
    }
    pub fn poll(&mut self) -> bool {
        if self.case.as_os_str().is_empty() {
            return false;
        }
        let path = self.case.join("tests.jsonl");
        if !local(&path) {
            if matches!(
                self.case.file_name().and_then(|v| v.to_str()),
                Some("v6-temporary" | "v6-public")
            ) {
                return self.activation();
            }
            return false;
        }
        let (reset, events) = self.tests.poll(&path);
        if reset {
            self.items.clear();
            self.numbers.clear();
            self.cursor = 0;
            self.capped = false;
        }
        let changed = reset || !events.is_empty();
        for v in events {
            let Some(number) = v["number"].as_u64() else {
                continue;
            };
            let test = field(&v, "test");
            let status = field(&v, "status");
            if test.is_empty() || status.is_empty() {
                continue;
            }
            let item = Row::new(format!("{number}  {test}"), status, field(&v, "group"));
            if let Some(&idx) = self.numbers.get(&number) {
                self.items[idx] = item;
            } else if self.items.len() < LIMIT {
                self.numbers.insert(number, self.items.len());
                self.items.push(item)
            } else {
                self.capped = true
            }
        }
        changed
    }
    fn activation(&mut self) -> bool {
        let log = self.case.join("stdout.log");
        if !local(&log) {
            return false;
        }
        let Ok(cwd) = std::env::current_dir() else {
            return false;
        };
        let root = cwd.join(ROOT);
        let output = read(&log);
        let mut names = Vec::new();
        for line in output.split_terminator('\n') {
            let Some(path) = line.strip_prefix("evidência ").map(Path::new) else {
                continue;
            };
            let Ok(name) = path.strip_prefix(&root) else {
                continue;
            };
            if name
                .to_str()
                .and_then(|s| s.strip_prefix("activity-"))
                .is_some_and(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
                && !names.contains(&name)
            {
                names.push(name);
                if names.len() == 5 {
                    break;
                }
            }
        }
        let mut changed = false;
        if !names.starts_with(
            &self
                .sessions
                .iter()
                .map(|s| s.0.as_path())
                .collect::<Vec<_>>(),
        ) {
            self.sessions.clear();
            changed = true;
        }
        for (index, name) in names.into_iter().enumerate() {
            if index == self.sessions.len() {
                self.sessions.push((name.into(), Tail::default(), vec![]));
                changed = true
            }
            let (_, tail, rows) = &mut self.sessions[index];
            // The publisher moves the session into its case on completion.
            let file = name.join("activation.jsonl");
            let Some(path) = [self.case.join(&file), Path::new(ROOT).join(file)]
                .into_iter()
                .find(|p| local(p))
            else {
                continue;
            };
            let (reset, events) = tail.poll(&path);
            changed |= reset || !events.is_empty();
            if reset {
                rows.clear()
            }
            for v in events {
                let event = field(&v, "event");
                if rows.len() >= LIMIT / 5 {
                    self.capped = true;
                    break;
                }
                if !event.is_empty() {
                    rows.push(Row::new(
                        format!("{} · {event}", index + 1),
                        "",
                        name.to_string_lossy(),
                    ))
                }
            }
        }
        if changed {
            self.items = self
                .sessions
                .iter()
                .flat_map(|s| s.2.iter().cloned())
                .collect()
        }
        changed
    }
    pub fn click(&mut self, x: u16, y: u16) {
        if self.area.contains((x, y).into()) {
            self.cursor = self.offset + usize::from(y - self.area.y)
        }
    }
    pub fn draw(&mut self, f: &mut Frame, a: Rect, case: &Row, focused: bool) {
        let n = self.items.len();
        if !focused && case.state == "RUNNING" {
            self.cursor = n - 1
        }
        self.cursor = self.cursor.min(n - 1);
        let kind = if self.numbers.is_empty() && self.sessions.len() == 1 {
            "Etapas · 1 sessão".into()
        } else if self.numbers.is_empty() {
            format!("Etapas · {} sessões", self.sessions.len())
        } else {
            "Testes internos".into()
        };
        let count = format!(
            "{kind}  {}/{}{}",
            self.cursor + 1,
            n,
            if self.capped { "+" } else { "" }
        );
        let reason = case.detail.lines().nth(3).unwrap_or_default();
        let [heading, err, list, info] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(u16::from(!reason.is_empty())),
            Constraint::Fill(1),
            Constraint::Length(if a.height >= 8 { 3 } else { 0 }),
        ])
        .areas(a);
        f.render_widget(Paragraph::new(count).fg(CYAN), heading);
        f.render_widget(Paragraph::new(reason).fg(RED), err);
        self.area = list;
        let h = usize::from(list.height);
        self.offset = self
            .offset
            .min(self.cursor)
            .min(n.saturating_sub(h))
            .max((self.cursor + 1).saturating_sub(h));
        for (i, item) in self.items.iter().skip(self.offset).take(h).enumerate() {
            row(
                f,
                Rect::new(list.x, list.y + i as u16, list.width, 1),
                item,
                self.offset + i == self.cursor,
            );
        }
        let item = &self.items[self.cursor];
        f.render_widget(
            Paragraph::new(format!(
                "↑↓ Home End · i histórico\n{}  {}\n{}",
                item.state, item.title, item.detail
            ))
            .fg(DIM)
            .wrap(Wrap { trim: true }),
            info,
        );
    }
}
