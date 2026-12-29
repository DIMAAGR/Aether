//! The `lmkd` of the session: ends the least important Android process when
//! memory runs short. The protocol, the registry and the choice of a process
//! are ported from Android 15 r1 (`system/memory/lmkd`). The measure of memory
//! pressure is the one Darwin gives.
//!
//! Copyright (C) The Android Open Source Project, Apache License 2.0.

mod deadline;
mod policy;
mod protocol;
mod registry;
mod settings;
mod watchdog;

use super::{
    binder::{Domain, FixturePrincipal},
    properties::{PropertyClient, PropertyReader},
};
use crate::platforms::{
    fd_events::{self, Interest, Ready},
    memory_pressure::{HostMemory, PressureLevel, PressureMonitor},
    packet_stream::PacketStream,
    process_identity::ProcessIdentity,
    unix_rights,
};
pub use policy::Budget;
use policy::Pressure;
use protocol::{BootStatus, EVENT_KILL, EVENT_STATISTICS, Priority, Request, Statistics};
use registry::{Kill, Process, Registry};
use settings::Settings;
use std::{
    fs::File,
    io::{self, Read, Write},
    os::{
        fd::{AsFd, BorrowedFd, OwnedFd},
        unix::net::UnixStream,
    },
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};
use watchdog::Watchdog;

const MAX_CLIENTS: usize = 3;
const VALUE_MAX: usize = 91;
/// How often the limits may change.
const TARGETS_INTERVAL: Duration = Duration::from_secs(1);
/// Darwin takes about this long to account for the memory of a dead process.
const SETTLE: Duration = Duration::from_secs(1);

/// What the compositor gives to the lmkd of a session.
pub struct Config {
    /// The private channel to the session authority.
    pub channel: UnixStream,
    /// The property areas of the session and a channel to set properties.
    pub properties: Option<(PathBuf, UnixStream)>,
    pub budget: Budget,
    /// Takes the pressure level from here, one byte each, instead of the host.
    /// Each one is answered with the number of processes ended.
    pub script: Option<UnixStream>,
}

/// A process of the session, admitted by the authority.
struct Admitted {
    identity: ProcessIdentity,
    name: String,
    ended: Arc<File>,
}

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

/// What the watchdog also needs.
struct Shared {
    registry: Registry<Admitted>,
    budget: Budget,
    /// The last level of the script, when there is one.
    scripted: Option<PressureLevel>,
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
    fn bite(&mut self) {
        if self.pressure().is_none() {
            return;
        }
        if let Some(kill) = self.registry.kill(0, false) {
            eprintln!("lmkd: watchdog ended {} at {}", kill.pid, kill.adj);
        }
    }
}

struct Client {
    stream: Arc<PacketStream>,
    pid: u32,
    events: u8,
}

/// A process that was told to end and may not have done it yet.
struct Dying {
    ended: Arc<File>,
    since: Instant,
}

struct Service {
    domain: Domain,
    reader: Option<PropertyReader>,
    writer: Option<PropertyClient>,
    settings: Settings,
    shared: Arc<Mutex<Shared>>,
    clients: Vec<Client>,
    targets: Vec<(i32, i32)>,
    targets_at: Option<Instant>,
    monitoring: bool,
    boot_handled: bool,
    dying: Option<Dying>,
    /// No decision before this moment.
    settle: Option<Instant>,
}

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
    fn shared(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }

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

    /// Decide once at the level a script gives.
    fn follow(&mut self, level: u8) -> io::Result<u8> {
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

    fn next_look(&self, pending: Option<Instant>) -> Option<Instant> {
        let shared = self.shared();
        deadline::next(
            shared.registry.is_empty(),
            self.settle,
            pending,
            Instant::now,
            || shared.pressure().is_some(),
        )
    }

    /// False once the session ended.
    fn accept(&mut self, listener: &mut UnixStream) -> bool {
        let mut pid = [0; 4];
        let connection = listener
            .read_exact(&mut pid)
            .and_then(|()| unix_rights::receive_marked_descriptor(listener.as_fd()))
            .map(|file| UnixStream::from(OwnedFd::from(file)));
        let connection = match connection {
            Ok(connection) => connection,
            Err(error) => {
                if error.kind() != io::ErrorKind::UnexpectedEof {
                    eprintln!("lmkd: the session stopped sending clients: {error}");
                }
                return false;
            }
        };
        // Already closed connections are not worth a place.
        let Ok(stream) = PacketStream::new(connection) else {
            return true;
        };
        if self.clients.len() == MAX_CLIENTS {
            // As upstream: the ActivityManager reconnects if it was one of them.
            eprintln!("lmkd: too many clients, dropping all of them");
            while !self.clients.is_empty() {
                self.drop_client(0);
            }
        }
        let pid = u32::from_le_bytes(pid);
        eprintln!("lmkd: data connection established with {pid}");
        self.clients.push(Client {
            stream: Arc::new(stream),
            pid,
            events: 0,
        });
        true
    }

    fn drop_client(&mut self, index: usize) {
        let client = self.clients.remove(index);
        eprintln!("lmkd: data connection dropped with {}", client.pid);
        self.shared().registry.release_claims(client.pid);
    }

    fn forget_the_dead(&mut self) {
        self.shared().registry.retain(|_, process| {
            fd_events::read_marker(process.ended.as_fd())
                .is_err_and(|error| error.kind() == io::ErrorKind::WouldBlock)
        });
    }

    fn command(&mut self, index: usize) {
        let mut packet = [0; protocol::MAX_REQUEST];
        let pid = self.clients[index].pid;
        let count = match self.clients[index].stream.receive(&mut packet, false) {
            Ok(Some(packet)) => packet.count,
            // Part of a packet: the rest is on the way.
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return,
            Ok(None) => return self.drop_client(index),
            Err(error) => {
                #[cfg(feature = "runner-diagnostics")]
                eprintln!(
                    "lmkd: receive error from {pid}: kind={:?} errno={:?}",
                    error.kind(),
                    error.raw_os_error()
                );
                #[cfg(not(feature = "runner-diagnostics"))]
                let _ = error;
                return self.drop_client(index);
            }
        };
        let Some(request) = Request::parse(&packet[..count]) else {
            eprintln!("lmkd: ignored {:?} from {pid}", &packet[..count]);
            return;
        };
        match request {
            Request::Targets(targets) => self.set_targets(targets),
            Request::Priorities(priorities) => {
                for priority in priorities {
                    self.prioritize(priority, pid);
                }
            }
            Request::Remove(process) => {
                if self.shared().registry.remove(process, pid).is_err() {
                    eprintln!("lmkd: {pid} cannot remove {process}, registered by another client");
                }
            }
            Request::Purge => self.shared().registry.purge(pid),
            Request::KillCount { min, max } => {
                let count = self.shared().registry.kill_count(min, max);
                self.reply(index, &protocol::kill_count(count));
            }
            Request::Subscribe(event) => self.clients[index].events |= event,
            Request::UpdateProperties => {
                self.settings = Self::load_settings(&self.domain, self.reader.as_ref());
                self.reply(index, &protocol::properties_updated());
            }
            Request::StartMonitoring => {
                if !self.monitoring && !self.booted() {
                    eprintln!("lmkd: the monitors cannot start before the boot ends");
                } else {
                    self.monitoring = true;
                }
            }
            Request::BootCompleted => {
                let status = if self.boot_handled {
                    BootStatus::AlreadyHandled
                } else if self.booted() {
                    self.boot_handled = true;
                    BootStatus::Handled
                } else {
                    BootStatus::NotCompleted
                };
                self.reply(index, &protocol::boot_completed(status));
            }
        }
    }

    fn reply(&mut self, index: usize, packet: &[u8]) {
        // A client that does not read cannot hold the service.
        if let Err(error) = self.clients[index].stream.send(packet) {
            eprintln!("lmkd: dropping client {}: {error}", self.clients[index].pid);
            self.drop_client(index);
        }
    }

    fn prioritize(&mut self, priority: Priority, client: u32) {
        let Priority { pid, uid, adj, .. } = priority;
        if !priority.is_valid() {
            eprintln!("lmkd: invalid priority {priority:?}");
            return;
        }
        let known = self.shared().registry.update(pid, adj, client);
        match known {
            Some(Ok(())) => {}
            Some(Err(_)) => {
                eprintln!("lmkd: {client} cannot change {pid}, registered by another client");
            }
            // The lock is free while the authority answers.
            None => match self.domain.admit_process(pid) {
                Ok(admitted) => {
                    eprintln!("lmkd: registered '{}' ({pid}) at {adj}", admitted.name);
                    let process = Admitted {
                        identity: admitted.identity,
                        name: admitted.name,
                        ended: Arc::new(admitted.ended),
                    };
                    self.shared()
                        .registry
                        .register(pid, uid, adj, client, process);
                }
                Err(error) => eprintln!("lmkd: {pid} is not a process of the session: {error}"),
            },
        }
    }

    fn set_targets(&mut self, targets: Vec<(i32, i32)>) {
        let now = Instant::now();
        let early = |at| now.saturating_duration_since(at) < TARGETS_INTERVAL;
        if targets.is_empty() || self.targets_at.is_some_and(early) {
            return;
        }
        self.targets_at = Some(now);
        let levels: Vec<_> = targets
            .iter()
            .map(|(free, adj)| format!("{free}:{adj}"))
            .collect();
        let mut levels = levels.join(",");
        levels.truncate(VALUE_MAX);
        self.targets = targets;
        self.set_property("sys.lmk.minfree_levels", &levels);
    }

    fn property(domain: &Domain, reader: Option<&PropertyReader>, name: &str) -> Option<String> {
        // Class file of the policy: read, getattr, map and open.
        const FILE: u16 = 6;
        const READ: u32 = (1 << 1) | (1 << 4) | (1 << 10) | (1 << 18);
        let reader = reader?;
        let tid = i64::from(crate::platforms::process::pid());
        match domain.permits(tid, reader.context(name)?, FILE, READ) {
            Ok(true) => reader.get(name),
            _ => None,
        }
    }

    fn booted(&self) -> bool {
        Self::property(&self.domain, self.reader.as_ref(), "sys.boot_completed")
            .is_some_and(|value| value == "1")
    }

    /// Initial construction and UPDATE_PROPERTIES use the same checks.
    /// Neither the settings nor a permission decision outlive a reload.
    fn load_settings(domain: &Domain, reader: Option<&PropertyReader>) -> Settings {
        Settings::load(|name| Self::property(domain, reader, name))
    }

    fn set_property(&mut self, name: &str, value: &str) {
        if let Some(writer) = &mut self.writer
            && let Err(error) = writer.set(name, value)
        {
            eprintln!("lmkd: could not set {name}: {error}");
        }
    }

    /// End a process if the session has to give memory back. Returns whether
    /// it did.
    fn relieve(&mut self) -> bool {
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
        eprintln!(
            "lmkd: ended '{}' ({}), uid {}, priority {} to free {} kB",
            kill.process.name,
            kill.pid,
            kill.uid,
            kill.adj,
            kill.usage.footprint / 1024
        );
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
