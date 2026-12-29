use super::*;

impl Stop {
    pub(super) fn reasons(self) -> (i32, i32, &'static str) {
        match self {
            Self::Cancelled => (1, 0, "cancelled by the app"),
            Self::Timeout => (3, 3, "timeout"),
            Self::Network => (7, 1, "connectivity"),
        }
    }
}

impl Job {
    /// `JobStatus.createFromJobInfo`.
    pub(super) fn new(namespace: Option<String>, asked: Asked, now: i64) -> Self {
        let (earliest, latest) = match asked.period {
            Some((interval, flex)) => (now + interval - flex, Some(now + interval)),
            None => (
                now.saturating_add(asked.latency),
                asked.deadline.map(|delay| now.saturating_add(delay)),
            ),
        };
        Self {
            namespace,
            asked,
            earliest,
            latest,
            failures: 0,
            run: None,
        }
    }

    pub(super) fn is(&self, namespace: Option<&str>, id: i32) -> bool {
        self.asked.id == id && self.namespace.as_deref() == namespace
    }

    /// An old run of a job that the app cancelled or replaced.
    pub(super) fn cancelled(&self) -> bool {
        (self.run.as_ref()).is_some_and(|run| run.stopping == Some(Stop::Cancelled))
    }

    /// The deadline stands above the rest, but not the one of a period.
    pub(super) fn expired(&self, now: i64) -> bool {
        self.asked.period.is_none() && self.latest.is_some_and(|latest| latest <= now)
    }

    /// What it waits for, as `PENDING_JOB_REASON_*`. The app is told that the
    /// Mac is charged and has room, and that it is never idle.
    pub(super) fn waits(&self, now: i64, network: impl Fn(&Capabilities) -> bool) -> Option<i32> {
        if self.expired(now) {
            None
        } else if self.earliest > now {
            Some(REASON_MINIMUM_LATENCY)
        } else if self.asked.constraints & CONSTRAINT_DEVICE_IDLE != 0 {
            Some(REASON_DEVICE_IDLE)
        } else if self
            .asked
            .network
            .as_ref()
            .is_some_and(|asked| !network(asked))
        {
            Some(REASON_CONNECTIVITY)
        } else {
            None
        }
    }

    /// `getRescheduleJobForFailureLocked`.
    pub(super) fn retry(&mut self, now: i64, stop: Option<Stop>) {
        self.latest = None;
        // The system stopped it, which costs the job nothing.
        if stop == Some(Stop::Network) {
            self.earliest = now;
            return;
        }
        self.failures += 1;
        let (initial, policy) = self.asked.backoff;
        let initial = initial.max(*BACKOFF.start());
        let delay = match policy {
            BACKOFF_LINEAR => initial.saturating_mul(self.failures.into()),
            _ => initial.saturating_mul(1 << (self.failures - 1).min(30)),
        };
        self.earliest = now + delay.min(*BACKOFF.end());
    }

    /// `getRescheduleJobForPeriodic`: the end of the next period.
    pub(super) fn next_period(&mut self, now: i64, (interval, flex): (i64, i64)) {
        let latest = self.latest.unwrap_or(now);
        let missed = (now - latest).max(0) / interval;
        let latest = latest + (missed + 1) * interval;
        self.latest = Some(latest);
        self.earliest = latest - flex;
        self.failures = 0;
    }
}
