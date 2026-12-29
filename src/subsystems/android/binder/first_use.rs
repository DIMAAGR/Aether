//! Optional session observations. Registration is an offer, lookup
//! is interest, and dispatch is use. None grants a handle or authorizes IPC.
use super::{FixturePrincipal, Parcel, offers::Offer, wire::Reader};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{self, Write},
    sync::Mutex,
    sync::OnceLock,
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
}

impl FirstUse {
    pub(super) fn enabled() -> Option<Box<Self>> {
        (std::env::var_os("AETHER_TEST_FIRST_USE").as_deref() == Some("1".as_ref()))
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
            eprintln!("{args}");
        }
    }

    pub(super) fn finish(&mut self) -> io::Result<Option<File>> {
        if let Some(error) = self.failure.take() {
            return Err(error);
        }
        Ok(self.output.take())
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
        reader.interface("android.os.IServiceManager").ok()?;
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
            "android.service.gatekeeper.IGateKeeperService" => Some("gatekeeper"),
            "android.system.keystore2.IKeystoreService/default" => Some("keystore"),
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

    pub(super) fn dispatched(
        &self,
        sender: (u32, FixturePrincipal),
        target: (u32, FixturePrincipal),
        binder: u64,
        code: u32,
        offer: Option<Offer>,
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
        } else if let Some(Offer {
            owner: (pid, principal),
            binder: id,
            name,
        }) = offer
        {
            let publisher = (pid, principal.name());
            if state.offered.len() < 1024 {
                let now = self.origin.elapsed().as_micros();
                self.emit(format_args!("binder-offer us={now} pid={pid} name={name}"));
                // An unseen node cannot have first-use entries. Only
                // replacement starts another generation at the same key.
                if state.offered.insert((publisher, id), (name, now)).is_some() {
                    state
                        .used
                        .retain(|&(_, owner, node, _)| (owner, node) != (publisher, id));
                }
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
