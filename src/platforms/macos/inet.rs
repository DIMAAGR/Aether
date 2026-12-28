//! IP sockets of the Mac. The supervisor opens and connects them. A confined
//! process can then only use the one connection that it was given.
#![cfg_attr(
    not(any(test, feature = "keystore")),
    expect(
        dead_code,
        reason = "the supervisor of installed apps needs the keystore"
    )
)]
use std::{
    ffi::{CStr, CString},
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6},
    os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd},
};

fn check(status: libc::c_int) -> io::Result<()> {
    if status < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn with_address<R>(
    address: &SocketAddr,
    call: impl FnOnce(*const libc::sockaddr, libc::socklen_t) -> R,
) -> R {
    match address {
        SocketAddr::V4(v4) => {
            let raw = libc::sockaddr_in {
                sin_len: size_of::<libc::sockaddr_in>() as u8,
                sin_family: libc::AF_INET as u8,
                sin_port: v4.port().to_be(),
                sin_addr: libc::in_addr {
                    s_addr: u32::from_ne_bytes(v4.ip().octets()),
                },
                sin_zero: [0; 8],
            };
            call(
                (&raw const raw).cast(),
                size_of::<libc::sockaddr_in>() as libc::socklen_t,
            )
        }
        SocketAddr::V6(v6) => {
            let raw = libc::sockaddr_in6 {
                sin6_len: size_of::<libc::sockaddr_in6>() as u8,
                sin6_family: libc::AF_INET6 as u8,
                sin6_port: v6.port().to_be(),
                sin6_flowinfo: 0,
                sin6_addr: libc::in6_addr {
                    s6_addr: v6.ip().octets(),
                },
                sin6_scope_id: v6.scope_id(),
            };
            call(
                (&raw const raw).cast(),
                size_of::<libc::sockaddr_in6>() as libc::socklen_t,
            )
        }
    }
}

/// # Safety
/// `raw` is null or points to a live address of the family that it declares.
unsafe fn read_address(raw: *const libc::sockaddr) -> Option<SocketAddr> {
    if raw.is_null() {
        return None;
    }
    // SAFETY: the caller guarantees the size that the family implies.
    unsafe {
        match libc::c_int::from((*raw).sa_family) {
            libc::AF_INET => {
                let v4 = raw.cast::<libc::sockaddr_in>().read_unaligned();
                Some(SocketAddr::V4(SocketAddrV4::new(
                    Ipv4Addr::from(v4.sin_addr.s_addr.to_ne_bytes()),
                    u16::from_be(v4.sin_port),
                )))
            }
            libc::AF_INET6 => {
                let v6 = raw.cast::<libc::sockaddr_in6>().read_unaligned();
                Some(SocketAddr::V6(SocketAddrV6::new(
                    Ipv6Addr::from(v6.sin6_addr.s6_addr),
                    u16::from_be(v6.sin6_port),
                    0,
                    v6.sin6_scope_id,
                )))
            }
            _ => None,
        }
    }
}

/// The laboratory can run an app as if the Mac had no network.
#[cfg(feature = "counter-audit")]
fn unplugged() -> bool {
    std::env::var_os("AETHER_AUDIT_OFFLINE").is_some()
}

/// A nonblocking socket on its way to `to`. The outcome of a stream comes
/// later, as readiness and `take_error`.
pub(crate) fn connect(stream: bool, to: &SocketAddr) -> io::Result<OwnedFd> {
    #[cfg(feature = "counter-audit")]
    if unplugged() {
        return Err(io::Error::from_raw_os_error(libc::ENETUNREACH));
    }
    let family = if to.is_ipv4() {
        libc::AF_INET
    } else {
        libc::AF_INET6
    };
    let kind = if stream {
        libc::SOCK_STREAM
    } else {
        libc::SOCK_DGRAM
    };
    // SAFETY: socket takes three integers and returns an owned descriptor.
    let raw = unsafe { libc::socket(family, kind, 0) };
    check(raw)?;
    // SAFETY: the descriptor was just created and has no other owner.
    let socket = unsafe { OwnedFd::from_raw_fd(raw) };
    // SAFETY: the descriptor is live and F_SETFD takes an integer.
    check(unsafe { libc::fcntl(raw, libc::F_SETFD, libc::FD_CLOEXEC) })?;
    super::fd_events::set_nonblocking(socket.as_fd(), true)?;
    set_option(socket.as_fd(), Setting::NoSignal, 1)?;
    // SAFETY: the address lives through the call.
    let status = with_address(to, |address, len| unsafe {
        libc::connect(raw, address, len)
    });
    match check(status) {
        Err(error) if error.raw_os_error() != Some(libc::EINPROGRESS) => Err(error),
        _ => Ok(socket),
    }
}

/// Two ends of a connection inside this process.
pub(crate) fn pair() -> io::Result<[OwnedFd; 2]> {
    // About what a loopback connection of Linux holds before a writer waits.
    const BUFFER: i32 = 256 * 1024;
    let (one, other) = std::os::unix::net::UnixStream::pair()?;
    for end in [&one, &other] {
        end.set_nonblocking(true)?;
        set_option(end.as_fd(), Setting::NoSignal, 1)?;
        set_option(end.as_fd(), Setting::SendBuffer, BUFFER)?;
        set_option(end.as_fd(), Setting::ReceiveBuffer, BUFFER)?;
    }
    Ok([one.into(), other.into()])
}

/// Whether the address belongs to an interface of this Mac.
pub(crate) fn is_own(address: IpAddr) -> io::Result<bool> {
    let mut list: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: getifaddrs writes one pointer, released below.
    check(unsafe { libc::getifaddrs(&mut list) })?;
    let mut found = false;
    let mut entry = list;
    while !entry.is_null() {
        // SAFETY: the list is live until freeifaddrs and its addresses have
        // the size of their family.
        unsafe {
            found |= read_address((*entry).ifa_addr).is_some_and(|own| own.ip() == address);
            entry = (*entry).ifa_next;
        }
    }
    // SAFETY: the list came from getifaddrs and is freed once.
    unsafe { libc::freeifaddrs(list) };
    Ok(found)
}

pub(crate) struct Query<'a> {
    pub(crate) host: Option<&'a str>,
    pub(crate) service: Option<&'a str>,
    pub(crate) flags: i32,
    pub(crate) family: i32,
    pub(crate) kind: i32,
    pub(crate) protocol: i32,
}

pub(crate) struct Answer {
    pub(crate) kind: i32,
    pub(crate) protocol: i32,
    pub(crate) address: SocketAddr,
    pub(crate) canonical_name: Option<CString>,
}

/// `getaddrinfo` of the Mac, with its names, search domains and VPN rules.
/// None when there is no answer. The fields use the numbers of the Mac.
pub(crate) fn resolve(query: &Query<'_>) -> Option<Vec<Answer>> {
    #[cfg(feature = "counter-audit")]
    if unplugged() {
        return None;
    }
    let text = |value: Option<&str>| value.map(CString::new).transpose().ok();
    let (host, service) = (text(query.host)?, text(query.service)?);
    let pointer = |value: &Option<CString>| value.as_ref().map_or(std::ptr::null(), |v| v.as_ptr());
    // SAFETY: zero is a valid initial value for all fields of addrinfo.
    let mut hints: libc::addrinfo = unsafe { std::mem::zeroed() };
    hints.ai_flags = query.flags;
    hints.ai_family = query.family;
    hints.ai_socktype = query.kind;
    hints.ai_protocol = query.protocol;
    let mut list: *mut libc::addrinfo = std::ptr::null_mut();
    // SAFETY: the strings and hints live through the call, which writes one
    // pointer, released below.
    if unsafe { libc::getaddrinfo(pointer(&host), pointer(&service), &hints, &mut list) } != 0 {
        return None;
    }
    let mut answers = Vec::new();
    let mut entry = list;
    while !entry.is_null() {
        // SAFETY: the list is live until freeaddrinfo. Addresses have the size
        // of their family and names end in NUL.
        unsafe {
            let info = &*entry;
            if let Some(address) = read_address(info.ai_addr) {
                answers.push(Answer {
                    kind: info.ai_socktype,
                    protocol: info.ai_protocol,
                    address,
                    canonical_name: (!info.ai_canonname.is_null())
                        .then(|| CStr::from_ptr(info.ai_canonname).to_owned()),
                });
            }
            entry = info.ai_next;
        }
    }
    // SAFETY: the list came from getaddrinfo and is freed once.
    unsafe { libc::freeaddrinfo(list) };
    Some(answers)
}

#[derive(Clone, Copy)]
pub(crate) enum Setting {
    NoSignal,
    NoDelay,
    KeepAlive,
    KeepIdle,
    KeepInterval,
    KeepCount,
    SendBuffer,
    ReceiveBuffer,
}

pub(crate) fn set_option(fd: BorrowedFd<'_>, setting: Setting, value: i32) -> io::Result<()> {
    let (level, option) = match setting {
        Setting::NoSignal => (libc::SOL_SOCKET, libc::SO_NOSIGPIPE),
        Setting::KeepAlive => (libc::SOL_SOCKET, libc::SO_KEEPALIVE),
        Setting::SendBuffer => (libc::SOL_SOCKET, libc::SO_SNDBUF),
        Setting::ReceiveBuffer => (libc::SOL_SOCKET, libc::SO_RCVBUF),
        Setting::NoDelay => (libc::IPPROTO_TCP, libc::TCP_NODELAY),
        Setting::KeepIdle => (libc::IPPROTO_TCP, libc::TCP_KEEPALIVE),
        Setting::KeepInterval => (libc::IPPROTO_TCP, libc::TCP_KEEPINTVL),
        Setting::KeepCount => (libc::IPPROTO_TCP, libc::TCP_KEEPCNT),
    };
    // SAFETY: the descriptor is live and the integer lives through the call.
    check(unsafe {
        libc::setsockopt(
            fd.as_raw_fd(),
            level,
            option,
            (&raw const value).cast(),
            size_of::<i32>() as libc::socklen_t,
        )
    })
}

/// `SO_ERROR`, which reading clears.
pub(crate) fn take_error(fd: BorrowedFd<'_>) -> io::Result<Option<io::Error>> {
    let mut value = 0i32;
    let mut len = size_of::<i32>() as libc::socklen_t;
    // SAFETY: the output integer and its length live through the call.
    check(unsafe {
        libc::getsockopt(
            fd.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_ERROR,
            (&raw mut value).cast(),
            &mut len,
        )
    })?;
    Ok((value != 0).then(|| io::Error::from_raw_os_error(value)))
}

pub(crate) fn name(fd: BorrowedFd<'_>, peer: bool) -> io::Result<SocketAddr> {
    // SAFETY: zero is a valid initial value for the storage.
    let mut storage: libc::sockaddr_storage = unsafe { std::mem::zeroed() };
    let mut len = size_of::<libc::sockaddr_storage>() as libc::socklen_t;
    let ask = if peer {
        libc::getpeername
    } else {
        libc::getsockname
    };
    // SAFETY: the storage holds any address and its length says so.
    check(unsafe { ask(fd.as_raw_fd(), (&raw mut storage).cast(), &mut len) })?;
    // SAFETY: the kernel filled a whole address of the family it declares.
    unsafe { read_address((&raw const storage).cast()) }.ok_or(io::ErrorKind::InvalidData.into())
}

pub(crate) fn receive(fd: BorrowedFd<'_>, bytes: &mut [u8], peek: bool) -> io::Result<usize> {
    let flags = if peek { libc::MSG_PEEK } else { 0 };
    // SAFETY: recv writes at most the length of the live buffer.
    let count = unsafe {
        libc::recv(
            fd.as_raw_fd(),
            bytes.as_mut_ptr().cast(),
            bytes.len(),
            flags,
        )
    };
    usize::try_from(count).map_err(|_| io::Error::last_os_error())
}

pub(crate) fn send(fd: BorrowedFd<'_>, bytes: &[u8]) -> io::Result<usize> {
    // SAFETY: send reads only the live buffer. SO_NOSIGPIPE is set.
    let count = unsafe { libc::send(fd.as_raw_fd(), bytes.as_ptr().cast(), bytes.len(), 0) };
    usize::try_from(count).map_err(|_| io::Error::last_os_error())
}

pub(crate) fn available(fd: BorrowedFd<'_>) -> io::Result<i32> {
    let mut count = 0i32;
    // SAFETY: FIONREAD writes one integer.
    check(unsafe { libc::ioctl(fd.as_raw_fd(), libc::FIONREAD, &mut count) })?;
    Ok(count)
}

/// Also wakes whoever waits for the socket.
pub(crate) fn shutdown(fd: BorrowedFd<'_>, direction: std::net::Shutdown) -> io::Result<()> {
    let how = match direction {
        std::net::Shutdown::Read => libc::SHUT_RD,
        std::net::Shutdown::Write => libc::SHUT_WR,
        std::net::Shutdown::Both => libc::SHUT_RDWR,
    };
    // SAFETY: the descriptor is live and shutdown takes integers.
    check(unsafe { libc::shutdown(fd.as_raw_fd(), how) })
}

/// An address of this Mac on its way out, and the length of its prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LocalAddress {
    pub(crate) ip: IpAddr,
    pub(crate) prefix: u8,
}

/// What the Mac uses to reach the internet. Empty without a default route.
/// Choosing a route for a datagram socket sends nothing.
pub(crate) fn outgoing() -> Vec<LocalAddress> {
    #[cfg(feature = "counter-audit")]
    if unplugged() {
        return Vec::new();
    }
    // TEST-NET-1 and the documentation prefix, which only a default route has.
    ["192.0.2.1:9", "[2001:db8::1]:9"]
        .into_iter()
        .filter_map(|to| {
            let socket = connect(false, &to.parse().expect("a literal")).ok()?;
            let ip = name(socket.as_fd(), false).ok()?.ip();
            let usable = !ip.is_unspecified() && !ip.is_loopback();
            usable.then(|| LocalAddress {
                ip,
                prefix: prefix(ip).unwrap_or(if ip.is_ipv4() { 32 } else { 128 }),
            })
        })
        .collect()
}

fn prefix(address: IpAddr) -> Option<u8> {
    let mut list: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: getifaddrs writes one pointer, released below.
    check(unsafe { libc::getifaddrs(&mut list) }).ok()?;
    let mut found = None;
    let mut entry = list;
    while !entry.is_null() && found.is_none() {
        // SAFETY: the list is live until freeifaddrs. The mask of an address
        // has the layout and the size of that address, but not always its
        // family, so its bytes are read through the family of the address.
        unsafe {
            let info = &*entry;
            if read_address(info.ifa_addr).is_some_and(|own| own.ip() == address)
                && !info.ifa_netmask.is_null()
            {
                let mask = info.ifa_netmask;
                found = Some(match address {
                    IpAddr::V4(_) => (mask.cast::<libc::sockaddr_in>().read_unaligned())
                        .sin_addr
                        .s_addr
                        .count_ones(),
                    IpAddr::V6(_) => (mask.cast::<libc::sockaddr_in6>().read_unaligned())
                        .sin6_addr
                        .s6_addr
                        .iter()
                        .map(|byte| byte.count_ones())
                        .sum(),
                } as u8);
            }
            entry = info.ifa_next;
        }
    }
    // SAFETY: the list came from getifaddrs and is freed once.
    unsafe { libc::freeifaddrs(list) };
    found
}

/// Tells that the routes of the Mac changed, and not how.
pub(crate) struct RouteChanges(OwnedFd);

impl RouteChanges {
    pub(crate) fn watch() -> io::Result<Self> {
        // SAFETY: socket takes three integers and returns an owned descriptor.
        let raw = unsafe { libc::socket(libc::PF_ROUTE, libc::SOCK_RAW, 0) };
        check(raw)?;
        // SAFETY: the descriptor was just created and has no other owner.
        let socket = unsafe { OwnedFd::from_raw_fd(raw) };
        // SAFETY: the descriptor is live and F_SETFD takes an integer.
        check(unsafe { libc::fcntl(raw, libc::F_SETFD, libc::FD_CLOEXEC) })?;
        super::fd_events::set_nonblocking(socket.as_fd(), true)?;
        Ok(Self(socket))
    }

    /// Whether a real route, address, or interface change arrived since the
    /// last call. Ignores lookup noise such as `RTM_MISS` (0x7), which probing
    /// an unreachable IPv6 destination in `outgoing()` itself emits on macOS.
    pub(crate) fn news(&self) -> bool {
        let mut any = false;
        let mut message = [0; 2048];
        while let Ok(count) = receive(self.0.as_fd(), &mut message, false) {
            if count == 0 {
                break;
            }
            if count >= 4 && is_route_change(message[3]) {
                any = true;
            }
        }
        any
    }
}

/// macOS `net/route.h` message types that indicate an actual routing, address,
/// or interface state change (excluding `RTM_MISS`, `RTM_GET`, `RTM_LOSING`,
/// `RTM_RESOLVE`, etc.).
fn is_route_change(rtm_type: u8) -> bool {
    matches!(
        libc::c_int::from(rtm_type),
        libc::RTM_ADD
            | libc::RTM_DELETE
            | libc::RTM_CHANGE
            | libc::RTM_NEWADDR
            | libc::RTM_DELADDR
            | libc::RTM_IFINFO
            | libc::RTM_IFINFO2
    )
}

#[cfg(test)]
mod route_tests {
    use super::*;

    #[test]
    fn route_filter_ignores_miss_and_keeps_state_changes() {
        for real in [
            libc::RTM_ADD,
            libc::RTM_DELETE,
            libc::RTM_CHANGE,
            libc::RTM_NEWADDR,
            libc::RTM_DELADDR,
            libc::RTM_IFINFO,
            libc::RTM_IFINFO2,
        ] {
            assert!(is_route_change(real as u8), "expected change for {real:#x}");
        }
        for noise in [
            libc::RTM_GET,
            libc::RTM_LOSING,
            libc::RTM_REDIRECT,
            libc::RTM_MISS,
            libc::RTM_RESOLVE,
            libc::RTM_GET2,
        ] {
            assert!(!is_route_change(noise as u8), "expected ignore for {noise:#x}");
        }
    }
}

impl AsFd for RouteChanges {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}
