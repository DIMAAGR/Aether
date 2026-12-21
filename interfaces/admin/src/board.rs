//! Project board read from the repository files that own it.
use crate::{
    journal::{TASKS, Tail, clean, field, id, json, read},
    workspace::unix,
};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Stage {
    Active,
    Blocked,
    Next,
    Later,
    Done,
}
impl Stage {
    pub fn of(state: &str) -> Self {
        let s = state.trim_start_matches(['[', '*']).to_lowercase();
        let any = |words: &[&str]| words.iter().any(|w| s.starts_with(w));
        // A task delivered in stages names the stage it is in.
        if any(&["concluída", "encerrada"]) {
            Self::Done
        } else if s.starts_with("bloqueada") {
            Self::Blocked
        } else if any(&["em ", "etapa ", "fase ", "build ", "aberta"]) {
            Self::Active
        } else if s.starts_with("planejada") {
            Self::Next
        } else {
            Self::Later
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Active => "In progress",
            Self::Blocked => "Blocked",
            Self::Next => "Up next",
            Self::Later => "Conditional",
            Self::Done => "Done",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub id: String,
    pub title: String,
    /// Public English title, when the roadmap index has one.
    pub english: String,
    pub stage: Stage,
    pub state: String,
    pub notes: String,
    pub depends: Vec<String>,
    pub milestone: String,
    pub group: String,
    pub priority: String,
    pub issue: Option<u64>,
    pub file: PathBuf,
}
impl Task {
    pub fn label(&self) -> &str {
        if self.english.is_empty() {
            &self.title
        } else {
            &self.english
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Milestone {
    pub code: String,
    pub title: String,
    pub tasks: Vec<String>,
    pub current: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board {
    pub tasks: Vec<Task>,
    pub milestones: Vec<Milestone>,
}

/// Drops links and emphasis, keeps the words.
pub fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let Some((label, after)) = rest[open + 1..].split_once("](") else {
            break;
        };
        let Some(close) = after.find(')') else { break };
        out.push_str(&rest[..open]);
        out.push_str(label);
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    clean(&out.replace("**", "").replace('`', ""))
}

/// Every task number mentioned in a dependency cell.
fn mentions(text: &str) -> Vec<String> {
    let mut ids = Vec::new();
    for part in text.split("AET-").skip(1) {
        let digits: String = part.chars().take(3).collect();
        if digits.len() == 3 && digits.bytes().all(|b| b.is_ascii_digit()) {
            let id = format!("AET-{digits}");
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    ids
}

pub fn parse(board: &str, roadmap: &str, titles: &str) -> Board {
    let english: HashMap<_, _> = titles.lines().filter_map(|l| l.split_once('\t')).collect();
    let mut milestones: Vec<Milestone> = Vec::new();
    let current = roadmap
        .lines()
        .find_map(|l| l.strip_prefix("**Marco atual: "))
        .and_then(|l| l.split(" ·").next())
        .unwrap_or("");
    for l in roadmap.lines() {
        if let Some(h) = l.strip_prefix("## ") {
            let mut parts = h.split(" · ");
            let code = parts.next().unwrap_or("").to_string();
            milestones.push(Milestone {
                current: code == current,
                title: parts.next().unwrap_or("").into(),
                code,
                tasks: vec![],
            });
        } else if let Some(t) = l.strip_prefix("| [AET-")
            && let Some(m) = milestones.last_mut()
        {
            m.tasks
                .push(format!("AET-{}", t.split(']').next().unwrap_or("")));
        }
    }
    let mut group = String::new();
    let mut tasks = Vec::new();
    for l in board.lines() {
        if let Some(h) = l.strip_prefix("## ") {
            group = clean(h);
        }
        if !l.starts_with("| AET-") {
            continue;
        }
        let cols: Vec<_> = l.split('|').map(str::trim).collect();
        let [_, key, link, state, notes, ..] = cols[..] else {
            continue;
        };
        let Some((title, path)) = link.split_once("](") else {
            continue;
        };
        tasks.push(Task {
            id: clean(key),
            title: clean(title.trim_start_matches('[')),
            english: english
                .get(key.trim_start_matches("AET-"))
                .map(|s| clean(s))
                .unwrap_or_default(),
            stage: Stage::of(state),
            state: plain(state),
            notes: plain(notes),
            depends: mentions(notes).into_iter().filter(|d| d != key).collect(),
            milestone: milestones
                .iter()
                .find(|m| m.tasks.iter().any(|t| t == key))
                .map(|m| m.code.clone())
                .unwrap_or_default(),
            group: group.clone(),
            priority: String::new(),
            issue: None,
            file: Path::new("tasks").join(path.split([')', '#']).next().unwrap_or("")),
        });
    }
    Board { tasks, milestones }
}

impl Board {
    pub fn load() -> Self {
        let file = |p: &str| fs::read_to_string(p).unwrap_or_default();
        let mut b = parse(
            &read(Path::new("tasks/README.md")),
            &file("MARCOS.md"),
            &file(".github/roadmap/titles.tsv"),
        );
        let value = |p: &str| serde_json::from_str::<Value>(&file(p)).unwrap_or_default();
        let links = value(".github/roadmap/issue-links.json");
        let config = value(".github/roadmap/config.json");
        for t in &mut b.tasks {
            t.issue = links[&t.id].as_u64();
            t.priority = config["priorities"][&t.id].as_str().unwrap_or("").into();
        }
        b
    }
    /// Newest change among the files the board is built from.
    pub fn stamp() -> Option<SystemTime> {
        ["tasks/README.md", "MARCOS.md"]
            .iter()
            .filter_map(|p| fs::metadata(p).ok()?.modified().ok())
            .max()
    }
    pub fn task(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }
    pub fn current(&self) -> Option<&Milestone> {
        self.milestones.iter().find(|m| m.current)
    }
    pub fn progress(&self, m: &Milestone) -> (usize, usize) {
        let done = m
            .tasks
            .iter()
            .filter(|id| self.task(id).is_some_and(|t| t.stage == Stage::Done))
            .count();
        (done, m.tasks.len())
    }
    /// Dependencies that are still open on the board.
    pub fn open_dependencies(&self, t: &Task) -> Vec<String> {
        t.depends
            .iter()
            .filter(|d| self.task(d).is_some_and(|t| t.stage != Stage::Done))
            .cloned()
            .collect()
    }
    pub fn unblocks(&self, id: &str) -> Vec<String> {
        self.tasks
            .iter()
            .filter(|t| t.depends.iter().any(|d| d == id))
            .map(|t| t.id.clone())
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Progress {
    Done,
    /// Marked `[~]` or annotated `*(parcial: …)*`, with what is missing.
    Partial,
    Pending,
}

/// What finishing an item proves. Implemented, validated and accepted are
/// three different claims, and one never stands for another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Claim {
    Implementation,
    Validation,
    Acceptance,
}
impl Claim {
    pub const ALL: [Self; 3] = [Self::Implementation, Self::Validation, Self::Acceptance];
    pub fn name(self) -> &'static str {
        match self {
            Self::Implementation => "Implementation",
            Self::Validation => "Validation",
            Self::Acceptance => "Acceptance",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub progress: Progress,
    pub claim: Claim,
    /// `G12.4` when the text starts with an identifier.
    pub key: String,
    pub text: String,
    /// What the file says is missing from a partial item.
    pub missing: String,
    pub depth: usize,
    /// Heading the item is under.
    pub section: String,
    pub line: usize,
    /// Whether other items are nested under it.
    pub parent: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Detail {
    pub items: Vec<Item>,
    pub links: Vec<(String, PathBuf)>,
}

/// Counts of the items without children, so a group never counts twice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub done: usize,
    pub partial: usize,
    pub pending: usize,
}
impl Tally {
    pub fn total(&self) -> usize {
        self.done + self.partial + self.pending
    }
    fn add(&mut self, p: Progress) {
        match p {
            Progress::Done => self.done += 1,
            Progress::Partial => self.partial += 1,
            Progress::Pending => self.pending += 1,
        }
    }
}
impl Detail {
    pub fn tally(&self, claim: Option<Claim>) -> Tally {
        let mut t = Tally::default();
        for i in self.items.iter().filter(|i| !i.parent) {
            if claim.is_none_or(|c| c == i.claim) {
                t.add(i.progress);
            }
        }
        t
    }
}

/// The section decides first, then the words of the item. Everything else is
/// implementation, which is the weakest of the three claims.
fn claim(section: &str, text: &str) -> Claim {
    let section = section.to_lowercase();
    if ["aceite", "critérios", "saída", "encerramento"]
        .iter()
        .any(|w| section.contains(w))
    {
        return Claim::Acceptance;
    }
    let lower = text.to_lowercase();
    let head: String = lower.chars().take(90).collect();
    if section.contains("valida")
        || section.contains("prova")
        || [
            "valida",
            "medi",
            "medir",
            "comparar",
            "prova ",
            "regressão",
            "lote ",
            "matriz de valid",
        ]
        .iter()
        .any(|w| head.split(['*', ' ', '.']).any(|p| p == w.trim()) || head.starts_with(w))
        || head.contains("validaç")
        || head.contains("mediç")
        || head.contains("benchmark")
    {
        Claim::Validation
    } else if head.contains("aceite") {
        Claim::Acceptance
    } else {
        Claim::Implementation
    }
}

/// `*(parcial: text)*` at the start of an item. The text can have its own
/// parentheses and links.
fn partial(text: &str) -> Option<(String, String)> {
    let at = text.find("*(parcial")?;
    let rest = &text[at + "*(parcial".len()..];
    let end = rest.find(")*")?;
    let missing = plain(rest[..end].trim_start_matches(':').trim());
    Some((
        missing,
        format!("{}{}", &text[..at], rest[end + 2..].trim_start()),
    ))
}

/// Identifier such as `S1`, `G12.4bk` or `A0`, when followed by a dot.
fn key(text: &str) -> Option<(&str, &str)> {
    let (word, rest) = text.split_once(' ')?;
    let word = word.trim_end_matches(['.', ':']);
    let mut c = word.chars();
    let valid = c.next().is_some_and(|c| c.is_ascii_uppercase())
        && c.next().is_some_and(|c| c.is_ascii_digit())
        && word.len() <= 12
        && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '.');
    valid.then_some((word, rest))
}

pub fn items(text: &str) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::new();
    let mut section = String::new();
    // Indentation of the open parents.
    let mut open: Vec<usize> = Vec::new();
    for (n, l) in text.lines().enumerate() {
        if l.starts_with('#') {
            section = plain(l.trim_start_matches('#').trim());
            open.clear();
            continue;
        }
        let body = l.trim_start();
        let indent = l.len() - body.len();
        let Some((mark, body)) = body
            .strip_prefix("- [")
            .and_then(|b| b.split_once("] "))
            .filter(|(m, _)| matches!(*m, " " | "x" | "X" | "~"))
        else {
            continue;
        };
        open.retain(|i| *i < indent);
        let depth = open.len();
        open.push(indent);
        if depth > 0
            && let Some(p) = out.iter_mut().rfind(|p| p.depth + 1 == depth)
        {
            p.parent = true;
        }
        let note = partial(body);
        let (missing, body) = match &note {
            Some((m, b)) => (m.clone(), b.as_str()),
            None => (String::new(), body),
        };
        let body = plain(body);
        let (key, text) = key(&body).map_or(("", body.as_str()), |(k, t)| (k, t));
        out.push(Item {
            progress: match mark {
                "x" | "X" => Progress::Done,
                " " if note.is_none() => Progress::Pending,
                _ => Progress::Partial,
            },
            claim: claim(&section, text),
            key: key.into(),
            text: text.into(),
            missing,
            depth,
            section: section.clone(),
            line: n + 1,
            parent: false,
        });
    }
    out
}

/// Subtasks and local links of a canonical task file.
pub fn detail(file: &Path) -> Detail {
    let text = read(file);
    let mut d = Detail {
        items: items(&text),
        links: vec![],
    };
    let dir = file.parent().unwrap_or(Path::new(""));
    let mut seen = HashSet::new();
    for part in text.split("](").skip(1) {
        let target = part.split([')', '#']).next().unwrap_or("");
        if target.is_empty() || target.contains("://") || d.links.len() >= 12 {
            continue;
        }
        let path = normalize(&dir.join(target));
        if path.is_file() && seen.insert(path.clone()) {
            d.links.push((
                path.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                path,
            ));
        }
    }
    d
}

/// Subtask counts of every task file, by task.
pub fn tallies(board: &Board) -> HashMap<String, Detail> {
    board
        .tasks
        .iter()
        .map(|t| {
            let d = Detail {
                items: items(&read(&t.file)),
                links: vec![],
            };
            (t.id.clone(), d)
        })
        .collect()
}

/// Resolves `..` textually, and never above the workspace.
pub fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::Normal(n) => out.push(n),
            _ => (),
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Presence {
    pub task: String,
    pub agent: String,
    pub stage: String,
    pub message: String,
    pub at: u64,
    pub finished: bool,
}

/// Publications of `aether task`, newest entry per agent and task.
#[derive(Default)]
pub struct Agents {
    tail: Tail,
    pub items: Vec<Presence>,
}
impl Agents {
    pub fn refresh(&mut self) -> bool {
        let (reset, events) = self.tail.poll(Path::new(TASKS));
        if reset {
            self.items.clear();
        }
        let changed = reset || !events.is_empty();
        for v in events {
            let p = Presence {
                task: field(&v, "task"),
                agent: field(&v, "agent"),
                stage: field(&v, "stage"),
                message: field(&v, "message"),
                at: v["at"].as_u64().unwrap_or(0),
                finished: v["event"] == "finish",
            };
            self.items
                .retain(|o| (&o.task, &o.agent) != (&p.task, &p.agent));
            self.items.insert(0, p);
            self.items.truncate(256);
        }
        changed
    }
    /// A publication stops counting as presence after five minutes.
    pub fn active(&self) -> impl Iterator<Item = &Presence> {
        let now = unix(SystemTime::now());
        self.items
            .iter()
            .filter(move |p| !p.finished && now.saturating_sub(p.at) <= 300)
    }
}

/// Issue states fetched read-only through the authenticated GitHub CLI.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Issues {
    pub at: u64,
    pub open: HashSet<u64>,
    pub closed: HashSet<u64>,
}
impl Issues {
    pub fn fetch() -> Result<Self, String> {
        let config = fs::read_to_string(".github/roadmap/config.json").unwrap_or_default();
        let config: Value = serde_json::from_str(&config).unwrap_or_default();
        let repo = config["repository"].as_str().ok_or("repository not set")?;
        let mut parts = repo.split('/');
        if !(parts.next().is_some_and(id) && parts.next().is_some_and(id) && parts.next().is_none())
        {
            return Err("invalid repository".into());
        }
        let args = [
            "issue",
            "list",
            "--repo",
            repo,
            "--state",
            "all",
            "--limit",
            "500",
            "--json",
            "number,state",
        ];
        // An app bundle does not inherit the shell PATH.
        let gh = ["gh", "/opt/homebrew/bin/gh", "/usr/local/bin/gh"]
            .into_iter()
            .find_map(|gh| std::process::Command::new(gh).args(args).output().ok())
            .ok_or("GitHub CLI not found")?;
        if !gh.status.success() {
            return Err(clean(
                String::from_utf8_lossy(&gh.stderr)
                    .lines()
                    .next()
                    .unwrap_or("gh failed"),
            ));
        }
        let data: Value = serde_json::from_slice(&gh.stdout).map_err(|e| e.to_string())?;
        let mut issues = Self {
            at: unix(SystemTime::now()),
            ..Self::default()
        };
        for v in data.as_array().into_iter().flatten() {
            if let Some(n) = v["number"].as_u64() {
                if v["state"] == "OPEN" {
                    issues.open.insert(n)
                } else {
                    issues.closed.insert(n)
                };
            }
        }
        Ok(issues)
    }
    /// The repository owns the state. A mismatch is only reported.
    pub fn diverges(&self, t: &Task) -> bool {
        t.issue.is_some_and(|n| {
            if t.stage == Stage::Done {
                self.open.contains(&n)
            } else {
                self.closed.contains(&n)
            }
        })
    }
}

/// Inspected packages, used by [`crate::catalog`].
pub(crate) fn inventory() -> Value {
    json(Path::new("tasks/evidencias/118/inventory.json"))
}

#[cfg(test)]
mod tests {
    use super::*;
    const BOARD: &str = "## Gráficos\n| AET-118 | [Expandir](118-x.md) | Em andamento. Corpus | [AET-062](062.md), AET-133 |\n| AET-133 | [Correlacionar](133.md#a) | Concluída | AET-032 |\n| AET-062 | [Admitir](062.md) | Bloqueada | — |\n";
    const ROADMAP: &str = "**Marco atual: Pós-M06 · Segunda campanha** — 5%\n## Pós-M06 · Segunda campanha · 5%\n| [AET-118](x) · t | Em andamento | — |\n| [AET-133](x) · t | Concluída | — |\n";

    #[test]
    fn board_joins_milestones_titles_and_dependencies() {
        let b = parse(BOARD, ROADMAP, "118\tExpand the corpus\n");
        let t = b.task("AET-118").unwrap();
        assert_eq!(t.label(), "Expand the corpus");
        assert_eq!((t.stage, t.milestone.as_str()), (Stage::Active, "Pós-M06"));
        assert_eq!(t.depends, ["AET-062", "AET-133"]);
        assert_eq!(b.open_dependencies(t), ["AET-062"]);
        assert_eq!(b.unblocks("AET-133"), ["AET-118"]);
        assert_eq!(b.progress(b.current().unwrap()), (1, 2));
        assert_eq!(b.task("AET-133").unwrap().file, Path::new("tasks/133.md"));
    }
    #[test]
    fn subtasks_keep_hierarchy_partial_state_and_claim() {
        let d = Detail {
            items: items(
                "## Subtarefas\n- [ ] A0. *(parcial: falta a medida, ver [x](y.md))* **Baseline** do build\n- [x] G5. Parcelables:\n  - [x] Bundle\n  - [ ] Validação do Bundle em lote\n- [~] G6. Meio\n## Critérios de aceite\n- [ ] Aberta pelo Finder.\n",
            ),
            links: vec![],
        };
        let i = &d.items;
        assert_eq!(
            (i[0].key.as_str(), i[0].progress),
            ("A0", Progress::Partial)
        );
        assert_eq!(
            (i[0].missing.as_str(), i[0].text.as_str()),
            ("falta a medida, ver x", "Baseline do build")
        );
        assert_eq!(
            (i[1].parent, i[2].depth, i[3].claim),
            (true, 1, Claim::Validation)
        );
        assert_eq!(
            (i[4].progress, i[5].claim),
            (Progress::Partial, Claim::Acceptance)
        );
        // The group G5 is not counted next to its own items.
        assert_eq!(
            d.tally(None),
            Tally {
                done: 1,
                partial: 2,
                pending: 2
            }
        );
        assert_eq!(d.tally(Some(Claim::Acceptance)).total(), 1);
        assert!(items("no boxes\n- [link](a)\n").is_empty());
    }
    #[test]
    fn a_task_delivered_in_stages_is_in_progress() {
        for (state, stage) in [
            ("Etapa C (implementação integral)", Stage::Active),
            ("Fase 1: entregue", Stage::Active),
            ("Encerrada sem mudança", Stage::Done),
            ("Adiada. Fases seguintes", Stage::Later),
            ("Condicional", Stage::Later),
        ] {
            assert_eq!(Stage::of(state), stage, "{state}");
        }
    }
    #[test]
    fn markdown_is_reduced_to_words() {
        assert_eq!(plain("**Em** [x `y`](a.md#b), fim [z"), "Em x y, fim [z");
        assert_eq!(
            normalize(Path::new("tasks/../docs/a.md")),
            Path::new("docs/a.md")
        );
        assert_eq!(normalize(Path::new("../../etc")), Path::new("etc"));
    }
    #[test]
    fn divergence_never_overrides_the_board() {
        let mut t = parse(BOARD, ROADMAP, "").tasks.remove(1);
        t.issue = Some(7);
        let i = Issues {
            open: [7].into(),
            ..Default::default()
        };
        assert!(i.diverges(&t));
        t.stage = Stage::Active;
        assert!(!i.diverges(&t));
    }
}
