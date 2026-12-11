//! When the session has to give memory back, and from which priority on.
//!
//! Upstream decides with the stall time and the memory counters of Linux.
//! Darwin has neither, so the decision here combines the pressure level of the
//! host with what the session itself uses.
use super::{registry::MAX_ADJ, settings::Settings};
use crate::platforms::memory_pressure::{HostMemory, PressureLevel};

/// What the compositor lets a session use, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    /// Up to here, only a host in critical pressure takes processes away.
    pub floor: u64,
    /// Past this, the session gives memory back whatever the host says.
    pub limit: u64,
    /// Ending processes that would free less than this is not worth it, unless
    /// the pressure is critical.
    pub min_reclaim: u64,
}

impl Budget {
    /// A starting point, until sessions with applications can be measured.
    pub fn of_host() -> std::io::Result<Self> {
        let total = HostMemory::current()?.total;
        Ok(Self {
            floor: total / 8,
            limit: total / 2,
            min_reclaim: total / 256,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pressure {
    Medium,
    Critical,
}

impl Budget {
    /// How much the session is under pressure when it uses `footprint` bytes.
    pub(super) fn pressure(&self, host: PressureLevel, footprint: u64) -> Option<Pressure> {
        match host {
            PressureLevel::Critical if footprint > self.floor => Some(Pressure::Critical),
            PressureLevel::Critical => Some(Pressure::Medium),
            PressureLevel::Warning if footprint > self.floor => Some(Pressure::Medium),
            _ if footprint > self.limit => Some(Pressure::Medium),
            _ => None,
        }
    }
}

/// The lowest priority a kill may reach, if any.
pub(super) fn min_adj(
    settings: &Settings,
    targets: &[(i32, i32)],
    pressure: Pressure,
    memory: &HostMemory,
    page: u64,
) -> Option<i32> {
    let adj = if settings.use_minfree {
        // The limits come in pages of the guest, largest last.
        let available = memory.free.max(memory.file_backed) / page;
        targets
            .iter()
            .find(|(pages, _)| u64::try_from(*pages).is_ok_and(|pages| available < pages))?
            .1
    } else {
        match pressure {
            Pressure::Medium => settings.medium,
            Pressure::Critical => settings.critical,
        }
    };
    (adj <= MAX_ADJ).then_some(adj)
}

#[cfg(test)]
mod tests {
    use super::*;
    use PressureLevel::*;

    const BUDGET: Budget = Budget {
        floor: 100,
        limit: 400,
        min_reclaim: 10,
    };

    fn settings() -> Settings {
        Settings::load(|_| None)
    }

    #[test]
    fn pressure_weighs_the_host_and_the_session() {
        for (host, footprint, expected) in [
            (Normal, 0, None),
            (Normal, 400, None),
            (Normal, 401, Some(Pressure::Medium)),
            // A host that swaps because of another application.
            (Warning, 100, None),
            (Warning, 101, Some(Pressure::Medium)),
            (Warning, 1000, Some(Pressure::Medium)),
            (Critical, 0, Some(Pressure::Medium)),
            (Critical, 100, Some(Pressure::Medium)),
            (Critical, 101, Some(Pressure::Critical)),
        ] {
            assert_eq!(
                BUDGET.pressure(host, footprint),
                expected,
                "{host:?} {footprint}"
            );
        }
    }

    #[test]
    fn levels_map_to_the_configured_priorities() {
        let memory = HostMemory::default();
        let mut settings = settings();
        let min = |settings: &Settings, pressure| min_adj(settings, &[], pressure, &memory, 1);
        assert_eq!(min(&settings, Pressure::Medium), Some(800));
        assert_eq!(min(&settings, Pressure::Critical), Some(0));
        // 1001 turns a level off.
        settings.medium = MAX_ADJ + 1;
        assert_eq!(min(&settings, Pressure::Medium), None);
    }

    #[test]
    fn memory_limits_replace_the_levels() {
        let mut settings = settings();
        settings.use_minfree = true;
        let targets = [(10, 0), (20, 200), (40, 900)];
        for (free, file_backed, expected) in [
            (9, 9, Some(0)),
            (10, 0, Some(200)),
            // Enough cache to reclaim is as good as free memory.
            (0, 19, Some(200)),
            (39, 0, Some(900)),
            (40, 0, None),
            (0, 40, None),
        ] {
            let memory = HostMemory {
                free: free * 16384,
                file_backed: file_backed * 16384,
                ..HostMemory::default()
            };
            for pressure in [Pressure::Medium, Pressure::Critical] {
                assert_eq!(
                    min_adj(&settings, &targets, pressure, &memory, 16384),
                    expected
                );
            }
        }
        let memory = HostMemory::default();
        assert_eq!(
            min_adj(&settings, &[], Pressure::Critical, &memory, 16384),
            None
        );
        let negative = [(-1, 0)];
        assert_eq!(
            min_adj(&settings, &negative, Pressure::Critical, &memory, 16384),
            None
        );
    }
}
