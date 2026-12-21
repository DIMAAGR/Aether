//! Times every read an interface can ask for. Read-only.
//! `cargo run --release --example cost -- <checkout> [rounds]`
use aether_admin::*;
use std::time::Instant;

fn main() -> std::io::Result<()> {
    let root = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let rounds = std::env::args()
        .nth(2)
        .map_or(9, |n| n.parse().unwrap_or(9));
    workspace::enter(root.as_ref())?;
    let time = |name: &str, f: &mut dyn FnMut() -> usize| {
        let mut items = 0;
        let mut all: Vec<_> = (0..rounds)
            .map(|_| {
                let t = Instant::now();
                items = std::hint::black_box(f());
                t.elapsed().as_secs_f64() * 1000.
            })
            .collect();
        let first = all[0];
        all.sort_by(f64::total_cmp);
        println!(
            r#"{{"read":"{name}","first_ms":{first:.2},"median_ms":{:.2},"max_ms":{:.2},"items":{items}}}"#,
            all[rounds / 2],
            all[rounds - 1]
        );
    };
    let names = journal::discover();
    let history = history::History::load(&names);
    let recent = history.latest();
    let mut held = sessions::Sessions::default();
    held.refresh(24);
    let picked: Vec<_> = held.items.iter().take(2).collect();
    let batch: Vec<_> = names.iter().take(1).map(String::as_str).collect();
    time("batch list", &mut || journal::discover().len());
    time("batch history", &mut || {
        history::History::load(&names).batches.len()
    });
    time("applications", &mut || catalog::load(&recent).0.len());
    time("environments", &mut || catalog::environments().len());
    time("task board", &mut || board::Board::load().tasks.len());
    time("measurements", &mut || series::load().len());
    time("sessions, cold", &mut || {
        let mut s = sessions::Sessions::default();
        s.refresh(24);
        s.items.len()
    });
    time("session directories", &mut || {
        sessions::discover(true).len()
    });
    time("runs in progress", &mut || runs::list().len());
    let mut warm = sessions::Sessions::default();
    time("sessions, cached", &mut || {
        warm.refresh(24);
        warm.items.len()
    });
    time("sessions, timer", &mut || {
        warm.beat(24);
        warm.items.len()
    });
    time("local clock", &mut || format::time(0).len());
    time("logs of two sessions", &mut || {
        records::collect(&picked, &[], &[]).len()
    });
    time("logs of one batch", &mut || {
        records::collect(&[], &batch, &[]).len()
    });
    time("gates of one session", &mut || {
        picked.first().map_or(0, |s| gates::tree(s).len())
    });
    time("documentation index", &mut || library::index().len());
    time("build and revision", &mut || {
        workspace::Build::read().modified
    });
    Ok(())
}
