//! Prints what an interface would see in a checkout. Read-only.
//! `cargo run --example summary -- <checkout>`
use aether_admin::*;
fn main() -> std::io::Result<()> {
    let root = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    println!("workspace {}", workspace::enter(root.as_ref())?.display());
    let took = |name: &str, t: std::time::Instant| println!("  [{name} {:.0?}]", t.elapsed());
    let t = std::time::Instant::now();
    println!("{:?}", workspace::Build::read());
    println!("releases {}", workspace::releases().len());
    took("git", t);
    let t = std::time::Instant::now();
    let board = board::Board::load();
    println!(
        "tasks {} milestones {:?}",
        board.tasks.len(),
        board
            .milestones
            .iter()
            .map(|m| (&m.code, board.progress(m)))
            .collect::<Vec<_>>()
    );
    took("board", t);
    let t = std::time::Instant::now();
    let names = journal::discover();
    let history = history::History::load(&names);
    for b in history.batches.iter().take(6) {
        println!("batch {} {} {:?}", b.name, b.total, b.counts);
    }
    took("history", t);
    for a in catalog::load(&history.latest()).0 {
        println!(
            "app {:28} {:34} {:?} {}/{}",
            a.name,
            a.package,
            a.verdict,
            a.passed(),
            a.scenarios.len()
        );
    }
    for e in catalog::environments().iter().take(8) {
        println!(
            "env {} {:?} {:?}",
            e.name,
            e.kind,
            catalog::measure(&e.path)
        );
    }
    let t = std::time::Instant::now();
    let mut sessions = sessions::Sessions::default();
    sessions.refresh(40);
    for s in sessions.items.iter().take(8) {
        println!(
            "session {} {} {:?} [{}] {} events {} workers {:.0} ms cpu {:.0} mem {}",
            s.short(),
            s.package,
            s.state,
            s.origin,
            s.events.len(),
            s.workers.len(),
            s.duration,
            s.totals().map_or(0., |t| t.cpu_ms),
            format::bytes(s.totals().map_or(0, |t| t.footprint))
        );
    }
    took("sessions", t);
    if let Some(s) = sessions.items.iter().find(|s| !s.package.is_empty()) {
        for g in gates::tree(s) {
            println!(
                "{:indent$}{:20} {:12} prep {:?} ret {:?}",
                "",
                g.definition.id,
                g.state.name(),
                g.preparation(),
                g.retention(),
                indent = g.depth() * 2
            );
        }
        println!("logs {}", sessions::logs(s, 400).len());
    }
    for s in series::load() {
        println!(
            "series {:44} {:?}",
            s.id,
            s.stats().map(|t| (t.n, t.median, t.p95))
        );
    }
    println!("docs {}", library::index().len());
    Ok(())
}
