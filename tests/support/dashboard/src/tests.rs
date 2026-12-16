use super::*;
use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::backend::TestBackend;
use serde_json::json;
use std::{fs, io::Write, path::Path};
fn press(s: &mut State, key: KeyCode) {
    assert!(navigation::handle(
        s,
        Event::Key(KeyEvent::new(key, KeyModifiers::NONE))
    ))
}
fn fixture() -> State {
    let mut s = State::default();
    s.run.cases.push(json!({"name":"runner","component":"Local › Lote","contract":"falhas","status":"FAILED","seconds":2.}));
    s.run.cases.push(json!({"name":"other","component":"Local › Lote","contract":"outro","status":"APPROVED","seconds":1.}));
    s
}
#[test]
fn tabs_resize() {
    let mut s = fixture();
    let mut term = Terminal::new(TestBackend::new(145, 40)).unwrap();
    for (w, h) in [
        (145, 40),
        (103, 18),
        (65, 12),
        (40, 7),
        (18, 3),
        (2, 1),
        (144, 29),
    ] {
        term.backend_mut().resize(w, h);
        for i in 0..6 {
            s.select(i);
            for focus in 0..3 {
                s.focus = focus;
                term.draw(|f| views::draw(f, &mut s)).unwrap();
                if w >= 40 {
                    let line = term
                        .backend()
                        .buffer()
                        .content()
                        .iter()
                        .take(w as usize)
                        .map(|c| c.symbol())
                        .collect::<String>();
                    assert!(line.contains(views::TABS[i]), "{line}")
                }
            }
        }
    }
}
#[test]
fn navigation() {
    use KeyCode::*;
    let mut s = fixture();
    press(&mut s, Char('2'));
    assert_eq!(s.rows().len(), 4);
    press(&mut s, Char(' '));
    assert_eq!(s.rows().len(), 1);
    press(&mut s, Char('+'));
    press(&mut s, Char('f'));
    assert_eq!(s.rows().len(), 3);
    press(&mut s, Char('/'));
    press(&mut s, Char('x'));
    assert!(s.rows().is_empty());
    press(&mut s, Esc);
    press(&mut s, Tab);
    assert_eq!(s.focus, 1);
    press(&mut s, BackTab);
    press(&mut s, Char('R'));
    assert_eq!(s.pending, ["runner"]);
    press(&mut s, Esc);
    assert!(s.pending.is_empty())
}
#[test]
fn incremental_and_reconnect() {
    let base = Path::new("tests").join(format!("events-{}", std::process::id()));
    fs::create_dir_all(&base).unwrap();
    let p = base.join("events.jsonl");
    fs::write(&p, b"invalid\n{\"name\":\"ok\"").unwrap();
    let mut a = journal::Tail::default();
    assert!(a.poll(&p).1.is_empty());
    assert_eq!(a.invalid, 1);
    writeln!(fs::OpenOptions::new().append(true).open(&p).unwrap(), "}}").unwrap();
    assert_eq!(a.poll(&p).1.len(), 1);
    assert!(a.poll(&p).1.is_empty());
    assert_eq!(journal::Tail::default().poll(&p).1.len(), 1);
    fs::write(&p, b"{}\n").unwrap();
    assert!(a.poll(&p).0);
    fs::remove_file(p).unwrap();
    fs::remove_dir(base).unwrap();
}
#[test]
fn controls_and_sanitization() {
    assert!(!journal::id("../../bad"));
    assert!(!journal::safe(Path::new("/etc/hosts")));
    assert!(commands::repeat(&["--bad/file".into()]).is_err());
    assert!(!journal::clean("\x1b[2J\r\n\u{202e}").contains('\x1b'));
    let mut s = fixture();
    s.run.name = "missing".into();
    assert_ne!(s.run.status(), "APPROVED");
    s.run.exit = Some(4);
    assert!(s.run.status().contains("FAILED"));
    s.agents
        .push_back(json!({"at":0,"agent":"a","event":"start"}));
    assert_eq!(s.active(), 0);
}

#[test]
fn latest_batch_appears_without_reopening_or_stealing_history() {
    let mut state = fixture();
    state.select(1);
    let first = "suites/m06/20261216-190000-aaaaaaaaaa".to_string();
    let second = "suites/m06/20261216-191000-bbbbbbbbbb".to_string();
    assert!(state.follow_latest(vec![first.clone()]));
    assert_eq!(state.tab, 1);
    assert!(state.run.cases.is_empty());
    state.pinned = true;
    assert!(!state.follow_latest(vec![second.clone(), first.clone()]));
    assert_eq!(state.run.name, first);
    state.pinned = false;
    assert!(state.follow_latest(vec![second.clone(), first]));
    assert_eq!(state.run.name, second);
    assert!(!state.follow_latest(state.names.clone()));
}

#[test]
fn discovers_nested_runs_without_following_symlinks() {
    let root = std::env::temp_dir().join(format!("dashboard-discovery-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    for key in [
        "m05-suite-aaaaaaaaaa",
        "suites/m06/20261216-190000-bbbbbbbbbb",
    ] {
        fs::create_dir_all(root.join(key)).unwrap();
        fs::write(root.join(key).join("events.jsonl"), b"{}\n").unwrap();
    }
    std::os::unix::fs::symlink(root.join("suites/m06"), root.join("suites/m05")).unwrap();
    assert_eq!(journal::discover_in(&root).len(), 2);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn task_progress_keeps_pending_checks_distinct_from_completion() {
    let text = "Entrega\n- [x] buffer\n- [ ] retirada\n- outra nota\n- [X] foco";
    assert_eq!(
        sources::checklist(text),
        "Critérios  2/3\n✓ buffer\n○ retirada\n✓ foco\n\n"
    );
    assert!(sources::checklist("Sem lista").is_empty());
}

#[test]
fn task_id_selects_the_checklist_instead_of_dependents() {
    let mut s = State::default();
    s.select(4);
    for (task, dependency) in [("AET-032", "AET-036"), ("AET-036", "buffers")] {
        s.tasks.push(sources::Row {
            key: task.into(),
            ..sources::Row::new(task, "Concluída", dependency)
        });
    }
    s.query = "aet-036".into();
    let rows = s.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].key, "AET-036");
    s.query = "buffers".into();
    assert_eq!(s.rows().len(), 1);
}
