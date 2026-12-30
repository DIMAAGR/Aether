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
        for i in 0..views::TABS.len() {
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
    let read = |text: &str| {
        sources::checklist(&aether_admin::board::Detail {
            items: aether_admin::board::items(text),
            ..Default::default()
        })
    };
    let text = "Entrega\n- [x] buffer\n- [ ] retirada\n- outra nota\n- [X] foco\n- [~] S4. *(parcial: falta medir)* entrada\n## Critérios de aceite\n- [ ] janela fecha";
    assert_eq!(
        read(text),
        "Implementação  2/4 · 1 parcial\nAceite  0/1\n\nAbertas\n○ retirada\n◐ S4 entrada\n⚠ Falta  falta medir\n○ janela fecha\n\nConcluídas\n✓ buffer\n✓ foco\n\n"
    );
    assert!(read("Sem lista").is_empty());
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

#[test]
fn release_visible_in_compact_header() {
    let mut state = fixture();
    state.meta = "v0.6.0 (build 1)  main@abc".into();
    state.compact = true;
    for width in [40, 65, 80, 100, 146] {
        let mut term = Terminal::new(TestBackend::new(width, 12)).unwrap();
        for tab in 0..views::TABS.len() {
            state.select(tab);
            term.draw(|f| views::draw(f, &mut state)).unwrap();
            let row = term
                .backend()
                .buffer()
                .content()
                .iter()
                .take(width as usize)
                .map(|c| c.symbol())
                .collect::<String>();
            assert!(
                row.contains("v0.6.0 (build 1)") || row.contains("v0.6.0 #1"),
                "{row}"
            );
            assert!(row.contains(views::TABS[tab]), "{row}");
        }
    }
}

#[test]
fn running_timer_and_selection_follow_until_navigation_or_completion() {
    let mut s = fixture();
    s.select(1);
    s.follow = true;
    s.run.elapsed = 8.;
    s.run.clock = Some(std::time::Instant::now() - std::time::Duration::from_secs(2));
    s.run.cases.push(json!({"name":"active","component":"Local › Lote","contract":"timer","status":"RUNNING","elapsed":5.}));
    let mut term = Terminal::new(TestBackend::new(145, 16)).unwrap();
    term.draw(|f| views::draw(f, &mut s)).unwrap();
    assert_eq!(s.rows()[s.pos].key, "active");
    assert!(s.run.displayed_elapsed() >= 10.);
    assert!(!s.rows()[s.pos].title.contains("0.00s"));
    assert_eq!(rows::overview(&s)[2].key, "active");
    press(&mut s, KeyCode::Up);
    term.draw(|f| views::draw(f, &mut s)).unwrap();
    assert_eq!(s.rows()[s.pos].key, "other");
    assert!(s.run.cases[2].get("seconds").is_none());
}

#[test]
fn journal_clock_stops_at_recorded_exit() {
    let mut run = journal::Run {
        name: format!("clock-{}", std::process::id()),
        ..Default::default()
    };
    fs::create_dir_all(run.path()).unwrap();
    let path = run.path().join("events.jsonl");
    fs::write(
        &path,
        b"{\"name\":\"a\",\"status\":\"RUNNING\",\"elapsed\":2}\n",
    )
    .unwrap();
    assert!(run.refresh());
    assert!(run.refresh());
    assert!(run.displayed_elapsed() >= 2.);
    let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
    file.write_all(b"{\"name\":\"a\",\"status\":\"APPROVED\",\"seconds\":1.25,\"elapsed\":3.25}\n{\"done\":true,\"exit\":0,\"elapsed\":3.5}\n").unwrap();
    assert!(run.refresh());
    assert!(!run.refresh());
    assert_eq!(run.displayed_elapsed(), 3.5);
    assert_eq!(run.cases[0]["seconds"], 1.25);
    fs::remove_file(path).unwrap();
    fs::remove_dir(run.path()).unwrap();
}

#[test]
fn nested_results_follow_the_selected_case() {
    let mut s = State::default();
    s.select(1);
    s.run.name = format!("detail-test-{}", std::process::id());
    s.run
        .cases
        .push(json!({"name":"unit","component":"Rust","contract":"Suite","status":"APPROVED"}));
    s.run.cases.push(
        json!({"name":"v6-temporary","component":"Rust","contract":"Counter","status":"APPROVED"}),
    );
    let dir = s.run.path().join("unit");
    fs::create_dir_all(&dir).unwrap();
    let mut file = fs::File::create(dir.join("tests.jsonl")).unwrap();
    for n in 1..=300 {
        writeln!(file,"{}",json!({"number":n,"test":format!("inner{n}"),"group":"core","status":if n==1 {"SKIPPED"}else{"APPROVED"}})).unwrap();
    }
    let mut term = Terminal::new(TestBackend::new(146, 36)).unwrap();
    let mut render = |s: &mut State| {
        term.draw(|f| views::draw(f, s)).unwrap();
        term.backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect::<String>()
    };
    s.pos = 1;
    let first = render(&mut s);
    assert!(first.contains("2 casos"));
    assert!(first.contains("1/300") && first.contains("SKIPPED"));
    assert_eq!(s.rows().len(), 3);
    press(&mut s, KeyCode::Tab);
    press(&mut s, KeyCode::End);
    assert!(render(&mut s).contains("inner300"));
    write!(
        file,
        "{}",
        json!({"number":300,"test":"last","status":"FAILED"})
    )
    .unwrap();
    s.details.poll();
    assert_eq!(s.details.items[299].state, "APPROVED");
    writeln!(file).unwrap();
    assert!(s.details.poll());
    assert!(render(&mut s).contains("FAILED"));
    assert_eq!(s.details.items.len(), 300);
    press(&mut s, KeyCode::Home);
    assert!(render(&mut s).contains("1/300"));
    press(&mut s, KeyCode::Char('i'));
    assert!(s.overlay.contains("Suite"));
    press(&mut s, KeyCode::Esc);
    press(&mut s, KeyCode::Esc);
    press(&mut s, KeyCode::Down);
    let dir = s.run.path().join("v6-temporary");
    let name = "activity-0123456789abcdef0123456789abcdef";
    fs::create_dir_all(dir.join(name)).unwrap();
    fs::write(
        dir.join("stdout.log"),
        format!(
            "evidência {}/target/differential/{name}\n",
            std::env::current_dir().unwrap().display()
        ),
    )
    .unwrap();
    fs::write(
        dir.join(name).join("activation.jsonl"),
        "{\"event\":\"session.prepare\"}\n",
    )
    .unwrap();
    let other = render(&mut s);
    assert!(
        other.contains("Etapas") && other.contains("session.prepare") && !other.contains("inner1")
    );
    s.select(0);
    assert!(s.details.items.is_empty());
    fs::remove_dir_all(s.run.path()).unwrap();
}

fn session(id: &str, state: aether_admin::sessions::State) -> aether_admin::sessions::Session {
    let (events, workers) = aether_admin::sessions::parse(
        r#"{"event":"session.prepare","monotonic_ns":1000000}
{"event":"worker.manager.started","monotonic_ns":3000000,"pid":7,"start_ticks":9}
{"event":"manager.ready","monotonic_ns":9000000}
{"event":"visual.preview.closed","monotonic_ns":60000000}
{"event":"worker.manager.before_cleanup","monotonic_ns":70000000,"pid":7,"timebase":[1,1],"user_ticks":5000000,"system_ticks":0,"threads":2,"footprint_bytes":2097152}
{"event":"worker.manager.reaped","monotonic_ns":80000000,"pid":7,"returncode":0}"#,
    );
    aether_admin::sessions::Session {
        id: id.into(),
        package: "dev.aether.probes.counter".into(),
        duration: events.last().unwrap().ms,
        events,
        workers,
        state,
        ..Default::default()
    }
}
fn screen(s: &mut State, w: u16, h: u16) -> String {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| views::draw(f, s)).unwrap();
    let cells = term.backend().buffer().content().iter();
    cells.map(|c| c.symbol()).collect()
}

#[test]
fn runtime_shows_gates_and_processes_of_recorded_sessions() {
    use aether_admin::sessions::State::*;
    let mut s = State::default();
    s.select(state::RUNTIME);
    assert!(screen(&mut s, 146, 40).contains("aether run"));
    s.sessions.items = vec![session("aaaa1111", Ended), session("bbbb2222", Interrupted)];
    let key = |r: &str| format!("{}{r}", rows::CLOSED);
    s.closed.insert(key("s:bbbb2222"));
    let rows = s.rows();
    let gate = rows
        .iter()
        .find(|r| r.title.trim() == "binder.names")
        .unwrap();
    assert_eq!(gate.state, "liberado");
    assert!(
        gate.detail
            .contains("Liberado 20 ms depois que a janela fechou.")
    );
    assert!(
        rows.iter()
            .any(|r| r.title.trim() == "manager" && r.state == "2 MB · 2 thr")
    );
    let last = rows.last().unwrap();
    assert!(last.group && last.state == "interrompida");
    // A lost release is never shown as a release.
    s.closed.clear();
    s.sessions.items[1].events.truncate(5);
    let lost = s.rows();
    let gate = lost
        .iter()
        .rfind(|r| r.title.trim() == "binder.names")
        .unwrap();
    assert_eq!(gate.state, "sem liberação");
    for (w, h) in [(160, 44), (100, 24), (60, 12), (20, 4), (2, 1)] {
        for pos in 0..lost.len() {
            s.pos = pos;
            for focus in 0..3 {
                s.focus = focus;
                screen(&mut s, w, h);
            }
        }
    }
}

#[test]
fn idle_tabs_have_no_timer_and_release_what_they_read() {
    let mut s = State::default();
    s.run.exit = Some(0);
    for tab in 1..views::TABS.len() {
        s.select(tab);
        assert_eq!(s.period(), None, "{}", views::TABS[tab]);
    }
    s.sessions.items = vec![session("aaaa1111", aether_admin::sessions::State::Live)];
    s.select(state::RUNTIME);
    assert_eq!(s.period(), Some(std::time::Duration::from_secs(1)));
    s.acquire();
    s.sessions.items = vec![session("aaaa1111", aether_admin::sessions::State::Live)];
    s.select(state::PERFORMANCE);
    s.acquire();
    assert!(s.sessions.items.is_empty() && s.period().is_none());
}

#[test]
fn apps_open_only_after_confirmation() {
    let mut s = fixture();
    s.select(state::RUNTIME);
    s.sessions.items = vec![session("aaaa1111", aether_admin::sessions::State::Ended)];
    press(&mut s, KeyCode::Char('x'));
    assert_eq!(s.launch.as_ref().unwrap().app, "dev.aether.probes.counter");
    assert!(screen(&mut s, 120, 30).contains("aether run dev.aether.probes.counter -l"));
    press(&mut s, KeyCode::Esc);
    press(&mut s, KeyCode::Enter);
    assert!(s.launch.is_none() && s.children.is_empty());
}

#[test]
fn palette_finds_and_runs() {
    let mut s = fixture();
    s.names = vec!["suites/m06/20261216-190000-aaaaaaaaaa".into()];
    let open = Event::Key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL));
    assert!(navigation::handle(&mut s, open.clone()));
    for c in "runtime".chars() {
        press(&mut s, KeyCode::Char(c));
    }
    assert!(screen(&mut s, 100, 30).contains("aba 7"));
    press(&mut s, KeyCode::Enter);
    assert!(s.palette.is_none() && s.tab == state::RUNTIME);
    s.select(state::TESTS);
    assert!(navigation::handle(&mut s, open.clone()));
    for c in "repetir falhas".chars() {
        press(&mut s, KeyCode::Char(c));
    }
    press(&mut s, KeyCode::Enter);
    assert_eq!(s.pending, ["runner"]);
    press(&mut s, KeyCode::Esc);
    assert!(navigation::handle(&mut s, open));
    press(&mut s, KeyCode::Char('¬'));
    assert!(screen(&mut s, 30, 8).contains("Nada encontrado"));
    press(&mut s, KeyCode::Enter);
    press(&mut s, KeyCode::Esc);
    assert!(s.palette.is_none());
}

#[test]
fn cases_group_by_owner_state_or_not_at_all() {
    let mut s = fixture();
    s.select(state::TESTS);
    press(&mut s, KeyCode::Char('g'));
    let titles: Vec<_> = s.rows().into_iter().map(|r| r.title).collect();
    assert_eq!(titles[0], "▾ FAILED");
    assert_eq!(titles.len(), 4);
    press(&mut s, KeyCode::Char('-'));
    assert_eq!(s.rows().len(), 2);
    press(&mut s, KeyCode::Char('g'));
    assert!(s.rows().iter().all(|r| !r.group));
}

#[test]
fn files_under_watch_follow_the_tab() {
    let mut s = fixture();
    s.run.name = "suites/m06/20261216-190000-aaaaaaaaaa".into();
    let events = s.run.path().join("events.jsonl");
    s.select(state::TESTS);
    assert!(s.watched().contains(&events));
    s.run.exit = Some(0);
    assert!(!s.watched().contains(&events));
    s.select(state::LOGS);
    s.set_log("target/x.log".into());
    assert!(s.watched().contains(&"target/x.log".into()));
    s.select(state::APPS);
    assert!(!s.watched().contains(&"target/x.log".into()));
}

#[test]
fn a_regime_without_samples_is_not_shown_as_zero() {
    use aether_admin::sessions::{Regime, State::Ended};
    let mut s = State::default();
    s.select(state::RUNTIME);
    let mut x = session("aaaa1111", Ended);
    x.regime = Some(Regime::QuickCore);
    x.workers.iter_mut().for_each(|w| w.last = None);
    x.failure = Some("falha fatal no processo hospedado".into());
    s.sessions.items = vec![x];
    let rows = s.rows();
    assert!(rows[0].title.ends_with("QuickCore") && rows[0].state == "falhou");
    assert!(rows[0].detail.contains("× falha fatal") && rows[0].detail.contains("não amostradas"));
    assert!(rows.iter().any(|r| r.state == "sem amostra"));
    assert!(!rows.iter().any(|r| r.state.starts_with("0 ")));
    assert!(screen(&mut s, 160, 40).contains("Sem amostras"));
}

#[test]
fn a_private_run_shows_only_what_the_host_shows() {
    let mut s = State::default();
    s.select(state::RUNTIME);
    s.sessions.runs = vec![aether_admin::runs::Run {
        pid: 41,
        start: 1,
        at: 0,
        target: String::new(),
        regime: aether_admin::sessions::Regime::QuickCore,
        bench: false,
        private: true,
        processes: vec![],
    }];
    let rows = s.rows();
    assert!(rows[0].title.contains("Sessão privada"));
    assert!(rows[0].file.as_os_str().is_empty() && rows[0].app.is_empty());
    assert_eq!(s.period(), Some(Duration::from_secs(1)));
}

#[test]
fn services_count_what_was_used_and_group_the_rest() {
    use aether_admin::{services::Services, sessions::State::Ended};
    let mut s = State::default();
    s.select(state::RUNTIME);
    s.sessions.items = vec![session("aaaa1111", Ended)];
    s.services.insert(
        "aaaa1111".into(),
        Services::parse(
            "binder-offer us=10 pid=1 name=activity\nbinder-offer us=11 pid=1 name=clipboard\nbinder-interest us=21 pid=7 role=org.a name=power code=1\nbinder-first us=40 pid=7 role=org.a name=activity code=25 since_offer_us=30\n",
        ),
    );
    let rows = s.rows();
    let at = rows
        .iter()
        .position(|r| r.title.contains("Serviços Binder"))
        .unwrap();
    assert_eq!(rows[at].state, "1 usados de 2");
    let states: Vec<_> = rows[at + 1..].iter().map(|r| r.state.as_str()).collect();
    assert_eq!(states, ["usado", "não oferecido"]);
    assert!(rows[at + 1].detail.contains("Códigos  25"));
}

#[test]
fn a_runtime_without_a_reported_collection_has_no_heap_size() {
    use aether_admin::{art::Runtime, sessions::State::Ended};
    let mut s = State::default();
    s.select(state::RUNTIME);
    s.sessions.items = vec![session("aaaa1111", Ended)];
    let quiet = Runtime {
        process: "org.a".into(),
        pid: "7".into(),
        ..Default::default()
    };
    let busy = Runtime {
        pid: "8".into(),
        reported: 2,
        heap: Some((2 << 20, 4 << 20)),
        ..quiet.clone()
    };
    s.art.insert("aaaa1111".into(), vec![quiet, busy]);
    let rows = s.rows();
    let at = rows.iter().position(|r| r.title.ends_with("ART")).unwrap();
    assert_eq!(rows[at + 1].state, "sem coleta registrada");
    assert!(!rows[at + 1].detail.contains("Heap"));
    assert_eq!(rows[at + 2].state, "2 MB de 4 MB");
}

#[test]
fn failures_group_by_cause_and_open_their_log() {
    use aether_admin::{
        faults::{Fault, Kind, group},
        sessions::State::Ended,
    };
    let fault = Fault {
        kind: Kind::Fatal,
        category: "Uncaught Java exception",
        signature: "main · IllegalStateException: x".into(),
        text: "IllegalStateException: x".into(),
        causes: vec!["IOException: y".into()],
        frames: vec![],
        thread: "main".into(),
        worker: "activity-probe".into(),
        file: "target/none.stderr".into(),
        line: 3,
        times: 2,
    };
    let (a, b) = (session("aaaa1111", Ended), session("bbbb2222", Ended));
    let one = [fault];
    let mut s = State::default();
    s.select(state::LOGS);
    press(&mut s, KeyCode::Char('g'));
    assert!(s.causes() && screen(&mut s, 146, 30).contains("Nenhuma falha"));
    s.faults.groups = group([(&a, &one[..]), (&b, &one[..])].into_iter());
    let rows = s.rows();
    assert_eq!((rows.len(), rows[1].state.as_str()), (2, "2 sessões"));
    assert!(rows[1].detail.contains("Ocorrências  4") && rows[1].detail.contains("× IOException"));
    press(&mut s, KeyCode::Down);
    press(&mut s, KeyCode::Char('l'));
    assert_eq!(s.log, Path::new("target/none.stderr"));
    press(&mut s, KeyCode::Esc);
    assert!(s.causes() && s.tab == state::LOGS);
    press(&mut s, KeyCode::Char('g'));
    assert!(!s.causes());
}

#[test]
fn launches_keep_refused_samples_outside_the_statistics() {
    use aether_admin::{
        bench::{Report, Sample, groups},
        sessions::Regime,
    };
    let sample = |ns: u64| Sample {
        regime: Some(Regime::QuickCore),
        version: "0.10.16 (build 93)".into(),
        pressure: "Normal".into(),
        power: "AC Power".into(),
        result: Ok(aether_admin::bench::Launch {
            startup_ns: ns * 9,
            shutdown_ns: 1,
            phases_ns: [ns; 9],
            memory: Default::default(),
            processes: vec![],
        }),
    };
    let refused = Sample {
        result: Err("janela tocada".into()),
        ..sample(1)
    };
    let mut s = State::default();
    s.select(state::PERFORMANCE);
    s.launches = groups(&[Report {
        file: "x".into(),
        at: 1,
        app: "org.a.math".into(),
        regime: Some(Regime::QuickCore),
        samples: vec![sample(1_000_000), refused, sample(3_000_000)],
    }]);
    let rows = s.rows();
    assert_eq!(rows[1].title.trim(), "Math · QuickCore · build 93");
    assert_eq!(rows[1].state, "18.0 ms · n 2");
    assert!(rows[1].detail.contains("× 1×  janela tocada"));
    assert!(rows[1].detail.contains("não reportado abaixo de 100"));
    for (w, h) in [(200, 50), (146, 36), (100, 24), (60, 12), (40, 8)] {
        for pos in 0..rows.len() {
            s.pos = pos;
            screen(&mut s, w, h);
        }
    }
}
#[test]
fn dormant_service_is_observed_but_not_requested() {
    use aether_admin::gates::State as Hold;
    assert_eq!(crate::rows::hold(Hold::Dormant), "sem pedidos");
    assert_ne!(
        crate::rows::hold(Hold::Dormant),
        crate::rows::hold(Hold::NotObserved)
    );
}
