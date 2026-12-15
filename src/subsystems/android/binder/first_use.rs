//! Optional fixture-only observations. Registration is an offer, lookup
//! is interest, and dispatch is use. None grants a handle or authorizes IPC.
use super::{FixturePrincipal, Parcel, wire::Reader};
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

pub(super) struct Offer(u64, String);

impl FirstUse {
    pub(super) fn enabled() -> Option<Box<Self>> {
        (std::env::var_os("AETHER_TEST_FIRST_USE").as_deref() == Some("1".as_ref())).then(|| {
            Box::new(Self {
                origin: Instant::now(),
                observed: Mutex::default(),
            })
        })
    }

    // Decode only the service name and object identity before parcel translation.
    // No token, key, address or argument from an application call is logged.
    pub(super) fn offer(target: FixturePrincipal, code: u32, parcel: &Parcel) -> Option<Offer> {
        if !matches!(target, FixturePrincipal::ServiceManager) || code != 3 {
            return None;
        }
        let mut reader = Reader::with_objects(&parcel.bytes, &parcel.offsets);
        reader.interface("android.os.IServiceManager").ok()?;
        let name = reader.string().ok()?;
        if name.is_empty()
            || name.len() > 127
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b))
        {
            return None;
        }
        let offset = usize::try_from(reader.position()).ok()?;
        if parcel.offsets.first().copied() != Some(reader.position())
            || reader.i32().ok()? as u32 != 0x7362_2a85
        {
            return None;
        }
        let binder =
            u64::from_le_bytes(parcel.bytes.get(offset + 8..offset + 16)?.try_into().ok()?);
        (binder != 0).then_some(Offer(binder, name))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subsystems::android::binder::wire::Writer;

    #[test]
    fn only_manager_registration_with_listed_local_object_is_an_offer() {
        let mut writer = Writer::default();
        writer
            .interface("android.os.IServiceManager")
            .string("activity_task");
        let offset = writer.bytes.len() as u64;
        let mut bytes = writer.bytes;
        bytes.extend(0x7362_2a85u32.to_le_bytes());
        bytes.extend([0; 4]);
        bytes.extend(27u64.to_le_bytes());
        bytes.extend([0; 8]);
        let mut parcel = Parcel::new(bytes, vec![offset]);
        let manager = FixturePrincipal::ServiceManager;
        assert!(
            matches!(FirstUse::offer(manager,3,&parcel),Some(Offer(27,name)) if name=="activity_task")
        );
        assert!(FirstUse::offer(manager, 2, &parcel).is_none());
        assert!(FirstUse::offer(FixturePrincipal::Shell, 3, &parcel).is_none());
        parcel.offsets.clear();
        assert!(FirstUse::offer(manager, 3, &parcel).is_none());
    }
}
