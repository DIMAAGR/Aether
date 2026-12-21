//! Ctrl+P. Finds a tab, a command, an app, a session, a task or a batch.
use crate::{rows, state::*, views::TABS};
use aether_admin::{board::Stage, history};

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Tab(usize),
    /// Failures of the last sessions, in Logs.
    Causes,
    Key(char),
    Open(Launch),
    Session(String),
    Task(String),
    Batch(String),
}
#[derive(Clone, Debug)]
pub struct Item {
    pub label: String,
    pub hint: String,
    pub action: Action,
}
#[derive(Default)]
pub struct Palette {
    pub query: String,
    pub pos: usize,
    items: Vec<Item>,
}

const COMMANDS: [(char, &str); 11] = [
    ('r', "Repetir o caso selecionado"),
    ('R', "Repetir as falhas do lote"),
    ('h', "Escolher outro lote"),
    ('a', "Voltar ao vivo"),
    ('f', "Filtrar por estado"),
    ('g', "Trocar o agrupamento"),
    ('/', "Buscar nesta aba"),
    ('o', "Abrir o arquivo no editor"),
    ('y', "Copiar a linha"),
    ('p', "Copiar o caminho"),
    ('?', "Ajuda do teclado"),
];

impl Palette {
    pub fn new(s: &State) -> Self {
        let mut items = vec![];
        let mut add = |label: String, hint: &str, action| {
            items.push(Item {
                label,
                hint: hint.into(),
                action,
            })
        };
        for (i, t) in TABS.iter().enumerate() {
            add((*t).into(), &format!("aba {}", i + 1), Action::Tab(i));
        }
        add("Falhas por causa".into(), "logs", Action::Causes);
        let recent = std::collections::HashMap::new();
        for a in aether_admin::catalog::load(&recent)
            .0
            .iter()
            .filter(|a| a.installation.is_some())
        {
            let launch = Launch {
                app: a.package.clone(),
                name: a.name.clone(),
            };
            add(format!("Abrir {}", a.name), "app", Action::Open(launch));
        }
        for x in s.sessions.items.iter().take(8) {
            add(
                format!("Sessão {}", rows::name(x)),
                rows::life(x),
                Action::Session(x.id.clone()),
            );
        }
        for (key, label) in COMMANDS {
            add(label.into(), &key.to_string(), Action::Key(key));
        }
        for n in s.names.iter().take(8) {
            add(
                format!("Lote {} {}", history::suite(n), history::short(n)),
                "lote",
                Action::Batch(n.clone()),
            );
        }
        let board = aether_admin::board::Board::load();
        let mut tasks: Vec<_> = board.tasks.iter().collect();
        tasks.sort_by_key(|t| t.stage == Stage::Done);
        for t in tasks {
            add(
                format!("{}  {}", t.id, t.title),
                rows::phase(t.stage),
                Action::Task(t.id.clone()),
            );
        }
        Self {
            items,
            ..Self::default()
        }
    }
    /// Every word has to appear. Labels that start with the query come first.
    pub fn found(&self) -> Vec<&Item> {
        let query = self.query.to_lowercase();
        let words: Vec<_> = query.split_whitespace().collect();
        let mut all: Vec<_> = self
            .items
            .iter()
            .filter(|i| {
                let text = format!("{} {}", i.label, i.hint).to_lowercase();
                words.iter().all(|w| text.contains(w))
            })
            .collect();
        all.sort_by_key(|i| !i.label.to_lowercase().starts_with(query.trim()));
        all
    }
}
