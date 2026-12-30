//! Optional session observations. Registration is an offer, lookup
//! is interest, and dispatch is use. None grants a handle or authorizes IPC.
use crate::core::constants::android::interfaces as descriptors;
use crate::core::constants::environment as env_keys;
use crate::core::constants::android::interfaces::SERVICE_MANAGER_DESCRIPTOR;
use super::{FixturePrincipal, Parcel, offers::Offer, parcel::Object, wire::Reader};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{self, Write},
    sync::OnceLock,
    sync::{Mutex, Weak},
    time::Instant,
};

pub(super) struct FirstUse {
    output: Option<File>,
    failure: OnceLock<io::Error>,
    origin: Instant,
    observed: Mutex<Observed>,
}

// Native endpoints can share the supervisor PID and reuse local node numbers.
type Peer = (u32, &'static str);

#[derive(Default)]
struct Observed {
    offered: BTreeMap<(Peer, u64), (String, u128)>,
    lookups: BTreeSet<(Peer, u32, &'static str)>,
    used: BTreeSet<(Peer, Peer, u64, u32)>,
    // Ordinal within this output, including aliases and repeated offers.
    receipts: Vec<(u32, String, Option<Weak<Object>>)>,
    omitted: bool,
    // Counts actual lines, including re-offers beyond receipt capacity.
    offers: u64,
}

impl FirstUse {
    pub(super) fn enabled() -> Option<Box<Self>> {
        (std::env::var_os(env_keys::TEST_FIRST_USE).as_deref() == Some("1".as_ref()))
            .then(|| Self::new(None))
    }

    pub(super) fn new(output: Option<File>) -> Box<Self> {
        Box::new(Self {
            origin: Instant::now(),
            observed: Mutex::default(),
            output,
            failure: OnceLock::new(),
        })
    }

    // The observation mutex orders these lines. An I/O error invalidates the
    // report after join, never the call that happened to produce this line.
    fn emit(&self, args: std::fmt::Arguments<'_>) {
        if let Some(mut file) = self.output.as_ref() {
            if self.failure.get().is_none()
                && let Err(e) = writeln!(file, "{args}")
            {
                let _ = self.failure.set(e);
            }
        } else {
            // Preview has no report file. A closed reader must not poison
            // the observation mutex or unwind the broker's dispatch.
            let _ = writeln!(io::stderr(), "{args}");
        }
    }

    pub(super) fn tracks_releases(&self) -> bool {
        self.output.is_some() && self.failure.get().is_none()
    }

    /// Called after the last broker worker has joined. Zero is conclusive:
    /// a Weak cannot bring the node back. The timestamp bounds the time
    /// of disappearance, not the time of a ServiceManager reply or unlink.
    fn report_releases(&self) {
        let Ok(mut state) = self.observed.lock() else {
            self.emit(format_args!("binder-release-incomplete reason=interrupted"));
            let _ = self.failure.set(io::Error::other("interrupted offer observation"));
            return;
        };
        let mut confirmed = 0;
        let mut partial = state.omitted;
        for (index, (pid, name, witness)) in state.receipts.drain(..).enumerate() {
            if witness.is_some_and(|node| node.strong_count() == 0) {
                let now = self.origin.elapsed().as_micros();
                confirmed += 1;
                let ordinal = index + 1;
                self.emit(format_args!(
                    "binder-release us={now} pid={pid} name={name} offer={ordinal} proof=unreferenced"
                ));
            } else {
                partial = true;
            }
        }
        if partial {
            let now = self.origin.elapsed().as_micros();
            self.emit(format_args!(
                "binder-release-incomplete us={now} reason=unconfirmed"
            ));
        }
        // Seal before handing the sink to transaction totals. This is a
        // boundary, not a timed event. emit suppresses it after any I/O error.
        self.emit(format_args!(
            "binder-release-end offers={} confirmed={confirmed}",
            state.offers
        ));
    }

    pub(super) fn finish(&mut self) -> io::Result<Option<File>> {
        if self.output.is_some() {
            self.report_releases();
        }
        // Consume the destination even on error. Retrying after a short
        // write must never append a successful terminal record.
        let output = self.output.take();
        if let Some(error) = self.failure.take() {
            return Err(error);
        }
        Ok(output)
    }

    // Android 15 IServiceManager getService/checkService. Keep arbitrary
    // package strings and parcel contents out of the observation channel.
    pub(super) fn lookup(
        target: FixturePrincipal,
        code: u32,
        parcel: &Parcel,
    ) -> Option<&'static str> {
        if !matches!(target, FixturePrincipal::ServiceManager)
            || !matches!(code, 1 | 2)
            || !parcel.offsets.is_empty()
            || parcel.bytes.len() > 512
        {
            return None;
        }
        let mut reader = Reader::new(&parcel.bytes);
        reader.interface(SERVICE_MANAGER_DESCRIPTOR).ok()?;
        let name = reader.string().ok()?;
        if !reader.is_empty() {
            return None;
        }
        Self::listed(&name)
    }

    /// Counted lookups can include extensions. Never expose a dynamic name
    /// or relax the first-use shape just because the counter decoded it.
    pub(super) fn interest(parcel: &Parcel, name: &str, complete: bool) -> Option<&'static str> {
        if !complete || !parcel.offsets.is_empty() || parcel.bytes.len() > 512 {
            return None;
        }
        Self::listed(name)
    }

    fn listed(name: &str) -> Option<&'static str> {
        match name {
            descriptors::GATEKEEPER => Some("gatekeeper"),
            descriptors::KEYSTORE_SERVICE => Some("keystore"),
            "package" => Some("package"),
            "activity" => Some("activity"),
            "window" => Some("window"),
            "activity_task" => Some("activity_task"),
            "display" => Some("display"),
            "accessibility" => Some("accessibility"),
            "content" => Some("content"),
            "input" => Some("input"),
            "input_method" => Some("input_method"),
            "connectivity" => Some("connectivity"),
            "network_management" => Some("network_management"),
            "user" => Some("user"),
            "voiceinteraction" => Some("voiceinteraction"),
            "audio" => Some("audio"),
            "appops" => Some("appops"),
            "vibrator_manager" => Some("vibrator_manager"),
            "clipboard" => Some("clipboard"),
            "font" => Some("font"),
            "location" => Some("location"),
            "notification" => Some("notification"),
            "power" => Some("power"),
            "dropbox" => Some("dropbox"),
            "serial" => Some("serial"),
            "uimode" => Some("uimode"),
            "search" => Some("search"),
            "slice" => Some("slice"),
            "usagestats" => Some("usagestats"),
            "inputflinger" => Some("inputflinger"),
            "SurfaceFlingerAIDL" => Some("SurfaceFlingerAIDL"),
            "SurfaceFlinger" => Some("SurfaceFlinger"),
            "vold" => Some("vold"),
            "netd" => Some("netd"),
            _ => None,
        }
    }

    // Existing synthetic dispatches carry no parcel and cannot establish
    // an object lifetime. They still exercise the same observation path.
    #[cfg(test)]
    pub(super) fn dispatched(
        &self,
        sender: (u32, FixturePrincipal),
        target: (u32, FixturePrincipal),
        binder: u64,
        code: u32,
        offer: Option<Offer>,
        lookup: Option<&'static str>,
    ) {
        self.delivered(
            sender,
            target,
            binder,
            code,
            offer.map(|item| (item, None)),
            lookup,
        )
    }

    pub(super) fn delivered(
        &self,
        sender: (u32, FixturePrincipal),
        target: (u32, FixturePrincipal),
        binder: u64,
        code: u32,
        offer: Option<(Offer, Option<Weak<Object>>)>,
        lookup: Option<&'static str>,
    ) {
        let Ok(mut state) = self.observed.lock() else {
            return;
        };
        // Duplicate lookups and dispatches do not produce a line. Read
        // the clock only on emission, still ordered by the same mutex.
        let (pid, role) = sender;
        let consumer = (pid, role.name());
        if let Some(name) = lookup {
            if state.lookups.len() < 1024 && state.lookups.insert((consumer, code, name)) {
                let now = self.origin.elapsed().as_micros();
                self.emit(format_args!(
                    "binder-interest us={now} pid={pid} role={} name={name} code={code}",
                    consumer.1
                ));
            }
        } else if let Some((
            Offer {
                owner: (pid, principal),
                binder: id,
                name,
            },
            witness,
        )) = offer
        {
            let publisher = (pid, principal.name());
            if state.offered.len() < 1024 {
                let now = self.origin.elapsed().as_micros();
                self.emit(format_args!("binder-offer us={now} pid={pid} name={name}"));
                if self.tracks_releases() {
                    let Some(total) = state.offers.checked_add(1) else {
                        let _ = self.failure.set(io::Error::other("offer counter overflow"));
                        return;
                    };
                    state.offers = total;
                    if state.receipts.len() < 1024 {
                        state.receipts.push((pid, name.clone(), witness));
                    } else {
                        state.omitted = true;
                    }
                }
                // An unseen node cannot have first-use entries. Only
                // replacement starts another generation at the same key.
                if state.offered.insert((publisher, id), (name, now)).is_some() {
                    state
                        .used
                        .retain(|&(_, owner, node, _)| (owner, node) != (publisher, id));
                }
            } else if self.tracks_releases() {
                state.omitted = true;
            }
        } else {
            let target = (target.0, target.1.name());
            let Observed { offered, used, .. } = &mut *state;
            let Some((name, start)) = offered.get(&(target, binder)) else {
                return;
            };
            if used.len() >= 8192 || !used.insert((consumer, target, binder, code)) {
                return;
            }
            let now = self.origin.elapsed().as_micros();
            self.emit(format_args!(
                "binder-first us={now} pid={pid} role={} name={name} code={code} since_offer_us={}",
                consumer.1,
                now - start
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subsystems::android::binder::wire::Writer;

    #[test]
    fn shared_pid_and_node_keep_first_use_per_owner_and_consumer() {
        use FixturePrincipal::*;
        let activity = (
            32,
            HostedActivity(crate::android::visual_fixture::VisualFixture::Counter.app()),
        );
        let display = (32, SurfaceFlinger);
        let manager = (33, ServiceManager);
        let trace = FirstUse::new(None);
        let offer = |owner, name: &str| {
            trace.dispatched(
                activity,
                manager,
                0,
                3,
                Some(Offer {
                    owner,
                    binder: 1,
                    name: name.into(),
                }),
                None,
            )
        };
        offer(activity, "activity");
        offer(display, "window");
        for sender in [activity, display, activity] {
            trace.dispatched(sender, manager, 0, 2, None, Some("window"));
            for target in [activity, display] {
                trace.dispatched(sender, target, 1, 7, None, None);
            }
        }
        {
            let state = trace.observed.lock().unwrap();
            assert_eq!(state.lookups.len(), 2);
            assert_eq!(state.used.len(), 4);
            assert_eq!(state.offered[&((32, activity.1.name()), 1)].0, "activity");
            assert_eq!(state.offered[&((32, display.1.name()), 1)].0, "window");
        }
        offer(display, "window");
        let state = trace.observed.lock().unwrap();
        assert_eq!(state.used.len(), 2);
        assert!(
            state
                .used
                .iter()
                .all(|(_, owner, _, _)| owner.1 == activity.1.name())
        );
    }

    #[test]
    fn manager_interest_is_bounded_and_never_an_offer_or_a_grant() {
        let manager = FixturePrincipal::ServiceManager;
        let request = |name| {
            let mut w = Writer::default();
            w.interface("android.os.IServiceManager").string(name);
            Parcel::new(w.bytes, vec![])
        };
        for name in [
            "audio",
            "appops",
            "vibrator_manager",
            "clipboard",
            "font",
            "location",
            "notification",
            "power",
            "dropbox",
            "serial",
            "uimode",
            "search",
            "slice",
            "usagestats",
        ] {
            for code in [1, 2] {
                assert_eq!(FirstUse::lookup(manager, code, &request(name)), Some(name));
            }
        }
        assert!(FirstUse::lookup(manager, 1, &request("audio.private")).is_none());
        let mut parcel = request("android.service.gatekeeper.IGateKeeperService");
        for code in [1, 2] {
            assert_eq!(FirstUse::lookup(manager, code, &parcel), Some("gatekeeper"));
        }
        assert!(FirstUse::lookup(manager, 3, &parcel).is_none());
        assert!(FirstUse::lookup(FixturePrincipal::SystemServer, 2, &parcel).is_none());
        assert!(FirstUse::lookup(manager, 1, &request("unlisted")).is_none());
        parcel.offsets.push(0);
        assert!(FirstUse::lookup(manager, 1, &parcel).is_none());
        parcel.offsets.clear();
        parcel.bytes.push(0);
        assert!(FirstUse::lookup(manager, 1, &parcel).is_none());
    }
}
