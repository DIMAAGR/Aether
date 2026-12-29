//! Translate one host link into the fields requested by Android clients.
use super::*;

pub(in super::super) fn known(code: u32) -> bool {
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

pub(super) fn host_link() -> Option<Link> {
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
    pub(super) fn capabilities(&self) -> Vec<u8> {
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

    pub(super) fn link_properties(&self) -> Vec<u8> {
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

pub(super) fn network_info(w: &mut Writer, kind: i32, connected: bool) {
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

impl Capabilities {
    pub(super) fn default_network() -> Self {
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
    pub(super) fn satisfied(&self) -> bool {
        let provided = PROVIDED | 1 << NET_CAPABILITY_FOREGROUND;
        self.capabilities & !provided == 0
            && self.forbidden & provided == 0
            && (self.transports == 0 || self.transports & 1 << TRANSPORT_ETHERNET != 0)
            && self.ssid.is_none()
            && self.sub_ids.is_empty()
            && self.enterprise == 0
    }

    pub(super) fn write(&self, w: &mut Writer, uid: i32, package: &str) {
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

pub(super) fn denied(permission: &str) -> Refusal {
    Refusal::Exception(
        EX_SECURITY,
        format!("ConnectivityService: Neither user nor current process has {permission}."),
    )
}
