//! `ConnectivityManager`. The way out of the Mac is one validated, unmetered
//! Ethernet network. Without a default route there is no network, and the
//! queries answer what r1 answers then.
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
const EX_SERVICE_SPECIFIC: i32 = -8;
const TOO_MANY_REQUESTS: i32 = 1;

pub(super) fn known(code: u32) -> bool {
    matches!(
        code,
        GET_PROXY_FOR_NETWORK
            | GET_ACTIVE_NETWORK
            | GET_ACTIVE_NETWORK_INFO
            | GET_NETWORK_INFO
            | GET_NETWORK_INFO_FOR_UID
            | GET_ALL_NETWORK_INFO
            | GET_NETWORK_FOR_TYPE
            | GET_ALL_NETWORKS
            | GET_ACTIVE_LINK_PROPERTIES
            | GET_LINK_PROPERTIES
            | GET_NETWORK_CAPABILITIES
            | IS_ACTIVE_NETWORK_METERED
            | REQUEST_NETWORK
            | LISTEN_FOR_NETWORK
            | RELEASE_NETWORK_REQUEST
    )
}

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

fn host_link() -> Option<Link> {
    let addresses = inet::outgoing();
    if addresses.is_empty() {
        return None;
    }
    // macOS keeps the servers of its main service here.
    let known = std::fs::read_to_string("/etc/resolv.conf").unwrap_or_default();
    let servers = (known.lines())
        .filter_map(|line| line.strip_prefix("nameserver ")?.trim().parse().ok())
        .filter(|server: &IpAddr| !server.is_loopback())
        .collect();
    Some(Link { addresses, servers })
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

fn write_bytes(w: &mut Writer, bytes: &[u8]) {
    w.i32(bytes.len() as i32);
    w.bytes.extend_from_slice(bytes);
    w.bytes.resize(w.bytes.len().next_multiple_of(4), 0);
}

/// `LinkProperties.writeAddress`.
fn write_address(w: &mut Writer, address: IpAddr) {
    match address {
        IpAddr::V4(v4) => write_bytes(w, &v4.octets()),
        IpAddr::V6(v6) => {
            write_bytes(w, &v6.octets());
            w.i32(0); // without a scope
        }
    }
}

impl Current {
    /// `NetworkCapabilities`, without what an app may not see.
    fn capabilities(&self) -> Vec<u8> {
        const LINK_KBPS: i32 = 100_000;
        let mut w = Writer::default();
        w.i64(PROVIDED).i64(0).i64(1 << TRANSPORT_ETHERNET);
        w.i32(LINK_KBPS).i32(LINK_KBPS).i32(-1).i32(-1);
        w.i32(i32::MIN); // signal
        w.i32(-1).i32(0).i32(-1).i32(0).i32(0); // UIDs, SSID and administrators
        w.i32(INVALID_UID).i32(INVALID_UID).i32(-1);
        w.i32(0).i32(-1).i32(0);
        w.bytes
    }

    fn link_properties(&self) -> Vec<u8> {
        const PERMANENT: i32 = 0x80;
        const UNICAST: i32 = 1;
        let mut w = Writer::default();
        w.string(INTERFACE);
        w.i32(self.link.addresses.len() as i32);
        for address in &self.link.addresses {
            w.string("android.net.LinkAddress");
            match address.ip {
                IpAddr::V4(v4) => write_bytes(&mut w, &v4.octets()),
                IpAddr::V6(v6) => write_bytes(&mut w, &v6.octets()),
            }
            w.i32(i32::from(address.prefix)).i32(PERMANENT).i32(0);
            w.i64(-1).i64(-1); // no lifetime known
        }
        w.i32(self.link.servers.len() as i32);
        for server in &self.link.servers {
            write_address(&mut w, *server);
        }
        // Private DNS, its name, P-CSCF, domains, DHCP server, MTU and TCP
        // buffers: none known.
        w.i32(0).i32(0).i32(-1).i32(0).i32(-1).i32(-1);
        w.i32(0).i32(-1);
        w.i32(self.link.addresses.len() as i32);
        for address in &self.link.addresses {
            let any: &[u8] = if address.ip.is_ipv4() {
                &[0; 4]
            } else {
                &[0; 16]
            };
            w.string("android.net.RouteInfo")
                .string("android.net.IpPrefix");
            write_bytes(&mut w, any);
            w.i32(0);
            write_bytes(&mut w, any); // on the link, through nobody
            w.string(INTERFACE).i32(UNICAST).i32(0);
        }
        // Proxy, NAT64 prefix, stacked links, wake on LAN and captive portal.
        w.i32(0).i32(-1).i32(0).i32(0).i32(-1).i32(-1);
        w.bytes
    }
}

fn network_info(w: &mut Writer, kind: i32, connected: bool) {
    let name = if kind == TYPE_WIFI {
        "WIFI"
    } else {
        "Ethernet"
    };
    let state = if connected {
        "CONNECTED"
    } else {
        "DISCONNECTED"
    };
    w.i32(1).i32(kind).i32(0).string(name).string("");
    w.string(state).string(state);
    w.i32(0).i32(1).i32(0).i32(-1).i32(-1);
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

impl Capabilities {
    fn default_network() -> Self {
        Self {
            capabilities: DEFAULT_NETWORK,
            forbidden: 0,
            transports: 0,
            bandwidth: [0; 2],
            signal_strength: i32::MIN,
            own_uid: true,
            ssid: None,
            sub_ids: Vec::new(),
            enterprise: 0,
        }
    }

    pub(crate) fn read(r: &mut Reader<'_>) -> io::Result<Self> {
        let unsupported = || io::Error::from(io::ErrorKind::Unsupported);
        let ints = |r: &mut Reader<'_>| -> io::Result<Vec<i32>> {
            let count = usize::try_from(r.i32()?).map_err(|_| io::ErrorKind::InvalidData)?;
            if count > 64 {
                return Err(io::ErrorKind::InvalidData.into());
            }
            (0..count).map(|_| r.i32()).collect()
        };
        let [capabilities, forbidden, transports] = [r.i64()?, r.i64()?, r.i64()?];
        let bandwidth = [r.i32()?, r.i32()?];
        // Network specifier and transport info, by class name.
        if r.nullable_string()?.is_some() || r.nullable_string()?.is_some() {
            return Err(unsupported());
        }
        let signal_strength = r.i32()?;
        let ranges = r.i32()?;
        if ranges > 1 {
            return Err(unsupported());
        }
        for _ in 0..ranges {
            if r.string()? != UID_RANGE {
                return Err(unsupported());
            }
            r.i32()?;
            r.i32()?;
        }
        if !ints(r)?.is_empty() {
            return Err(unsupported()); // allowed UIDs
        }
        let ssid = r.nullable_string()?;
        r.i32()?; // private DNS broken
        ints(r)?; // administrators, always cleared
        r.i32()?; // owner
        r.i32()?; // requestor, replaced by the caller
        r.nullable_string()?;
        let sub_ids = ints(r)?;
        if r.i32()? > 0 {
            return Err(unsupported()); // underlying networks
        }
        Ok(Self {
            capabilities,
            forbidden,
            transports,
            bandwidth,
            signal_strength,
            own_uid: ranges == 1,
            ssid,
            sub_ids,
            enterprise: r.i32()?,
        })
    }

    /// Whether the one network of the session has what is asked.
    fn satisfied(&self) -> bool {
        let provided = PROVIDED | 1 << NET_CAPABILITY_FOREGROUND;
        self.capabilities & !provided == 0
            && self.forbidden & provided == 0
            && (self.transports == 0 || self.transports & 1 << TRANSPORT_ETHERNET != 0)
            && self.ssid.is_none()
            && self.sub_ids.is_empty()
            && self.enterprise == 0
    }

    fn write(&self, w: &mut Writer, uid: i32, package: &str) {
        w.i64(self.capabilities)
            .i64(self.forbidden)
            .i64(self.transports)
            .i32(self.bandwidth[0])
            .i32(self.bandwidth[1])
            .i32(-1)
            .i32(-1)
            .i32(self.signal_strength);
        if self.own_uid {
            w.i32(1).string(UID_RANGE).i32(uid).i32(uid);
        } else {
            w.i32(-1);
        }
        w.i32(0); // allowed UIDs
        match &self.ssid {
            Some(ssid) => w.string(ssid),
            None => w.i32(-1),
        };
        w.i32(0).i32(0).i32(INVALID_UID).i32(uid).string(package);
        w.i32(self.sub_ids.len() as i32);
        for id in &self.sub_ids {
            w.i32(*id);
        }
        w.i32(-1).i32(self.enterprise);
    }
}

fn denied(permission: &str) -> Refusal {
    Refusal::Exception(
        EX_SECURITY,
        format!("ConnectivityService: Neither user nor current process has {permission}."),
    )
}

impl Networks {
    /// Look at the Mac again. A new way out is a new network.
    fn refresh(&mut self) {
        self.current = match ((self.probe)(), self.current.take()) {
            (None, _) => None,
            (Some(link), Some(Current { id, .. })) => Some(Current { id, link }),
            (Some(link), None) => {
                let id = self.next;
                self.next += 1;
                Some(Current { id, link })
            }
        };
    }

    fn has_listeners(&self) -> bool {
        self.requests
            .values()
            .any(|r| r.messenger.is_some() && r.satisfiable)
    }

    /// Subscribe before sampling. Otherwise a change between the probe and
    /// the first wait could leave a job asleep without a deadline to wake it.
    fn start_watch(&mut self) {
        match RouteChanges::watch() {
            Ok(changes) => self.changes = Some(changes),
            Err(error) => eprintln!("connectivity: changes not followed: {error}"),
        }
        self.refresh();
    }

    /// ActivityAuthority delivers callbacks before attending jobs. An eligible
    /// listener already attempted subscription this turn, even on failure.
    pub(super) fn follow(&mut self, wanted: bool) {
        if wanted && self.changes.is_none() && !self.has_listeners() {
            self.start_watch();
        } else if !wanted && self.followed && !self.has_listeners() {
            self.changes = None;
        }
        self.followed = wanted;
    }

    pub(super) fn has(&self, asked: &Capabilities) -> bool {
        self.current.is_some() && asked.satisfied()
    }

    pub(super) fn shown(&self) -> Option<i32> {
        self.current.as_ref().map(|current| current.id)
    }

    pub(super) fn signal(&self) -> Option<BorrowedFd<'_>> {
        self.changes.as_ref().map(AsFd::as_fd)
    }

    /// Send each callback what it has not heard yet.
    pub(super) fn tell(&mut self, app: &impl App) {
        if self.changes.is_none() {
            // Only callbacks can start the watch here. A job that requested it
            // last turn may already have been cancelled since the failed open.
            if !self.has_listeners() {
                return;
            }
            self.start_watch();
        } else if !self.followed && !self.has_listeners() {
            self.changes = None;
            return;
        } else if self.changes.as_ref().is_some_and(RouteChanges::news) {
            self.refresh();
        }
        let current = &self.current;
        let mut fields = CallbackFields::default();
        for request in self.requests.values_mut() {
            let Some(messenger) = request.messenger.filter(|_| request.satisfiable) else {
                continue;
            };
            if request.told == *current {
                continue;
            }
            let same = matches!((&request.told, current), (Some(a), Some(b)) if a.id == b.id);
            if let Some(told) = request.told.as_ref().filter(|_| !same) {
                notify(
                    app,
                    messenger,
                    CALLBACK_LOST,
                    &request.parcel,
                    told,
                    &mut fields,
                );
            }
            if let Some(current) = current {
                let what = if same {
                    CALLBACK_IP_CHANGED
                } else {
                    CALLBACK_AVAILABLE
                };
                notify(app, messenger, what, &request.parcel, current, &mut fields);
            }
            request.told.clone_from(current);
        }
    }

    fn drop_messenger(&mut self, app: &impl App, id: i32) -> io::Result<()> {
        let Some(handle) = self.requests.remove(&id).and_then(|r| r.messenger) else {
            return Ok(());
        };
        // The callbacks of a process usually share one messenger.
        if (self.requests.values()).any(|other| other.messenger == Some(handle)) {
            return Ok(());
        }
        app.forget(handle, false)
    }

    pub(super) fn release(&mut self, app: &impl App) -> io::Result<()> {
        let mut result = Ok(());
        while let Some(id) = self.requests.keys().next().copied() {
            result = result.and(self.drop_messenger(app, id));
        }
        self.followed = false;
        self.changes = None;
        result
    }

    pub(super) fn died(&mut self, app: &impl App, cookie: u64) -> bool {
        let gone = |request: &Request| request.messenger.is_some_and(|h| u64::from(h) == cookie);
        let Some(handle) = (self.requests.values())
            .find(|r| gone(r))
            .and_then(|r| r.messenger)
        else {
            return false;
        };
        self.requests.retain(|_, request| !gone(request));
        if let Err(error) = app.forget(handle, true) {
            eprintln!("connectivity: release dead callback failed: {error}");
        }
        true
    }

    pub(super) fn answer(
        &mut self,
        app: &impl App,
        call: &Call<'_>,
        package: &str,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        if call.code == GET_PROXY_FOR_NETWORK {
            // A null `Network`, or its net id.
            if request.i32().map_err(malformed)? != 0 {
                request.i32().map_err(malformed)?;
            }
            finish(request)?;
            reply.i32(0);
            return Ok(());
        }
        if matches!(call.code, REQUEST_NETWORK | LISTEN_FOR_NETWORK) {
            return self.register(app, call, package, request, reply);
        }
        if call.code == RELEASE_NETWORK_REQUEST {
            // r1 ignores a request that is not the caller's.
            if request.i32().map_err(malformed)? != 1 {
                return Err(malformed(io::ErrorKind::InvalidData.into()));
            }
            Capabilities::read(request).map_err(malformed)?;
            request.i32().map_err(malformed)?;
            let id = request.i32().map_err(malformed)?;
            request.string().map_err(malformed)?;
            finish(request)?;
            if let Err(error) = self.drop_messenger(app, id) {
                eprintln!("connectivity: release of a callback failed: {error}");
            }
            return Ok(());
        }
        if !self.grants.access {
            return Err(denied("android.permission.ACCESS_NETWORK_STATE"));
        }
        // The legacy type, or the network, that is asked for.
        let mut asked = None;
        match call.code {
            GET_NETWORK_INFO | GET_NETWORK_FOR_TYPE => {
                asked = Some(request.i32().map_err(malformed)?);
            }
            GET_LINK_PROPERTIES | GET_NETWORK_CAPABILITIES | GET_NETWORK_INFO_FOR_UID => {
                if request.i32().map_err(malformed)? != 0 {
                    asked = Some(request.i32().map_err(malformed)?);
                }
                if call.code == GET_NETWORK_CAPABILITIES {
                    request.nullable_string().map_err(malformed)?;
                    request.nullable_string().map_err(malformed)?;
                }
                if call.code == GET_NETWORK_INFO_FOR_UID {
                    // No network is blocked here, for any uid.
                    request.i32().map_err(malformed)?;
                    request.i32().map_err(malformed)?;
                }
            }
            _ => {}
        }
        finish(request)?;
        self.refresh();
        let current = self.current.as_ref();
        let known = current.filter(|current| asked == Some(current.id));
        let object = |reply: &mut Writer, fields: Option<Vec<u8>>| {
            reply.i32(i32::from(fields.is_some()));
            reply.bytes.extend(fields.into_iter().flatten());
        };
        let network = |current: &Current| current.id.to_le_bytes().to_vec();
        match call.code {
            GET_ACTIVE_NETWORK => object(reply, current.map(network)),
            GET_NETWORK_FOR_TYPE => object(
                reply,
                current
                    .filter(|_| asked == Some(TYPE_ETHERNET))
                    .map(network),
            ),
            GET_ALL_NETWORKS => {
                reply.i32(i32::from(current.is_some()));
                if let Some(current) = current {
                    object(reply, Some(network(current)));
                }
            }
            GET_ACTIVE_NETWORK_INFO if current.is_some() => {
                network_info(reply, TYPE_ETHERNET, true);
            }
            GET_NETWORK_INFO_FOR_UID if known.is_some() => {
                network_info(reply, TYPE_ETHERNET, true);
            }
            // The radio is there, turned off, as `WifiManager` says.
            GET_NETWORK_INFO if asked == Some(TYPE_WIFI) => network_info(reply, TYPE_WIFI, false),
            GET_NETWORK_INFO if asked == Some(TYPE_ETHERNET) => {
                network_info(reply, TYPE_ETHERNET, current.is_some());
            }
            GET_ALL_NETWORK_INFO => {
                reply.i32(2);
                network_info(reply, TYPE_WIFI, false);
                network_info(reply, TYPE_ETHERNET, current.is_some());
            }
            GET_ACTIVE_LINK_PROPERTIES => object(reply, current.map(Current::link_properties)),
            GET_LINK_PROPERTIES => object(reply, known.map(Current::link_properties)),
            GET_NETWORK_CAPABILITIES => object(reply, known.map(Current::capabilities)),
            // r1 calls no network metered, to be safe.
            IS_ACTIVE_NETWORK_METERED => {
                reply.i32(i32::from(current.is_none()));
            }
            _ => {
                reply.i32(0);
            }
        }
        Ok(())
    }

    fn register(
        &mut self,
        app: &impl App,
        call: &Call<'_>,
        package: &str,
        r: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        const TRACK_DEFAULT: i32 = 2;
        const REQUEST: i32 = 3;
        let listening = call.code == LISTEN_FOR_NETWORK;
        if !listening && r.i32().map_err(malformed)? != INVALID_UID {
            return Err(denied("android.permission.NETWORK_SETTINGS"));
        }
        let asked = match r.i32().map_err(malformed)? {
            0 => None,
            1 => Some(Capabilities::read(r).map_err(|e| {
                if e.kind() == io::ErrorKind::Unsupported {
                    unanswered("network request shape")
                } else {
                    malformed(e)
                }
            })?),
            _ => return Err(malformed(io::ErrorKind::InvalidData.into())),
        };
        let kind = if listening {
            1
        } else {
            r.i32().map_err(malformed)?
        };
        // `Messenger`, then the binder whose death ends the request. The same
        // process holds both, so the messenger tells for the two.
        let messenger = if r.i32().map_err(malformed)? != 0 {
            r.nullable_handle().map_err(malformed)?.filter(|h| *h != 0)
        } else {
            None
        };
        if !listening && r.i32().map_err(malformed)? != 0 {
            return Err(unanswered("network request with a timeout"));
        }
        r.nullable_handle().map_err(malformed)?;
        if !listening && r.i32().map_err(malformed)? != TYPE_NONE {
            return Err(denied("legacy network type"));
        }
        r.i32().map_err(malformed)?; // callback flags
        let name = r.nullable_string().map_err(malformed)?;
        r.nullable_string().map_err(malformed)?;
        finish(r)?;
        if name.as_deref() != Some(package) {
            return Err(denied("the calling package"));
        }
        let (mut wanted, kind) = match (kind, asked) {
            (1, Some(asked)) if self.grants.access => (asked, "LISTEN"),
            (TRACK_DEFAULT, _) if self.grants.access => {
                (Capabilities::default_network(), "TRACK_DEFAULT")
            }
            (REQUEST, Some(asked)) if self.grants.change => (asked, "REQUEST"),
            (1 | TRACK_DEFAULT, _) if !self.grants.access => {
                return Err(denied("android.permission.ACCESS_NETWORK_STATE"));
            }
            (REQUEST, _) if !self.grants.change => {
                return Err(denied("android.permission.CHANGE_NETWORK_STATE"));
            }
            _ => return Err(unanswered("network request type")),
        };
        if listening && !self.grants.change {
            wanted.capabilities |= 1 << NET_CAPABILITY_FOREGROUND;
        }
        if self.requests.len() == MAX_REQUESTS {
            // ServiceSpecificException, with an empty remote stack trace.
            reply.bytes.clear();
            reply
                .i32(EX_SERVICE_SPECIFIC)
                .i32(-1)
                .i32(0)
                .i32(TOO_MANY_REQUESTS);
            return Ok(());
        }
        if let Some(handle) = messenger
            && !(self.requests.values()).any(|other| other.messenger == Some(handle))
        {
            app.watch(handle).map_err(|error| {
                eprintln!("connectivity: callback not kept: {error}");
                unanswered("network callback not watched")
            })?;
        }
        self.last += 1;
        reply.i32(1);
        let start = reply.bytes.len();
        wanted.write(reply, call.uid as i32, package);
        reply.i32(TYPE_NONE).i32(self.last).string(kind);
        let request = Request {
            messenger,
            parcel: reply.bytes[start..].to_vec(),
            satisfiable: kind == "TRACK_DEFAULT" || wanted.satisfied(),
            told: None,
        };
        // Registration only returns the request. The first listener samples
        // after subscription in tell. Existing watches can be shared at once.
        if self.changes.is_some() && request.messenger.is_some() && request.satisfiable {
            self.refresh();
        }
        self.requests.insert(self.last, request);
        Ok(())
    }
}

/// Per delivery pass in a single app's Networks. All recipients see the
/// same public projection of the current link. LOST refers to an older id
/// and never reads these fields. Keep the request and id per message.
#[derive(Default)]
struct CallbackFields {
    capabilities: Option<Vec<u8>>,
    link: Option<Vec<u8>>,
}

/// `ConnectivityService.callCallbackForRequest`, through `Messenger.send`.
fn notify(
    app: &impl App,
    messenger: u32,
    what: i32,
    request: &[u8],
    network: &Current,
    fields: &mut CallbackFields,
) {
    use bundle::Reply::Parcelable;
    let id = network.id.to_le_bytes();
    let mut entries = vec![
        (
            "NetworkRequest",
            Parcelable("android.net.NetworkRequest", request),
        ),
        ("Network", Parcelable("android.net.Network", &id)),
    ];
    if what == CALLBACK_AVAILABLE {
        let capabilities = fields
            .capabilities
            .get_or_insert_with(|| network.capabilities());
        entries.push((
            "NetworkCapabilities",
            Parcelable("android.net.NetworkCapabilities", capabilities),
        ));
    }
    if what != CALLBACK_LOST {
        let link = fields.link.get_or_insert_with(|| network.link_properties());
        entries.push((
            "LinkProperties",
            Parcelable("android.net.LinkProperties", link),
        ));
    }
    let mut message = Writer::default();
    message.interface(MESSENGER).i32(1);
    // `Message`: what, two arguments (not blocked), no object and no time.
    message.i32(what).i32(0).i32(0).i32(0).i64(0);
    bundle::write(&mut message, entries);
    message.null_binder(); // replyTo
    message.i32(-1).i32(-1); // sender and work source
    if let Err(error) = app.send(messenger, 1, Parcel::new(message.bytes, Vec::new())) {
        eprintln!("connectivity: callback {what} failed: {error}");
    }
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
