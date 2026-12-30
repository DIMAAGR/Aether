//! Pressure is measured in host bytes. Only the minfree decision converts
//! to guest pages. Both watchdog and service use the same admitted identities.
//!
//! Based on Android 15 r1 (system/memory/lmkd).
//! Copyright (C) The Android Open Source Project, Apache License 2.0.

use super::{
    Admitted, Dying, Service, Shared, deadline,
    policy::{self, Pressure},
    protocol::{self, EVENT_KILL, EVENT_STATISTICS, Statistics},
    registry::{self, Kill, Process},
};
use crate::android::binder::refusal::note;
use crate::core::constants::units::KIB;
use crate::platforms::memory_pressure::{HostMemory, PressureLevel};
use std::{
    io,
    time::{Duration, Instant},
};

/// Darwin takes about this long to account for the memory of a dead process.
const SETTLE: Duration = Duration::from_secs(1);

impl Process for Admitted {
    fn usage(&self) -> io::Result<crate::platforms::process_identity::Usage> {
        self.identity.usage()
    }

    fn kill(&self) -> io::Result<()> {
        self.identity.kill()
    }

    fn is_alive(&self) -> bool {
        self.identity.is_alive()
    }
}

impl Shared {
    fn level(&self) -> io::Result<PressureLevel> {
        self.scripted.map_or_else(PressureLevel::current, Ok)
    }

    fn pressure(&self) -> Option<Pressure> {
        let footprint = self.registry.footprint(registry::MIN_ADJ);
        self.budget.pressure(self.level().ok()?, footprint)
    }

    /// Last resort, when the service itself is stuck.
    pub(super) fn bite(&mut self) {
        if self.pressure().is_none() {
            return;
        }
        if let Some(kill) = self.registry.kill(0, false) {
            note(format_args!(
                "lmkd: watchdog ended {} at {}",
                kill.pid, kill.adj
            ));
        }
    }
}

impl Service {
    /// Decide once at the level a script gives.
    pub(super) fn follow(&mut self, level: u8) -> io::Result<u8> {
        self.shared().scripted = Some(match level {
            0 => PressureLevel::Normal,
            1 => PressureLevel::Warning,
            2 => PressureLevel::Critical,
            _ => return Err(io::ErrorKind::InvalidData.into()),
        });
        // Each level of a script stands for the moment after the last one.
        self.settle = None;
        Ok(u8::from(self.relieve()))
    }

    pub(super) fn next_look(&self, pending: Option<Instant>) -> Option<Instant> {
        let shared = self.shared();
        deadline::next(
            shared.registry.is_empty(),
            self.settle,
            pending,
            Instant::now,
            || shared.pressure().is_some(),
        )
    }

    /// End a process if the session has to give memory back. Returns whether
    /// it did.
    pub(super) fn relieve(&mut self) -> bool {
        if !self.monitoring || self.settle.is_some_and(|at| Instant::now() < at) {
            return false;
        }
        if self
            .dying
            .as_ref()
            .is_some_and(|dying| dying.since.elapsed() < self.settings.kill_timeout)
        {
            return false;
        }
        self.dying = None;
        self.settle = None;
        let Ok(memory) = HostMemory::current() else {
            return false;
        };
        let Some((min_adj, kill)) = self.choose(&memory) else {
            return false;
        };
        let now = Instant::now();
        self.settle = Some(now + SETTLE);
        self.dying = Some(Dying {
            ended: kill.process.ended.clone(),
            since: now,
        });
        self.announce(min_adj, &kill, &memory);
        true
    }

    fn choose(&self, memory: &HostMemory) -> Option<(i32, Kill<Admitted>)> {
        let page = crate::subsystems::guest_abi::PAGE_SIZE as u64;
        let mut shared = self.shared();
        let pressure = shared.pressure()?;
        let min_adj = policy::min_adj(&self.settings, &self.targets, pressure, memory, page)?;
        if pressure == Pressure::Medium
            && shared.registry.footprint(min_adj) < shared.budget.min_reclaim
        {
            return None;
        }
        let kill = shared.registry.kill(min_adj, self.settings.kill_heaviest)?;
        Some((min_adj, kill))
    }

    fn announce(&mut self, min_adj: i32, kill: &Kill<Admitted>, memory: &HostMemory) {
        note(format_args!(
            "lmkd: ended '{}' ({}), uid {}, priority {} to free {} kB",
            kill.process.name,
            kill.pid,
            kill.uid,
            kill.adj,
            kill.usage.footprint / KIB
        ));
        let statistics = Statistics {
            uid: kill.uid,
            adj: kill.adj,
            min_adj,
            usage: kill.usage,
            free: memory.free,
            free_swap: memory.swap_free,
            name: &kill.process.name,
        };
        if self.settings.send_statistics {
            self.notify(EVENT_STATISTICS, || statistics.encode());
        }
        self.notify(EVENT_KILL, || protocol::killed(kill.pid, kill.uid));
    }

    /// A failed reply can remove a client. Traverse the live list backwards
    /// for each event and only encode on the first matching subscription.
    fn notify<P: AsRef<[u8]>>(&mut self, event: u8, encode: impl FnOnce() -> P) {
        let packet = std::cell::LazyCell::new(encode);
        for index in (0..self.clients.len()).rev() {
            if self.clients[index].events & event != 0 {
                self.reply(index, packet.as_ref());
            }
        }
    }
}
