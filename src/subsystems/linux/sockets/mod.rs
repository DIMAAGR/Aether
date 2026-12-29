//! Linux socket dispatch and shared access to validated guest memory.

use super::{AddressSpace, Descriptors, FILES, Pending, SPACE};
use crate::platforms::{
    fd_events::{self, Interest},
    memory::copy,
};
use crate::subsystems::guest_abi::iovec::{self, IOVEC_SIZE, MAX_IOVECS};
use crate::subsystems::guest_abi::network::AF_UNIX;
pub(crate) use crate::subsystems::guest_abi::network::ip_available;
use crate::subsystems::linux::errno::{EACCES, EBADF, EFAULT, EINVAL};
#[cfg(test)]
use std::sync::atomic::Ordering::Relaxed;
use std::{io, os::fd::AsFd, sync::Arc};

mod endpoints;
pub(super) mod inet;
mod local;
pub(super) mod netlink;
mod options;
pub(super) mod packets;
mod rights;
pub(super) use endpoints::{
    accept, bind, connect, create, get_own_name, get_peer_name, listen, pair, shutdown,
};
#[cfg(test)]
use endpoints::{app_grant, app_refusal, bind_uevent};
pub(super) use options::{get_option, set_option};
pub(super) use rights::Endpoint;

const SOCK_RAW: u64 = 3;
const AF_NETLINK: u64 = 16;
const SOCK_STREAM: u64 = 1;
const SOCK_DGRAM: u64 = 2;
const SOCK_NONBLOCK: u64 = 0o4000;
const SOCK_CLOEXEC: u64 = 0o2000000;
const EAFNOSUPPORT: i64 = 97;
const ENOTSOCK: i64 = 88;
const MSG_PEEK: u64 = 2;
const MSG_CTRUNC: u64 = 8;
const MSG_TRUNC: u64 = 0x20;
const MSG_DONTWAIT: u64 = 0x40;
const MSG_NOSIGNAL: u64 = 0x4000;
const MSG_WAITALL: u64 = 0x100;
const MSG_CMSG_CLOEXEC: u64 = 0x40000000;
const MAX_PAYLOAD: usize = 1024 * 1024;
const MSGHDR_SIZE: usize = 56;
const SOL_SOCKET: u64 = 1;
const SO_TYPE: u64 = 3;
const SO_ERROR: u64 = 4;
const SO_LINGER: u64 = 13;
const SO_DOMAIN: u64 = 39;
const SO_SNDBUF: u64 = 7;
const SO_RCVBUF: u64 = 8;

fn endpoint(fd: i32) -> Result<Arc<Endpoint>, i64> {
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    files
        .unix_stream(fd)
        .ok_or_else(|| not_a_socket(&files, fd))
}

/// What a call on a socket acts on, and whether it waits.
pub(super) enum Route {
    Inet(inet::Found),
    Packets(packets::Socket),
    Stream(Arc<Endpoint>, bool),
}

fn not_a_socket(files: &Descriptors, fd: i32) -> i64 {
    if files.fcntl(fd, 1) == Ok(-EBADF) {
        -EBADF
    } else {
        -ENOTSOCK
    }
}

/// Decided under one hold of the table: asking for each kind on its own
/// could see two owners of a number that is closed and reused meanwhile.
pub(super) fn route(files: &Descriptors, fd: i32) -> Result<Route, i64> {
    if let Some(found) = files.inet(fd) {
        return Ok(Route::Inet(found));
    }
    if let Some(found) = files.unix_packets(fd) {
        return Ok(Route::Packets(found));
    }
    let Some(stream) = files.unix_stream(fd) else {
        return Err(not_a_socket(files, fd));
    };
    let waits = matches!(files.fcntl(fd, 3), Ok(status) if status & SOCK_NONBLOCK as i64 == 0);
    Ok(Route::Stream(stream, waits))
}

fn look_up(fd: i32) -> Result<Route, i64> {
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    route(&files, fd)
}

impl Route {
    /// A stream adopted from the supervisor only answers the socket calls.
    pub(super) fn has_read(&self) -> bool {
        !matches!(self, Self::Stream(stream, _) if !stream.paired)
    }

    /// `read`, after the caller has released the tables. A socket answers
    /// with what it has, so a long request is cut to one part.
    pub(super) fn read(&self, address: u64, len: u64) -> Result<i64, Pending> {
        let part = len.min(MAX_PAYLOAD as u64);
        match self {
            Self::Inet(found) => inet::exchange(found, [0, address, len, 0, 0, 0], false),
            Self::Packets(socket) => {
                packets::receive_buffer(socket, address as usize, part as usize, 0)
            }
            Self::Stream(stream, waits) => {
                pair_transfer(stream, *waits, address as usize, part, 0, false)
            }
        }
    }
}

fn transport_error(error: io::Error) -> Result<i64, Pending> {
    match error.kind() {
        io::ErrorKind::WouldBlock => Ok(-11),
        io::ErrorKind::Interrupted => Ok(-4),
        io::ErrorKind::BrokenPipe => Ok(-32),
        io::ErrorKind::ConnectionReset => Ok(-104),
        io::ErrorKind::NotConnected => Ok(-107),
        _ if error.raw_os_error() == Some(libc::EMSGSIZE) => Ok(-90),
        _ => Err(Pending("operação em socket Unix recusada pelo host")),
    }
}

fn read_guest(space: &AddressSpace, address: usize, bytes: &mut [u8]) -> Result<bool, Pending> {
    Ok(bytes.is_empty()
        || (space.accessible(address, bytes.len(), false)? && copy::read(address, bytes)))
}

fn read_u64(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(
        bytes[offset..offset + 8]
            .try_into()
            .expect("campo UAPI de 64 bits"),
    )
}

fn write_guest(space: &AddressSpace, address: usize, bytes: &[u8]) -> Result<bool, Pending> {
    if bytes.is_empty() {
        return Ok(true);
    }
    if !space.accessible(address, bytes.len(), true)? {
        return Ok(false);
    }
    // SAFETY: SPACE conserves the validated writable guest mapping.
    Ok(unsafe { copy::write(address, bytes) })
}

pub(super) fn message(args: [u64; 6], receiving: bool) -> Result<i64, Pending> {
    let [fd, at, flags, ..] = args;
    let stream = match look_up(fd as i32) {
        Ok(Route::Inet(found)) => return inet::message(&found, args, receiving),
        Ok(Route::Packets(socket)) => {
            return packets::message(&socket, at as usize, flags, receiving);
        }
        Ok(Route::Stream(stream, _)) => stream,
        Err(errno) => return Ok(errno),
    };
    // libbase passes both truncation flags on input. A Unix byte stream
    // has no packet length to return. Compute output flags independently.
    if receiving
        && flags
            & !(MSG_PEEK | MSG_DONTWAIT | MSG_NOSIGNAL | MSG_CMSG_CLOEXEC | MSG_TRUNC | MSG_CTRUNC)
            != 0
        || !receiving
            && (flags & MSG_NOSIGNAL == 0
                || flags & !(MSG_NOSIGNAL | MSG_DONTWAIT | MSG_CMSG_CLOEXEC) != 0)
    {
        return Err(Pending("flags da mensagem Unix fora do perfil"));
    }
    let at = at as usize;
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut header = [0; MSGHDR_SIZE];
    if !read_guest(&space, at, &mut header)? {
        return Ok(-EFAULT);
    }
    if read_u64(&header, 0) != 0 {
        return Err(Pending(
            "mensagem Unix com endereço fora do perfil conectado",
        ));
    }
    let control_at = read_u64(&header, 32) as usize;
    let control_len = read_u64(&header, 40) as usize;
    if receiving && flags & MSG_PEEK != 0 && control_len != 0 {
        return Err(Pending(
            "MSG_PEEK com capacidades auxiliares fora do perfil",
        ));
    }
    if receiving && !space.accessible(at, MSGHDR_SIZE, true)? {
        return Ok(-EFAULT);
    }
    let count = read_u64(&header, 24) as usize;
    if count > MAX_IOVECS {
        return Ok(-90); // EMSGSIZE
    }
    let mut entries = vec![0; count * IOVEC_SIZE];
    if !read_guest(&space, read_u64(&header, 16) as usize, &mut entries)? {
        return Ok(-EFAULT);
    }
    let ranges = iovec::entries(&entries).collect::<Vec<_>>();
    let Some(total) = ranges
        .iter()
        .try_fold(0usize, |total, &(_, len)| total.checked_add(len))
    else {
        return Ok(-EINVAL);
    };
    if total > MAX_PAYLOAD {
        return Err(Pending("mensagem Unix acima do limite do perfil"));
    }
    let mut payload = vec![0; total];
    if !receiving {
        let mut offset = 0;
        for (address, len) in ranges {
            if !read_guest(&space, address, &mut payload[offset..offset + len])? {
                return Ok(-EFAULT);
            }
            offset += len;
        }
        let mut resources = Vec::new();
        if control_len != 0 {
            if control_len > rights::MAX_CONTROL || total == 0 {
                return Ok(-EINVAL);
            }
            let mut control = vec![0; control_len];
            if !read_guest(&space, control_at, &mut control)? {
                return Ok(-EFAULT);
            }
            let Some(fds) = rights::decode(&control) else {
                return Ok(-EINVAL);
            };
            let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
            for fd in fds {
                let Some(file) = files.transferable_file(fd) else {
                    return Ok(if files.fcntl(fd, 1) == Ok(-EBADF) {
                        -EBADF
                    } else {
                        -EACCES
                    });
                };
                if !stream
                    .authorizes(&file)
                    .map_err(|_| Pending("identidade do descritor indisponível"))?
                {
                    return Ok(-EACCES);
                }
                resources.push(file);
            }
        }
        drop(space);
        let handles: Vec<_> = resources.iter().map(|file| file.as_fd()).collect();
        return stream
            .connected
            .send_files(&payload, &handles)
            .map(|n| n as i64)
            .or_else(transport_error);
    }
    for &(address, len) in &ranges {
        if len != 0 && !space.accessible(address, len, true)? {
            return Ok(-EFAULT);
        }
    }
    let capacity = control_len.min(rights::MAX_CONTROL);
    if capacity != 0 && !space.accessible(control_at, capacity, true)? {
        return Ok(-EFAULT);
    }
    let slots = capacity.saturating_sub(rights::HEADER) / 4;
    drop(space);
    let waits = {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        if !files
            .unix_stream(fd as i32)
            .is_some_and(|s| Arc::ptr_eq(&s, &stream))
        {
            return Ok(-EBADF);
        }
        files.fcntl(fd as i32, 3)? & SOCK_NONBLOCK as i64 == 0
    };
    let received = loop {
        match stream
            .connected
            .receive(&mut payload, flags & MSG_PEEK != 0, slots > 0)
        {
            Ok(received) => break received,
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                if let Err(e) = wait(&stream, waits, flags, false) {
                    return transport_error(e);
                }
            }
            Err(error) => return transport_error(error),
        }
    };
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut offset = 0;
    for (address, capacity) in ranges {
        let len = capacity.min(received.count - offset);
        if !write_guest(&space, address, &payload[offset..offset + len])? {
            return Ok(-EFAULT);
        }
        offset += len;
    }
    let mut truncated = received.control_truncated;
    let mut authorized = Vec::new();
    for file in received.files {
        if authorized.len() < slots
            && stream
                .authorizes(&file)
                .map_err(|_| Pending("identidade do descritor indisponível"))?
        {
            authorized.push(file);
        } else {
            truncated = true;
        }
    }
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let fds = match files.publish_transferred(authorized, flags & MSG_CMSG_CLOEXEC != 0) {
        Some(fds) => fds,
        None => {
            truncated = true;
            Vec::new()
        }
    };
    let control = rights::encode(&fds, capacity);
    let flags = (u32::from(truncated) * 0x08) | (u32::from(received.truncated) * 0x20);
    // Roll back the guest descriptor table even if guest copyout fails.
    let output = (|| -> Result<bool, Pending> {
        Ok(write_guest(&space, at + 8, &0u32.to_le_bytes())?
            && write_guest(&space, at + 40, &(control.len() as u64).to_le_bytes())?
            && write_guest(&space, at + 48, &flags.to_le_bytes())?
            && write_guest(&space, control_at, &control)?)
    })();
    if output != Ok(true) {
        for fd in fds {
            files.close(fd);
        }
        return output.map(|_| -EFAULT);
    }
    Ok(received.count as i64)
}

pub(super) fn receive_from(args: [u64; 6]) -> Result<i64, Pending> {
    let [fd, address, len, flags, source, source_len] = args;
    let anonymous = source == 0 && source_len == 0;
    let stream = match look_up(fd as i32) {
        Ok(Route::Inet(found)) => return inet::exchange(&found, args, false),
        Ok(Route::Stream(stream, waits)) if anonymous && stream.paired => {
            return pair_transfer(&stream, waits, address as usize, len, flags, false);
        }
        Ok(Route::Packets(socket)) => {
            if !anonymous {
                return Err(Pending("endereço no recebimento de pacote Unix anônimo"));
            }
            return packets::receive_buffer(&socket, address as usize, len as usize, flags);
        }
        Ok(Route::Stream(stream, _)) => stream,
        Err(errno) => return Ok(errno),
    };
    if stream.is_property_service()
        && flags == MSG_WAITALL
        && len == 4
        && source == 0
        && source_len == 0
    {
        if !SPACE.lock().unwrap_or_else(|e| e.into_inner()).accessible(
            address as usize,
            len as usize,
            true,
        )? {
            return Ok(-EFAULT);
        }
        let mut status = [0; 4];
        let count = match stream.connected.receive_property_status(&mut status) {
            Ok(count) => count,
            Err(error) => {
                eprintln!("property service: receive failed kind={:?}", error.kind());
                return transport_error(error);
            }
        };
        if count != status.len() {
            eprintln!("property service: short status bytes={count}");
        }
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        return Ok(
            if write_guest(&space, address as usize, &status[..count])? {
                count as i64
            } else {
                -EFAULT
            },
        );
    }
    if source != 0
        || source_len != 0
        || flags & !(MSG_PEEK | MSG_DONTWAIT) != 0
        || len > MAX_PAYLOAD as u64
    {
        return Err(Pending("recvfrom fora do perfil de stream Unix concedida"));
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if len != 0 && !space.accessible(address as usize, len as usize, true)? {
        return Ok(-EFAULT);
    }
    let mut payload = vec![0; len as usize];
    let result = match stream
        .connected
        .receive(&mut payload, flags & MSG_PEEK != 0, false)
    {
        Ok(result) => result,
        Err(error) => return transport_error(error),
    };
    Ok(
        if write_guest(&space, address as usize, &payload[..result.count])? {
            result.count as i64
        } else {
            -EFAULT
        },
    )
}

pub(super) fn send_to(args: [u64; 6]) -> Result<i64, Pending> {
    let [fd, address, len, flags, destination, destination_len] = args;
    let found = look_up(fd as i32);
    if let Ok(Route::Inet(found)) = &found {
        return inet::exchange(found, args, true);
    }
    if destination != 0 || destination_len != 0 {
        return Err(Pending("endereço no envio de pacote Unix anônimo"));
    }
    match found {
        Ok(Route::Stream(stream, waits)) if stream.paired => {
            pair_transfer(&stream, waits, address as usize, len, flags, true)
        }
        Ok(Route::Packets(socket)) => packets::send_buffer(&socket, address as usize, len, flags),
        Ok(_) => Err(Pending("sendto fora do perfil de pacotes Unix")),
        Err(errno) => Ok(errno),
    }
}

fn wait(stream: &impl AsFd, waits: bool, flags: u64, write: bool) -> io::Result<()> {
    if !waits || flags & MSG_DONTWAIT != 0 {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    fd_events::poll_one(
        Interest {
            fd: stream.as_fd(),
            read: !write,
            write,
        },
        None,
    )
    .map(drop)
}

/// `write` to a number that may be something else.
pub(super) fn pair_io(
    fd: i32,
    address: usize,
    len: u64,
    flags: u64,
    write: bool,
) -> Option<Result<i64, Pending>> {
    let (stream, waits) = {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        let stream = files.unix_stream(fd).filter(|s| s.paired)?;
        let status = files.fcntl(fd, 3).ok()?;
        (stream, status & SOCK_NONBLOCK as i64 == 0)
    };
    Some(pair_transfer(&stream, waits, address, len, flags, write))
}

// FileBridge uses read/write on an anonymous stream. Like packet
// sockets, wait only after EAGAIN and never under FILES or SPACE.
fn pair_transfer(
    stream: &Endpoint,
    waits: bool,
    address: usize,
    len: u64,
    flags: u64,
    write: bool,
) -> Result<i64, Pending> {
    if len > MAX_PAYLOAD as u64
        || flags & !(MSG_DONTWAIT | if write { MSG_NOSIGNAL } else { MSG_PEEK }) != 0
    {
        return Err(Pending(
            "anonymous Unix stream flags or length outside profile",
        ));
    }
    if len == 0 {
        return Ok(0);
    }
    let mut bytes = vec![0; len as usize];
    {
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        if !(if write {
            read_guest(&space, address, &mut bytes)?
        } else {
            space.accessible(address, bytes.len(), true)?
        }) {
            return Ok(-EFAULT);
        }
    }
    loop {
        let result = if write {
            stream.connected.send(&bytes)
        } else {
            stream
                .connected
                .receive(&mut bytes, flags & MSG_PEEK != 0, false)
                .map(|r| r.count)
        };
        match result {
            Ok(n) => {
                if !write
                    && !write_guest(
                        &SPACE.lock().unwrap_or_else(|e| e.into_inner()),
                        address,
                        &bytes[..n],
                    )?
                {
                    return Ok(-EFAULT);
                }
                return Ok(n as i64);
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                if let Err(e) = wait(stream, waits, flags, write) {
                    return transport_error(e);
                }
            }
            Err(e) => return transport_error(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn netd_socket_diagnostics_are_unavailable_without_a_subscription() {
        assert_eq!(create([16, 0x802, 4, 0, 0, 0]), Ok(-EAFNOSUPPORT));
        assert!(create([16, 0x802, 1, 0, 0, 0]).is_err());
        assert!(create([16, SOCK_STREAM, 4, 0, 0, 0]).is_err());
    }

    #[test]
    fn nsd_route_monitor_cannot_subscribe_to_host_address_changes() {
        assert_eq!(create([16, 0x802, 0, 0, 0, 0]), Ok(-EAFNOSUPPORT));
        // `getifaddrs` in an app.
        assert_eq!(create([16, 0x80003, 0, 0, 0, 0]), Ok(-EAFNOSUPPORT));
        assert!(create([16, SOCK_STREAM, 0, 0, 0, 0]).is_err());
        assert!(create([16, 0x902, 0, 0, 0, 0]).is_err());
        assert!(!ip_available());
    }

    #[test]
    fn the_device_observer_can_only_bind_its_own_port_once() {
        let mut address = [0u8; 12];
        address[..4].copy_from_slice(&(AF_NETLINK as u32).to_le_bytes());
        address[4..8].copy_from_slice(&crate::platforms::process::pid().to_le_bytes());
        address[8..].fill(255);
        let bound = std::sync::atomic::AtomicBool::new(false);
        for index in [0, 2, 4, 8] {
            let mut wrong = address;
            wrong[index] ^= 1;
            assert_eq!(bind_uevent(&bound, wrong), -EINVAL);
            assert!(!bound.load(Relaxed));
        }
        assert_eq!(bind_uevent(&bound, address), 0);
        assert_eq!(bind_uevent(&bound, address), -EINVAL);
        assert!(
            fd_events::poll(&[], Some(std::time::Duration::from_millis(1)))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn uevent_observer_has_no_kernel_device_events() {
        // uevent_open_socket: SOCK_DGRAM | SOCK_CLOEXEC, NETLINK_KOBJECT_UEVENT.
        assert_eq!(create([16, 0x80002, 15, 0, 0, 0]), Ok(-EAFNOSUPPORT));
        assert_eq!(create([16, SOCK_DGRAM, 15, 0, 0, 0]), Ok(-EAFNOSUPPORT));
        // Only datagram sockets of the listed protocols; others stay pending.
        assert!(create([16, SOCK_STREAM, 15, 0, 0, 0]).is_err());
        assert!(create([16, 0x802, 16, 0, 0, 0]).is_err());
    }

    #[test]
    fn multicast_probe_reports_absent_ipv6_without_admitting_other_protocols() {
        assert!(!ip_available());
        for flags in [0, SOCK_CLOEXEC, SOCK_NONBLOCK, SOCK_CLOEXEC | SOCK_NONBLOCK] {
            assert_eq!(create([10, 3 | flags, 58, 0, 0, 0]), Ok(-EAFNOSUPPORT));
        }
        for (family, kind, protocol) in [(2, 3, 58), (10, 3, 6), (10, 2, 58), (10, 0x103, 58)] {
            assert!(create([family, kind, protocol, 0, 0, 0]).is_err());
        }
    }

    #[test]
    fn only_an_app_has_an_answer_about_the_network() {
        assert_eq!(app_grant(10_009, false), Some(false));
        assert_eq!(app_grant(1_010_009, true), Some(true));
        // The system is not refused as an app would be. It has no profile.
        assert_eq!(app_grant(1000, true), None);
        assert_eq!(app_grant(1_001_000, true), None);
    }

    /// The answers of Android 15, from tests/differential/network.expected.
    #[test]
    fn an_app_is_refused_in_the_order_of_the_kernel() {
        const INVALID: Option<i64> = Some(-EINVAL);
        const DENIED: Option<i64> = Some(-EACCES);
        const FAMILY: Option<i64> = Some(-EAFNOSUPPORT);
        const TYPE: Option<i64> = Some(-94);
        for (family, kind, protocol, expected) in [
            (77, 77, 0, INVALID),
            (77, 15, 0, FAMILY),
            (u64::from(u32::MAX), 1, 0, FAMILY),
            (2, 15, 0, INVALID),
            (17, 1, 0, DENIED),
            (45, 1, 0, DENIED),
            (16, 2, 0, None),
            (16, 2, 4, DENIED),
            (16, 2, 99, DENIED),
            (16, 1, 0, TYPE),
            (1, 1 | SOCK_NONBLOCK | SOCK_CLOEXEC, 0, None),
            (1, 3, 0, None),
            (1, 5, 1, None),
            (1, 4, 0, DENIED),
            (1, 1, 9, Some(-93)),
            (2, 1, 0, None),
            (10, 2, 0, None),
        ] {
            assert_eq!(app_refusal(family, kind, protocol), expected, "{family} {kind} {protocol}");
        }
    }

    #[test]
    fn netd_control_does_not_admit_ip_sockets() {
        for family in [2, 10] {
            for kind in [SOCK_STREAM, SOCK_DGRAM] {
                assert!(create([family, kind, 0, 0, 0, 0]).is_err());
            }
        }
    }

    #[test]
    fn reports_unavailable_datagram_family() {
        let request = [
            AF_UNIX,
            SOCK_DGRAM | SOCK_CLOEXEC | SOCK_NONBLOCK,
            0,
            0,
            0,
            0,
        ];
        for flags in [0, SOCK_CLOEXEC, SOCK_NONBLOCK, SOCK_CLOEXEC | SOCK_NONBLOCK] {
            let mut datagram = request;
            datagram[1] = SOCK_DGRAM | flags;
            assert_eq!(create(datagram), Ok(-EAFNOSUPPORT));
        }
        let mut other = request;
        other[0] = 2;
        assert!(create(other).is_err());
    }
}
