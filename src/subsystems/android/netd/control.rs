//! Private fixed-size operations on the netd participant of one Binder domain.
//! The endpoint serving netd owns the only durable strong reference. No guest
//! path, PID, descriptor or UID can select a domain or identify the caller.
use super::FixturePrincipal;
use crate::subsystems::guest_abi::network::ip_available;
use std::{
    collections::BTreeMap,
    io,
    sync::{Arc, Mutex, OnceLock, Weak},
};

#[derive(Default)]
pub(crate) struct Control(Mutex<Registry>);

#[derive(Default)]
struct Registry {
    generation: u64,
    owner: Weak<Mutex<Lease>>,
}

// Android 15 netd.h, CONFIGURATION_MAP_SIZE == 2. The initial profile
// supports default rules. The two isolated accounting sets have no writers
// in the no-IP profile. A live data path would also require draining writers.
#[derive(Default)]
struct Lease {
    writer: Weak<()>,
    uid_rules: Option<u32>,
    active_stats: Option<u32>,
    owners: BTreeMap<u32, u32>,
    permissions: BTreeMap<u32, u8>,
    // Only live, tagged IP grants. No guest operation can mint a grant by
    // writing an arbitrary UID/cookie. Unix sockets never enter this index.
    tags: BTreeMap<u64, Weak<SocketTag>>,
    data_saver: Option<bool>,
    foreground: BTreeMap<u32, ()>,
}

// The tag lives with the open socket description. Its weak index owns
// neither a descriptor nor bytes of traffic. Only the host test creates
// such descriptions until the network profile admits IP grants.
struct SocketTag {
    _socket: std::os::fd::OwnedFd,
    uid: u32,
    tag: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Request {
    Activate,
    Open,
    Rules(u64),
    Stats(u64),
    SetRules(u64, u32),
    SelectStats(u64, u32),
    FirstOwner(u64),
    NextOwner(u64, u32),
    Owner(u64, u32),
    RemoveOwner(u64, u32),
    SetOwner(u64, u32, u32),
    FirstApp(u64),
    NextApp(u64, u32),
    Permission(u64, u32),
    RemovePermission(u64, u32),
    SetPermission(u64, u32, u8),
    FirstCookie(u64),
    NextCookie(u64, u64),
    CookieTag(u64, u64),
    DataSaver(u64),
    SetDataSaver(u64, u8),
    FirstForeground(u64),
    NextForeground(u64, u32),
    Foreground(u64, u32),
    MarkForeground(u64, u32),
    ClearForeground(u64, u32),
}

pub(crate) const OWNER_LIMIT: usize = 4000;
pub(crate) const COOKIE_LIMIT: u32 = 10000;
pub(crate) const OBJECT_COUNT: u32 = 12;
pub(crate) const FRAME: usize = 17;

impl Request {
    pub(crate) fn encode(self) -> [u8; FRAME] {
        let (op, generation, value) = match self {
            Self::Activate => (1, 0, 0),
            Self::Open => (2, 0, 0),
            Self::Rules(g) => (3, g, 0),
            Self::Stats(g) => (4, g, 0),
            Self::SetRules(g, v) => (5, g, v),
            Self::SelectStats(g, v) => (6, g, v),
            Self::FirstOwner(g) => (7, g, 0),
            Self::NextOwner(g, uid) => (8, g, uid),
            Self::Owner(g, uid) => (9, g, uid),
            Self::RemoveOwner(g, uid) => (10, g, uid),
            Self::SetOwner(g, uid, _) => (11, g, uid),
            Self::FirstApp(g) => (12, g, 0),
            Self::NextApp(g, id) => (13, g, id),
            Self::Permission(g, id) => (14, g, id),
            Self::RemovePermission(g, id) => (15, g, id),
            Self::SetPermission(g, id, _) => (16, g, id),
            Self::DataSaver(g) => (20, g, 0),
            Self::SetDataSaver(g, flag) => (21, g, u32::from(flag)),
            Self::FirstForeground(g) => (22, g, 0),
            Self::NextForeground(g, uid) => (23, g, uid),
            Self::Foreground(g, uid) => (24, g, uid),
            Self::MarkForeground(g, uid) => (25, g, uid),
            Self::ClearForeground(g, uid) => (26, g, uid),
            Self::FirstCookie(g) => (17, g, 0),
            Self::NextCookie(g, id) => (18, g, id as u32),
            Self::CookieTag(g, id) => (19, g, id as u32),
        };
        let mut out = [0; FRAME];
        out[0] = op;
        if let Self::SetOwner(_, _, rules) = self {
            out[13..].copy_from_slice(&rules.to_le_bytes());
        }
        if let Self::SetPermission(_, _, mask) = self {
            out[13] = mask;
        }
        if let Self::NextCookie(_, id) | Self::CookieTag(_, id) = self {
            out[13..].copy_from_slice(&((id >> 32) as u32).to_le_bytes());
        }
        out[1..9].copy_from_slice(&generation.to_le_bytes());
        out[9..13].copy_from_slice(&value.to_le_bytes());
        out
    }

    pub(crate) fn decode(bytes: [u8; FRAME]) -> io::Result<Self> {
        let g = u64::from_le_bytes(bytes[1..9].try_into().unwrap());
        let v = u32::from_le_bytes(bytes[9..13].try_into().unwrap());
        let rules = u32::from_le_bytes(bytes[13..].try_into().unwrap());
        if !matches!(bytes[0], 11 | 16 | 18 | 19) && rules != 0 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        match (bytes[0], g, v) {
            (1, 0, 0) => Ok(Self::Activate),
            (2, 0, 0) => Ok(Self::Open),
            (3, 1.., 0) => Ok(Self::Rules(g)),
            (4, 1.., 0) => Ok(Self::Stats(g)),
            (5, 1.., _) => Ok(Self::SetRules(g, v)),
            (6, 1.., _) => Ok(Self::SelectStats(g, v)),
            (7, 1.., 0) => Ok(Self::FirstOwner(g)),
            (8, 1.., _) => Ok(Self::NextOwner(g, v)),
            (9, 1.., _) => Ok(Self::Owner(g, v)),
            (10, 1.., _) => Ok(Self::RemoveOwner(g, v)),
            (11, 1.., _) => Ok(Self::SetOwner(g, v, rules)),
            (12, 1.., 0) => Ok(Self::FirstApp(g)),
            (13, 1.., _) => Ok(Self::NextApp(g, v)),
            (14, 1.., _) => Ok(Self::Permission(g, v)),
            (15, 1.., _) => Ok(Self::RemovePermission(g, v)),
            (16, 1.., _) if rules <= 255 => Ok(Self::SetPermission(g, v, rules as u8)),
            (20, 1.., 0) => Ok(Self::DataSaver(g)),
            (21, 1.., 0..=255) => Ok(Self::SetDataSaver(g, v as u8)),
            (22, 1.., 0) => Ok(Self::FirstForeground(g)),
            (23, 1.., _) => Ok(Self::NextForeground(g, v)),
            (24, 1.., _) => Ok(Self::Foreground(g, v)),
            (25, 1.., _) => Ok(Self::MarkForeground(g, v)),
            (26, 1.., _) => Ok(Self::ClearForeground(g, v)),
            (17, 1.., 0) => Ok(Self::FirstCookie(g)),
            (18, 1.., _) => Ok(Self::NextCookie(
                g,
                u64::from_le_bytes(bytes[9..].try_into().unwrap()),
            )),
            (19, 1.., _) => Ok(Self::CookieTag(
                g,
                u64::from_le_bytes(bytes[9..].try_into().unwrap()),
            )),
            _ => Err(io::ErrorKind::InvalidInput.into()),
        }
    }
}

#[derive(Default)]
pub(crate) struct Peer {
    service: OnceLock<Arc<Mutex<Lease>>>,
    client: OnceLock<Arc<()>>,
}

fn next_key<K: Copy + Ord + Into<u64>, V>(
    entries: &BTreeMap<K, V>,
    after: Option<K>,
) -> io::Result<u64> {
    let next = match after {
        None => entries.first_key_value(),
        Some(cursor) => {
            // A deleted cursor restarts enumeration. Including it in the
            // range lets us distinguish that case from a live final key.
            let mut suffix = entries.range(cursor..);
            match suffix.next() {
                Some((&key, _)) if key == cursor => suffix.next(),
                _ => entries.first_key_value(),
            }
        }
    };
    next.map(|(&id, _)| id.into())
        .ok_or(io::ErrorKind::NotFound.into())
}

impl Control {
    pub(crate) fn apply(
        &self,
        role: FixturePrincipal,
        peer: &Peer,
        request: Request,
    ) -> io::Result<u64> {
        use io::ErrorKind::*;
        let mut state = self.0.lock().map_err(|_| Other)?;
        if request == Request::Activate {
            if !matches!(role, FixturePrincipal::Netd)
                || peer.service.get().is_some()
                || state.owner.upgrade().is_some()
            {
                return Err(PermissionDenied.into());
            }
            let lease = Arc::new(Mutex::new(Lease::default()));
            state.generation = state
                .generation
                .checked_add(1)
                .filter(|g| *g <= i32::MAX as u64 / u64::from(OBJECT_COUNT))
                .ok_or(Other)?;
            state.owner = Arc::downgrade(&lease);
            peer.service.set(lease).map_err(|_| PermissionDenied)?;
            return Ok(state.generation);
        }
        if !matches!(role, FixturePrincipal::SystemServer) {
            return Err(PermissionDenied.into());
        }
        let lease = state.owner.upgrade().ok_or(NotConnected)?;
        let mut config = lease.lock().map_err(|_| Other)?;
        let generation = state.generation;
        let client = peer.client.get_or_init(Arc::default);
        match config.writer.upgrade() {
            Some(current) if !Arc::ptr_eq(&current, client) => return Err(PermissionDenied.into()),
            Some(_) => {}
            None if request == Request::Open => config.writer = Arc::downgrade(client),
            None => return Err(NotConnected.into()),
        }
        match request {
            Request::Open => Ok(generation),
            Request::FirstForeground(g) if g == generation => next_key(&config.foreground, None),
            Request::NextForeground(g, uid) if g == generation => {
                next_key(&config.foreground, Some(uid))
            }
            Request::Foreground(g, uid) if g == generation => config
                .foreground
                .get(&uid)
                .map(|_| 1)
                .ok_or(NotFound.into()),
            Request::ClearForeground(g, uid) if g == generation => config
                .foreground
                .remove(&uid)
                .map(|_| 0)
                .ok_or(NotFound.into()),
            Request::MarkForeground(g, uid) if g == generation => {
                if uid > i32::MAX as u32 {
                    return Err(InvalidInput.into());
                }
                if config.foreground.len() >= 4000 && !config.foreground.contains_key(&uid) {
                    return Err(StorageFull.into());
                }
                config.foreground.insert(uid, ());
                Ok(0)
            }
            Request::FirstCookie(g) | Request::NextCookie(g, _) if g == generation => {
                // Prune only expired keys encountered by this walk. An
                // enumeration of n live grants should not scan n² entries.
                let after = if let Request::NextCookie(_, id) = request {
                    Some(id)
                } else {
                    None
                };
                let after =
                    after.filter(|id| config.tags.get(id).is_some_and(|s| s.strong_count() != 0));
                loop {
                    let id = next_key(&config.tags, after)?;
                    if config.tags[&id].strong_count() != 0 {
                        break Ok(id);
                    }
                    config.tags.remove(&id);
                }
            }
            Request::CookieTag(g, id) if g == generation => config
                .tags
                .get(&id)
                .and_then(Weak::upgrade)
                .map(|t| u64::from(t.uid) | (u64::from(t.tag) << 32))
                .ok_or(NotFound.into()),
            Request::DataSaver(g) if g == generation => {
                Ok(u64::from(config.data_saver.unwrap_or(false)))
            }
            Request::SetDataSaver(g, flag) if g == generation => {
                // No metered IP enforcement is available in this profile.
                match flag {
                    0 => config.data_saver = Some(false),
                    1 => return Err(Unsupported.into()),
                    _ => return Err(InvalidInput.into()),
                }
                Ok(0)
            }
            Request::Rules(g) if g == generation => Ok(config.uid_rules.unwrap_or_default().into()),
            Request::Stats(g) if g == generation => {
                Ok(config.active_stats.unwrap_or_default().into())
            }
            Request::SetRules(g, rules) if g == generation => {
                if rules != 0 {
                    return Err(Unsupported.into());
                }
                config.uid_rules = Some(rules);
                Ok(0)
            }
            Request::SelectStats(g, set) if g == generation => {
                if set > 1 || ip_available() {
                    return Err(Unsupported.into());
                }
                config.active_stats = Some(set);
                Ok(0)
            }
            Request::FirstOwner(g) if g == generation => next_key(&config.owners, None),
            Request::NextOwner(g, id) if g == generation => next_key(&config.owners, Some(id)),
            Request::FirstApp(g) if g == generation => next_key(&config.permissions, None),
            Request::NextApp(g, id) if g == generation => next_key(&config.permissions, Some(id)),
            Request::Permission(g, id) if g == generation => config
                .permissions
                .get(&id)
                .copied()
                .map(u64::from)
                .ok_or(NotFound.into()),
            Request::RemovePermission(g, id) if g == generation => config
                .permissions
                .remove(&id)
                .map(|_| 0)
                .ok_or(NotFound.into()),
            Request::SetPermission(g, id, mask) if g == generation => {
                // AOSP netd.c get_app_permissions: appId, never the full UID.
                // Missing is distinct from an explicit denial (zero).
                if id >= 100_000 || mask & !(4 | 8) != 0 {
                    return Err(InvalidInput.into());
                }
                if config.permissions.len() >= OWNER_LIMIT && !config.permissions.contains_key(&id)
                {
                    return Err(StorageFull.into());
                }
                config.permissions.insert(id, mask);
                Ok(0)
            }
            Request::Owner(g, uid) if g == generation => config
                .owners
                .get(&uid)
                .copied()
                .map(u64::from)
                .ok_or(NotFound.into()),
            Request::RemoveOwner(g, uid) if g == generation => {
                config.owners.remove(&uid).map(|_| 0).ok_or(NotFound.into())
            }
            Request::SetOwner(g, uid, rules) if g == generation => {
                // netd.h DROP_IF_SET | DROP_IF_UNSET. Only membership of
                // disabled chains. No interface, VPN or metered grants.
                const CHAINS: u32 = 0x7c | 0x1e00;
                if uid > i32::MAX as u32 || rules == 0 {
                    return Err(InvalidInput.into());
                }
                if rules & !CHAINS != 0 {
                    return Err(Unsupported.into());
                }
                if config.owners.len() >= OWNER_LIMIT && !config.owners.contains_key(&uid) {
                    return Err(StorageFull.into());
                }
                config.owners.insert(uid, rules);
                Ok(0)
            }
            _ => Err(NotConnected.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FixturePrincipal::*, Request::*, *};
    use io::ErrorKind::*;

    #[test]
    fn accounting_selection_is_atomic_and_scoped_to_the_netd_generation() {
        let registry = Control::default();
        let owner = Peer::default();
        let client = Peer::default();
        let g = registry.apply(Netd, &owner, Activate).unwrap();
        let run = |r| registry.apply(SystemServer, &client, r);
        assert_eq!(run(Open).unwrap(), g);
        assert_eq!(run(Stats(g)).unwrap(), 0);
        for set in [1, 0, 1] {
            assert_eq!(run(SelectStats(g, set)).unwrap(), 0);
            assert!(registry.apply(Shell, &client, SelectStats(g, 0)).is_err());
            assert!(run(SelectStats(g, 2)).is_err());
            assert!(run(SelectStats(g, u32::MAX)).is_err());
            assert_eq!(run(Stats(g)).unwrap(), u64::from(set));
            assert_eq!(run(Rules(g)).unwrap(), 0);
        }
        drop(owner);
        assert!(run(Stats(g)).is_err());
        let owner = Peer::default();
        let next = registry.apply(Netd, &owner, Activate).unwrap();
        assert_eq!(run(Open).unwrap(), next);
        assert!(run(SelectStats(g, 1)).is_err());
        assert_eq!(run(Stats(next)).unwrap(), 0);
    }

    #[test]
    fn authenticated_lease_is_local_exclusive_and_revoked_on_disconnect() {
        let a = Control::default();
        let b = Control::default();
        let owner = Peer::default();
        let client = Peer::default();
        for role in [SystemServer, Shell, Vold, Installd, Health] {
            assert_eq!(
                a.apply(role, &client, Activate).unwrap_err().kind(),
                PermissionDenied
            );
        }
        let g = a.apply(Netd, &owner, Activate).unwrap();
        assert!(a.apply(Netd, &client, Activate).is_err());
        assert!(b.apply(SystemServer, &client, Open).is_err());
        assert_eq!(a.apply(SystemServer, &client, Open).unwrap(), g);
        for role in [Shell, Vold, Installd, Netd, Health] {
            for req in [
                Open,
                Rules(g),
                Stats(g),
                SetRules(g, 0),
                SelectStats(g, 0),
                SetOwner(g, 1, 8),
                SetPermission(g, 1, 4),
                RemovePermission(g, 1),
            ] {
                assert_eq!(
                    a.apply(role, &client, req).unwrap_err().kind(),
                    PermissionDenied
                );
            }
        }
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    for _ in 0..32 {
                        for req in [SetRules(g, 0), SelectStats(g, 0), Rules(g), Stats(g)] {
                            assert_eq!(a.apply(SystemServer, &client, req).unwrap(), 0);
                        }
                        for req in [SetRules(g, 1), SelectStats(g, 2)] {
                            assert_eq!(
                                a.apply(SystemServer, &client, req).unwrap_err().kind(),
                                Unsupported
                            );
                        }
                    }
                });
            }
        });
        let competing = Peer::default();
        assert_eq!(
            a.apply(SystemServer, &competing, Open).unwrap_err().kind(),
            PermissionDenied
        );
        drop(client);
        assert!(a.apply(SystemServer, &competing, Rules(g)).is_err());
        assert_eq!(a.apply(SystemServer, &competing, Open).unwrap(), g);
        let client = competing;
        drop(owner);
        let owner = Peer::default();
        assert_eq!(
            a.apply(SystemServer, &client, Open).unwrap_err().kind(),
            NotConnected
        );
        let next = a.apply(Netd, &owner, Activate).unwrap();
        assert_ne!(next, g);
        assert_eq!(a.apply(SystemServer, &client, Open).unwrap(), next);
        assert_eq!(
            a.apply(SystemServer, &client, Rules(g)).unwrap_err().kind(),
            NotConnected
        );
        assert_eq!(a.apply(SystemServer, &client, Rules(next)).unwrap(), 0);
    }

    #[test]
    fn owner_membership_is_scoped_bounded_and_clearable() {
        let a = Control::default();
        let owner = Peer::default();
        let client = Peer::default();
        let g = a.apply(Netd, &owner, Activate).unwrap();
        let apply = |r| a.apply(SystemServer, &client, r);
        apply(Open).unwrap();
        assert_eq!(apply(FirstOwner(g)).unwrap_err().kind(), NotFound);
        for uid in 0..OWNER_LIMIT as u32 {
            apply(SetOwner(g, uid, 4)).unwrap();
        }
        assert_eq!(
            apply(SetOwner(g, 100001, 4)).unwrap_err().kind(),
            StorageFull
        );
        assert_eq!(apply(SetOwner(g, 1, 128)).unwrap_err().kind(), Unsupported);
        assert_eq!(apply(SetRules(g, 4)).unwrap_err().kind(), Unsupported);
        assert_eq!(apply(NextOwner(g, 1)).unwrap(), 2);
        apply(SetOwner(g, 1, 8)).unwrap();
        assert_eq!(apply(Owner(g, 1)).unwrap(), 8);
        for uid in 0..OWNER_LIMIT as u32 {
            assert_eq!(apply(FirstOwner(g)).unwrap(), u64::from(uid));
            apply(RemoveOwner(g, uid)).unwrap();
        }
        assert_eq!(apply(RemoveOwner(g, 1)).unwrap_err().kind(), NotFound);
        assert_eq!(apply(FirstOwner(g)).unwrap_err().kind(), NotFound);
    }

    #[test]
    fn app_permissions_distinguish_absence_denial_and_revocation() {
        let service = Peer::default();
        let server = Peer::default();
        let control = Control::default();
        let g = control.apply(Netd, &service, Activate).unwrap();
        let apply = |r| control.apply(SystemServer, &server, r);
        apply(Open).unwrap();
        assert_eq!(apply(Permission(g, 123)).unwrap_err().kind(), NotFound);
        assert!(apply(SetPermission(g, 100123, 4)).is_err());
        assert!(apply(SetPermission(g, 123, 1)).is_err());
        for mask in [0, 8, 12, 4, 0] {
            apply(SetPermission(g, 123, mask)).unwrap();
            assert_eq!(apply(Permission(g, 123)).unwrap(), u64::from(mask));
            assert_eq!(apply(FirstApp(g)).unwrap(), 123);
            assert_eq!(apply(Owner(g, 123)).unwrap_err().kind(), NotFound);
        }
        apply(RemovePermission(g, 123)).unwrap();
        assert_eq!(apply(FirstApp(g)).unwrap_err().kind(), NotFound);
        drop(service);
        assert_eq!(apply(Permission(g, 123)).unwrap_err().kind(), NotConnected);
    }

    #[test]
    fn two_live_environments_keep_same_app_and_uid_independent() {
        let a = Control::default();
        let b = Control::default();
        let (service_a, service_b) = (Peer::default(), Peer::default());
        let (server_a, server_b) = (Peer::default(), Peer::default());
        let ga = a.apply(Netd, &service_a, Activate).unwrap();
        let gb = b.apply(Netd, &service_b, Activate).unwrap();
        assert_eq!(ga, gb);
        let left = |r| a.apply(SystemServer, &server_a, r);
        let right = |r| b.apply(SystemServer, &server_b, r);
        left(Open).unwrap();
        right(Open).unwrap();
        left(SetPermission(ga, 123, 0)).unwrap();
        left(SetOwner(ga, 100123, 8)).unwrap();
        assert_eq!(right(FirstApp(gb)).unwrap_err().kind(), NotFound);
        assert_eq!(right(FirstOwner(gb)).unwrap_err().kind(), NotFound);
        right(SetPermission(gb, 123, 12)).unwrap();
        assert_eq!(left(Permission(ga, 123)).unwrap(), 0);
        drop(service_a);
        assert_eq!(left(Permission(ga, 123)).unwrap_err().kind(), NotConnected);
        assert_eq!(right(Permission(gb, 123)).unwrap(), 12);
    }

    #[test]
    fn cookie_view_tracks_live_open_descriptions_without_holding_sockets() {
        use std::net::UdpSocket;
        let control = Control::default();
        let owner = Peer::default();
        let server = Peer::default();
        let g = control.apply(Netd, &owner, Activate).unwrap();
        let apply = |request| control.apply(SystemServer, &server, request);
        apply(Open).unwrap();
        assert_eq!(apply(FirstCookie(g)).unwrap_err().kind(), NotFound);
        // The host fixture alone owns loopback sockets. Assign one opaque
        // serial per real open description within this service generation.
        let mut serial = g << 32;
        let mut publish = |tag| {
            let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
            let address = socket.local_addr().unwrap();
            let description = Arc::new(SocketTag {
                _socket: socket.into(),
                uid: 2000,
                tag,
            });
            serial += 1;
            owner
                .service
                .get()
                .unwrap()
                .lock()
                .unwrap()
                .tags
                .insert(serial, Arc::downgrade(&description));
            (serial, description, address)
        };
        let (a, first, address) = publish(0x1234);
        let (b, second, _) = publish(0x2345);
        let alias = Arc::clone(&first);
        drop(first);
        assert!(UdpSocket::bind(address).is_err());
        assert_eq!(apply(FirstCookie(g)).unwrap(), a);
        assert_eq!(apply(NextCookie(g, a)).unwrap(), b);
        assert_eq!(apply(CookieTag(g, a)).unwrap(), (0x1234u64 << 32) | 2000);
        assert_eq!(
            control
                .apply(Shell, &server, CookieTag(g, a))
                .unwrap_err()
                .kind(),
            PermissionDenied
        );
        drop(alias);
        let _reused = UdpSocket::bind(address).unwrap();
        assert_eq!(apply(CookieTag(g, a)).unwrap_err().kind(), NotFound);
        assert_eq!(apply(FirstCookie(g)).unwrap(), b);
        assert_eq!(apply(NextCookie(g, b)).unwrap_err().kind(), NotFound);
        drop(owner);
        assert_eq!(apply(CookieTag(g, b)).unwrap_err().kind(), NotConnected);
        drop(second);
    }

    #[test]
    fn foreground_selection_is_not_a_traffic_record() {
        let c = Control::default();
        let owner = Peer::default();
        let peer = Peer::default();
        let g = c.apply(Netd, &owner, Activate).unwrap();
        let apply = |request| c.apply(SystemServer, &peer, request);
        apply(Open).unwrap();
        assert_eq!(apply(FirstForeground(g)).unwrap_err().kind(), NotFound);
        apply(MarkForeground(g, 100123)).unwrap();
        assert_eq!(apply(FirstForeground(g)).unwrap(), 100123);
        assert_eq!(apply(Foreground(g, 100123)).unwrap(), 1);
        assert_eq!(apply(Foreground(g, 123)).unwrap_err().kind(), NotFound);
        assert_eq!(apply(FirstCookie(g)).unwrap_err().kind(), NotFound);
        assert_eq!(
            apply(MarkForeground(g, u32::MAX)).unwrap_err().kind(),
            InvalidInput
        );
        apply(ClearForeground(g, 100123)).unwrap();
        assert_eq!(
            apply(ClearForeground(g, 100123)).unwrap_err().kind(),
            NotFound
        );
        drop(owner);
        assert_eq!(apply(FirstForeground(g)).unwrap_err().kind(), NotConnected);
    }

    #[test]
    fn data_saver_cannot_claim_metered_enforcement() {
        let c = Control::default();
        let owner = Peer::default();
        let peer = Peer::default();
        let g = c.apply(Netd, &owner, Activate).unwrap();
        let apply = |request| c.apply(SystemServer, &peer, request);
        apply(Open).unwrap();
        apply(SetDataSaver(g, 0)).unwrap();
        assert_eq!(apply(SetDataSaver(g, 1)).unwrap_err().kind(), Unsupported);
        assert_eq!(apply(SetDataSaver(g, 2)).unwrap_err().kind(), InvalidInput);
        assert_eq!(apply(DataSaver(g)).unwrap(), 0);
    }

    #[test]
    fn command_format_is_closed() {
        for req in [
            Activate,
            Open,
            Rules(1),
            Stats(1),
            SetRules(1, 12),
            SelectStats(1, 1),
            FirstOwner(1),
            NextOwner(1, 12),
            Owner(1, 12),
            SetOwner(1, 12, 4),
            FirstApp(1),
            NextApp(1, 12),
            Permission(1, 12),
            SetPermission(1, 12, 8),
            RemovePermission(1, 12),
            FirstForeground(1),
            NextForeground(1, 10),
            Foreground(1, 10),
            MarkForeground(1, 10),
            ClearForeground(1, 10),
            DataSaver(1),
            SetDataSaver(1, 1),
            FirstCookie(1),
            NextCookie(1, u64::MAX),
            CookieTag(1, 1 << 48),
            RemoveOwner(1, 12),
        ] {
            assert_eq!(Request::decode(req.encode()).unwrap(), req);
        }
        assert!(Request::decode([0xff; FRAME]).is_err());
        assert!(Request::decode(Rules(0).encode()).is_err());
        let mut packet = Open.encode();
        packet[10] = 1;
        assert!(Request::decode(packet).is_err());
    }
}
