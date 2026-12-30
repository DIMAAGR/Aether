//! The `lmkd` of the session: ends the least important Android process when
//! memory runs short. The protocol, the registry and the choice of a process
//! are ported from Android 15 r1 (`system/memory/lmkd`). The measure of memory
//! pressure is the one Darwin gives.
//!
//! Copyright (C) The Android Open Source Project, Apache License 2.0.

mod clients;
mod deadline;
mod policy;
mod pressure;
mod protocol;
mod registry;
mod settings;
mod supervision;
mod watchdog;

use super::{
    binder::{Domain, refusal::note},
    properties::{PropertyClient, PropertyReader},
};
use crate::platforms::{
    memory_pressure::PressureLevel, packet_stream::PacketStream, process_identity::ProcessIdentity,
};
pub use policy::Budget;
use registry::Registry;
use settings::Settings;
use std::{
    fs::File,
    os::unix::net::UnixStream,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::Instant,
};
pub use supervision::serve;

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

/// What the watchdog also needs.
struct Shared {
    registry: Registry<Admitted>,
    budget: Budget,
    /// The last level of the script, when there is one.
    scripted: Option<PressureLevel>,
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

// The same registry and permission checks serve initial construction,
// updates from clients, and pressure decisions. No per-module copy.
impl Service {
    fn shared(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Bind the synchronously executing reader to this process for a
    /// single settings load. Each property still crosses the policy boundary.
    fn property(
        domain: &Domain,
        reader: Option<&PropertyReader>,
    ) -> impl Fn(&str) -> Option<String> {
        // Class file of the policy: read, getattr, map and open.
        const FILE: u16 = 6;
        const READ: u32 = (1 << 1) | (1 << 4) | (1 << 10) | (1 << 18);
        let caller = reader.map(|reader| (reader, i64::from(crate::platforms::process::pid())));
        move |name| {
            let (reader, pid) = caller?;
            reader.get_if(name, |context| {
                matches!(domain.permits(pid, context, FILE, READ), Ok(true))
            })
        }
    }

    fn booted(&self) -> bool {
        Self::property(&self.domain, self.reader.as_ref())("sys.boot_completed")
            .is_some_and(|value| value == "1")
    }

    /// Initial construction and UPDATE_PROPERTIES use the same checks.
    /// Neither the settings nor a permission decision outlive a reload.
    fn load_settings(domain: &Domain, reader: Option<&PropertyReader>) -> Settings {
        Settings::load(Self::property(domain, reader))
    }

    fn set_property(&mut self, name: &str, value: &str) {
        if let Some(writer) = &mut self.writer
            && let Err(error) = writer.set(name, value)
        {
            note(format_args!("lmkd: could not set {name}: {error}"));
        }
    }
}
