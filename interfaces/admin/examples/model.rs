//! Prints what the newer readers find in a checkout, with their cost.
use aether_admin::{bench, board, builds, faults, runs, services, sessions, windows};
use std::time::Instant;

fn main() {
    if let Some(p) = std::env::args().nth(1) {
        aether_admin::workspace::enter(p.as_ref()).unwrap();
    }
    let mut clock = Instant::now();
    let mut lap = |name: &str| {
        println!("-- {name} {:.1} ms", clock.elapsed().as_secs_f64() * 1e3);
        clock = Instant::now();
    };
    let r = runs::list();
    lap("runs");
    println!("{r:?}");
    let mut s = sessions::Sessions::default();
    s.refresh(45);
    lap("sessions");
    s.refresh(45);
    lap("sessions again");
    for x in s.items.iter().take(12) {
        println!(
            "{} {:?} {:?} {} workers={} failure={:?} totals={}",
            x.short(),
            x.state,
            x.regime,
            x.app(),
            x.workers.len(),
            x.failure,
            x.totals().is_some()
        );
    }
    let mut f = faults::Faults::default();
    f.refresh(&s.items);
    lap("faults");
    f.refresh(&s.items);
    lap("faults again");
    for g in f.groups.iter().take(24) {
        println!(
            "{:?} n={} x{} {} | {}",
            g.kind,
            g.hits.len(),
            g.times(),
            g.category,
            g.signature
        );
    }
    let m = services::Methods::load();
    lap("methods");
    for x in s.items.iter().take(45) {
        let v = services::Services::read(x);
        let scene = windows::Scene::read(x);
        let p = windows::Presentation::read(x);
        if v.items.is_empty() && scene.is_none() && p.is_none() {
            continue;
        }
        println!(
            "{} {} published={} used={} looked={} unused={} missing={} layers={:?} presented={:?} end={:?}",
            x.short(),
            x.app(),
            v.published(),
            v.count(services::Use::Used),
            v.count(services::Use::Consulted),
            v.count(services::Use::Unused),
            v.count(services::Use::Missing),
            scene.map(|s| (s.layers.len(), s.history.len(), s.rejected)),
            p.as_ref().map(|p| (p.presented, p.dropped, p.occluded)),
            p.map(|p| p.end)
        );
        if let Some(c) = v
            .items
            .iter()
            .find(|s| s.name == "activity")
            .and_then(|s| s.clients.first())
        {
            println!(
                "   activity: {:?}",
                c.codes
                    .iter()
                    .take(6)
                    .map(|c| m.name("activity", *c))
                    .collect::<Vec<_>>()
            );
        }
    }
    lap("services and windows of all");
    let b = builds::load();
    lap("builds");
    for b in b.iter().take(6) {
        println!(
            "{} +{} -{} {:?} {:?} {}",
            b.number,
            b.closed,
            b.reopened,
            b.tasks,
            b.tests,
            b.notes.chars().take(70).collect::<String>()
        );
    }
    let board = board::Board::load();
    let t = board::tallies(&board);
    lap("tallies");
    for id in ["AET-169", "AET-062", "AET-147", "AET-131", "AET-160"] {
        let Some(d) = t.get(id) else { continue };
        println!(
            "{id} {:?} {:?}",
            d.tally(None),
            board::Claim::ALL.map(|c| d.tally(Some(c)))
        );
    }
    println!("bench reports {}", bench::reports().len());
}
