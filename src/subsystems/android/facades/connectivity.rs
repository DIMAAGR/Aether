//! `ConnectivityManager` of a session without a network. Queries answer what
//! r1 answers with no default network, and a callback is registered but has
//! nothing to report, as in ConnectivityService before the first network.
use super::*;

pub(super) const GET_ACTIVE_NETWORK: u32 = 1;
const GET_ACTIVE_NETWORK_INFO: u32 = 3;
const GET_NETWORK_INFO: u32 = 5;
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
}

#[derive(Default)]
pub(super) struct Networks {
    pub(super) grants: NetworkGrants,
    last: i32,
    requests: std::collections::BTreeSet<i32>,
}

/// The fields of `NetworkCapabilities` an app can set. The others are
/// refused, not dropped.
struct Capabilities {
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

    fn read(r: &mut Reader<'_>) -> io::Result<Self> {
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
    pub(super) fn answer(
        &mut self,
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
            return self.register(call, package, request, reply);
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
            self.requests.remove(&id);
            return Ok(());
        }
        if !self.grants.access {
            return Err(denied("android.permission.ACCESS_NETWORK_STATE"));
        }
        match call.code {
            GET_NETWORK_INFO | GET_NETWORK_FOR_TYPE => {
                request.i32().map_err(malformed)?;
            }
            GET_LINK_PROPERTIES | GET_NETWORK_CAPABILITIES => {
                if request.i32().map_err(malformed)? != 0 {
                    request.i32().map_err(malformed)?;
                }
                if call.code == GET_NETWORK_CAPABILITIES {
                    request.nullable_string().map_err(malformed)?;
                    request.nullable_string().map_err(malformed)?;
                }
            }
            _ => {}
        }
        finish(request)?;
        // A null object, an empty array, or r1's conservative "metered".
        reply.i32(i32::from(call.code == IS_ACTIVE_NETWORK_METERED));
        Ok(())
    }

    fn register(
        &mut self,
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
        // `Messenger`, then the binder whose death ends the request. The only
        // process of the session holds both, and no message is ever sent.
        if r.i32().map_err(malformed)? != 0 {
            r.nullable_handle().map_err(malformed)?;
        }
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
        self.last += 1;
        self.requests.insert(self.last);
        reply.i32(1);
        wanted.write(reply, call.uid as i32, package);
        reply.i32(TYPE_NONE).i32(self.last).string(kind);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACKAGE: &str = "dev.app";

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
        match networks.answer(&call, PACKAGE, &mut request, &mut reply) {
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
}
