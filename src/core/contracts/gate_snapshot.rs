//! State and reason for the QGK health and suspend snapshot schemas.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Snapshot {
    Dormant,
    Callbacks,
    Blockers,
    Released,
    Closed,
}

impl Snapshot {
    pub(crate) fn health(generation: u64, consumers: u64, resources: u64) -> Option<Self> {
        Self::live(generation, consumers, resources, Self::Callbacks)
    }

    pub(crate) fn suspend(
        generation: u64,
        consumers: u64,
        resources: u64,
        closed: bool,
    ) -> Option<Self> {
        if closed {
            return (consumers == 0 && resources == 0).then_some(Self::Closed);
        }
        if consumers > 64 {
            return None;
        }
        Self::live(generation, consumers, resources, Self::Blockers)
    }

    fn live(generation: u64, consumers: u64, resources: u64, active: Self) -> Option<Self> {
        match (generation, consumers, resources) {
            (0, 0, 0) => Some(Self::Dormant),
            (1.., 1.., 1) => Some(active),
            (1.., 0, 0) => Some(Self::Released),
            _ => None,
        }
    }

    pub(crate) fn wire(self) -> (&'static str, &'static str) {
        match self {
            Self::Dormant => ("dormant", "never_requested"),
            Self::Callbacks => ("active", "live_callbacks"),
            Self::Blockers => ("active", "live_blockers"),
            Self::Released => ("released", "last_consumer_left"),
            Self::Closed => ("closed", "endpoint_closed"),
        }
    }
}

#[cfg(test)]
mod reconstrucao {
    use super::Snapshot;

    #[test]
    fn counts_distinguish_dormancy_activity_and_release() {
        for (generation, consumers, resources, expected) in [
            (0, 0, 0, Some(("dormant", "never_requested"))),
            (1, 0, 0, Some(("released", "last_consumer_left"))),
            (0, 1, 1, None),
            (1, 0, 1, None),
            (1, 1, 0, None),
            (1, 1, 2, None),
        ] {
            assert_eq!(
                Snapshot::health(generation, consumers, resources).map(Snapshot::wire),
                expected
            );
            assert_eq!(
                Snapshot::suspend(generation, consumers, resources, false).map(Snapshot::wire),
                expected
            );
        }
    }

    #[test]
    fn only_blockers_have_a_count_limit_and_can_close() {
        assert_eq!(
            Snapshot::health(1, 65, 1).unwrap().wire(),
            ("active", "live_callbacks")
        );
        assert_eq!(
            Snapshot::suspend(1, 64, 1, false).unwrap().wire(),
            ("active", "live_blockers")
        );
        assert!(Snapshot::suspend(1, 65, 1, false).is_none());
        for generation in [0, u64::MAX] {
            assert_eq!(
                Snapshot::suspend(generation, 0, 0, true).unwrap().wire(),
                ("closed", "endpoint_closed")
            );
            assert!(Snapshot::suspend(generation, 1, 0, true).is_none());
            assert!(Snapshot::suspend(generation, 0, 1, true).is_none());
        }
    }
}
