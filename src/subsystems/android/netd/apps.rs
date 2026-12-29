//! The network of an app, as netd gives it to one uid on a device. The app
//! process has no network. It asks for each connection over a private
//! channel, and gets back a socket that reaches only that destination.
#![cfg_attr(
    not(any(test, feature = "keystore")),
    expect(
        dead_code,
        reason = "the supervisor of installed apps needs the keystore"
    )
)]
use crate::platforms::{inet, unix_rights};
use crate::subsystems::guest_abi::{errno, network::socket_address};
use std::{
    io::{self, Read, Write},
    net::{IpAddr, Ipv6Addr, SocketAddr, SocketAddrV6},
    os::fd::{AsFd, OwnedFd},
    os::unix::net::UnixStream,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
    time::Duration,
};

/// Kind, three zeros, port, two zeros, scope and address.
const REQUEST: usize = 28;
const STREAM: u8 = 1;
const DATAGRAM: u8 = 2;
const RESOLVER: u8 = 3;
const ADDRESSES: u8 = 4;
const ECONNREFUSED: i32 = 111;
const ENETUNREACH: i32 = 101;
/// Names of one app resolved at the same time.
const MAX_QUERIES: usize = 64;
const QUERY_TIMEOUT: Duration = Duration::from_secs(10);
/// A name has 255 bytes. The rest is a service and six numbers.
const MAX_QUERY: usize = 1024;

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
    fn encode(self) -> [u8; REQUEST] {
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

    fn decode(bytes: &[u8; REQUEST]) -> io::Result<Self> {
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
}

impl Network {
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
            eprintln!("network: addresses: {error}");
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

fn addresses() -> io::Result<OwnedFd> {
    let (app, mut own) = UnixStream::pair()?;
    for address in inet::outgoing() {
        let ip = match address.ip {
            IpAddr::V4(v4) => v4.to_ipv6_mapped(),
            IpAddr::V6(v6) => v6,
        };
        own.write_all(&ip.octets())?;
        own.write_all(&[address.prefix])?;
    }
    Ok(app.into())
}

/// Serve one process of an app until it closes the channel.
pub(crate) fn serve(channel: UnixStream) -> io::Result<()> {
    serve_where(channel, refusal)
}

fn serve_where(mut channel: UnixStream, refusal: fn(IpAddr) -> Option<i32>) -> io::Result<()> {
    let queries = Arc::new(AtomicUsize::new(0));
    std::thread::Builder::new()
        .name("app-network".into())
        .spawn(move || {
            let mut request = [0; REQUEST];
            while channel.read_exact(&mut request).is_ok() {
                let done = Wanted::decode(&request)
                    .and_then(|wanted| reply(&mut channel, open(wanted, &queries, refusal)));
                if let Err(error) = done {
                    eprintln!("network: app channel ended: {error}");
                    return;
                }
            }
        })?;
    Ok(())
}

fn reply(channel: &mut UnixStream, opened: Result<OwnedFd, i32>) -> io::Result<()> {
    match opened {
        Ok(socket) => {
            channel.write_all(&0i32.to_le_bytes())?;
            unix_rights::send_marked_file(channel.as_fd(), &socket.into())
        }
        Err(errno) => channel.write_all(&errno.to_le_bytes()),
    }
}

/// None when the app may go there. The session has no services of its own, so
/// an address of this Mac is a closed port and never a service of the Mac.
fn refusal(address: IpAddr) -> Option<i32> {
    let multicast = match address {
        IpAddr::V4(v4) => {
            if v4.is_loopback() || v4.octets()[0] == 0 {
                return Some(ECONNREFUSED);
            }
            v4.is_multicast() || v4.is_broadcast()
        }
        IpAddr::V6(v6) => {
            if v6.is_loopback() || v6.is_unspecified() {
                return Some(ECONNREFUSED);
            }
            // `::a.b.c.d`, which no route has. It must not name an IPv4 host.
            if v6.octets()[..12] == [0; 12] {
                return Some(ENETUNREACH);
            }
            v6.is_multicast()
        }
    };
    if multicast {
        return Some(ENETUNREACH);
    }
    match inet::is_own(address) {
        Ok(false) => None,
        Ok(true) => Some(ECONNREFUSED),
        // Without the list the address may be of this Mac.
        Err(_) => Some(ENETUNREACH),
    }
}

fn open(
    wanted: Wanted,
    queries: &Arc<AtomicUsize>,
    refusal: fn(IpAddr) -> Option<i32>,
) -> Result<OwnedFd, i32> {
    let (stream, address) = match wanted {
        Wanted::Stream(address) => (true, address),
        Wanted::Datagram(address) => (false, address),
        Wanted::Resolver => return resolver(queries).map_err(|_| ECONNREFUSED),
        Wanted::Addresses => return addresses().map_err(|_| ENETUNREACH),
    };
    if let Some(errno) = refusal(address.ip()) {
        return Err(errno);
    }
    inet::connect(stream, &address).map_err(|error| errno::of(&error) as i32)
}

struct Slot(Arc<AtomicUsize>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Relaxed);
    }
}

/// `dnsproxyd` takes one question per connection.
fn resolver(queries: &Arc<AtomicUsize>) -> io::Result<OwnedFd> {
    let slot = Slot(Arc::clone(queries));
    if queries.fetch_add(1, Relaxed) >= MAX_QUERIES {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    let (app, mut own) = UnixStream::pair()?;
    own.set_read_timeout(Some(QUERY_TIMEOUT))?;
    own.set_write_timeout(Some(QUERY_TIMEOUT))?;
    std::thread::Builder::new()
        .name("app-resolver".into())
        .spawn(move || {
            let _slot = slot;
            // An app that went away gets no answer, and needs none.
            let _ = answer_query(&mut own);
        })?;
    Ok(app.into())
}

/// DnsProxyListener.cpp. The question ends in NUL.
fn answer_query(channel: &mut UnixStream) -> io::Result<()> {
    // DnsProxyOperationFailed. Bionic consumes a four-byte value after
    // the NUL and reports EAI_NODATA regardless of its contents.
    const FAILED: &[u8; 8] = b"401\0\0\0\0\0";
    // Even at MAX_QUERY without a terminator, read the next full chunk
    // before rejecting overflow. Never pass that extra space to resolve.
    const CHUNK: usize = 256;
    let mut question = [0; MAX_QUERY + CHUNK];
    let mut len = 0;
    loop {
        let count = channel.read(&mut question[len..len + CHUNK])?;
        len += count;
        if count == 0 || len > MAX_QUERY {
            return Ok(());
        }
        if question[len - 1] == 0 {
            break;
        }
    }
    let answer = std::str::from_utf8(&question[..len - 1])
        .ok()
        .and_then(resolve);
    channel.write_all(answer.as_deref().unwrap_or(FAILED))
}

/// `getaddrinfo host service flags family socktype protocol netid`, with `^`
/// for none and -1 for no hints.
fn resolve(question: &str) -> Option<Vec<u8>> {
    const AF_INET6: i32 = 10;
    const NUMERIC_SERVICE: i32 = 8;
    // AI_PASSIVE, AI_CANONNAME, AI_NUMERICHOST and AI_ADDRCONFIG have the
    // same number on both sides.
    const SAME: i32 = 1 | 2 | 4 | 0x400;
    let mut words = question.split(' ');
    if words.next() != Some("getaddrinfo") {
        return None;
    }
    let mut text = || words.next().map(|word| (word != "^").then_some(word));
    let (host, service) = (text()?, text()?);
    let mut number = || words.next()?.parse::<i32>().ok().map(|value| value.max(0));
    let [flags, family, kind, protocol] = [number()?, number()?, number()?, number()?];
    let answers = inet::resolve(&inet::Query {
        host,
        service,
        flags: flags & SAME
            | if flags & NUMERIC_SERVICE != 0 {
                libc::AI_NUMERICSERV
            } else {
                0
            },
        family: match family {
            0 | 2 => family,
            AF_INET6 => libc::AF_INET6,
            _ => return None,
        },
        kind,
        protocol,
    })?;
    let mut bytes = b"222\0".to_vec();
    let int = |bytes: &mut Vec<u8>, value: i32| bytes.extend_from_slice(&value.to_be_bytes());
    for answer in answers {
        let address = socket_address(&answer.address);
        int(&mut bytes, 1);
        int(&mut bytes, flags);
        int(
            &mut bytes,
            if answer.address.is_ipv4() {
                2
            } else {
                AF_INET6
            },
        );
        int(&mut bytes, answer.kind);
        int(&mut bytes, answer.protocol);
        int(&mut bytes, address.len() as i32);
        bytes.extend_from_slice(&address);
        let name = answer.canonical_name.map(|name| name.into_bytes_with_nul());
        let name = name.unwrap_or_default();
        int(&mut bytes, name.len() as i32);
        bytes.extend_from_slice(&name);
    }
    int(&mut bytes, 0);
    Some(bytes)
}

/// A network of this Mac, for the tests of the guest side.
#[cfg(test)]
pub(crate) fn local() -> Network {
    let (app, own) = UnixStream::pair().unwrap();
    serve_where(own, |_| None).unwrap();
    Network::new(app)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network() -> Network {
        let (app, own) = UnixStream::pair().unwrap();
        serve(own).unwrap();
        Network::new(app)
    }

    #[test]
    fn a_request_survives_the_channel_and_ipv4_has_one_form() {
        for wanted in [
            Wanted::Stream("192.0.2.7:443".parse().unwrap()),
            Wanted::Datagram("[2001:db8::5]:53".parse().unwrap()),
            Wanted::Stream("[fe80::1%7]:80".parse().unwrap()),
            Wanted::Resolver,
            Wanted::Addresses,
        ] {
            assert_eq!(Wanted::decode(&wanted.encode()).unwrap(), wanted);
        }
        let mapped = Wanted::Stream("[::ffff:127.0.0.1]:80".parse().unwrap());
        assert_eq!(
            Wanted::decode(&mapped.encode()).unwrap(),
            Wanted::Stream("127.0.0.1:80".parse().unwrap())
        );
        assert!(Wanted::decode(&[9; REQUEST]).is_err());
    }

    #[test]
    fn no_address_of_this_mac_is_reached() {
        // Something listens on every address of the Mac.
        let listener = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let network = network();
        for host in ["127.0.0.1", "127.9.9.9", "0.0.0.0", "[::1]", "[::]"] {
            let to = format!("{host}:{port}").parse().unwrap();
            for wanted in [Wanted::Stream(to), Wanted::Datagram(to)] {
                assert_eq!(network.open(wanted).unwrap().unwrap_err(), ECONNREFUSED);
            }
        }
        let mapped = Wanted::Stream(format!("[::ffff:7f00:1]:{port}").parse().unwrap());
        assert_eq!(network.open(mapped).unwrap().unwrap_err(), ECONNREFUSED);
        for host in ["[::7f00:1]", "224.0.0.251", "255.255.255.255", "[ff02::1]"] {
            let to = Wanted::Datagram(format!("{host}:{port}").parse().unwrap());
            assert_eq!(network.open(to).unwrap().unwrap_err(), ENETUNREACH);
        }
        assert!(inet::is_own("127.0.0.1".parse().unwrap()).unwrap());
        assert!(!inet::is_own("192.0.2.1".parse().unwrap()).unwrap());
    }

    #[test]
    fn the_resolver_answers_in_the_form_of_bionic() {
        let network = network();
        let ask = |question: &[u8]| {
            let mut stream = UnixStream::from(network.open(Wanted::Resolver).unwrap().unwrap());
            stream.write_all(question).unwrap();
            let mut answer = Vec::new();
            stream.read_to_end(&mut answer).unwrap();
            answer
        };
        // A literal needs no network.
        let answer = ask(b"getaddrinfo 192.0.2.7 80 4 0 1 6 0\0");
        assert_eq!(&answer[..4], b"222\0");
        let ints: Vec<_> = (answer[4..28].chunks(4))
            .map(|word| i32::from_be_bytes(word.try_into().unwrap()))
            .collect();
        assert_eq!(ints, [1, 4, 2, 1, 6, 16]);
        assert_eq!(&answer[28..36], &[2, 0, 0, 80, 192, 0, 2, 7]);
        assert_eq!(&answer[44..], &[0; 8]);
        for refused in [
            &b"getaddrinfo nome.invalid ^ 0 0 1 0 0\0"[..],
            b"gethostbyaddr 192.0.2.7 4 2 0\0",
            b"getaddrinfo x\0",
            b"\xff\0",
        ] {
            assert_eq!(ask(refused), b"401\0\0\0\0\0");
        }
    }
}
