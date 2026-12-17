//! Optional fixture-only observations. Registration is an offer, lookup
//! is interest, and dispatch is use. None grants a handle or authorizes IPC.
use super::{FixturePrincipal, Parcel, offers::Offer, wire::Reader};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Mutex,
    time::Instant,
};

pub(super) struct FirstUse {
    origin: Instant,
    observed: Mutex<Observed>,
}

#[derive(Default)]
struct Observed {
    offered: BTreeMap<(u32, u64), (String, u128)>,
    lookups: BTreeSet<(u32, u32, &'static str)>,
    used: BTreeSet<(u32, u32, u64, u32)>,
}

impl FirstUse {
    pub(super) fn enabled() -> Option<Box<Self>> {
        (std::env::var_os("AETHER_TEST_FIRST_USE").as_deref() == Some("1".as_ref())).then(|| {
            Box::new(Self {
                origin: Instant::now(),
                observed: Mutex::default(),
            })
        })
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
        match name.as_str() {
            "android.service.gatekeeper.IGateKeeperService" => Some("gatekeeper"),
            "android.system.keystore2.IKeystoreService/default" => Some("keystore"),
            "package" => Some("package"),
            "activity" => Some("activity"),
            "window" => Some("window"),
            "inputflinger" => Some("inputflinger"),
            "SurfaceFlinger" => Some("SurfaceFlinger"),
            "vold" => Some("vold"),
            "netd" => Some("netd"),
            _ => None,
        }
    }

    pub(super) fn dispatched(
        &self,
        sender: (u32, FixturePrincipal),
        target: u32,
        binder: u64,
        code: u32,
        offer: Option<Offer>,
        lookup: Option<&'static str>,
    ) {
        let Ok(mut state) = self.observed.lock() else {
            return;
        };
        let now = self.origin.elapsed().as_micros();
        let (pid, role) = sender;
        if let Some(name) = lookup {
            if state.lookups.len() < 1024 && state.lookups.insert((pid, code, name)) {
                eprintln!(
                    "binder-interest us={now} pid={pid} role={} name={name} code={code}",
                    role.name()
                );
            }
        } else if let Some(Offer(id, name)) = offer {
            if state.offered.len() < 1024 {
                eprintln!("binder-offer us={now} pid={pid} name={name}");
                state.offered.insert((pid, id), (name, now));
                state
                    .used
                    .retain(|&(_, owner, node, _)| (owner, node) != (pid, id));
            }
        } else if state.offered.contains_key(&(target, binder))
            && state.used.len() < 8192
            && state.used.insert((pid, target, binder, code))
        {
            let (name, start) = &state.offered[&(target, binder)];
            eprintln!(
                "binder-first us={now} pid={pid} role={} name={name} code={code} since_offer_us={}",
                role.name(),
                now - start
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subsystems::android::binder::wire::Writer;

    #[test]
    fn manager_interest_is_bounded_and_never_an_offer_or_a_grant() {
        let manager = FixturePrincipal::ServiceManager;
        let request = |name| {
            let mut w = Writer::default();
            w.interface("android.os.IServiceManager").string(name);
            Parcel::new(w.bytes, vec![])
        };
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
