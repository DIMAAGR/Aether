//! `ConnectivityManager`. The way out of the Mac is one validated, unmetered
//! Ethernet network. Without a default route there is no network, and the
//! queries answer what r1 answers then.

use crate::core::constants::android::parcel::EX_SERVICE_SPECIFIC;

use super::*;
use crate::{
    android::binder::bundle,
    platforms::inet::{self, LocalAddress, RouteChanges},
};
use std::{
    collections::BTreeMap,
    net::IpAddr,
    os::fd::{AsFd, BorrowedFd},
};

pub(super) const GET_ACTIVE_NETWORK: u32 = 1;
const GET_ACTIVE_NETWORK_INFO: u32 = 3;
const GET_NETWORK_INFO: u32 = 5;
const GET_NETWORK_INFO_FOR_UID: u32 = 6;
const GET_ALL_NETWORK_INFO: u32 = 7;
const GET_NETWORK_FOR_TYPE: u32 = 8;
pub(super) const GET_ALL_NETWORKS: u32 = 9;
const GET_ACTIVE_LINK_PROPERTIES: u32 = 12;
const GET_LINK_PROPERTIES: u32 = 14;
const GET_NETWORK_CAPABILITIES: u32 = 16;
pub(super) const IS_ACTIVE_NETWORK_METERED: u32 = 20;
pub(super) const REQUEST_NETWORK: u32 = 42;
pub(super) const LISTEN_FOR_NETWORK: u32 = 45;
pub(super) const RELEASE_NETWORK_REQUEST: u32 = 47;

const INVALID_UID: i32 = -1;
const TYPE_NONE: i32 = -1;
const UID_RANGE: &str = "android.net.UidRange";
const NET_CAPABILITY_FOREGROUND: u32 = 19;
const TRANSPORT_ETHERNET: u32 = 3;
const TYPE_WIFI: i32 = 1;
const TYPE_ETHERNET: i32 = 9;
/// NOT_METERED, INTERNET, NOT_RESTRICTED, TRUSTED, NOT_VPN, VALIDATED,
/// NOT_ROAMING, FOREGROUND, NOT_CONGESTED, NOT_SUSPENDED, NOT_VCN_MANAGED and
/// NOT_BANDWIDTH_CONSTRAINED.
const PROVIDED: i64 = 0b11_1011_1111 << 11 | 1 << 21 | 1 << 28 | 1 << 37;
const INTERFACE: &str = "eth0";
/// NetworkAgentInfo numbers from here.
const FIRST_NETWORK: i32 = 100;
const MESSENGER: &str = "android.os.IMessenger";
const CALLBACK_AVAILABLE: i32 = 2;
const CALLBACK_LOST: i32 = 4;
const CALLBACK_IP_CHANGED: i32 = 7;
/// INTERNET, NOT_RESTRICTED, TRUSTED, NOT_VCN_MANAGED and
/// NOT_BANDWIDTH_CONSTRAINED: createDefaultNetworkCapabilitiesForUid.
const DEFAULT_NETWORK: i64 = 1 << 12 | 1 << 13 | 1 << 14 | 1 << 28 | 1 << 37;
/// ConnectivityService.MAX_NETWORK_REQUESTS_PER_UID.
pub(super) const MAX_REQUESTS: usize = 100;
const TOO_MANY_REQUESTS: i32 = 1;

mod callbacks;
mod projection;

pub(super) use projection::known;
use projection::{host_link, network_info, denied};

/// ACCESS_NETWORK_STATE and CHANGE_NETWORK_STATE of the package.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct NetworkGrants {
    pub(crate) access: bool,
    pub(crate) change: bool,
    pub(crate) internet: bool,
}

/// The addresses of the Mac on the way out, and its name servers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Link {
    addresses: Vec<LocalAddress>,
    servers: Vec<IpAddr>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Current {
    id: i32,
    link: Link,
}

struct Request {
    messenger: Option<u32>,
    /// The `NetworkRequest` that the app holds, which its client looks up.
    parcel: Vec<u8>,
    satisfiable: bool,
    told: Option<Current>,
}

pub(super) struct Networks {
    pub(super) grants: NetworkGrants,
    last: i32,
    requests: BTreeMap<i32, Request>,
    probe: fn() -> Option<Link>,
    current: Option<Current>,
    next: i32,
    /// Scheduled jobs wait for the network, or run with it.
    followed: bool,
    /// From the first callback or such a job on.
    changes: Option<RouteChanges>,
}

impl Default for Networks {
    fn default() -> Self {
        Self {
            grants: Default::default(),
            last: 0,
            requests: BTreeMap::new(),
            // The other tests of the facades have no network, as before.
            probe: if cfg!(test) { || None } else { host_link },
            current: None,
            next: FIRST_NETWORK,
            followed: false,
            changes: None,
        }
    }
}

/// The fields of `NetworkCapabilities` an app can set. The others are
/// refused, not dropped.
pub(crate) struct Capabilities {
    capabilities: i64,
    forbidden: i64,
    transports: i64,
    bandwidth: [i32; 2],
    signal_strength: i32,
    own_uid: bool,
    ssid: Option<String>,
    sub_ids: Vec<i32>,
    enterprise: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACKAGE: &str = "dev.app";

    #[derive(Default)]
    struct Phone(std::cell::RefCell<Vec<(u32, Vec<u8>)>>);

    impl App for Phone {
        fn watch(&self, _: u32) -> io::Result<()> {
            Ok(())
        }
        fn forget(&self, _: u32, _: bool) -> io::Result<()> {
            Ok(())
        }
        fn send(&self, handle: u32, code: u32, parcel: Parcel) -> io::Result<()> {
            assert_eq!(code, 1);
            self.0.borrow_mut().push((handle, parcel.bytes.clone()));
            Ok(())
        }
    }

    fn wired() -> Option<Link> {
        Some(Link {
            addresses: vec![LocalAddress {
                ip: "192.0.2.10".parse().unwrap(),
                prefix: 24,
            }],
            servers: vec!["192.0.2.53".parse().unwrap()],
        })
    }

    fn ask(networks: &mut Networks, code: u32, fill: impl FnOnce(&mut Writer)) -> (i32, Vec<u8>) {
        let mut w = Writer::default();
        fill(&mut w);
        let call = Call {
            node: 1,
            code,
            uid: 10_009,
            pid: 7,
            security_context: b"",
            parcel: &w.bytes,
            objects: &[],
        };
        let mut reply = Writer::default();
        reply.i32(0);
        let mut request = Reader::new(&w.bytes);
        match networks.answer(&Phone::default(), &call, PACKAGE, &mut request, &mut reply) {
            Ok(()) => (0, reply.bytes),
            Err(Refusal::Exception(code, _)) => (code, Vec::new()),
        }
    }

    /// `requestNetwork` for the default network, up to the timeout.
    fn track(w: &mut Writer, timeout: i32, package: &str) {
        w.i32(INVALID_UID).i32(0).i32(2).i32(0).i32(timeout);
        w.null_binder();
        w.i32(TYPE_NONE).i32(0).string(package).i32(-1);
    }

    fn id(reply: &[u8]) -> i32 {
        let mut r = Reader::new(reply);
        assert_eq!((r.i32().unwrap(), r.i32().unwrap()), (0, 1));
        Capabilities::read(&mut r).unwrap();
        assert_eq!(r.i32().unwrap(), TYPE_NONE);
        let id = r.i32().unwrap();
        assert_eq!(r.string().unwrap(), "TRACK_DEFAULT");
        assert!(r.is_empty());
        id
    }

    #[test]
    fn queries_find_no_network_and_need_the_permission() {
        let mut networks = Networks::default();
        assert_eq!(
            ask(&mut networks, GET_ACTIVE_NETWORK, |_| {}).0,
            EX_SECURITY
        );
        networks.grants.access = true;
        for (code, answer) in [
            (GET_ACTIVE_NETWORK, 0),
            (GET_ALL_NETWORKS, 0),
            (IS_ACTIVE_NETWORK_METERED, 1),
        ] {
            let (status, reply) = ask(&mut networks, code, |_| {});
            assert_eq!(status, 0);
            assert_eq!(reply, [[0; 4], i32::to_le_bytes(answer)].concat());
        }
    }

    #[test]
    fn a_callback_is_registered_once_and_bounded() {
        let mut networks = Networks::default();
        let refused = ask(&mut networks, REQUEST_NETWORK, |w| track(w, 0, PACKAGE));
        assert_eq!(refused.0, EX_SECURITY);
        networks.grants.access = true;
        let refused = ask(&mut networks, REQUEST_NETWORK, |w| track(w, 0, "dev.other"));
        assert_eq!(refused.0, EX_SECURITY);
        let refused = ask(&mut networks, REQUEST_NETWORK, |w| track(w, 50, PACKAGE));
        assert_ne!(refused.0, 0);
        let mut first = Vec::new();
        for expected in 1..=MAX_REQUESTS as i32 {
            let (status, reply) = ask(&mut networks, REQUEST_NETWORK, |w| track(w, 0, PACKAGE));
            assert_eq!((status, id(&reply)), (0, expected));
            if expected == 1 {
                first = reply;
            }
        }
        let (_, full) = ask(&mut networks, REQUEST_NETWORK, |w| track(w, 0, PACKAGE));
        assert_eq!(full[..4], EX_SERVICE_SPECIFIC.to_le_bytes());
        // The request the app got back is what it releases.
        let release = ask(&mut networks, RELEASE_NETWORK_REQUEST, |w| {
            w.bytes.extend_from_slice(&first[4..]);
        });
        assert_eq!(release.0, 0);
        let (_, next) = ask(&mut networks, REQUEST_NETWORK, |w| track(w, 0, PACKAGE));
        assert_eq!(id(&next), MAX_REQUESTS as i32 + 1);
    }

    #[test]
    fn the_way_out_of_the_mac_is_one_ethernet_network() {
        let mut networks = Networks {
            probe: wired,
            ..Default::default()
        };
        networks.grants.access = true;
        let (_, active) = ask(&mut networks, GET_ACTIVE_NETWORK, |_| {});
        assert_eq!(
            active,
            [[0; 4], 1i32.to_le_bytes(), 100i32.to_le_bytes()].concat()
        );
        let (_, metered) = ask(&mut networks, IS_ACTIVE_NETWORK_METERED, |_| {});
        assert_eq!(metered, [0; 8]);
        let capabilities = |networks: &mut Networks, id: i32| {
            ask(networks, GET_NETWORK_CAPABILITIES, |w| {
                w.i32(1).i32(id).string(PACKAGE).i32(-1);
            })
            .1
        };
        let known = capabilities(&mut networks, 100);
        let mut r = Reader::new(&known);
        assert_eq!((r.i32().unwrap(), r.i32().unwrap()), (0, 1));
        let read = Capabilities::read(&mut r).unwrap();
        assert!(r.is_empty());
        // The words of NetworkCapabilities that apps ask for.
        for bit in [11, 12, 13, 14, 15, 16, 18, 19, 20, 21, 28, 37] {
            assert_ne!(read.capabilities & 1 << bit, 0, "{bit}");
        }
        assert_eq!(read.capabilities & 1 << 17, 0);
        assert_eq!(read.transports, 8);
        assert_eq!(capabilities(&mut networks, 101), [0; 8]);
        let info = |networks: &mut Networks, kind: i32| {
            ask(networks, GET_NETWORK_INFO, |w| {
                w.i32(kind);
            })
            .1
        };
        assert_eq!(info(&mut networks, 0), [0; 8]); // no mobile radio
        assert_ne!(info(&mut networks, TYPE_WIFI), info(&mut networks, 9));
        let of = |networks: &mut Networks, id: i32| {
            ask(networks, GET_NETWORK_INFO_FOR_UID, |w| {
                w.i32(1).i32(id).i32(10_009).i32(0);
            })
        };
        assert_eq!(of(&mut networks, 100), (0, info(&mut networks, 9)));
        assert_eq!(of(&mut networks, 101), (0, [0; 8].into()));
        networks.probe = || None;
        assert_eq!(ask(&mut networks, GET_ACTIVE_NETWORK, |_| {}).1, [0; 8]);
    }

    #[test]
    fn callbacks_hear_the_network_come_change_and_go() {
        let mut networks = Networks {
            probe: wired,
            ..Default::default()
        };
        networks.grants.access = true;
        ask(&mut networks, REQUEST_NETWORK, |w| track(w, 0, PACKAGE));
        // One messenger for the default network, and one for a Wi-Fi network.
        let default = networks.requests.get_mut(&1).unwrap();
        default.messenger = Some(30);
        let parcel = default.parcel.clone();
        let mut wifi = Capabilities::default_network();
        wifi.transports = 1 << TYPE_WIFI;
        assert!(!wifi.satisfied());
        assert!(Capabilities::default_network().satisfied());
        let unmet = Request {
            messenger: Some(31),
            parcel: Vec::new(),
            satisfiable: false,
            told: None,
        };
        networks.requests.insert(2, unmet);
        let phone = Phone::default();
        let heard = |networks: &mut Networks| {
            networks.tell(&phone);
            let sent = phone.0.take();
            sent.into_iter()
                .map(|(handle, bytes)| {
                    assert_eq!(handle, 30);
                    let mut r = Reader::new(&bytes);
                    r.interface(MESSENGER).unwrap();
                    assert_eq!(r.i32().unwrap(), 1);
                    let what = r.i32().unwrap();
                    r.take(20).unwrap();
                    let data = bundle::envelope(&mut r).unwrap().unwrap();
                    assert!(data.windows(parcel.len()).any(|part| part == parcel));
                    what
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(heard(&mut networks), [CALLBACK_AVAILABLE]);
        assert_eq!(heard(&mut networks), []);
        assert!(networks.signal().is_some());
        networks.probe = || Some(Link::default());
        networks.refresh();
        assert_eq!(heard(&mut networks), [CALLBACK_IP_CHANGED]);
        networks.probe = || None;
        networks.refresh();
        assert_eq!(heard(&mut networks), [CALLBACK_LOST]);
        networks.probe = wired;
        networks.refresh();
        assert_eq!(networks.current.as_ref().unwrap().id, 101);
        assert_eq!(heard(&mut networks), [CALLBACK_AVAILABLE]);
        networks.release(&phone).unwrap();
        assert_eq!(heard(&mut networks), []);
        assert!(networks.signal().is_none());
    }
}
