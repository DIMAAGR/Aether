//! Inspect notification ownership on the service thread. A snapshot carries
//! no handle, descriptor or authority to change the owner's retention policy.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Observation {
    pub consumers: usize,
    pub generation: u64,
    pub resources: usize,
}

impl Observation {
    fn sample<P>(health: &Health<'_, P>, generation: u64) -> Self {
        Self {
            consumers: health.callbacks.len(),
            generation,
            resources: usize::from(health.changes.is_some()),
        }
    }
}

/// Only the tracing worker needs this wrapper. An ordinary worker runs
/// Health directly, without sampling, generation tracking or a sink.
pub(crate) fn serve_observed(
    channel: UnixStream,
    observe: impl FnMut(Observation),
) -> io::Result<()> {
    let service = register(channel)?;
    service.run(&mut Observed::new(Health::new(&service), observe))
}

pub(super) struct Observed<'a, P, F> {
    pub(super) health: Health<'a, P>,
    observe: F,
    last: Observation,
}

impl<'a, P: Peers, F: FnMut(Observation)> Observed<'a, P, F> {
    pub(super) fn new(health: Health<'a, P>, mut observe: F) -> Self {
        let last = Observation::sample(&health, 0);
        observe(last);
        Self {
            health,
            observe,
            last,
        }
    }

    /// Last representable report, not authority for a trim or a registration.
    pub(super) fn snapshot(&self) -> Observation {
        self.last
    }

    fn update(&mut self) {
        let before = self.snapshot();
        let mut next = Observation::sample(&self.health, before.generation);
        if next == before {
            return;
        }
        if before.consumers == 0 && next.consumers > 0 {
            // Keep the last released report on overflow. Every later nonempty
            // set, including shared use, must pass this same check. Losing
            // diagnostics cannot abort or roll back a successful registration.
            let Some(generation) = before.generation.checked_add(1) else {
                return;
            };
            next.generation = generation;
        }
        self.last = next;
        (self.observe)(next);
    }
}

impl<P: Peers, F: FnMut(Observation)> Service for Observed<'_, P, F> {
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        let reply = self.health.answer(call);
        // A failed watch drops its pending subscription before this point.
        // Death is the only other operation that changes callback ownership.
        if matches!(call.code, REGISTER_CALLBACK | UNREGISTER_CALLBACK) {
            self.update();
        }
        reply
    }

    fn died(&mut self, cookie: u64) {
        self.health.died(cookie);
        self.update();
    }

    fn event_source(&mut self) -> io::Result<Option<HostEvent<'_>>> {
        // Drains power events. Inspection must never call this to count them.
        self.health.event_source()
    }
}
