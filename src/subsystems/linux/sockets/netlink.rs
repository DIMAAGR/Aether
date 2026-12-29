//! `NETLINK_ROUTE` and the interface requests of `ioctl`, as far as the policy
//! lets an app ask: which addresses the device has. There are two interfaces,
//! `lo` and the one that `ConnectivityManager` tells.
use super::{EFAULT, FILES, Pending, SPACE, inet, read_guest, write_guest};
use crate::platforms::inet::LocalAddress;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

pub(super) const FAMILY: u64 = super::AF_NETLINK;
const LOOPBACK: (u32, &str) = (1, "lo");
const NETWORK: (u32, &str) = (2, "eth0");
const EACCES: i64 = 13;
const EINVAL: i64 = 22;
const EOPNOTSUPP: i32 = 95;
/// `struct nlmsghdr`.
const HEADER: usize = 16;

fn all(network: Vec<LocalAddress>) -> impl Iterator<Item = (u32, &'static str, LocalAddress)> {
    let own = [
        (IpAddr::V4(Ipv4Addr::LOCALHOST), 8),
        (IpAddr::V6(Ipv6Addr::LOCALHOST), 128),
    ];
    (own.into_iter())
        .map(|(ip, prefix)| (LOOPBACK, LocalAddress { ip, prefix }))
        .chain(network.into_iter().map(|address| (NETWORK, address)))
        .map(|((index, name), address)| (index, name, address))
}

fn message(
    bytes: &mut Vec<u8>,
    kind: u16,
    flags: u16,
    request: &[u8],
    payload: impl FnOnce(&mut Vec<u8>),
) {
    // The message includes attribute padding. Backfill only its own length
    // after writing it into the same datagram as its predecessors.
    let start = bytes.len();
    bytes.extend_from_slice(&[0; 4]);
    bytes.extend_from_slice(&kind.to_le_bytes());
    bytes.extend_from_slice(&flags.to_le_bytes());
    // The sequence of the request. The port is that of a socket with no name.
    bytes.extend_from_slice(&request[8..12]);
    bytes.extend_from_slice(&[0; 4]);
    payload(bytes);
    let len = (bytes.len() - start) as u32;
    bytes[start..start + 4].copy_from_slice(&len.to_le_bytes());
}

fn attribute(bytes: &mut Vec<u8>, kind: u16, value: &[u8]) {
    bytes.extend_from_slice(&((4 + value.len()) as u16).to_le_bytes());
    bytes.extend_from_slice(&kind.to_le_bytes());
    bytes.extend_from_slice(value);
    bytes.resize(bytes.len().next_multiple_of(4), 0);
}

/// The datagrams that answer one request, or the errno of `send`.
pub(super) fn answer(
    request: &[u8],
    network: impl FnOnce() -> Vec<LocalAddress>,
) -> Result<Vec<Vec<u8>>, i64> {
    const NLMSG_ERROR: u16 = 2;
    const NLMSG_DONE: u16 = 3;
    const RTM_NEWADDR: u16 = 20;
    const RTM_GETADDR: u16 = 22;
    const RTM_GETLINK: u16 = 18;
    const NLM_F_MULTI: u16 = 2;
    const IFA_ADDRESS: u16 = 1;
    const IFA_LOCAL: u16 = 2;
    const IFA_LABEL: u16 = 3;
    const RT_SCOPE_HOST: u8 = 254;
    const PERMANENT: u8 = 0x80;
    if request.len() < HEADER {
        return Err(-EINVAL);
    }
    let family = request.get(HEADER).copied().unwrap_or(0);
    match u16::from_le_bytes([request[4], request[5]]) {
        // It would tell the hardware address.
        RTM_GETLINK => Err(-EACCES),
        RTM_GETADDR => {
            let mut dump = Vec::new();
            for (index, name, address) in all(network()) {
                let (own, octets): (u8, &[u8]) = match address.ip {
                    IpAddr::V4(v4) => (2, &v4.octets()),
                    IpAddr::V6(v6) => (10, &v6.octets()),
                };
                if family != 0 && family != own {
                    continue;
                }
                let scope = if index == LOOPBACK.0 {
                    RT_SCOPE_HOST
                } else {
                    0
                };
                message(&mut dump, RTM_NEWADDR, NLM_F_MULTI, request, |payload| {
                    payload.extend_from_slice(&[own, address.prefix, PERMANENT, scope]);
                    payload.extend_from_slice(&index.to_le_bytes());
                    attribute(payload, IFA_ADDRESS, octets);
                    if own == 2 {
                        attribute(payload, IFA_LOCAL, octets);
                        // Both synthetic names fit IFNAMSIZ with a trailing NUL.
                        let mut label = [0; 16];
                        label[..name.len()].copy_from_slice(name.as_bytes());
                        attribute(payload, IFA_LABEL, &label[..=name.len()]);
                    }
                });
            }
            let mut done = Vec::with_capacity(HEADER + 4);
            message(&mut done, NLMSG_DONE, NLM_F_MULTI, request, |bytes| {
                bytes.extend_from_slice(&[0; 4]);
            });
            Ok(vec![dump, done])
        }
        _ => {
            let mut error = Vec::with_capacity(2 * HEADER + 4);
            message(&mut error, NLMSG_ERROR, 0, request, |bytes| {
                bytes.extend_from_slice(&(-EOPNOTSUPP).to_le_bytes());
                bytes.extend_from_slice(&request[..HEADER]);
            });
            Ok(vec![error])
        }
    }
}

/// `sock_ioctl` for `struct ifreq`. None when the descriptor is no IP socket
/// or the request is another.
pub(in crate::subsystems::linux) fn interface(args: [u64; 6]) -> Option<Result<i64, Pending>> {
    const REQUEST: usize = 40;
    let [fd, request, at, ..] = args;
    let request = u32::try_from(request).ok().filter(|r| r >> 8 == 0x89)?;
    let network = {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        files.inet(fd as i32)?;
        files.network.clone()
    };
    let mut bytes = [0; REQUEST];
    let read = {
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        read_guest(&space, at as usize, &mut bytes)
    };
    Some(read.and_then(|read| {
        if !read {
            return Ok(-EFAULT);
        }
        let addresses = || network.map_or_else(Vec::new, |network| network.addresses());
        let errno = ask(request, &mut bytes, addresses);
        if errno != 0 {
            return Ok(errno);
        }
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        Ok(if write_guest(&space, at as usize, &bytes)? {
            0
        } else {
            -EFAULT
        })
    }))
}

fn ask(request: u32, bytes: &mut [u8; 40], network: impl FnOnce() -> Vec<LocalAddress>) -> i64 {
    const SIOCGIFNAME: u32 = 0x8910;
    const SIOCGIFFLAGS: u32 = 0x8913;
    const SIOCGIFADDR: u32 = 0x8915;
    const SIOCGIFBRDADDR: u32 = 0x8919;
    const SIOCGIFNETMASK: u32 = 0x891b;
    const SIOCGIFMTU: u32 = 0x8921;
    const SIOCGIFHWADDR: u32 = 0x8927;
    const SIOCGIFINDEX: u32 = 0x8933;
    const ENODEV: i64 = 19;
    const ENOTTY: i64 = 25;
    const EADDRNOTAVAIL: i64 = 99;
    /// UP, LOOPBACK and RUNNING. UP, BROADCAST, RUNNING and MULTICAST.
    const FLAGS: [u16; 2] = [0x49, 0x1043];
    const MTU: [i32; 2] = [65536, 1500];
    const VALUE: usize = 16;
    if !matches!(
        request,
        SIOCGIFNAME
            | SIOCGIFFLAGS
            | SIOCGIFADDR
            | SIOCGIFBRDADDR
            | SIOCGIFNETMASK
            | SIOCGIFMTU
            | SIOCGIFHWADDR
            | SIOCGIFINDEX
    ) {
        return -ENOTTY;
    }
    let index = if request == SIOCGIFNAME {
        u32::from_le_bytes(bytes[VALUE..VALUE + 4].try_into().expect("index"))
    } else {
        let name = bytes[..VALUE].split(|byte| *byte == 0).next();
        ([LOOPBACK, NETWORK].iter())
            .find(|(_, known)| Some(known.as_bytes()) == name)
            .map_or(0, |(index, _)| *index)
    };
    let Some((_, name)) = [LOOPBACK, NETWORK].iter().find(|(own, _)| *own == index) else {
        return -ENODEV;
    };
    if request == SIOCGIFHWADDR {
        return -EACCES;
    }
    let own = index as usize - 1;
    // Without a network the Mac has only its own loopback.
    let address = matches!(request, SIOCGIFADDR | SIOCGIFBRDADDR | SIOCGIFNETMASK);
    let mut found = None;
    if index == NETWORK.0 || address {
        let mut known = all(network()).filter(|(at, ..)| *at == index).peekable();
        if known.peek().is_none() {
            return -ENODEV;
        }
        if address {
            found = known.find_map(|(_, _, address)| match address.ip {
                IpAddr::V4(v4) => Some((v4.to_bits(), address.prefix)),
                _ => None,
            });
        }
    }
    let mut set = |value: &[u8]| {
        bytes[VALUE..].fill(0);
        bytes[VALUE..VALUE + value.len()].copy_from_slice(value);
        0
    };
    match request {
        SIOCGIFNAME => {
            bytes[..VALUE].fill(0);
            bytes[..name.len()].copy_from_slice(name.as_bytes());
            0
        }
        SIOCGIFFLAGS => set(&FLAGS[own].to_le_bytes()),
        SIOCGIFMTU => set(&MTU[own].to_le_bytes()),
        SIOCGIFINDEX => set(&index.to_le_bytes()),
        _ => {
            let Some((ip, prefix)) = found else {
                return -EADDRNOTAVAIL;
            };
            let mask = u32::MAX.checked_shl(32 - u32::from(prefix)).unwrap_or(0);
            let ip = match request {
                SIOCGIFADDR => ip,
                SIOCGIFNETMASK => mask,
                _ if index == LOOPBACK.0 => 0,
                _ => ip | !mask,
            };
            set(&inet::socket_address(&(Ipv4Addr::from_bits(ip), 0).into()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network() -> Vec<LocalAddress> {
        vec![LocalAddress {
            ip: "192.0.2.7".parse().unwrap(),
            prefix: 24,
        }]
    }

    fn request(kind: u16, family: u8) -> Vec<u8> {
        let mut bytes = 20u32.to_le_bytes().to_vec();
        bytes.extend_from_slice(&kind.to_le_bytes());
        bytes.extend_from_slice(&0x301u16.to_le_bytes());
        bytes.extend_from_slice(&7u32.to_le_bytes());
        bytes.extend_from_slice(&[0, 0, 0, 0, family, 0, 0, 0]);
        bytes
    }

    #[test]
    fn a_dump_has_every_address_and_an_end() {
        let count = |family| {
            let answers = answer(&request(22, family), network).unwrap();
            assert_eq!(answers[1][4], 3, "NLMSG_DONE");
            let (mut at, mut count) = (0, 0);
            while at < answers[0].len() {
                let length = u32::from_le_bytes(answers[0][at..at + 4].try_into().unwrap());
                assert_eq!(length % 4, 0);
                assert_eq!(answers[0][at + 4], 20);
                assert_eq!(answers[0][at + 8], 7, "the sequence of the request");
                at += length as usize;
                count += 1;
            }
            assert_eq!(at, answers[0].len());
            count
        };
        assert_eq!([count(0), count(2), count(10)], [3, 2, 1]);
        assert_eq!(answer(&request(18, 0), network), Err(-EACCES));
        assert_eq!(answer(&request(22, 0)[..15], network), Err(-EINVAL));
        let refused = answer(&request(26, 0), network).unwrap();
        assert_eq!(refused[0][4], 2, "NLMSG_ERROR");
        assert_eq!(refused[0][16..20], (-95i32).to_le_bytes());
    }

    #[test]
    fn an_interface_is_asked_by_its_name() {
        let ask = |request, name: &str, has: bool| {
            let mut bytes = [0; 40];
            bytes[..name.len()].copy_from_slice(name.as_bytes());
            let errno = ask(request, &mut bytes, || if has { network() } else { vec![] });
            (errno, bytes)
        };
        assert_eq!(ask(0x8933, "eth0", true).1[16], 2);
        assert_eq!(ask(0x8915, "eth0", true).1[20..24], [192, 0, 2, 7]);
        assert_eq!(ask(0x891b, "eth0", true).1[20..24], [255, 255, 255, 0]);
        assert_eq!(ask(0x8919, "eth0", true).1[20..24], [192, 0, 2, 255]);
        assert_eq!(ask(0x8913, "lo", false).1[16], 0x49);
        assert_eq!(ask(0x8913, "eth0", false).0, -19, "no network");
        assert_eq!(ask(0x8913, "nobody0", true).0, -19);
        assert_eq!(ask(0x8927, "eth0", true).0, -EACCES);
        assert_eq!(ask(0x89ff, "eth0", true).0, -25);
        let mut bytes = [0; 40];
        bytes[16] = 2;
        assert_eq!(super::ask(0x8910, &mut bytes, network), 0);
        assert_eq!(&bytes[..5], b"eth0\0");
    }
}
