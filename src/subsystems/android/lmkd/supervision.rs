//! Own the session listener and the descriptor snapshot across poll.
//! Only the watchdog may run concurrently with this service loop.
//!
//! Based on Android 15 r1 (system/memory/lmkd).
//! Copyright (C) The Android Open Source Project, Apache License 2.0.

use super::{Config, Service, Shared, registry::Registry, watchdog::Watchdog};
use crate::platforms::{
    fd_events::{self, Interest, Ready},
    memory_pressure::{PressureLevel, PressureMonitor},
};
use crate::subsystems::android::{
    binder::{Domain, FixturePrincipal},
    properties::{PropertyClient, PropertyReader},
};
use std::{
    io::{self, Read, Write},
    os::{
        fd::{AsFd, BorrowedFd},
        unix::net::UnixStream,
    },
    sync::{Arc, Mutex},
    time::Instant,
};

pub fn serve(config: Config) -> io::Result<()> {
    let domain = Domain::remote(config.channel, FixturePrincipal::Lmkd)?;
    let listener = domain.serve_lmkd()?;
    let (reader, writer) = match config.properties {
        Some((root, channel)) => (
            Some(PropertyReader::open(root)?),
            Some(PropertyClient::new(channel)?),
        ),
        None => (None, None),
    };
    let source = match config.script {
        Some(script) => Source::Script(script),
        None => Source::Host(PressureMonitor::new()?),
    };
    let shared = Arc::new(Mutex::new(Shared {
        registry: Registry::default(),
        budget: config.budget,
        scripted: matches!(source, Source::Script(_)).then_some(PressureLevel::Normal),
    }));
    let bitten = shared.clone();
    let watchdog = Watchdog::start(move || {
        // Held only while a process is chosen, so it is soon free.
        if let Ok(mut shared) = bitten.try_lock() {
            shared.bite();
        }
    })?;
    let mut service = Service {
        settings: Service::load_settings(&domain, reader.as_ref()),
        domain,
        reader,
        writer,
        shared,
        clients: Vec::new(),
        targets: Vec::new(),
        targets_at: None,
        monitoring: false,
        boot_handled: false,
        dying: None,
        settle: None,
    };
    service.monitoring = !service.settings.wait_for_boot || service.booted();
    service.set_property("sys.lmk.reportkills", "1");
    println!("lmkd: ready");
    service.run(listener, source, &watchdog)
}

/// Where the pressure of the host comes from.
enum Source {
    Host(PressureMonitor),
    Script(UnixStream),
}

impl AsFd for Source {
    fn as_fd(&self) -> BorrowedFd<'_> {
        match self {
            Self::Host(monitor) => monitor.as_fd(),
            Self::Script(script) => script.as_fd(),
        }
    }
}

fn gone(ready: &Ready) -> bool {
    ready.hangup || ready.error || ready.invalid
}

fn pending(ready: &Ready) -> bool {
    ready.read || gone(ready)
}

impl Service {
    fn run(
        &mut self,
        mut listener: UnixStream,
        mut source: Source,
        watchdog: &Watchdog,
    ) -> io::Result<()> {
        let mut next_look = Some(Instant::now());
        let mut streams = Vec::new();
        let mut deaths = Vec::new();
        loop {
            // Reuse capacity only. Even on EINTR, release the old descriptors
            // before taking a fresh snapshot. Arcs keep it live across poll
            // without holding the registry lock against the watchdog.
            deaths.clear();
            streams.clear();
            streams.extend(self.clients.iter().map(|c| c.stream.clone()));
            deaths.extend(self.shared().registry.processes().map(|p| p.ended.clone()));
            let processes = deaths.len();
            deaths.extend(self.dying.iter().map(|dying| dying.ended.clone()));
            let interests: Vec<_> = [listener.as_fd(), source.as_fd()]
                .into_iter()
                .chain(streams.iter().map(|stream| stream.as_fd()))
                .chain(deaths.iter().map(|ended| ended.as_fd()))
                .map(|fd| Interest {
                    fd,
                    read: true,
                    write: false,
                })
                .collect();
            let timeout = next_look.map(|at| at.saturating_duration_since(Instant::now()));
            let ready = match fd_events::poll(&interests, timeout) {
                Ok(ready) => ready,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            };
            let _busy = watchdog.watch();
            let (fixed, ready) = ready.split_at(2);
            let (clients, dead) = ready.split_at(streams.len());

            // A client may have left and come back since the last look.
            for (index, status) in clients.iter().enumerate().rev() {
                if gone(status) {
                    self.drop_client(index);
                }
            }
            let (registered, dying) = dead.split_at(processes);
            if registered.iter().any(pending) {
                self.forget_the_dead();
            }
            if dying.iter().any(pending) {
                self.dying = None;
            }
            for (stream, _) in streams
                .iter()
                .zip(clients)
                .filter(|(_, ready)| ready.read && !gone(ready))
            {
                let index = self
                    .clients
                    .iter()
                    .position(|client| Arc::ptr_eq(&client.stream, stream));
                if let Some(index) = index {
                    self.command(index);
                }
            }
            if pending(&fixed[0]) && !self.accept(&mut listener) {
                return Ok(());
            }
            match &mut source {
                Source::Host(monitor) => {
                    if pending(&fixed[1]) {
                        monitor.drain();
                        next_look = Some(Instant::now());
                    }
                    let due = next_look.is_some_and(|at| at <= Instant::now());
                    if due {
                        self.relieve();
                    }
                    // A due alarm has just been consumed. Only a pending
                    // deadline may constrain the next poll during a burst.
                    next_look = self.next_look(if due { None } else { next_look });
                }
                Source::Script(script) => {
                    next_look = None;
                    if pending(&fixed[1]) {
                        let mut level = [0];
                        if script.read(&mut level)? == 0 {
                            return Ok(());
                        }
                        let ended = self.follow(level[0])?;
                        script.write_all(&[ended])?;
                    }
                }
            }
        }
    }

    fn forget_the_dead(&mut self) {
        self.shared().registry.retain(|_, process| {
            fd_events::read_marker(process.ended.as_fd())
                .is_err_and(|error| error.kind() == io::ErrorKind::WouldBlock)
        });
    }
}
