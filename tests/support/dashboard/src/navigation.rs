use crate::{commands, images, journal::*, state::*, views::TABS};
use crossterm::event::*;
use std::path::PathBuf;
const HELP: &str = "1–6  abas   Tab / ⇧Tab  painéis   ↑↓ PgUp PgDn  navegar\nEnter  detalhes / anexar lote   Esc  voltar   q  fechar painel\n/  texto ou componente   f  estado / nível   h  lotes   a  ao vivo\nEspaço  grupo / follow   + −  expandir / recolher todos\nb  série e base local   l  log   [ stderr   ] stdout   L feed\no  editor   c  código   y  copiar   p  copiar caminho\nd  diferenças de pixels (Apps)   r  repetir caso   R  repetir falhas\nConfirme com Enter. Sem pausa ou cancelamento de processos.\nCtrl+P  paleta   ? ajuda";
pub fn handle(s: &mut State, e: Event) -> bool {
    let k = match e {
        Event::Mouse(m) if !s.inline => match m.kind {
            MouseEventKind::ScrollUp => KeyCode::Up,
            MouseEventKind::ScrollDown => KeyCode::Down,
            MouseEventKind::Down(MouseButton::Left) if s.overlay.is_empty() && !s.editing => {
                if m.row == 0 {
                    if let Some(i) = s
                        .links
                        .iter()
                        .position(|(l, r)| (*l..*r).contains(&m.column))
                    {
                        s.select(i)
                    }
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
                    KeyCode::Char('p') if s.pending.is_empty() => {
                        s.overlay = format!(
                            "Comandos · selecione uma tecla\n1–6 {}\n{HELP}",
                            TABS.join("  ")
                        );
                        s.scroll = 0;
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
            s.scroll = 0;
            return true;
        }
        if k == Enter && !s.pending.is_empty() {
            s.notice = commands::repeat(&s.pending).unwrap_or_else(|e| e.to_string());
            s.overlay.clear();
            s.pending.clear();
            s.scroll = 0;
            return true;
        }
        if s.overlay.starts_with("Comandos") && matches!(k, Char(_)) {
            s.overlay.clear()
        } else {
            scroll(s, k);
            return true;
        }
    }
    let rows = s.rows();
    let r = rows.get(s.pos).cloned().unwrap_or_default();
    s.notice.clear();
    match k {
        Char('1'..='6') => {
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
            } else if s.tab == 5 && !s.log.as_os_str().is_empty() {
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
            s.closed = s
                .run
                .cases
                .iter()
                .flat_map(|v| parents(&field(v, "component")))
                .collect();
            s.pos = 0
        }
        Char(' ') if s.tab == 5 => s.follow = !s.follow,
        Enter | Char('b') => {
            s.focus = 1;
            s.scroll = 0
        }
        Char('/') => {
            s.editing = true;
            s.follow = false
        }
        Char('f') => {
            s.filter = (s.filter + 1) % if s.tab == 5 { 4 } else { 5 };
            s.pos = 0
        }
        Char('L') => {
            s.select(5);
            s.set_log(PathBuf::new())
        }
        Char('l' | '[' | ']')
            if !r.key.is_empty() && !r.group && !s.picker && matches!(s.tab, 0..=2) =>
        {
            let mut p = r.file;
            if k != Char('l') {
                p = p.with_extension("").join(if k == Char('[') {
                    "stderr.log"
                } else {
                    "stdout.log"
                })
            }
            s.select(5);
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
        Char('r' | 'R') if !s.picker => {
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
