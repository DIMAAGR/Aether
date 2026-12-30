//! On-demand Binder count for the AET-169 comparison (A8 and the regime
//! manifest). Explicitly enabled by the session owner. It observes and
//! never grants, refuses or reorders a transaction.
//!
//! Calls are counted by sender role, target role, interface descriptor, code
//! and one-way flag, in both directions, so the system-to-app callbacks on
//! anonymous nodes (`IApplicationThread`, `IWindow`) are counted by their
//! descriptor. A Service Manager lookup answered without a binder is counted
//! as an absent contract. The totals are written when the authority ends,
//! followed by `binder-count-end`; a log without that line is incomplete.
use super::{FixturePrincipal, wire::Reader};
use crate::core::constants::android::interfaces::SERVICE_MANAGER_DESCRIPTOR;
use crate::core::constants::environment as env_keys;
use std::{
    collections::BTreeMap,
    io::{self, Write},
    sync::Mutex,
};

type Call = (&'static str, &'static str, String, u32, bool);

#[derive(Default)]
struct Totals {
    stderr: bool,
    incomplete: bool,
    calls: BTreeMap<Call, u64>,
    absent: BTreeMap<(&'static str, String), u64>,
}

#[derive(Default)]
pub(super) struct TransactionCount(Mutex<Totals>);

// Bounded key space: a misbehaving guest cannot grow the table without limit.
const MAX_KEYS: usize = 4096;

/// A full table still accepts increments of existing keys. Use one
/// descent for both cases and let the report remember any lost key.
fn increment<K: Ord>(table: &mut BTreeMap<K, u64>, key: K) -> bool {
    let full = table.len() >= MAX_KEYS;
    match table.entry(key) {
        std::collections::btree_map::Entry::Vacant(_) if full => false,
        entry => {
            *entry.or_default() += 1;
            true
        }
    }
}

impl TransactionCount {
    pub(super) fn enabled() -> Option<Box<Self>> {
        (std::env::var_os(env_keys::TEST_BINDER_COUNT).as_deref() == Some("1".as_ref())).then(
            || {
                Box::new(Self(Mutex::new(Totals {
                    stderr: true,
                    ..Default::default()
                })))
            },
        )
    }

    pub(super) fn call(
        &self,
        sender: FixturePrincipal,
        target: FixturePrincipal,
        bytes: &[u8],
        code: u32,
        one_way: bool,
    ) -> Option<(String, bool)> {
        // send_call needs the name again for a possible absent reply. Reuse
        // the same cursor even if the counter is full or its lock is poisoned.
        let mut reader = Reader::new(bytes);
        let interface = reader
            .descriptor()
            .map_or_else(|_| "-".to_owned(), |name| shown(name, platform_interface));
        let lookup = Self::read_lookup(target, code, &interface, reader);
        let key = (sender.name(), target.name(), interface, code, one_way);
        if let Ok(mut totals) = self.0.lock() {
            totals.incomplete |= !increment(&mut totals.calls, key);
        }
        lookup
    }

    /// A counter accepts a prefix. First-use evidence additionally requires
    /// the end of the parcel and checks its offsets and size separately.
    fn read_lookup(
        target: FixturePrincipal,
        code: u32,
        interface: &str,
        mut reader: Reader<'_>,
    ) -> Option<(String, bool)> {
        if !matches!(target, FixturePrincipal::ServiceManager)
            || !matches!(code, 1 | 2)
            || interface != SERVICE_MANAGER_DESCRIPTOR
        {
            return None;
        }
        Some((
            shown(reader.string().ok()?, service_name),
            reader.is_empty(),
        ))
    }

    #[cfg(test)]
    pub(super) fn lookup(target: FixturePrincipal, code: u32, bytes: &[u8]) -> Option<String> {
        let mut reader = Reader::new(bytes);
        let interface = reader.descriptor().ok()?;
        Self::read_lookup(target, code, &interface, reader).map(|(name, _)| name)
    }

    pub(super) fn absent(&self, sender: FixturePrincipal, name: String) {
        let key = (sender.name(), name);
        if let Ok(mut totals) = self.0.lock() {
            totals.incomplete |= !increment(&mut totals.absent, key);
        }
    }
}

impl Drop for TransactionCount {
    fn drop(&mut self) {
        if !self.0.get_mut().is_ok_and(|totals| totals.stderr) {
            return;
        }
        // report owns the lock until it returns. Keep the capacity marker
        // best-effort, but never retry a pipe whose reader is gone.
        let result = self.report(io::stderr().lock());
        if let Err(e) = result
            && e.kind() != io::ErrorKind::BrokenPipe
        {
            let _ = writeln!(io::stderr(), "binder-count incomplete: {e}");
        }
    }
}

impl TransactionCount {
    pub(super) fn report(&mut self, mut output: impl Write) -> io::Result<()> {
        let totals = self
            .0
            .get_mut()
            .map_err(|_| io::Error::other("binder-count interrupted"))?;
        if totals.incomplete {
            return Err(io::Error::other("binder-count capacity exceeded"));
        }
        for ((sender, target, interface, code, one_way), n) in &totals.calls {
            writeln!(
                output,
                "binder-count sender={sender} target={target} interface={interface} code={code} oneway={} n={n}",
                u8::from(*one_way)
            )?;
        }
        for ((sender, name), n) in &totals.absent {
            writeln!(output, "binder-absent sender={sender} name={name} n={n}")?;
        }
        writeln!(
            output,
            "binder-count-end keys={} absent={}",
            totals.calls.len(),
            totals.absent.len()
        )
    }
}

fn shown(name: String, allowed: fn(&str) -> bool) -> String {
    if allowed(&name) {
        name
    } else {
        "<other>".to_owned()
    }
}

// Platform AIDL descriptors only; an app's own interfaces stay unnamed.
fn platform_interface(name: &str) -> bool {
    (name.starts_with("android.") || name.starts_with("com.android."))
        && name.len() <= 128
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'$'))
}

// Service Manager names such as `activity`, `media.audio_policy` or
// `android.hardware.health.IHealth/default`.
fn service_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 96
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'/'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subsystems::android::binder::wire::Writer;

    fn token(descriptor: &str) -> Vec<u8> {
        let mut w = Writer::default();
        w.interface(descriptor).string("x");
        w.bytes
    }

    #[test]
    fn counts_by_descriptor_and_hides_foreign_interfaces() {
        let count = TransactionCount(Mutex::default());
        let app = FixturePrincipal::ActivityProbe;
        let system = FixturePrincipal::SystemServer;
        for _ in 0..3 {
            count.call(
                system,
                app,
                &token("android.app.IApplicationThread"),
                7,
                true,
            );
        }
        count.call(app, system, &token("org.example.Secret"), 1, false);
        count.call(app, system, &[1, 2, 3], 1598968902, false);
        let totals = count.0.lock().unwrap();
        let get = |i: &str, c| totals.calls[&(system.name(), app.name(), i.to_owned(), c, true)];
        assert_eq!(get("android.app.IApplicationThread", 7), 3);
        assert!(totals.calls.contains_key(&(
            app.name(),
            system.name(),
            "<other>".to_owned(),
            1,
            false
        )));
        assert!(totals.calls.contains_key(&(
            app.name(),
            system.name(),
            "-".to_owned(),
            1598968902,
            false
        )));
    }

    #[test]
    fn lookup_reads_only_service_manager_requests() {
        let manager = FixturePrincipal::ServiceManager;
        let request = |name: &str| {
            let mut w = Writer::default();
            w.interface("android.os.IServiceManager").string(name);
            w.bytes
        };
        assert_eq!(
            TransactionCount::lookup(manager, 1, &request("activity")).as_deref(),
            Some("activity")
        );
        assert_eq!(
            TransactionCount::lookup(manager, 2, &request("a b")).as_deref(),
            Some("<other>")
        );
        assert!(TransactionCount::lookup(manager, 3, &request("activity")).is_none());
        assert!(
            TransactionCount::lookup(FixturePrincipal::SystemServer, 1, &request("activity"))
                .is_none()
        );
    }

    #[test]
    fn key_space_is_bounded() {
        let count = TransactionCount(Mutex::default());
        let app = FixturePrincipal::ActivityProbe;
        for code in 0..(MAX_KEYS as u32 + 10) {
            count.call(app, app, &[], code, false);
        }
        assert_eq!(count.0.lock().unwrap().calls.len(), MAX_KEYS);
        let mut count = count;
        let mut bytes = Vec::new();
        assert!(count.report(&mut bytes).is_err());
        assert!(bytes.is_empty());
    }
}
