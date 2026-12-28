//! Choose the next host pressure poll without postponing an earlier decision.
use std::time::{Duration, Instant};

const POLL_UNDER_PRESSURE: Duration = Duration::from_secs(1);
const POLL_IDLE: Duration = Duration::from_secs(5);

pub(crate) fn next(
    empty: bool,
    settle: Option<Instant>,
    pending: Option<Instant>,
    now: impl Fn() -> Instant,
    pressure: impl FnOnce() -> bool,
) -> Option<Instant> {
    if empty {
        return None;
    }
    let limit = settle.into_iter().chain(pending).min();
    // pressure() walks the process registry and asks Darwin for each
    // footprint. If either poll would wake later, the answer cannot affect
    // this schedule. Never carry a pressure sample into a kill decision.
    if limit.is_some_and(|at| at <= now() + POLL_UNDER_PRESSURE.min(POLL_IDLE)) {
        return limit;
    }
    // Keep scheduling from the end of a real sample, as before.
    let wait = if pressure() {
        POLL_UNDER_PRESSURE
    } else {
        POLL_IDLE
    };
    let at = now() + wait;
    Some(limit.map_or(at, |earlier| earlier.min(at)))
}

#[cfg(test)]
mod reconstrucao_lmkd {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn earlier_deadline_skips_sampling_without_changing_wakeup() {
        let start = Instant::now();
        let samples = Cell::new(0);
        let after = |ms| start + Duration::from_millis(ms);
        for high in [true, false] {
            // Cover the boundary, an already elapsed settling interval and
            // an earlier scheduled alarm during a burst of control messages.
            for (empty, settle, pending, expected, reads) in [
                (true, Some(900), None, None, 0),
                (false, Some(0), None, Some(0), 0),
                (false, Some(1000), None, Some(1000), 0),
                (false, Some(1200), Some(350), Some(350), 0),
                (false, None, Some(900), Some(900), 0),
                (
                    false,
                    None,
                    Some(1001),
                    Some(if high { 1000 } else { 1001 }),
                    1,
                ),
                (false, None, None, Some(if high { 1000 } else { 5000 }), 1),
            ] {
                samples.set(0);
                let actual = next(
                    empty,
                    settle.map(after),
                    pending.map(after),
                    || start,
                    || {
                        samples.set(samples.get() + 1);
                        high
                    },
                );
                assert_eq!(actual, expected.map(after));
                assert_eq!(
                    samples.get(),
                    reads,
                    "settle={settle:?} pending={pending:?}"
                );
            }
        }
    }
}
