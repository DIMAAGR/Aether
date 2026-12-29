//! Coleta restrita a uma chamada já autorizada. O dono da abertura publica
//! o resultado somente depois da drenagem. Nenhum escritor fica no produtor.

use super::activation::Mode;
use super::{Collector, Producer, Session};
use crate::core::contracts::telemetry::{Context, Loss};
use std::io;
use std::time::Duration;

#[derive(Clone, Copy)]
pub(crate) struct Limits {
    pub queue: usize,
    pub events: usize,
    pub bytes: usize,
    pub duration: Duration,
    /// Applied when the report is written. The producer never reads it.
    pub minimum_ns: Option<u64>,
}

impl Limits {
    /// A trace holds as many events as a capture may retain, and room for all of
    /// them at their widest, so a full one is never refused after the opening.
    /// What does not fit is counted in `loss` and `discarded`. The mode stays.
    pub(crate) fn of(mode: Mode) -> Self {
        match mode {
            Mode::Trace => Self {
                queue: 4096,
                events: MAX_RETAINED,
                bytes: 20 * 1024 * 1024,
                ..Self::default()
            },
            Mode::Aggregate | Mode::Detailed => Self::default(),
        }
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            queue: 1024,
            events: 8192,
            bytes: 4 * 1024 * 1024,
            duration: Duration::from_secs(600),
            minimum_ns: None,
        }
    }
}

pub(crate) struct Report {
    pub json: Vec<u8>,
    pub events: usize,
    pub discarded: u64,
    pub loss: Loss,
    pub expired: bool,
}

use super::aggregate::{Groups, accumulate};
use super::export::{Bounds, Statement};
use crate::core::contracts::telemetry::Event;
#[cfg(test)]
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::Instant;

const DRAIN: Duration = Duration::from_millis(250);
const MAX_DURATION: Duration = Duration::from_secs(600);
const MAX_RETAINED: usize = (2 * 1024 * 1024) / size_of::<Event>();

/// A captura pode ser compartilhada pelos donos que criam um produtor local
/// por thread. Só finish toma posse da resposta. Ao abandonar a captura os
/// canais fecham e o resultado em memória é descartado sem saída persistente.
pub(crate) struct Capture {
    session: Owner,
    // O teste de fila unitária confirma a drenagem antes de fechar o escopo
    // externo. Em produção, só o relatório final precisa da contagem.
    #[cfg(test)]
    retained: Arc<AtomicUsize>,
    result: Mutex<mpsc::Receiver<io::Result<Report>>>,
}

struct Owner(Arc<Session>);

impl Drop for Owner {
    fn drop(&mut self) {
        // Só a captura cria produtores. Aqui já não há empréstimos dela,
        // então a contagem pode diminuir, mas não surgem novos vínculos.
        // Se algum produtor sobreviver, não esperar seu destrutor TLS.
        if Arc::strong_count(&self.0) > 1 {
            self.0.revoke();
        }
    }
}

impl Capture {
    pub(crate) fn start(
        context: Context,
        mode: Mode,
        clock: fn() -> u64,
        limits: Limits,
    ) -> io::Result<Self> {
        if limits.duration.is_zero()
            || limits.duration > MAX_DURATION
            || !(1..=MAX_RETAINED).contains(&limits.events)
            || !(1..=super::export::MAX_EXPORT).contains(&limits.bytes)
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let (mut session, collector) = Session::channel(context, clock, limits.queue)
            .map_err(|_| io::ErrorKind::InvalidInput)?;
        let start = clock();
        let end = start
            .checked_add(limits.duration.as_nanos() as u64)
            .ok_or(io::ErrorKind::InvalidInput)?;
        let deadline = Instant::now() + limits.duration;
        let expired = Arc::new(AtomicBool::new(false));
        session.limit(start..end, expired.clone());
        #[cfg(test)]
        let (retained, progress) = {
            let counter = Arc::new(AtomicUsize::new(0));
            (Arc::clone(&counter), counter)
        };
        let (tx, result) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("profile-drain".into())
            .spawn(move || {
                let report = collect(
                    collector,
                    limits,
                    mode,
                    deadline,
                    &expired,
                    #[cfg(test)]
                    &progress,
                );
                let _ = tx.send(report);
            })?;
        Ok(Self {
            session: Owner(Arc::new(session)),
            #[cfg(test)]
            retained,
            result: Mutex::new(result),
        })
    }

    pub(crate) fn producer(&self, thread: u64, trace: u64) -> Producer<'_> {
        self.session.0.producer(thread, trace)
    }

    /// Criar uma vez por thread e retirar do TLS antes de finish. Um vínculo
    /// estático conserva a alocação da sessão, nunca a permissão de emitir
    /// após seu encerramento. A marca !Send/!Sync continua em vigor.
    pub(crate) fn owned_producer(&self, thread: u64, trace: u64) -> Producer<'static> {
        self.session.0.owned_producer(thread, trace)
    }

    #[cfg(test)]
    pub(crate) fn collected(&self) -> usize {
        self.retained.load(Ordering::Acquire)
    }

    /// Executar fora da thread crítica. O último vínculo desconecta o canal.
    /// Vínculos remanescentes são revogados e tornam o relatório parcial.
    pub(crate) fn finish(self) -> io::Result<Report> {
        drop(self.session);
        self.result
            .into_inner()
            .map_err(|_| io::ErrorKind::Other)?
            .recv_timeout(DRAIN)
            .map_err(|e| match e {
                RecvTimeoutError::Timeout => io::ErrorKind::TimedOut,
                RecvTimeoutError::Disconnected => io::ErrorKind::BrokenPipe,
            })?
    }
}

fn collect(
    collector: Collector,
    limits: Limits,
    mode: Mode,
    deadline: Instant,
    expired: &AtomicBool,
    #[cfg(test)] retained: &AtomicUsize,
) -> io::Result<Report> {
    let mut groups = (mode == Mode::Aggregate).then(Groups::default);
    let mut events = if groups.is_some() {
        Vec::new()
    } else {
        Vec::with_capacity(limits.events)
    };
    let mut discarded = 0;
    let mut count = 0;
    let mut accept = |event: Event| {
        if count == limits.events {
            discarded += 1;
            return;
        }
        if let Some(groups) = &mut groups {
            accumulate(groups, &event);
        } else {
            events.push(event);
        }
        count += 1;
        #[cfg(test)]
        retained.store(count, Ordering::Release);
    };

    // O prazo local também encerra uma sessão que parou de emitir eventos.
    // A consulta periódica observa expiração já publicada pelo produtor.
    while !expired.load(Ordering::Acquire) && !collector.revoked() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            expired.store(true, Ordering::Release);
            break;
        }
        match collector.wait(remaining.min(Duration::from_millis(25))) {
            Ok(event) => accept(event),
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    let expired = expired.load(Ordering::Acquire);
    let partial = expired || collector.revoked();
    if partial {
        // Uma passagem limitada à capacidade, sem aguardar novos envios.
        collector.pending().for_each(accept);
    }
    let batch = collector.assembled(events, partial || discarded != 0);
    // O modo agregado já descartou os intervalos, sem caminho a reconstruir.
    let critical = if groups.is_none() {
        batch.critical()
    } else {
        None
    };
    let statement = Statement {
        mode,
        expired,
        discarded,
        budget: limits.bytes,
        minimum_ns: limits.minimum_ns,
        bounds: (mode == Mode::Trace).then_some(Bounds {
            queue: limits.queue,
            events: limits.events,
            duration_ns: limits.duration.as_nanos(),
        }),
    };
    let json = batch.encode(&statement, groups, critical.as_deref())?;
    Ok(Report {
        json,
        events: count,
        discarded,
        loss: batch.loss,
        expired,
    })
}

#[cfg(test)]
mod reconstrucao_capture {
    use super::*;
    use crate::core::services::telemetry::site;
    use std::cell::Cell;
    use std::time::Instant;

    const CTX: Context = Context {
        session: 11,
        generation: 4,
        process: 8,
        pid: 7,
    };

    thread_local! {
        static TIME: Cell<u64> = const { Cell::new(1) };
    }

    fn clock() -> u64 {
        TIME.get()
    }

    #[test]
    fn owned_tls_preserves_tree() -> io::Result<()> {
        use std::cell::RefCell;
        thread_local! {
            static LOCAL: RefCell<Option<Producer<'static>>> = const { RefCell::new(None) };
        }
        let capture = Capture::start(CTX, Mode::Detailed, clock, Limits::default())?;
        std::thread::scope(|threads| {
            threads
                .spawn(|| {
                    LOCAL.set(Some(capture.owned_producer(7, 2)));
                    LOCAL.with_borrow(|entry| {
                        entry.as_ref().unwrap().timed(site!("outer"), 0, || {
                            TIME.set(3);
                            LOCAL.with_borrow(|entry| {
                                entry
                                    .as_ref()
                                    .unwrap()
                                    .timed(site!("inner"), 0, || TIME.set(5));
                            });
                            TIME.set(9);
                        });
                    });
                    // O join explícito espera os destrutores TLS. A saída do
                    // escopo de threads, por si só, só garante o fim da closure.
                })
                .join()
                .unwrap();
        });
        let report = capture.finish()?;
        assert_eq!((report.events, report.loss), (2, Loss::default()));
        let json = String::from_utf8(report.json).unwrap();
        assert!(json.contains("\"parent\":\"1\""));
        assert!(json.contains("\"exclusive_ns\":\"6\""), "{json}");
        assert!(json.contains("\"fragmented\":false"));
        Ok(())
    }

    #[test]
    fn finish_revokes_retained_producer() -> io::Result<()> {
        fn tick() -> u64 {
            TIME.replace(TIME.get() + 1)
        }
        let capture = Capture::start(CTX, Mode::Trace, tick, Limits::default())?;
        let stale = capture.owned_producer(7, 9);
        stale.mark(site!("before"));
        let report = capture.finish()?;
        assert_eq!(report.events, 1);
        assert!(
            String::from_utf8(report.json)
                .unwrap()
                .contains("\"fragmented\":true")
        );
        let before = TIME.get();
        stale.mark(site!("after"));
        assert_eq!(stale.timed(site!("pass"), 0, || 42), 42);
        assert_eq!(before, TIME.get());

        let next = Capture::start(CTX, Mode::Detailed, tick, Limits::default())?;
        stale.mark(site!("wrong_generation"));
        assert_eq!(next.finish()?.events, 0);
        Ok(())
    }

    #[test]
    fn drains_and_reassembles() -> io::Result<()> {
        let limits = Limits {
            queue: 1,
            ..Limits::default()
        };
        let capture = Capture::start(CTX, Mode::Detailed, clock, limits)?;
        let p = capture.producer(3, 1);
        p.timed(site!("outer"), 0, || {
            TIME.set(2);
            p.timed(site!("inner"), 0, || TIME.set(5));
            // A fila só comporta um evento. A drenagem deve ocorrer antes
            // de a operação raiz terminar. O prazo limita um possível impasse.
            let deadline = Instant::now() + Duration::from_secs(2);
            while capture.collected() == 0 && Instant::now() < deadline {
                std::thread::yield_now();
            }
            assert_eq!(capture.collected(), 1);
            TIME.set(9);
        });
        let report = capture.finish()?;
        assert_eq!(
            (report.events, report.loss, report.discarded),
            (2, Loss::default(), 0)
        );
        let json = String::from_utf8(report.json).unwrap();
        assert!(json.contains("\"exclusive_ns\":\"5\""));
        assert!(json.contains("\"mode\":\"Detailed\""));
        Ok(())
    }

    #[test]
    fn deadline_disables_open_producers() -> io::Result<()> {
        let limits = Limits {
            duration: Duration::from_secs(2),
            ..Limits::default()
        };
        let capture = Capture::start(CTX, Mode::Trace, clock, limits)?;
        let producer = capture.producer(3, 8);
        producer.mark(site!("early"));
        TIME.set(2_000_000_001);
        producer.mark(site!("late"));
        TIME.set(2);
        assert_eq!(producer.timed(site!("rewound"), 0, || 8), 8);
        let report = capture.finish()?;
        assert!(report.expired);
        assert_eq!(report.events, 1);
        let text = String::from_utf8(report.json).unwrap();
        assert!(!text.contains("late") && !text.contains("rewound"));
        assert!(text.contains("\"expired\":true"));
        Ok(())
    }

    #[test]
    fn limits_are_enforced() -> io::Result<()> {
        let mut limits = Limits {
            queue: 4,
            events: 1,
            ..Limits::default()
        };
        let capture = Capture::start(CTX, Mode::Detailed, clock, limits)?;
        let producer = capture.producer(1, 9);
        for _ in 0..3 {
            producer.mark(site!("bounded"));
        }
        let report = capture.finish()?;
        assert_eq!((report.events, report.discarded), (1, 2));
        let json = String::from_utf8(report.json).unwrap();
        assert!(json.contains("\"discarded\":\"2\""));
        assert!(json.contains("\"exclusive_ns\":null"));
        limits.bytes = 1;
        let small = Capture::start(CTX, Mode::Detailed, clock, limits)?;
        assert_eq!(
            small.finish().err().unwrap().kind(),
            io::ErrorKind::FileTooLarge
        );
        for invalid in [
            Limits {
                events: 0,
                ..limits
            },
            Limits {
                events: usize::MAX,
                ..limits
            },
            Limits {
                duration: Duration::ZERO,
                ..limits
            },
            Limits {
                duration: Duration::from_secs(601),
                ..limits
            },
            Limits {
                bytes: usize::MAX,
                ..limits
            },
        ] {
            assert!(Capture::start(CTX, Mode::Detailed, clock, invalid).is_err());
        }
        Ok(())
    }

    #[test]
    fn expiry_keeps_admitted_events() -> io::Result<()> {
        let (session, collector) = Session::channel(CTX, clock, 2).unwrap();
        let p = session.producer(6, 4);
        p.mark(site!("first"));
        p.mark(site!("second"));
        let limits = Limits {
            events: 1,
            ..Limits::default()
        };
        let expired = AtomicBool::new(false);
        let count = AtomicUsize::new(0);
        let report = collect(
            collector,
            limits,
            Mode::Trace,
            Instant::now(),
            &expired,
            &count,
        )?;
        assert!(report.expired);
        assert_eq!((report.events, report.discarded), (1, 1));
        assert_eq!(count.load(Ordering::Acquire), 1);
        Ok(())
    }

    #[test]
    fn aggregate_hides_individual_spans() -> io::Result<()> {
        let capture = Capture::start(CTX, Mode::Aggregate, clock, Limits::default())?;
        let p = capture.producer(1, 4);
        for index in 1..=3 {
            let _: Result<(), ()> = p.timed_result(site!("query"), 7, || {
                TIME.set(TIME.get() + index);
                if index == 1 { Err(()) } else { Ok(()) }
            });
        }
        let report = capture.finish()?;
        let json = String::from_utf8(report.json).unwrap();
        assert!(!json.contains("\"span\"") && !json.contains("\"start_ns\""));
        for expected in [
            "\"calls\":\"3\"",
            "\"errors\":\"1\"",
            "\"bytes\":\"21\"",
            "\"total_ns\":\"6\"",
            "\"max_ns\":\"3\"",
        ] {
            assert!(json.contains(expected), "{expected}");
        }
        Ok(())
    }
}
