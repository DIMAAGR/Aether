//! Socket addresses and direct family availability for the guest ABI.

use std::net::SocketAddr;

pub(crate) const AF_UNIX: u64 = 1;
pub(crate) const AF_INET: u64 = 2;
pub(crate) const AF_INET6: u64 = 10;

/// Linux sockaddr bytes for both netd replies and guest socket syscalls.
/// Ports are in network order. Family and scope use guest byte order.
/// The profile exposes neither IPv4 padding contents nor IPv6 flow labels.
pub(crate) fn socket_address(address: &SocketAddr) -> Vec<u8> {
    let mut bytes = match address {
        SocketAddr::V4(_) => vec![0; 16],
        SocketAddr::V6(_) => vec![0; 28],
    };
    bytes[2..4].copy_from_slice(&address.port().to_be_bytes());
    match address {
        SocketAddr::V4(v4) => {
            bytes[..2].copy_from_slice(&(AF_INET as u16).to_le_bytes());
            bytes[4..8].copy_from_slice(&v4.ip().octets());
        }
        SocketAddr::V6(v6) => {
            bytes[..2].copy_from_slice(&(AF_INET6 as u16).to_le_bytes());
            bytes[8..24].copy_from_slice(&v6.ip().octets());
            bytes[24..].copy_from_slice(&v6.scope_id().to_le_bytes());
        }
    }
    bytes
}

/// Direct guest access only. A mediated app connection still needs its own grant.
pub(crate) fn admitted_family(family: u64) -> bool {
    family == AF_UNIX
}

pub(crate) fn ip_available() -> bool {
    admitted_family(AF_INET) || admitted_family(AF_INET6)
}

#[cfg(test)]
mod reconstrucao_rede {
    use super::*;
    use std::net::SocketAddrV6;

    #[test]
    fn guest_sockaddr_preserves_port_padding_and_scope() {
        let v4: SocketAddr = "192.0.2.5:4660".parse().unwrap();
        assert_eq!(
            socket_address(&v4),
            [2, 0, 0x12, 0x34, 192, 0, 2, 5, 0, 0, 0, 0, 0, 0, 0, 0]
        );

        let v6 = SocketAddrV6::new("fe80::abcd".parse().unwrap(), 443, 17, 0x12345678);
        assert_eq!(
            socket_address(&v6.into()),
            [
                10, 0, 1, 187, 0, 0, 0, 0, 254, 128, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 171, 205,
                120, 86, 52, 18,
            ]
        );
    }

    #[test]
    fn direct_profile_allows_only_unix_and_never_grants_ip() {
        assert!(admitted_family(1));
        for family in [0, 2, 10, 16, 46, 0x10001, u64::MAX] {
            assert!(!admitted_family(family));
        }
        assert!(!ip_available());
    }
}
