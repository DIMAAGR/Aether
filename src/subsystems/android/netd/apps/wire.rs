//! The app endpoint owns a whole request, status and optional descriptor
//! under one lock. The private channel uses network order for the scope,
//! independently of the guest sockaddr layout used by DNS replies.
use crate::platforms::{inet, unix_rights};
use std::{
    io::{self, Read, Write},
    net::{IpAddr, Ipv6Addr, SocketAddr, SocketAddrV6},
    os::{
        fd::{AsFd, OwnedFd},
        unix::net::UnixStream,
    },
    sync::Mutex,
};

/// Kind, three zeros, port, two zeros, scope and address.
pub(super) const REQUEST: usize = 28;
const STREAM: u8 = 1;
const DATAGRAM: u8 = 2;
const RESOLVER: u8 = 3;
const ADDRESSES: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wanted {
    Stream(SocketAddr),
    Datagram(SocketAddr),
    /// A connection to `dnsproxyd`.
    Resolver,
    /// The addresses that `ConnectivityManager` tells, to read until the end.
    Addresses,
}

impl Wanted {
    pub(super) fn encode(self) -> [u8; REQUEST] {
        let mut bytes = [0; REQUEST];
        let address = match self {
            Self::Stream(address) => {
                bytes[0] = STREAM;
                address
            }
            Self::Datagram(address) => {
                bytes[0] = DATAGRAM;
                address
            }
            Self::Resolver => {
                bytes[0] = RESOLVER;
                return bytes;
            }
            Self::Addresses => {
                bytes[0] = ADDRESSES;
                return bytes;
            }
        };
        let (ip, scope) = match address {
            SocketAddr::V4(v4) => (v4.ip().to_ipv6_mapped(), 0),
            SocketAddr::V6(v6) => (*v6.ip(), v6.scope_id()),
        };
        bytes[4..6].copy_from_slice(&address.port().to_be_bytes());
        bytes[8..12].copy_from_slice(&scope.to_be_bytes());
        bytes[12..].copy_from_slice(&ip.octets());
        bytes
    }

    pub(super) fn decode(bytes: &[u8; REQUEST]) -> io::Result<Self> {
        let port = u16::from_be_bytes([bytes[4], bytes[5]]);
        let scope = u32::from_be_bytes(bytes[8..12].try_into().expect("scope"));
        let ip = Ipv6Addr::from(<[u8; 16]>::try_from(&bytes[12..]).expect("address"));
        // An IPv4 address has one form from here on, for the rules below too.
        let address = match ip.to_ipv4_mapped() {
            Some(v4) => SocketAddr::new(v4.into(), port),
            None => SocketAddr::V6(SocketAddrV6::new(ip, port, 0, scope)),
        };
        match bytes[0] {
            STREAM => Ok(Self::Stream(address)),
            DATAGRAM => Ok(Self::Datagram(address)),
            RESOLVER => Ok(Self::Resolver),
            ADDRESSES => Ok(Self::Addresses),
            _ => Err(io::ErrorKind::InvalidData.into()),
        }
    }
}

/// The end of the app.
pub(crate) struct Network(Mutex<UnixStream>);

impl Network {
    pub(crate) fn new(channel: UnixStream) -> Self {
        Self(Mutex::new(channel))
    }

    /// The socket, or the Linux number of the refusal. A stream may still be
    /// connecting.
    pub(crate) fn open(&self, wanted: Wanted) -> io::Result<Result<OwnedFd, i32>> {
        let mut channel = self.0.lock().unwrap_or_else(|e| e.into_inner());
        channel.write_all(&wanted.encode())?;
        let mut status = [0; 4];
        channel.read_exact(&mut status)?;
        Ok(match i32::from_le_bytes(status) {
            0 => Ok(unix_rights::receive_marked_descriptor(channel.as_fd())?.into()),
            errno => Err(errno),
        })
    }

    /// Where this Mac is in its network. Empty when it is in none.
    pub(crate) fn addresses(&self) -> Vec<inet::LocalAddress> {
        let read = || -> io::Result<Vec<u8>> {
            let Ok(list) = self.open(Wanted::Addresses)? else {
                return Ok(Vec::new());
            };
            let mut bytes = Vec::new();
            UnixStream::from(list).read_to_end(&mut bytes)?;
            Ok(bytes)
        };
        let bytes = read().unwrap_or_else(|error| {
            let _ = writeln!(io::stderr(), "network: addresses: {error}");
            Vec::new()
        });
        (bytes.chunks_exact(ENTRY))
            .map(|entry| {
                let ip = Ipv6Addr::from(<[u8; 16]>::try_from(&entry[..16]).expect("address"));
                inet::LocalAddress {
                    ip: ip.to_ipv4_mapped().map_or(ip.into(), IpAddr::V4),
                    prefix: entry[16],
                }
            })
            .collect()
    }
}

/// An address in the form of IPv6 and the length of its prefix.
const ENTRY: usize = 17;

pub(super) fn write_address(own: &mut UnixStream, address: inet::LocalAddress) -> io::Result<()> {
    let ip = match address.ip {
        IpAddr::V4(v4) => v4.to_ipv6_mapped(),
        IpAddr::V6(v6) => v6,
    };
    own.write_all(&ip.octets())?;
    own.write_all(&[address.prefix])?;
    Ok(())
}
