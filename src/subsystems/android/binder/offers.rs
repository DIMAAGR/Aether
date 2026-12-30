//! One session-local wakeup for the package consumer. A queued registration
//! is only a scheduling hint. The consumer must acquire both actual proxies.
#[cfg(feature = "keystore")]
use crate::core::constants::units::NANOS_PER_SECOND;
use crate::core::constants::environment as env_keys;
use crate::core::constants::android::binder::TYPE_BINDER;
use crate::core::constants::android::interfaces::SERVICE_MANAGER_DESCRIPTOR;
use super::{FixturePrincipal, Parcel, parcel::Endpoint, wire::Reader};
use std::{io::Write, os::unix::net::UnixStream, sync::Mutex};

pub(super) struct Offer {
    pub(super) owner: (u32, FixturePrincipal),
    pub(super) binder: u64,
    pub(super) name: String,
}

impl Offer {
    // Decode only the service name and object identity before parcel translation.
    // No token, key, address or argument from an application call is logged.
    #[cfg(test)]
    pub(super) fn decode(
        sender: &Endpoint,
        target: FixturePrincipal,
        code: u32,
        parcel: &Parcel,
    ) -> Option<Offer> {
        Self::decode_at(sender, target, code, parcel).map(|(offer, _)| offer)
    }

    /// Return the validated offset too. For a forwarded compositor object
    /// the handle we need is at the reader's position, not necessarily the
    /// first offset. Transfer rewrites the object in place.
    pub(super) fn decode_at(
        sender: &Endpoint,
        target: FixturePrincipal,
        code: u32,
        parcel: &Parcel,
    ) -> Option<(Offer, usize)> {
        if !matches!(target, FixturePrincipal::ServiceManager) || code != 3 {
            return None;
        }
        let mut reader = Reader::with_objects(&parcel.bytes, &parcel.offsets);
        reader.interface(SERVICE_MANAGER_DESCRIPTOR).ok()?;
        let name = reader.string().ok()?;
        if name.is_empty()
            || name.len() > 127
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b))
        {
            return None;
        }
        let position = reader.position();
        let offset = usize::try_from(position).ok()?;
        // Only the hosted window publisher forwards a compositor object.
        // Resolve it before translation without keeping a reference in the trace.
        if matches!(sender.principal, FixturePrincipal::HostedActivity(_)) && name == "window" {
            let object = sender.object(reader.handle().ok()?).ok()?;
            let owner = object.owner.upgrade()?;
            return matches!(owner.principal, FixturePrincipal::SurfaceFlinger).then_some((
                Offer {
                    owner: (owner.pid, owner.principal),
                    binder: object.node.binder,
                    name,
                },
                offset,
            ));
        }
        if parcel.offsets.first().copied() != Some(position)
            || reader.i32().ok()? as u32 != TYPE_BINDER
        {
            return None;
        }
        let binder =
            u64::from_le_bytes(parcel.bytes.get(offset + 8..offset + 16)?.try_into().ok()?);
        (binder != 0).then_some((
            Offer {
                owner: (sender.pid, sender.principal),
                binder,
                name,
            },
            offset,
        ))
    }
}

pub(super) struct PackageOffers {
    sender: Option<UnixStream>,
    package: Option<(u32, Option<i64>)>,
    activity: Option<(u32, Option<i64>)>,
    trace: bool,
}

fn sample(enabled: bool) -> Option<i64> {
    #[cfg(feature = "keystore")]
    if enabled {
        use crate::platforms::process::{Clock, clock_time};
        let (s, ns) = clock_time(Clock::UptimeRaw).ok()?;
        return s.checked_mul(NANOS_PER_SECOND as i64)?.checked_add(ns);
    }
    let _ = enabled;
    None
}

impl PackageOffers {
    pub(super) fn new(sender: UnixStream) -> Mutex<Self> {
        Mutex::new(Self {
            sender: Some(sender),
            package: None,
            activity: None,
            trace: std::env::var_os(env_keys::TEST_ACTIVATION_TRACE).as_deref()
                == Some("1".as_ref()),
        })
    }

    pub(super) fn observe(&mut self, pid: u32, name: &str) {
        if self.sender.is_none() || pid == 0 {
            return;
        }
        match name {
            "package" => self.package = Some((pid, sample(self.trace))),
            "activity" => self.activity = Some((pid, sample(self.trace))),
            _ => return,
        }
        if let (Some((p, package)), Some((a, activity))) = (self.package, self.activity)
            && p == a
            && let Some(mut sender) = self.sender.take()
        {
            // The receiver may already have cancelled. Never alter the result
            // of a posted Binder transaction or retry a consumed notification.
            let signal = sample(self.trace);
            let sent = sender.write_all(&[1]).is_ok();
            drop(sender);
            if sent && let (Some(p), Some(a), Some(s)) = (package, activity, signal) {
                let _ = writeln!(std::io::stderr().lock(), "package-offers-ns {p} {a} {s}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subsystems::android::binder::wire::Writer;

    #[test]
    fn both_offers_same_owner_once_or_cancelled() {
        use std::io::Read;
        for (a, b) in [("activity", "package"), ("package", "activity")] {
            let (tx, mut rx) = UnixStream::pair().unwrap();
            rx.set_nonblocking(true).unwrap();
            let offers = PackageOffers::new(tx);
            let mut gate = offers.lock().unwrap();
            for (pid, name) in [(0, b), (7, a), (7, a), (7, "activity_task"), (8, b)] {
                gate.observe(pid, name);
                assert_eq!(
                    rx.read(&mut [0]).unwrap_err().kind(),
                    std::io::ErrorKind::WouldBlock
                );
            }
            gate.observe(7, b);
            gate.observe(7, a);
            let mut result = Vec::new();
            rx.read_to_end(&mut result).unwrap();
            assert_eq!(result, [1]);
        }
        let (tx, rx) = UnixStream::pair().unwrap();
        drop(rx);
        let offers = PackageOffers::new(tx);
        let mut gate = offers.lock().unwrap();
        gate.observe(1, "package");
        gate.observe(1, "activity");
        assert!(gate.sender.is_none());
    }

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
        let sender = Endpoint::new(31, FixturePrincipal::SystemServer, None);
        let manager = FixturePrincipal::ServiceManager;
        assert!(
            matches!(Offer::decode(&sender, manager,3,&parcel),Some(Offer{binder:27,name,owner:(31,FixturePrincipal::SystemServer)}) if name=="activity_task")
        );
        assert!(Offer::decode(&sender, manager, 2, &parcel).is_none());
        assert!(Offer::decode(&sender, FixturePrincipal::Shell, 3, &parcel).is_none());
        parcel.offsets.clear();
        assert!(Offer::decode(&sender, manager, 3, &parcel).is_none());
    }
}
