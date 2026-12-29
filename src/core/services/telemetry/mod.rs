//! Coleta solicitada pelo Core, sem dependência de interface ou adaptador.
//! Um produtor por thread e uma saída privada por sessão.

pub(crate) mod activation;
mod aggregate;
mod export;
mod producer;
pub(crate) mod session;

pub(crate) use aggregate::Batch;
pub(crate) use producer::{Collector, Handoff, Producer, Session};

macro_rules! site {
    ($name:literal) => {
        $crate::core::contracts::telemetry::Site {
            name: $name,
            module: module_path!(),
            file: file!(),
            line: line!(),
        }
    };
}

pub(crate) use site;

#[cfg(all(test, feature = "telemetry"))]
mod reconstrucao_profile {
    use super::*;
    use crate::core::contracts::telemetry::{Context, Event, Loss, Metrics, Outcome};
    use std::cell::Cell;

    const CONTEXT: Context = Context {
        session: 8,
        generation: 2,
        process: 3,
        pid: 15,
    };

    thread_local! {
        static READS: Cell<u64> = const { Cell::new(0) };
    }

    fn clock() -> u64 {
        READS.replace(READS.get() + 1)
    }

    #[test]
    fn disconnected_has_no_effects() {
        let off = Producer::disabled();
        assert_eq!(off.timed(site!("off"), 0, || 7), 7);
        off.mark(super::site!("off"));
        assert_eq!(READS.get(), 0);
        let (session, collector): (Session, Collector) =
            Session::channel(CONTEXT, clock, 1).unwrap();
        session.producer(4, 2).mark(site!("on"));
        assert_eq!(READS.get(), 1);
        let batch = collector.drain();
        assert_eq!(batch.events[0].outcome, Outcome::Point);
        assert!(!batch.closed);
        let p = session.producer(4, 2);
        let metrics = Metrics {
            cpu_ns: Some(0),
            wait_ns: Some(2),
            ..Metrics::default()
        };
        p.emit(site!("sample"), metrics);
        assert_eq!(collector.drain().events[0].metrics, metrics);
        assert!(Session::channel(CONTEXT, clock, 0).is_err());
        assert!(Session::channel(CONTEXT, clock, usize::MAX).is_err());
    }

    #[test]
    fn scope_restores_parent() {
        let (session, collector) = Session::channel(CONTEXT, clock, 8).unwrap();
        let p = session.producer(4, 2);
        let result: Result<(), u32> = p.timed_result(site!("outer"), 12, || {
            p.timed_result(site!("early"), 1, || Err::<(), _>(3u32))?;
            Ok(())
        });
        assert_eq!(result, Err(3));
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            p.timed(site!("unwind"), 0, || panic!("controlled"));
        }));
        assert!(panic.is_err());
        p.mark(site!("next"));
        let batch = collector.drain();
        assert_eq!(batch.events.len(), 4);
        let e = &batch.events;
        assert_eq!(e[0].parent, Some(e[1].span));
        assert_eq!(
            (e[0].outcome, e[1].outcome),
            (Outcome::Error, Outcome::Error)
        );
        assert_eq!((e[1].start_ns, e[1].end_ns, e[1].metrics.bytes), (0, 3, 12));
        assert_eq!(e[2].outcome, Outcome::Panicked);
        assert_eq!((e[2].parent, e[3].parent), (None, None));
    }

    #[test]
    fn prior_drain_prevents_false_exclusive() {
        let (session, collector) = Session::channel(CONTEXT, clock, 3).unwrap();
        let p = session.producer(7, 1);
        p.timed(site!("parent"), 0, || {
            p.timed(site!("child"), 0, || ());
            let active = collector.drain();
            assert_eq!(active.events.len(), 1);
            assert!(!active.closed);
        });
        drop(session);
        let tail = collector.drain();
        assert!(tail.closed);
        assert_eq!(tail.events.len(), 1);
        assert_eq!(tail.coverage().exclusive_ns(&tail.events[0]), None);
    }

    fn sample(span: u64, start_ns: u64, end_ns: u64) -> Event {
        Event {
            site: site!("work"),
            thread: 5,
            trace: 4,
            span,
            parent: (span != 1).then_some(1),
            start_ns,
            end_ns,
            metrics: Metrics::default(),
            outcome: Outcome::Returned,
        }
    }

    #[test]
    fn exclusive_unions_local_children() {
        let root = sample(1, 0, 100);
        let mut batch = Batch {
            context: CONTEXT,
            loss: Loss::default(),
            closed: true,
            fragmented: false,
            events: vec![
                root,
                sample(2, 40, 80),
                sample(3, 20, 60),
                sample(4, 90, 100),
                Event {
                    thread: 6,
                    ..sample(5, 0, 100)
                },
                Event {
                    trace: 9,
                    ..sample(6, 0, 100)
                },
                Event {
                    parent: Some(2),
                    ..sample(7, 42, 50)
                },
            ],
        };
        assert_eq!(batch.coverage().exclusive_ns(&root), Some(30));
        assert_eq!(batch.coverage().exclusive_ns(&batch.events[1]), Some(32));
        batch.events.push(sample(8, 99, 101));
        assert_eq!(batch.coverage().exclusive_ns(&root), None);
        batch.events.pop();
        batch.loss.full = 1;
        assert_eq!(batch.coverage().exclusive_ns(&root), None);
    }

    #[test]
    fn thread_exit_retains_overflow() {
        let (session, collector) = Session::channel(CONTEXT, clock, 1).unwrap();
        std::thread::spawn(move || {
            let p = session.producer(17, 9);
            p.mark(site!("first"));
            p.mark(site!("full"));
            p.mark(site!("full"));
        })
        .join()
        .unwrap();
        let batch = collector.drain();
        assert_eq!((batch.events.len(), batch.loss.full), (1, 2));
        assert_eq!(batch.events[0].thread, 17);
        assert!(batch.closed);
        assert!(collector.drain().events.is_empty());

        let (session, collector) = Session::channel(CONTEXT, clock, 1).unwrap();
        drop(collector);
        assert_eq!(session.producer(1, 1).timed(site!("lost"), 0, || 42), 42);
        assert_eq!(session.loss().disconnected, 1);
    }

    #[test]
    fn export_is_bounded() {
        let batch = Batch {
            context: CONTEXT,
            loss: Loss::default(),
            closed: true,
            fragmented: false,
            events: vec![sample(1, 0, 100)],
        };
        let mut out = Vec::new();
        batch.write_json(&mut out, 4096).unwrap();
        let json = std::str::from_utf8(&out).unwrap();
        assert!(json.contains("\"exclusive_ns\":\"100\""));
        assert!(json.contains("\"session\":\"8\""));
        assert!(json.contains("\"cpu_ns\":null"));
        let mut short = Vec::new();
        assert!(batch.write_json(&mut short, out.len() - 1).is_err());
        assert!(short.is_empty());
        batch.write_json(&mut short, out.len()).unwrap();
        assert_eq!(short, out);
        let mut bad = batch;
        bad.events[0].site.name = "invalid\nsite";
        assert!(bad.write_json(&mut Vec::new(), 4096).is_err());
    }
}
