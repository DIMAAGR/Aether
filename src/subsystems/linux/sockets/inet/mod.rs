//! IP sockets of an app. The process has no network: the supervisor opens
//! each connection, and the host socket that it hands over reaches only that
//! destination. Options set before the connection apply when it exists.

mod messages;
mod options;
pub(in crate::subsystems::linux) use messages::buffer;
pub(super) use messages::{exchange, message};
#[cfg(test)]
use messages::source;
use options::setting;
pub(super) use options::{get_option, set_option};

use super::{
    EACCES, EAFNOSUPPORT, EFAULT, EINVAL, FILES, MSG_DONTWAIT, MSG_PEEK, MSG_TRUNC, MSG_WAITALL,
    Pending, SOCK_CLOEXEC, SOCK_DGRAM, SOCK_NONBLOCK, SOCK_STREAM, SPACE, read_guest, write_guest,
};
use super::{
    local::{self, Arrival, Bound, Place},
    netlink,
};
pub(crate) use crate::subsystems::guest_abi::network::socket_address;
use crate::{
    platforms::{
        fd_events::{self, Interest},
        inet,
    },
    subsystems::{
        android::netd::{Network, Wanted},
        guest_abi::network::{AF_INET, AF_INET6},
        linux::errno,
    },
};
use std::{
    collections::BTreeMap,
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, SocketAddrV6},
    os::fd::{AsFd, OwnedFd},
    sync::{
        Arc, Condvar, Mutex, MutexGuard,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

const IPPROTO_TCP: u64 = 6;
const IPPROTO_UDP: u64 = 17;
const EPERM: i64 = 1;
const EAGAIN: i64 = 11;
const EPROTONOSUPPORT: i64 = 93;
const EOPNOTSUPP: i64 = 95;
const ENETDOWN: i64 = 100;
const EISCONN: i64 = 106;
const ENOTCONN: i64 = 107;
const EALREADY: i64 = 114;
const EINPROGRESS: i64 = 115;
const EPIPE: i64 = 32;

#[derive(Default)]
struct State {
    host: Option<Arc<OwnedFd>>,
    peer: Option<SocketAddr>,
    /// What `bind` took. A server has no host socket.
    bound: Option<Arc<Bound>>,
    /// The own address of a connection inside the process.
    local: Option<SocketAddr>,
    /// What a netlink socket has to say.
    answers: std::collections::VecDeque<Vec<u8>>,
    /// By `connect`, and not by the address of a datagram.
    connected: bool,
    connecting: bool,
    options: BTreeMap<(u64, u64), i32>,
    receive_timeout: Option<Duration>,
    send_timeout: Option<Duration>,
}

pub(in crate::subsystems::linux) struct Socket {
    family: u64,
    stream: bool,
    /// Guest numbers of this socket.
    names: AtomicUsize,
    state: Mutex<State>,
    /// A datagram socket got its destination, or closed.
    changed: Condvar,
}

impl Socket {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The host socket, once there is a destination.
    pub(in crate::subsystems::linux) fn host(&self) -> Option<Arc<OwnedFd>> {
        let state = self.state();
        let server = state.bound.as_ref().and_then(|bound| bound.ready());
        server.or_else(|| state.host.clone())
    }

    pub(super) fn new(family: u64, stream: bool) -> Self {
        Self {
            family,
            stream,
            names: AtomicUsize::new(1),
            state: Mutex::default(),
            changed: Condvar::new(),
        }
    }

    /// A Unix server, once it has its name.
    pub(super) fn named(name: Vec<u8>) -> Result<Self, i64> {
        let socket = Self::new(super::AF_UNIX, true);
        socket.state().bound = Some(local::bind(Place::Name(name), false)?);
        Ok(socket)
    }

    fn only_v6(state: &State) -> bool {
        state
            .options
            .get(&(41, 26))
            .is_some_and(|value| *value != 0)
    }

    fn bind(&self, to: SocketAddr) -> i64 {
        let mut state = self.state();
        if state.bound.is_some() || state.host.is_some() {
            return -EINVAL;
        }
        let place = if self.stream {
            Place::Stream(to)
        } else if to.port() == 0 {
            Place::Datagram(to)
        } else {
            // Nothing would ever arrive at the port that the app counts on.
            eprintln!("linux: bind to datagram port {} refused", to.port());
            return -EACCES;
        };
        match local::bind(place, Self::only_v6(&state)) {
            Ok(bound) => {
                state.bound = Some(bound);
                0
            }
            Err(errno) => errno,
        }
    }

    fn listen(&self, backlog: i32) -> i64 {
        if !self.stream {
            return -EOPNOTSUPP;
        }
        let mut state = self.state();
        if state.host.is_some() {
            return -EINVAL;
        }
        if state.bound.is_none() {
            let any = Place::Stream(self.unspecified());
            match local::bind(any, Self::only_v6(&state)) {
                Ok(bound) => state.bound = Some(bound),
                Err(errno) => return errno,
            }
        }
        let bound = state.bound.as_ref().expect("just bound");
        if let Place::Stream(address) = &bound.place
            && address.ip().is_unspecified()
        {
            eprintln!(
                "linux: port {} listens for this process only",
                address.port()
            );
        }
        bound
            .listen(backlog)
            .map_or_else(|error| -errno::of(&error), |()| 0)
    }

    /// The other end of a server of this process.
    fn join(&self, server: &Bound, to: SocketAddr) -> Result<OwnedFd, i64> {
        let [own, other] = inet::pair().map_err(|error| -errno::of(&error))?;
        let from = SocketAddr::new(to.ip(), local::next_port());
        if !server.offer(Arrival::Ip(other, from)) {
            return Err(-111); // ECONNREFUSED
        }
        self.state().local = Some(from);
        Ok(own)
    }

    pub(in crate::subsystems::linux) fn is_stream(&self) -> bool {
        self.stream
    }

    /// One more guest number names the socket.
    pub(in crate::subsystems::linux) fn retain(&self) {
        self.names.fetch_add(1, Relaxed);
    }

    /// One less. After the last one, a thread that still waits on the socket
    /// wakes up, as on Linux after the signal of the runtime.
    pub(in crate::subsystems::linux) fn release(&self) {
        if self.names.fetch_sub(1, Relaxed) != 1 {
            return;
        }
        let state = self.state();
        if let Some(bound) = &state.bound {
            bound.close();
        }
        if let Some(host) = &state.host {
            let _ = inet::shutdown(host.as_fd(), Shutdown::Both);
        }
        self.changed.notify_all();
    }

    fn adopt(&self, state: &mut State, host: OwnedFd, to: SocketAddr) {
        for (option, value) in &state.options {
            if let Some(setting) = setting(*option) {
                let _ = inet::set_option(host.as_fd(), setting, *value);
            }
        }
        // A reader of the previous destination must not wait for ever.
        if let Some(previous) = state.host.replace(Arc::new(host)) {
            let _ = inet::shutdown(previous.as_fd(), Shutdown::Both);
        }
        state.peer = Some(to);
        self.changed.notify_all();
    }

    /// The address in the family of the socket.
    fn seen(&self, address: SocketAddr) -> SocketAddr {
        match address {
            SocketAddr::V4(v4) if self.family == AF_INET6 => {
                SocketAddr::new(v4.ip().to_ipv6_mapped().into(), v4.port())
            }
            other => other,
        }
    }

    fn unspecified(&self) -> SocketAddr {
        let ip = if self.family == AF_INET6 {
            IpAddr::V6(Ipv6Addr::UNSPECIFIED)
        } else {
            IpAddr::V4(Ipv4Addr::UNSPECIFIED)
        };
        SocketAddr::new(ip, 0)
    }

    /// `sockaddr` as Linux reads it. None is AF_UNSPEC.
    fn parse(&self, bytes: &[u8]) -> Result<Option<SocketAddr>, i64> {
        if bytes.len() < 2 {
            return Err(-EINVAL);
        }
        let family = u64::from(u16::from_le_bytes([bytes[0], bytes[1]]));
        if family == 0 || self.family == netlink::FAMILY {
            return Ok(None);
        }
        // Only a datagram socket of IPv6 also takes the form of IPv4.
        if family != self.family && (self.stream || family != AF_INET) {
            return Err(-EAFNOSUPPORT);
        }
        let (AF_INET | AF_INET6) = family else {
            return Err(-EAFNOSUPPORT);
        };
        if bytes.len() < if family == AF_INET { 16 } else { 24 } {
            return Err(-EINVAL);
        }
        let port = u16::from_be_bytes([bytes[2], bytes[3]]);
        if family == AF_INET {
            let ip = <[u8; 4]>::try_from(&bytes[4..8]).expect("four bytes");
            return Ok(Some(SocketAddr::new(Ipv4Addr::from(ip).into(), port)));
        }
        let ip = Ipv6Addr::from(<[u8; 16]>::try_from(&bytes[8..24]).expect("sixteen bytes"));
        if let Some(v4) = ip.to_ipv4_mapped() {
            return Ok(Some(SocketAddr::new(v4.into(), port)));
        }
        let scope = bytes
            .get(24..28)
            .map_or(0, |b| u32::from_le_bytes(b.try_into().expect("scope")));
        Ok(Some(SocketAddrV6::new(ip, port, 0, scope).into()))
    }

    fn open(&self, network: &Network, to: SocketAddr) -> Result<OwnedFd, i64> {
        let wanted = if self.stream {
            Wanted::Stream(to)
        } else {
            Wanted::Datagram(to)
        };
        match network.open(wanted) {
            Ok(opened) => opened.map_err(|errno| -i64::from(errno)),
            Err(error) => {
                eprintln!("linux: the network of the session is gone: {error}");
                Err(-ENETDOWN)
            }
        }
    }

    fn connect(&self, network: &Network, to: Option<SocketAddr>, waits: bool) -> i64 {
        let Some(to) = to else {
            if !self.stream {
                let mut state = self.state();
                state.host = None;
                state.peer = None;
                state.local = None;
                state.connected = false;
            }
            return 0;
        };
        if self.stream {
            let mut state = self.state();
            if state.connecting {
                return match self.settled(&mut state) {
                    None => -EALREADY,
                    Some(result) => result,
                };
            }
            if state.connected {
                return -EISCONN;
            }
            state.connecting = true;
        }
        let place = Place::Stream(match to.ip() {
            // Linux takes no address for its own.
            IpAddr::V4(Ipv4Addr::UNSPECIFIED) => (Ipv4Addr::LOCALHOST, to.port()).into(),
            IpAddr::V6(Ipv6Addr::UNSPECIFIED) => (Ipv6Addr::LOCALHOST, to.port()).into(),
            _ => to,
        });
        let server = self.stream.then(|| local::listening(&place)).flatten();
        let (opened, to) = match (server, place) {
            (Some(server), Place::Stream(to)) => (self.join(&server, to), to),
            _ => (self.open(network, to), to),
        };
        let host = match opened {
            Ok(host) => host,
            Err(errno) => {
                self.state().connecting = false;
                return errno;
            }
        };
        let (host, timeout) = {
            let mut state = self.state();
            self.adopt(&mut state, host, to);
            state.connected = !self.stream;
            (state.host.clone(), state.send_timeout)
        };
        if !self.stream {
            return 0;
        }
        if !waits {
            return -EINPROGRESS;
        }
        let host = host.expect("just adopted");
        match wait(&host, true, timeout) {
            Ok(true) => self.settled(&mut self.state()).unwrap_or(-EINPROGRESS),
            Ok(false) => -EINPROGRESS,
            Err(error) => -errno::of(&error),
        }
    }

    /// The outcome of a connection in progress, once it has one.
    fn settled(&self, state: &mut State) -> Option<i64> {
        let host = state.host.clone()?;
        match wait(&host, true, Some(Duration::ZERO)) {
            Ok(true) => {}
            _ => return None,
        }
        state.connecting = false;
        match inet::take_error(host.as_fd()) {
            Ok(None) => {
                state.connected = true;
                Some(0)
            }
            Ok(Some(error)) | Err(error) => {
                // Linux lets the socket try again.
                state.host = None;
                state.peer = None;
                state.local = None;
                Some(-errno::of(&error))
            }
        }
    }

    /// Receive into, or send from, one buffer.
    fn transfer(&self, bytes: &mut [u8], flags: u64, waits: bool, write: bool) -> i64 {
        let waits = waits && flags & MSG_DONTWAIT == 0;
        if self.family == netlink::FAMILY {
            return self.netlink(bytes, flags, write);
        }
        let (host, timeout) = {
            let state = self.state();
            let timeout = if write {
                state.send_timeout
            } else {
                state.receive_timeout
            };
            (state.host.clone(), timeout)
        };
        let Some(host) = host else {
            return match (self.stream, write) {
                (true, true) => -EPIPE,
                (true, false) => -ENOTCONN,
                (false, true) => -89, // EDESTADDRREQ
                // Nothing can arrive before there is a destination.
                (false, false) if !waits => -EAGAIN,
                (false, false) => {
                    let still =
                        |state: &mut State| state.host.is_none() && self.names.load(Relaxed) != 0;
                    let state = self.state();
                    let state = match timeout {
                        Some(timeout) => {
                            (self.changed.wait_timeout_while(state, timeout, still))
                                .unwrap_or_else(|e| e.into_inner())
                                .0
                        }
                        None => (self.changed.wait_while(state, still))
                            .unwrap_or_else(|e| e.into_inner()),
                    };
                    let found = state.host.is_some();
                    drop(state);
                    if self.names.load(Relaxed) == 0 {
                        -errno::EBADF
                    } else if found {
                        self.transfer(bytes, flags, waits, write)
                    } else {
                        -EAGAIN
                    }
                }
            };
        };
        // A stream that waits takes every byte that it is given.
        let whole =
            self.stream && waits && (write || flags & MSG_WAITALL != 0 && flags & MSG_PEEK == 0);
        let deadline = timeout.map(|timeout| Instant::now() + timeout);
        let mut done = 0;
        loop {
            let part = &mut bytes[done..];
            let result = if write {
                inet::send(host.as_fd(), part)
            } else {
                inet::receive(host.as_fd(), part, flags & MSG_PEEK != 0)
            };
            let error = match result {
                // The socket was sent elsewhere while this thread waited.
                Ok(0)
                    if !self.stream
                        && !write
                        && !part.is_empty()
                        && (self.state().host.as_ref())
                            .is_some_and(|now| !Arc::ptr_eq(now, &host)) =>
                {
                    return self.transfer(bytes, flags, waits, write);
                }
                Ok(count) => {
                    done += count;
                    if !whole || count == 0 || done == bytes.len() {
                        return done as i64;
                    }
                    continue;
                }
                Err(error) => error,
            };
            if done > 0 && error.kind() != io::ErrorKind::WouldBlock {
                return done as i64;
            }
            if error.kind() != io::ErrorKind::WouldBlock {
                return -errno::of(&error);
            }
            if !waits {
                return -EAGAIN;
            }
            let left = deadline.map(|at| at.saturating_duration_since(Instant::now()));
            match wait(&host, write, left) {
                Ok(true) => {}
                Ok(false) if done > 0 => return done as i64,
                Ok(false) => return -EAGAIN,
                Err(_) if done > 0 => return done as i64,
                Err(error) => return -errno::of(&error),
            }
        }
    }
}

impl Socket {
    /// One message for each call, as netlink has it.
    fn netlink(&self, bytes: &mut [u8], flags: u64, write: bool) -> i64 {
        if write {
            let addresses = || network().map_or_else(Vec::new, |network| network.addresses());
            return match netlink::answer(bytes, addresses) {
                Ok(answers) => {
                    self.state().answers.extend(answers);
                    bytes.len() as i64
                }
                Err(errno) => errno,
            };
        }
        let mut state = self.state();
        // Only an answer ever arrives, and it is there when the request ends.
        let Some(answer) = state.answers.front() else {
            return -EAGAIN;
        };
        let count = answer.len().min(bytes.len());
        bytes[..count].copy_from_slice(&answer[..count]);
        let whole = answer.len();
        if flags & MSG_PEEK == 0 {
            state.answers.pop_front();
        }
        (if flags & MSG_TRUNC != 0 { whole } else { count }) as i64
    }
}

/// Whether the socket became ready before the time ran out.
fn wait(host: &OwnedFd, write: bool, timeout: Option<Duration>) -> io::Result<bool> {
    // The host takes a time that fits its integer. A longer one is no limit.
    let timeout = timeout.filter(|timeout| timeout.as_millis() < i32::MAX as u128);
    let ready = fd_events::poll_one(
        Interest {
            fd: host.as_fd(),
            read: !write,
            write,
        },
        timeout,
    )?;
    Ok(ready.read || ready.write || ready.hangup || ready.error)
}

pub(in crate::subsystems::linux) type Found = (Arc<Socket>, bool);

fn find(fd: u64) -> Option<Found> {
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    files.inet(fd as i32)
}

fn network() -> Option<Arc<Network>> {
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    files.network.clone()
}

/// `inet_create`. Its last step asks netd, which refuses without INTERNET.
pub(super) fn create(family: u64, kind: u64, protocol: u64, granted: bool) -> i64 {
    const IPPROTO_MAX: u64 = 263;
    if protocol >= IPPROTO_MAX {
        return -EINVAL;
    }
    let flags = kind & (SOCK_CLOEXEC | SOCK_NONBLOCK);
    let stream = match (kind & !flags, protocol) {
        (SOCK_STREAM, 0 | IPPROTO_TCP) => true,
        (SOCK_DGRAM, 0 | IPPROTO_UDP) => false,
        // ping_group_range of the session admits no group.
        (SOCK_DGRAM, 1 | 58) => return -EACCES,
        (SOCK_STREAM | SOCK_DGRAM, _) => return -EPROTONOSUPPORT,
        (super::SOCK_RAW, _) => return -EPERM,
        _ => return -94, // ESOCKTNOSUPPORT
    };
    if !granted {
        return -EPERM;
    }
    publish(Socket::new(family, stream), flags)
}

pub(super) fn publish(socket: Socket, flags: u64) -> i64 {
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    files
        .publish_inet(socket, flags as u32)
        .map_or(-24, i64::from)
}

/// Linux sockaddr_storage capacity. Options can supply a narrower buffer.
const ADDRESS_SIZE: usize = 128;

/// Keep Pending separate from errno even when a stream ignores the address.
fn address_bytes(
    address: u64,
    len: u64,
    scratch: &mut [u8],
) -> Result<Result<&[u8], i64>, Pending> {
    if len > scratch.len() as u64 {
        return Ok(Err(-EINVAL));
    }
    let bytes = &mut scratch[..len as usize];
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    Ok(if read_guest(&space, address as usize, bytes)? {
        Ok(bytes)
    } else {
        Err(-EFAULT)
    })
}

pub(super) fn connect(args: [u64; 6]) -> Option<Result<i64, Pending>> {
    let [fd, address, len, ..] = args;
    let (socket, waits) = find(fd)?;
    let network = network()?;
    Some(
        address_bytes(address, len, &mut [0; ADDRESS_SIZE]).map(|bytes| {
            match bytes.and_then(|bytes| socket.parse(bytes)) {
                Ok(to) => socket.connect(&network, to, waits),
                Err(errno) => errno,
            }
        }),
    )
}

/// Inside the process. A connection to elsewhere leaves from a port that the
/// Mac chooses, as behind any router.
pub(super) fn bind(args: [u64; 6]) -> Option<Result<i64, Pending>> {
    let [fd, address, len, ..] = args;
    let (socket, _) = find(fd)?;
    Some(
        address_bytes(address, len, &mut [0; ADDRESS_SIZE]).map(|bytes| {
            match bytes.and_then(|bytes| socket.parse(bytes)) {
                // No multicast group of netlink is open to an app.
                Ok(_) if socket.family == netlink::FAMILY => -EACCES,
                Ok(Some(address)) => socket.bind(address),
                Ok(None) if socket.family == AF_INET => socket.bind(socket.unspecified()),
                Ok(None) => -EAFNOSUPPORT,
                Err(errno) => errno,
            }
        }),
    )
}

pub(super) fn listen(args: [u64; 6]) -> i64 {
    if let Some((socket, _)) = find(args[0]) {
        return socket.listen(args[1] as i32);
    }
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    if files.unconnected_unix(args[0] as i32).is_some() {
        return -EINVAL; // It has no name.
    }
    if files.fcntl(args[0] as i32, 1) == Ok(-errno::EBADF) {
        -errno::EBADF
    } else {
        -EOPNOTSUPP
    }
}

/// `accept4` of a server of this process.
pub(super) fn accept(args: [u64; 6]) -> Option<Result<i64, Pending>> {
    let [fd, address, length, flags, ..] = args;
    let (socket, waits) = find(fd)?;
    if flags & !(SOCK_CLOEXEC | SOCK_NONBLOCK) != 0 {
        return Some(Ok(-EINVAL));
    }
    if !socket.stream {
        return Some(Ok(-EOPNOTSUPP));
    }
    let (bound, timeout) = {
        let state = socket.state();
        (state.bound.clone(), state.receive_timeout)
    };
    let arrival = match bound.ok_or(-EINVAL).and_then(|b| b.accept(waits, timeout)) {
        Ok(arrival) => arrival,
        Err(errno) => return Some(Ok(errno)),
    };
    let (number, from) = match arrival {
        Arrival::Ip(host, from) => {
            let taken = Socket::new(socket.family, true);
            let own = match bound_address(&socket) {
                Some(own) => SocketAddr::new(from.ip(), own.port()),
                None => from,
            };
            *taken.state() = State {
                host: Some(Arc::new(host)),
                peer: Some(from),
                local: Some(own),
                connected: true,
                ..Default::default()
            };
            let from = socket_address(&socket.seen(from));
            (publish(taken, flags), from)
        }
        Arrival::Unix(endpoint) => {
            let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
            let number = files.publish_stream(endpoint, flags as u32);
            let unnamed = (super::AF_UNIX as u16).to_le_bytes().to_vec();
            (number.map_or(-24, i64::from), unnamed)
        }
    };
    if number < 0 || address == 0 {
        return Some(Ok(number));
    }
    Some(write_sized(address, length, &from).map(|written| {
        if written < 0 {
            let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
            let taken = files.unlink(number as i32);
            drop(files);
            taken.map(|taken| taken.finish_close());
            return written;
        }
        number
    }))
}

fn bound_address(socket: &Socket) -> Option<SocketAddr> {
    match &socket.state().bound.as_ref()?.place {
        Place::Stream(address) | Place::Datagram(address) => Some(*address),
        Place::Name(_) => None,
    }
}

pub(super) fn shutdown(args: [u64; 6]) -> Option<Result<i64, Pending>> {
    let (socket, _) = find(args[0])?;
    if let Some(bound) = &socket.state().bound
        && bound.ready().is_some()
    {
        if args[1] != 1 {
            bound.close();
        }
        return Some(Ok(0));
    }
    let direction = match args[1] {
        0 => Shutdown::Read,
        1 => Shutdown::Write,
        2 => Shutdown::Both,
        _ => return Some(Ok(-EINVAL)),
    };
    Some(Ok(match socket.host() {
        None => -ENOTCONN,
        Some(host) => {
            inet::shutdown(host.as_fd(), direction).map_or_else(|error| -errno::of(&error), |()| 0)
        }
    }))
}

/// `value` and its length, as the kernel fills an output that may be shorter.
pub(super) fn write_sized(output: u64, length: u64, value: &[u8]) -> Result<i64, Pending> {
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut count = [0; 4];
    if !read_guest(&space, length as usize, &mut count)? {
        return Ok(-EFAULT);
    }
    let count = i32::from_le_bytes(count);
    if count < 0 {
        return Ok(-EINVAL);
    }
    let written = value.len().min(count as usize);
    let whole = (value.len() as u32).to_le_bytes();
    Ok(
        if write_guest(&space, output as usize, &value[..written])?
            && write_guest(&space, length as usize, &whole)?
        {
            0
        } else {
            -EFAULT
        },
    )
}

pub(super) fn name(args: [u64; 6], peer: bool) -> Option<Result<i64, Pending>> {
    let [fd, output, length, ..] = args;
    let (socket, _) = find(fd)?;
    let address = {
        let state = socket.state();
        if peer {
            match state.peer.filter(|_| state.connected || state.connecting) {
                Some(peer) => peer,
                None => return Some(Ok(-ENOTCONN)),
            }
        } else {
            if socket.family == netlink::FAMILY {
                let mut bytes = [0; 12]; // sockaddr_nl
                bytes[0] = netlink::FAMILY as u8;
                drop(state);
                return Some(write_sized(output, length, &bytes));
            }
            let bound = match state.bound.as_ref().map(|bound| &bound.place) {
                Some(Place::Name(name)) => {
                    let mut bytes = (super::AF_UNIX as u16).to_le_bytes().to_vec();
                    bytes.extend_from_slice(name);
                    drop(state);
                    return Some(write_sized(output, length, &bytes));
                }
                Some(Place::Stream(address) | Place::Datagram(address)) => Some(*address),
                None => None,
            };
            let host = (state.host.as_ref())
                .filter(|_| state.local.is_none())
                .and_then(|host| inet::name(host.as_fd(), false).ok());
            match (state.local, bound, host) {
                (Some(own), ..) => own,
                (_, Some(bound), Some(host)) => SocketAddr::new(host.ip(), bound.port()),
                (_, Some(bound), None) => bound,
                (_, None, Some(host)) => host,
                _ => socket.unspecified(),
            }
        }
    };
    let bytes = socket_address(&socket.seen(address));
    Some(write_sized(output, length, &bytes))
}

#[cfg(test)]
mod reconstrucao_rede {
    use super::*;

    #[test]
    fn guest_reader_rejects_truncated_addresses_and_preserves_full_scope() {
        let v4 = Socket::new(AF_INET, true);
        let v6 = Socket::new(AF_INET6, true);
        let four: SocketAddr = "192.0.2.5:4660".parse().unwrap();
        let six = SocketAddr::V6(SocketAddrV6::new(
            "fe80::abcd".parse().unwrap(),
            443,
            0,
            0x12345678,
        ));
        let four_bytes = socket_address(&four);
        let six_bytes = socket_address(&six);
        for size in 0..16 {
            assert_eq!(v4.parse(&four_bytes[..size]), Err(-EINVAL));
        }
        for size in 0..24 {
            assert_eq!(v6.parse(&six_bytes[..size]), Err(-EINVAL));
        }
        // The legacy IPv6 form lacks a scope. A partial scope is not a new id.
        for size in 24..28 {
            assert_eq!(
                v6.parse(&six_bytes[..size]),
                Ok(Some("[fe80::abcd]:443".parse().unwrap()))
            );
        }
        assert_eq!(v4.parse(&four_bytes), Ok(Some(four)));
        assert_eq!(v6.parse(&six_bytes), Ok(Some(six)));
        assert_eq!(v4.parse(&six_bytes), Err(-EAFNOSUPPORT));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subsystems::android::netd::local_network;
    use std::{
        io::{Read, Write},
        net::{TcpListener, UdpSocket},
    };

    fn socket(family: u64, stream: bool) -> Arc<Socket> {
        Arc::new(Socket::new(family, stream))
    }

    #[test]
    fn a_stream_connects_moves_bytes_and_ends() {
        let network = local_network();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let to = listener.local_addr().unwrap();
        for family in [AF_INET, AF_INET6] {
            let socket = socket(family, true);
            assert_eq!(socket.transfer(&mut [0], 0, true, true), -EPIPE);
            assert_eq!(socket.transfer(&mut [0], 0, true, false), -ENOTCONN);
            assert_eq!(socket.connect(&network, Some(to), true), 0);
            assert_eq!(socket.connect(&network, Some(to), true), -EISCONN);
            let (mut peer, _) = listener.accept().unwrap();
            assert_eq!(socket.transfer(&mut [0; 4], 0, false, false), -EAGAIN);
            // More than a socket buffer, to a reader that is slow to start.
            let mut sent = vec![7u8; 3 * 1024 * 1024];
            let writer = Arc::clone(&socket);
            let writer = std::thread::spawn(move || writer.transfer(&mut sent, 0, true, true));
            let mut got = vec![0; 3 * 1024 * 1024];
            peer.read_exact(&mut got).unwrap();
            assert_eq!(writer.join().unwrap(), got.len() as i64);
            assert!(got.iter().all(|byte| *byte == 7));
            peer.write_all(b"resposta").unwrap();
            let mut bytes = [0; 8];
            assert_eq!(socket.transfer(&mut bytes, MSG_WAITALL, true, false), 8);
            assert_eq!(&bytes, b"resposta");
            drop(peer);
            assert_eq!(socket.transfer(&mut bytes, 0, true, false), 0);
        }
    }

    #[test]
    fn a_refused_connection_reports_once_and_can_try_again() {
        let network = local_network();
        let closed = TcpListener::bind("127.0.0.1:0").unwrap();
        let to = closed.local_addr().unwrap();
        drop(closed);
        let waiting = socket(AF_INET, true);
        assert_eq!(waiting.connect(&network, Some(to), true), -111);
        let polling = socket(AF_INET, true);
        assert_eq!(polling.connect(&network, Some(to), false), -EINPROGRESS);
        let host = polling.host().unwrap();
        assert!(wait(&host, true, Some(Duration::from_secs(5))).unwrap());
        assert_eq!(polling.connect(&network, Some(to), false), -111);
        let listener = TcpListener::bind(to).unwrap();
        assert_eq!(polling.connect(&network, Some(to), true), 0);
        drop(listener);
    }

    #[test]
    fn a_reader_stops_at_its_time_and_when_another_thread_closes() {
        let network = local_network();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let socket = socket(AF_INET6, true);
        let to = Some(listener.local_addr().unwrap());
        assert_eq!(socket.connect(&network, to, true), 0);
        let _peer = listener.accept().unwrap();
        socket.state().receive_timeout = Some(Duration::from_millis(30));
        assert_eq!(socket.transfer(&mut [0], 0, true, false), -EAGAIN);
        socket.state().receive_timeout = None;
        socket.retain();
        let reader = Arc::clone(&socket);
        let reader = std::thread::spawn(move || reader.transfer(&mut [0], 0, true, false));
        socket.release();
        // The other number still names the socket.
        assert_eq!(socket.transfer(&mut [1], 0, true, true), 1);
        socket.release();
        assert_eq!(reader.join().unwrap(), 0);
    }

    #[test]
    fn a_datagram_goes_to_its_address_and_answers_from_it() {
        let network = local_network();
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let to = server.local_addr().unwrap();
        let socket = socket(AF_INET6, false);
        assert_eq!(socket.transfer(&mut [1], 0, true, true), -89);
        assert_eq!(socket.transfer(&mut [1], 0, false, false), -EAGAIN);
        assert_eq!(socket.connect(&network, Some(to), true), 0);
        assert_eq!(
            socket.transfer(&mut *b"oi".to_owned().as_mut(), 0, true, true),
            2
        );
        let mut bytes = [0; 8];
        let (count, from) = server.recv_from(&mut bytes).unwrap();
        assert_eq!(&bytes[..count], b"oi");
        server.send_to(b"ola", from).unwrap();
        assert_eq!(socket.transfer(&mut bytes, 0, true, false), 3);
        let source = source(&socket);
        assert_eq!(source.len(), 28);
        assert_eq!(source[18..24], [255, 255, 127, 0, 0, 1]);
        assert_eq!(socket.connect(&network, None, true), 0);
        assert!(socket.host().is_none());
    }

    #[test]
    fn netd_refuses_last_and_without_internet() {
        for (kind, protocol, expected) in [
            (SOCK_STREAM, 0, -EPERM),
            (SOCK_DGRAM, IPPROTO_UDP, -EPERM),
            (SOCK_STREAM, IPPROTO_UDP, -EPROTONOSUPPORT),
            (SOCK_STREAM, 9999, -EINVAL),
            (4, 0, -94),
        ] {
            assert_eq!(create(AF_INET, kind, protocol, false), expected);
        }
    }

    #[test]
    fn a_server_answers_a_client_of_the_same_process_and_nobody_else() {
        let network = local_network();
        let server = socket(AF_INET6, true);
        assert_eq!(server.bind("[::]:0".parse().unwrap()), 0);
        assert_eq!(server.bind("[::]:0".parse().unwrap()), -EINVAL);
        let port = bound_address(&server).unwrap().port();
        let to: SocketAddr = ([127, 0, 0, 1], port).into();
        let client = socket(AF_INET, true);
        assert_eq!(client.connect(&network, Some(to), true), -111, "no listen yet");
        assert_eq!(server.listen(1), 0);
        assert_eq!(server.transfer(&mut [0], 0, true, false), -ENOTCONN);
        // The Mac has no such port.
        assert!(std::net::TcpStream::connect(to).is_err());
        assert_eq!(client.connect(&network, Some(to), false), -EINPROGRESS);
        assert_eq!(client.connect(&network, Some(to), false), 0);
        assert_eq!(client.connect(&network, Some(to), true), -EISCONN);
        let bound = server.state().bound.clone().unwrap();
        let Ok(Arrival::Ip(host, from)) = bound.accept(true, None) else {
            panic!("a connection waits");
        };
        assert_eq!(client.state().local, Some(from));
        let taken = socket(AF_INET6, true);
        taken.state().host = Some(Arc::new(host));
        assert_eq!(client.transfer(&mut *b"oi".to_owned().as_mut(), 0, true, true), 2);
        let mut bytes = [0; 4];
        assert_eq!(taken.transfer(&mut bytes, 0, true, false), 2);
        client.release();
        assert_eq!(taken.transfer(&mut bytes, 0, true, false), 0);
        server.release();
        let late = socket(AF_INET, true);
        assert_eq!(late.connect(&network, Some(to), true), -111);
        assert_eq!(socket(AF_INET, true).bind(to), 0, "the port is free");
    }

    #[test]
    fn a_datagram_reader_waits_for_the_first_destination() {
        let network = local_network();
        let peer = UdpSocket::bind("127.0.0.1:0").unwrap();
        let socket = socket(AF_INET, false);
        assert_eq!(socket.bind("0.0.0.0:5353".parse().unwrap()), -EACCES);
        assert_eq!(socket.bind("0.0.0.0:0".parse().unwrap()), 0);
        socket.state().receive_timeout = Some(Duration::from_millis(10));
        assert_eq!(socket.transfer(&mut [0], 0, true, false), -EAGAIN);
        socket.state().receive_timeout = None;
        let read = |socket: &Arc<Socket>| {
            let socket = Arc::clone(socket);
            std::thread::spawn(move || {
                let mut bytes = [0; 8];
                (socket.transfer(&mut bytes, 0, true, false), bytes)
            })
        };
        let reader = read(&socket);
        let to = peer.local_addr().unwrap();
        assert_eq!(socket.connect(&network, Some(to), true), 0);
        assert_eq!(socket.transfer(&mut [1], 0, true, true), 1);
        let (_, from) = peer.recv_from(&mut [0]).unwrap();
        peer.send_to(b"ola", from).unwrap();
        let (count, bytes) = reader.join().unwrap();
        assert_eq!((count, &bytes[..3]), (3, &b"ola"[..]));
        // Without a destination, closing is what ends the wait.
        assert_eq!(socket.connect(&network, None, true), 0);
        let reader = read(&socket);
        socket.release();
        assert_eq!(reader.join().unwrap().0, -errno::EBADF);
    }

    #[test]
    fn addresses_are_read_by_the_rules_of_each_family() {
        let four = socket_address(&"192.0.2.7:443".parse().unwrap());
        let mapped = socket_address(&"[::ffff:192.0.2.7]:443".parse().unwrap());
        let plain = Some("192.0.2.7:443".parse().unwrap());
        assert_eq!(socket(AF_INET, true).parse(&four), Ok(plain));
        assert_eq!(socket(AF_INET6, true).parse(&mapped), Ok(plain));
        assert_eq!(socket(AF_INET6, false).parse(&four), Ok(plain));
        assert_eq!(socket(AF_INET6, true).parse(&four), Err(-EAFNOSUPPORT));
        assert_eq!(socket(AF_INET, false).parse(&mapped), Err(-EAFNOSUPPORT));
        assert_eq!(socket(AF_INET, true).parse(&four[..8]), Err(-EINVAL));
        assert_eq!(socket(AF_INET, true).parse(&[0; 16]), Ok(None));
    }
}
