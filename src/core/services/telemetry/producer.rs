//! Uma sessão compartilha somente a sequência, os contadores e uma fila
//! limitada. A árvore aberta pertence ao produtor local. Nenhum produtor
//! recebe um escritor, um descritor de arquivo ou acesso ao exportador.

use super::Batch;
use crate::core::contracts::telemetry::{
    Context, Event, Loss, MAX_EVENTS, Metrics, Outcome, Site, StartError,
};
use std::cell::Cell;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};

const MAX_DEPTH: u8 = 64;

#[derive(Default)]
struct Counters {
    full: AtomicU64,
    disconnected: AtomicU64,
    invalid: AtomicU64,
    depth: AtomicU64,
    closed: AtomicBool,
    revoked: AtomicBool,
}

impl Counters {
    fn snapshot(&self) -> Loss {
        Loss {
            full: self.full.load(Ordering::Relaxed),
            disconnected: self.disconnected.load(Ordering::Relaxed),
            invalid: self.invalid.load(Ordering::Relaxed),
            depth: self.depth.load(Ordering::Relaxed),
        }
    }
}

pub(crate) struct Session {
    sender: SyncSender<Event>,
    counters: Arc<Counters>,
    next: AtomicU64,
    clock: fn() -> u64,
    window: Option<(std::ops::Range<u64>, Arc<AtomicBool>)>,
}

pub(crate) struct Collector {
    context: Context,
    receiver: Receiver<Event>,
    #[cfg(test)]
    drained: Cell<bool>,
    capacity: usize,
    counters: Arc<Counters>,
}

enum Link<'a> {
    Disabled,
    Borrowed(&'a Session),
    Owned(Arc<Session>),
}

impl Link<'_> {
    #[inline]
    fn session(&self) -> Option<&Session> {
        match self {
            Self::Disabled => None,
            Self::Borrowed(session) => Some(session),
            Self::Owned(session) => Some(session),
        }
    }
}

/// A marca !Send/!Sync impede usar a mesma pilha em duas threads ou após
/// migração. O vínculo TLS mantém os dados vivos, sem poder reativá-los.
pub(crate) struct Producer<'a> {
    link: Link<'a>,
    thread: u64,
    trace: u64,
    parent: Cell<Option<u64>>,
    depth: Cell<u8>,
    local: PhantomData<Rc<()>>,
}

/// O vínculo causal entre duas threads. Capturado no escopo aberto e usado
/// uma vez pela thread nova. Enquanto existir, mantém a sessão alcançável, e
/// encerrar a captura antes do uso declara o relatório parcial.
pub(crate) struct Handoff {
    session: Arc<Session>,
    trace: u64,
    parent: Option<u64>,
}

impl Handoff {
    /// A profundidade recomeça porque mede a pilha local, não a causalidade.
    pub(crate) fn adopt(self, thread: u64) -> Producer<'static> {
        Producer {
            link: Link::Owned(self.session),
            thread,
            trace: self.trace,
            parent: Cell::new(self.parent),
            ..Producer::disabled()
        }
    }
}

impl Session {
    /// Chamar somente após a admissão. O adaptador fornece nanossegundos
    /// monotônicos, sem alocação, reentrada ou pânico, inclusive no unwind.
    pub(crate) fn channel(
        context: Context,
        clock: fn() -> u64,
        capacity: usize,
    ) -> Result<(Self, Collector), StartError> {
        if !cfg!(feature = "telemetry") {
            return Err(StartError::Disabled);
        }
        if !(1..=MAX_EVENTS).contains(&capacity) {
            return Err(StartError::Capacity);
        }
        let (sender, receiver) = mpsc::sync_channel(capacity);
        let counters = Arc::new(Counters::default());
        let session = Self {
            sender,
            clock,
            next: AtomicU64::new(1),
            window: None,
            counters: counters.clone(),
        };
        Ok((
            session,
            Collector {
                context,
                receiver,
                capacity,
                counters,
                #[cfg(test)]
                drained: Cell::new(false),
            },
        ))
    }

    #[cfg(test)]
    pub(crate) fn loss(&self) -> Loss {
        self.counters.snapshot()
    }

    pub(super) fn limit(&mut self, window: std::ops::Range<u64>, expired: Arc<AtomicBool>) {
        self.window = Some((window, expired));
    }

    fn stamp(&self) -> Option<u64> {
        if self.counters.revoked.load(Ordering::Acquire) {
            return None;
        }
        let Some((window, expired)) = &self.window else {
            return Some((self.clock)());
        };
        if expired.load(Ordering::Acquire) {
            return None;
        }
        let now = (self.clock)();
        if !window.contains(&now) {
            expired.store(true, Ordering::Release);
            return None;
        }
        Some(now)
    }

    pub(crate) fn producer(&self, thread: u64, trace: u64) -> Producer<'_> {
        Producer {
            link: Link::Borrowed(self),
            thread,
            trace,
            ..Producer::disabled()
        }
    }

    pub(super) fn owned_producer(self: &Arc<Self>, thread: u64, trace: u64) -> Producer<'static> {
        Producer {
            link: Link::Owned(Arc::clone(self)),
            thread,
            trace,
            ..Producer::disabled()
        }
    }

    pub(super) fn revoke(&self) {
        self.counters.revoked.store(true, Ordering::Release);
    }

    fn send(&self, event: Event) {
        let counter = if event.end_ns < event.start_ns {
            &self.counters.invalid
        } else {
            match self.sender.try_send(event) {
                Ok(()) => return,
                Err(TrySendError::Full(_)) => &self.counters.full,
                Err(TrySendError::Disconnected(_)) => &self.counters.disconnected,
            }
        };
        counter.fetch_add(1, Ordering::Relaxed);
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.counters.closed.store(true, Ordering::Release);
    }
}

struct Scope<'a> {
    session: &'a Session,
    producer: &'a Producer<'a>,
    event: Event,
}

impl Drop for Scope<'_> {
    fn drop(&mut self) {
        self.producer.parent.set(self.event.parent);
        self.producer.depth.set(self.producer.depth.get() - 1);
        let Some(end) = self.session.stamp() else {
            return;
        };
        self.event.end_ns = end;
        self.session.send(self.event);
    }
}

impl Producer<'_> {
    pub(crate) const fn disabled() -> Self {
        Self {
            link: Link::Disabled,
            thread: 0,
            trace: 0,
            parent: Cell::new(None),
            depth: Cell::new(0),
            local: PhantomData,
        }
    }

    #[inline]
    pub(crate) fn timed<T>(&self, site: Site, bytes: u64, work: impl FnOnce() -> T) -> T {
        self.measure(site, bytes, work, |_| Outcome::Returned)
    }

    #[cfg(test)]
    #[inline]
    pub(crate) fn timed_result<T, E>(
        &self,
        site: Site,
        bytes: u64,
        work: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        self.measure(site, bytes, work, |value| {
            if value.is_ok() {
                Outcome::Ok
            } else {
                Outcome::Error
            }
        })
    }

    /// Para o despacho genérico, onde só o ponto de chamada conhece o tipo.
    /// None conserva o resultado como desconhecido.
    #[inline]
    pub(crate) fn settled(&self, site: Site, bytes: u64, work: impl FnOnce() -> Option<bool>) {
        self.measure(site, bytes, work, |failed| match failed {
            None => Outcome::Returned,
            Some(false) => Outcome::Ok,
            Some(true) => Outcome::Error,
        });
    }

    /// Um vínculo emprestado não pode sair do escopo da sessão.
    pub(crate) fn handoff(&self) -> Option<Handoff> {
        match &self.link {
            Link::Owned(session) => Some(Handoff {
                session: Arc::clone(session),
                trace: self.trace,
                parent: self.parent.get(),
            }),
            _ => None,
        }
    }

    #[inline]
    fn measure<T>(
        &self,
        site: Site,
        bytes: u64,
        work: impl FnOnce() -> T,
        classify: impl FnOnce(&T) -> Outcome,
    ) -> T {
        let Some(session) = self.link.session() else {
            return work();
        };
        let Some(mut scope) = self.enter(session, site, bytes) else {
            return work();
        };
        let value = work();
        scope.event.outcome = classify(&value);
        value
    }

    fn enter<'a>(&'a self, session: &'a Session, site: Site, bytes: u64) -> Option<Scope<'a>> {
        if self.depth.get() == MAX_DEPTH {
            session.counters.depth.fetch_add(1, Ordering::Relaxed);
            return None;
        }
        let mut event = self.event(
            session,
            site,
            Metrics {
                bytes,
                ..Metrics::default()
            },
        )?;
        event.outcome = Outcome::Panicked;
        self.parent.set(Some(event.span));
        self.depth.set(self.depth.get() + 1);
        Some(Scope {
            session,
            producer: self,
            event,
        })
    }

    fn event(&self, session: &Session, site: Site, metrics: Metrics) -> Option<Event> {
        let now = session.stamp()?;
        Some(Event {
            site,
            thread: self.thread,
            trace: self.trace,
            span: session.next.fetch_add(1, Ordering::Relaxed),
            parent: self.parent.get(),
            start_ns: now,
            end_ns: now,
            metrics,
            outcome: Outcome::Point,
        })
    }

    #[inline]
    pub(crate) fn emit(&self, site: Site, metrics: Metrics) {
        if let Some(session) = self.link.session() {
            if let Some(event) = self.event(session, site, metrics) {
                session.send(event);
            }
        }
    }

    #[inline]
    pub(crate) fn mark(&self, site: Site) {
        self.emit(site, Metrics::default());
    }
}

impl Collector {
    pub(super) fn revoked(&self) -> bool {
        self.counters.revoked.load(Ordering::Acquire)
    }

    pub(super) fn pending(&self) -> impl Iterator<Item = Event> + '_ {
        self.receiver.try_iter().take(self.capacity)
    }
    pub(super) fn wait(
        &self,
        timeout: std::time::Duration,
    ) -> Result<Event, mpsc::RecvTimeoutError> {
        self.receiver.recv_timeout(timeout)
    }

    pub(super) fn assembled(self, events: Vec<Event>, fragmented: bool) -> Batch {
        Batch {
            context: self.context,
            events,
            loss: self.counters.snapshot(),
            closed: true,
            fragmented,
        }
    }

    /// Um lote por chamada, mesmo se os produtores continuarem ativos.
    /// O consumidor deve preservar a ordem dos lotes ao juntá-los.
    #[cfg(test)]
    pub(crate) fn drain(&self) -> Batch {
        let closed = self.counters.closed.load(Ordering::Acquire);
        let events: Vec<_> = self.pending().collect();
        let fragmented = self.drained.get();
        self.drained.set(fragmented || !events.is_empty());
        Batch {
            context: self.context,
            events,
            loss: self.counters.snapshot(),
            closed,
            fragmented,
        }
    }
}
