//! Optional fixture-only observations. Registration is an offer, lookup
//! is interest, and dispatch is use. None grants a handle or authorizes IPC.
use super::{FixturePrincipal, offers::Offer};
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

    pub(super) fn dispatched(
        &self,
        sender: (u32, FixturePrincipal),
        target: u32,
        binder: u64,
        code: u32,
        offer: Option<Offer>,
    ) {
        let Ok(mut state) = self.observed.lock() else {
            return;
        };
        let now = self.origin.elapsed().as_micros();
        let (pid, role) = sender;
        if let Some(Offer(id, name)) = offer {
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
