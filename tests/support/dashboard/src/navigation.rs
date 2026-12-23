use crate::{
    commands, images,
    journal::*,
    palette::{Action, Palette},
    rows::CLOSED,
    state::{APPS, *},
};
use crossterm::event::*;
use std::path::PathBuf;
const HELP: &str = "Navegar
1–7  abas · Tab e ⇧Tab  painéis · ↑↓ PgUp PgDn Home End  linhas
Ctrl+P  paleta · /  busca · f  filtro · g  agrupar por dono, estado ou lista
Espaço  abrir ou fechar grupo · +  abrir todos · −  fechar todos
Esc  voltar · q  sair

Testes
h  lotes · a  ao vivo · r  repetir caso · R  repetir falhas
l  log · [  stderr · ]  stdout · i  histórico do caso · d  diferença de pixels

Apps e runtime
x  abrir o app em janela própria, pelo aether run
Não há pausa nem encerramento daqui. Feche a janela do app.

Arquivos
o  editor · c  código do caso · y  copiar linha · p  copiar caminho
L  registros reunidos · Espaço nos logs  acompanhar ou pausar
g nos logs  falhas por causa · l  registro da falha";
pub fn handle(s: &mut State, e: Event) -> bool {
    let k = match e {
        Event::Mouse(m) if !s.inline => match m.kind {
            MouseEventKind::ScrollUp => KeyCode::Up,
            MouseEventKind::ScrollDown => KeyCode::Down,
            MouseEventKind::Down(MouseButton::Left)
                if s.overlay.is_empty() && s.palette.is_none() && !s.editing =>
            {
                if m.row == 0 {
                    if let Some(i) = s
                        .links
                        .iter()
                        .position(|(l, r)| (*l..*r).contains(&m.column))
                    {
                        s.select(i)
                    }
                } else if let Some((_, tab)) = s
                    .cards
                    .iter()
                    .find(|(a, _)| a.contains((m.column, m.row).into()))
                    .copied()
                {
                    s.select(tab)
                } else if let Some(i) = s
                    .areas
                    .iter()
                    .position(|a| a.contains((m.column, m.row).into()))
                {
                    s.focus = i;
                    if i == 1 {
                        s.details.click(m.column, m.row)
                    }
                    s.scroll = 0;
                    if i == 0 && m.row > s.areas[0].y {
                        s.pos = s.offset + (m.row - s.areas[0].y - 1) as usize;
                        s.follow = false;
                        if s.rows().get(s.pos).is_some_and(|r| r.group) {
                            toggle(s)
                        }
                    }
                }
                return true;
            }
            _ => return true,
        },
        Event::Key(k) if k.kind != KeyEventKind::Release => {
            if k.modifiers.contains(KeyModifiers::CONTROL) {
                match k.code {
                    KeyCode::Char('c') => return false,
                    KeyCode::Char('p') if s.pending.is_empty() && s.launch.is_none() => {
                        s.overlay.clear();
                        s.palette = Some(Palette::new(s));
                        return true;
                    }
                    _ => return true,
                }
            }
            k.code
        }
        _ => return true,
    };
    use KeyCode::*;
    if s.palette.is_some() {
        return choose(s, k);
    }
    if s.editing {
        match k {
            Esc => {
                s.query.clear();
                s.editing = false
            }
            Enter => s.editing = false,
            Char(c) if s.query.len() < 128 => s.query.push(c),
            Backspace => {
                s.query.pop();
            }
            _ => (),
        }
        s.pos = 0;
        return true;
    }
    if k == Char('q') {
        return false;
    }
    if !s.overlay.is_empty() {
        if k == Esc {
            s.overlay.clear();
            s.pending.clear();
            s.launch = None;
            s.scroll = 0;
            return true;
        }
        if k == Enter
            && let Some(l) = s.launch.take()
        {
            s.overlay.clear();
            s.notice = match commands::launch(&l.app, true) {
                Ok((child, log)) => {
                    s.children.push((l.name.clone(), child, log));
                    format!("Abrindo {} · acompanhe em 7 Runtime", l.name)
                }
                Err(e) => e.to_string(),
            };
            return true;
        }
        if k == Enter && !s.pending.is_empty() {
            s.notice = commands::repeat(&s.pending).unwrap_or_else(|e| e.to_string());
            s.overlay.clear();
            s.pending.clear();
            s.scroll = 0;
            return true;
        }
        scroll(s, k);
        return true;
    }
    let rows = s.rows();
    let r = s.current(&rows).unwrap_or_default();
    s.notice.clear();
    match k {
        Char('1'..='7') => {
            if let Char(c) = k {
                s.select(c as usize - '1' as usize)
            }
        }
        Char('?') => {
            s.overlay = HELP.into();
            s.scroll = 0
        }
        Esc => {
            if s.focus != 0 {
                s.focus = 0;
                s.scroll = 0
            } else if s.picker {
                s.picker = false;
                s.pos = 0
            } else if s.tab == LOGS && !s.log.as_os_str().is_empty() && s.groups[LOGS] == 1 {
                // The log was opened from a failure, so Esc returns to it.
                s.set_log(PathBuf::new())
            } else if s.tab == LOGS && !s.log.as_os_str().is_empty() {
                s.select(1)
            } else {
                s.query.clear();
                s.filter = 0
            }
        }
        Tab | BackTab => {
            s.focus = (s.focus + if k == Tab { 1 } else { 2 }) % 3;
            s.scroll = 0
        }
        Char('i') if s.tab == 1 => {
            s.overlay = format!("{}\n{}\n{}", r.title, r.state, r.detail);
            s.scroll = 0
        }
        Up | Down | PageUp | PageDown | Home | End
            if s.focus == 1 && !s.details.items.is_empty() =>
        {
            let pos = s.details.cursor;
            let last = s.details.items.len() - 1;
            s.details.cursor = match k {
                Up => pos.saturating_sub(1),
                Down => pos + 1,
                PageUp => pos.saturating_sub(10),
                PageDown => pos + 10,
                Home => 0,
                _ => last,
            }
            .min(last);
        }
        Up | Down | PageUp | PageDown | Home | End if s.focus > 0 => scroll(s, k),
        Up | Down | PageUp | PageDown | Home | End => {
            s.follow = false;
            s.pos = match k {
                Up => s.pos.saturating_sub(1),
                Down => s.pos + 1,
                PageUp => s.pos.saturating_sub(10),
                PageDown => s.pos + 10,
                Home => 0,
                _ => rows.len(),
            }
            .min(rows.len().saturating_sub(1))
        }
        Char('a') => {
            s.pinned = false;
            s.follow = true;
            s.notice = "Ao vivo".into();
            s.picker = false;
            s.follow_latest(discover());
        }
        Char('h') => {
            s.select(1);
            s.names = discover();
            s.picker = true
        }
        Enter if s.picker && !r.key.is_empty() => {
            // Selecting the current batch resumes automatic discovery.
            s.pinned = s.names.first() != Some(&r.key);
            s.attach(r.key);
            s.select(1)
        }
        Char(' ') | Enter if r.group => toggle(s),
        Char('+') => s.closed.clear(),
        Char('-') => {
            let open = std::mem::take(&mut s.closed);
            let keys: Vec<_> = s.rows().into_iter().filter(|r| r.group).collect();
            s.closed = open;
            s.closed.extend(keys.into_iter().map(|r| r.key));
            s.pos = 0
        }
        Char('g') if !s.picker => {
            if s.tab == LOGS {
                s.set_log(PathBuf::new());
            }
            let ways = if s.tab == LOGS { 2 } else { 3 };
            s.groups[s.tab] = (s.groups[s.tab] + 1) % ways;
            s.filter = if s.tab == LOGS { 0 } else { s.filter };
            s.pos = 0
        }
        Char('x') if !r.app.is_empty() => {
            let name = aether_admin::sessions::app_name(&r.app);
            confirm(s, Launch { app: r.app, name })
        }
        Char(' ') if s.tab == LOGS && !s.causes() => s.follow = !s.follow,
        Enter | Char('b') => {
            s.focus = 1;
            s.scroll = 0
        }
        Char('/') => {
            s.editing = true;
            s.follow = false
        }
        Char('f') => {
            s.filter = (s.filter + 1) % s.filters().len();
            s.pos = 0
        }
        Char('L') => {
            s.groups[LOGS] = 0;
            s.select(LOGS);
            s.set_log(PathBuf::new())
        }
        Char('l' | '[' | ']')
            if !r.file.as_os_str().is_empty()
                && !r.group
                && !s.picker
                && (id(&r.key) && s.tab <= APPS
                    || s.tab == RUNTIME
                    || s.tab == LOGS && s.causes()) =>
        {
            let mut p = r.file;
            if k != Char('l') {
                p = p.with_extension("").join(if k == Char('[') {
                    "stderr.log"
                } else {
                    "stdout.log"
                })
            }
            s.select(LOGS);
            s.notice = p.display().to_string();
            s.set_log(p)
        }
        Char('o') => s.notice = commands::open(&r.file).unwrap_or_else(|e| e.to_string()),
        Char('c') if id(&r.key) => {
            let path = PathBuf::from(format!("tests/differential/{}.py", r.key));
            s.notice = commands::open(if safe(&path) {
                &path
            } else {
                std::path::Path::new("tests/differential/m05_suite.py")
            })
            .unwrap_or_else(|e| e.to_string())
        }
        Char('y' | 'p') => {
            let text = if k == Char('p') {
                r.file.display().to_string()
            } else {
                r.title
            };
            s.notice = commands::copy(&text).unwrap_or_else(|e| e.to_string())
        }
        Char('d') => {
            s.overlay = images::compare(&r.file, &r.image).unwrap_or_else(|e| e.to_string());
            s.scroll = 0
        }
        Char('r' | 'R') if !s.picker && s.tab <= APPS => {
            s.pending = if k == Char('R') {
                s.run
                    .cases
                    .iter()
                    .filter(|v| v["status"] == "FAILED")
                    .map(|v| field(v, "name"))
                    .collect()
            } else if !r.group && matches!(s.tab, 0..=2) && id(&r.key) {
                vec![r.key]
            } else {
                vec![]
            };
            if s.pending.is_empty() {
                s.notice = "Sem caso autorizado".into()
            } else {
                s.scroll = 0;
                s.overlay = format!(
                    "Reexecutar com pré-requisitos? Enter confirma · Esc cancela\n{}",
                    s.pending.join("\n")
                )
            }
        }
        _ => (),
    }
    true
}
fn confirm(s: &mut State, launch: Launch) {
    s.overlay = format!(
        "Abrir {} numa janela própria?\nEnter confirma · Esc cancela\n\naether run {} -l\nA sessão continua mesmo que este painel feche.",
        launch.name, launch.app
    );
    s.scroll = 0;
    s.launch = Some(launch)
}
fn choose(s: &mut State, k: KeyCode) -> bool {
    use KeyCode::*;
    let Some(p) = &mut s.palette else { return true };
    let last = p.found().len().saturating_sub(1);
    match k {
        Esc => s.palette = None,
        Up => p.pos = p.pos.saturating_sub(1),
        Down => p.pos = (p.pos + 1).min(last),
        Backspace => {
            p.query.pop();
            p.pos = 0
        }
        Char(c) if p.query.len() < 64 => {
            p.query.push(c);
            p.pos = 0
        }
        Enter => {
            let Some(action) = p.found().get(p.pos).map(|i| i.action.clone()) else {
                return true;
            };
            s.palette = None;
            match action {
                Action::Tab(i) => s.select(i),
                Action::Causes => {
                    s.groups[LOGS] = 1;
                    s.select(LOGS);
                    s.set_log(PathBuf::new())
                }
                Action::Key(c) => {
                    return handle(s, Event::Key(KeyEvent::new(Char(c), KeyModifiers::NONE)));
                }
                Action::Open(l) => confirm(s, l),
                Action::Session(id) => {
                    s.select(RUNTIME);
                    s.acquire();
                    let key = format!("{CLOSED}s:{id}");
                    s.closed.remove(&key);
                    s.pos = s.rows().iter().position(|r| r.key == key).unwrap_or(0)
                }
                Action::Task(id) => {
                    s.select(TASKS_TAB);
                    s.query = id
                }
                Action::Batch(name) => {
                    s.pinned = s.names.first() != Some(&name);
                    s.attach(name);
                    s.select(TESTS)
                }
            }
        }
        _ => (),
    }
    true
}
fn toggle(s: &mut State) {
    if let Some(r) = s.rows().get(s.pos)
        && !s.closed.remove(&r.key)
    {
        s.closed.insert(r.key.clone());
    }
}
fn scroll(s: &mut State, k: KeyCode) {
    use KeyCode::*;
    s.scroll = match k {
        Up => s.scroll.saturating_sub(1),
        Down => s.scroll.saturating_add(1),
        PageUp => s.scroll.saturating_sub(10),
        PageDown => s.scroll.saturating_add(10),
        Home => 0,
        _ => s.scroll,
    }
}
