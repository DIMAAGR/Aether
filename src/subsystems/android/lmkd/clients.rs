//! Client identity and claims follow the session authority. A client may
//! disconnect while its registered processes still belong to the session.
//!
//! Based on Android 15 r1 (system/memory/lmkd).
//! Copyright (C) The Android Open Source Project, Apache License 2.0.

use super::{
    Admitted, Client, Service,
    protocol::{self, BootStatus, Priority, Request},
};
use crate::android::binder::refusal::note;
use crate::platforms::{packet_stream::PacketStream, unix_rights};
use std::{
    io::{self, Read},
    os::{
        fd::{AsFd, OwnedFd},
        unix::net::UnixStream,
    },
    sync::Arc,
    time::{Duration, Instant},
};

const MAX_CLIENTS: usize = 3;
const VALUE_MAX: usize = 91;
/// How often the limits may change.
const TARGETS_INTERVAL: Duration = Duration::from_secs(1);

impl Service {
    /// False once the session ended.
    pub(super) fn accept(&mut self, listener: &mut UnixStream) -> bool {
        let mut pid = [0; 4];
        let connection = listener
            .read_exact(&mut pid)
            .and_then(|()| unix_rights::receive_marked_descriptor(listener.as_fd()))
            .map(|file| UnixStream::from(OwnedFd::from(file)));
        let connection = match connection {
            Ok(connection) => connection,
            Err(error) => {
                if error.kind() != io::ErrorKind::UnexpectedEof {
                    note(format_args!(
                        "lmkd: the session stopped sending clients: {error}"
                    ));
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
            note(format_args!("lmkd: too many clients, dropping all of them"));
            while !self.clients.is_empty() {
                self.drop_client(0);
            }
        }
        let pid = u32::from_le_bytes(pid);
        note(format_args!("lmkd: data connection established with {pid}"));
        self.clients.push(Client {
            stream: Arc::new(stream),
            pid,
            events: 0,
        });
        true
    }

    pub(super) fn drop_client(&mut self, index: usize) {
        let client = self.clients.remove(index);
        note(format_args!(
            "lmkd: data connection dropped with {}",
            client.pid
        ));
        self.shared().registry.release_claims(client.pid);
    }

    pub(super) fn command(&mut self, index: usize) {
        let mut packet = [0; protocol::MAX_REQUEST];
        let pid = self.clients[index].pid;
        let count = match self.clients[index].stream.receive(&mut packet, false) {
            Ok(Some(packet)) => packet.count,
            // Part of a packet: the rest is on the way.
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return,
            Ok(None) => return self.drop_client(index),
            Err(error) => {
                #[cfg(feature = "runner-diagnostics")]
                note(format_args!(
                    "lmkd: receive error from {pid}: kind={:?} errno={:?}",
                    error.kind(),
                    error.raw_os_error()
                ));
                #[cfg(not(feature = "runner-diagnostics"))]
                let _ = error;
                return self.drop_client(index);
            }
        };
        let Some(request) = Request::parse(&packet[..count]) else {
            // Never echo unparsed client bytes. A failed diagnostic must
            // leave the connection ready for its next command.
            use std::io::Write;
            let _ = writeln!(io::stderr(), "level=WARN event=lmkd.ignored bytes={count}");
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
                    note(format_args!(
                        "lmkd: {pid} cannot remove {process}, registered by another client"
                    ));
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
                    note(format_args!(
                        "lmkd: the monitors cannot start before the boot ends"
                    ));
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

    pub(super) fn reply(&mut self, index: usize, packet: &[u8]) {
        // A client that does not read cannot hold the service.
        if let Err(error) = self.clients[index].stream.send(packet) {
            note(format_args!(
                "lmkd: dropping client {}: {error}",
                self.clients[index].pid
            ));
            self.drop_client(index);
        }
    }

    fn prioritize(&mut self, priority: Priority, client: u32) {
        let Priority { pid, uid, adj, .. } = priority;
        if !priority.is_valid() {
            note(format_args!("lmkd: invalid priority {priority:?}"));
            return;
        }
        let known = self.shared().registry.update(pid, adj, client);
        match known {
            Some(Ok(())) => {}
            Some(Err(_)) => {
                note(format_args!(
                    "lmkd: {client} cannot change {pid}, registered by another client"
                ));
            }
            // The lock is free while the authority answers.
            None => match self.domain.admit_process(pid) {
                Ok(admitted) => {
                    note(format_args!(
                        "lmkd: registered '{}' ({pid}) at {adj}",
                        admitted.name
                    ));
                    let process = Admitted {
                        identity: admitted.identity,
                        name: admitted.name,
                        ended: Arc::new(admitted.ended),
                    };
                    self.shared()
                        .registry
                        .register(pid, uid, adj, client, process);
                }
                Err(error) => note(format_args!(
                    "lmkd: {pid} is not a process of the session: {error}"
                )),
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
}
