//! Disponibilidade de famílias de socket no perfil de execução convidado.

use super::{AddressSpace, FILES, Pending, SPACE};
use crate::platforms::packet_stream::PacketStream;
use crate::platforms::{
    fd_events::{self, Interest},
    memory::copy,
};
use crate::subsystems::linux::errno::{EACCES, EBADF, EFAULT, EINVAL};
use std::{
    io,
    net::Shutdown,
    os::fd::AsFd,
    sync::{Arc, atomic::Ordering::Relaxed},
};
pub(super) mod inet;
mod local;
pub(super) mod netlink;
pub(super) mod packets;
mod rights;
pub(super) use rights::Endpoint;

const AF_UNIX: u64 = 1;
const AF_INET6: u64 = 10;
const SOCK_RAW: u64 = 3;
const IPPROTO_ICMPV6: u64 = 58;
const AF_NETLINK: u64 = 16;
const NETLINK_ROUTE: u64 = 0;
const NETLINK_INET_DIAG: u64 = 4;
const NETLINK_KOBJECT_UEVENT: u64 = 15;
const SOCK_STREAM: u64 = 1;
const SOCK_DGRAM: u64 = 2;
const SOCK_NONBLOCK: u64 = 0o4000;
const SOCK_CLOEXEC: u64 = 0o2000000;
const EAFNOSUPPORT: i64 = 97;
const ENOTSOCK: i64 = 88;
const ENOENT: i64 = 2;
const EPROTOTYPE: i64 = 91;
const ECONNREFUSED: i64 = 111;
const MSG_PEEK: u64 = 2;
const MSG_CTRUNC: u64 = 8;
const MSG_TRUNC: u64 = 0x20;
const MSG_DONTWAIT: u64 = 0x40;
const MSG_NOSIGNAL: u64 = 0x4000;
const MSG_WAITALL: u64 = 0x100;
const MSG_CMSG_CLOEXEC: u64 = 0x40000000;
const MAX_PAYLOAD: usize = 1024 * 1024;
const MAX_IOVECS: usize = 1024;
const MSGHDR_SIZE: usize = 56;
const IOVEC_SIZE: usize = 16;
const SOL_SOCKET: u64 = 1;
const SO_SNDBUF: u64 = 7;
const SO_RCVBUF: u64 = 8;

fn endpoint(fd: i32) -> Result<Arc<Endpoint>, i64> {
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    files.unix_stream(fd).ok_or_else(|| {
        if files.fcntl(fd, 1) == Ok(-EBADF) {
            -EBADF
        } else {
            -ENOTSOCK
        }
    })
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
    if let Some(result) = inet::message(args, receiving) {
        return result;
    }
    if let Some(socket) = packets::find(fd as i32) {
        return packets::message(&socket, at as usize, flags, receiving);
    }
    let stream = match endpoint(fd as i32) {
        Ok(stream) => stream,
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
    let ranges = entries
        .chunks_exact(IOVEC_SIZE)
        .map(|entry| (read_u64(entry, 0) as usize, read_u64(entry, 8) as usize))
        .collect::<Vec<_>>();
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
    if let Some(result) = inet::buffer(args, false) {
        return result;
    }
    if source == 0
        && source_len == 0
        && let Some(result) = pair_io(fd as i32, address as usize, len, flags, false)
    {
        return result;
    }
    if let Some(socket) = packets::find(fd as i32) {
        if source != 0 || source_len != 0 {
            return Err(Pending("endereço no recebimento de pacote Unix anônimo"));
        }
        return packets::receive_buffer(&socket, address as usize, len as usize, flags);
    }
    let stream = match endpoint(fd as i32) {
        Ok(stream) => stream,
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
    if let Some(result) = inet::buffer(args, true) {
        return result;
    }
    if destination != 0 || destination_len != 0 {
        return Err(Pending("endereço no envio de pacote Unix anônimo"));
    }
    if let Some(result) = pair_io(fd as i32, address as usize, len, flags, true) {
        return result;
    }
    let Some(socket) = packets::find(fd as i32) else {
        return match endpoint(fd as i32) {
            Err(errno) => Ok(errno),
            Ok(_) => Err(Pending("sendto fora do perfil de pacotes Unix")),
        };
    };
    packets::send_buffer(&socket, address as usize, len, flags)
}

fn wait(stream: &impl AsFd, waits: bool, flags: u64, write: bool) -> io::Result<()> {
    if !waits || flags & MSG_DONTWAIT != 0 {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    fd_events::poll(
        &[Interest {
            fd: stream.as_fd(),
            read: !write,
            write,
        }],
        None,
    )
    .map(drop)
}

// FileBridge uses read/write on an anonymous stream. Like packet
// sockets, wait only after EAGAIN and never under FILES or SPACE.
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
    Some((|| {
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
                    if let Err(e) = wait(&stream, waits, flags, write) {
                        return transport_error(e);
                    }
                }
                Err(e) => return transport_error(e),
            }
        }
    })())
}

pub(super) fn pair(args: [u64; 6]) -> Result<i64, Pending> {
    let [family, kind, protocol, output, ..] = args;
    if family != AF_UNIX {
        return Ok(-EAFNOSUPPORT);
    }
    let flags = kind & (SOCK_CLOEXEC | SOCK_NONBLOCK);
    if !matches!(kind & !flags, packets::SOCK_SEQPACKET | SOCK_STREAM) {
        return Ok(-94); // ESOCKTNOSUPPORT
    }
    if !matches!(protocol, 0 | AF_UNIX) {
        return Ok(-93); // EPROTONOSUPPORT
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(output as usize, 8, true)? {
        return Ok(-EFAULT);
    }
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let published = if kind & !flags == SOCK_STREAM {
        Endpoint::pair().map(|pair| files.publish_stream_pair(pair, flags as u32))
    } else {
        PacketStream::pair().map(|pair| files.publish_packet_pair(pair, flags as u32))
    };
    let Some([first, second]) = (match published {
        Ok(fds) => fds,
        Err(error) => return Ok(-super::errno::of(&error)),
    }) else {
        return Ok(-24);
    };
    let mut fds = [0; 8];
    fds[..4].copy_from_slice(&first.to_le_bytes());
    fds[4..].copy_from_slice(&second.to_le_bytes());
    // SAFETY: SPACE still guards the writable range validated above.
    if !unsafe { copy::write(output as usize, &fds) } {
        files.close(first);
        files.close(second);
        return Ok(-EFAULT);
    }
    Ok(0)
}

fn admitted_family(family: u64) -> bool {
    family == AF_UNIX
}

pub(crate) fn ip_available() -> bool {
    const AF_INET: u64 = 2;
    admitted_family(AF_INET) || admitted_family(AF_INET6)
}

// The first app uid, Process.FIRST_APPLICATION_UID.
const FIRST_APPLICATION_UID: u32 = 10000;

/// Whether the process is of an app, and whether it holds INTERNET.
fn app_network() -> Option<bool> {
    app_network_of(&FILES.lock().unwrap_or_else(|e| e.into_inner()))
}

fn app_network_of(files: &super::descriptors::Descriptors) -> Option<bool> {
    app_grant(files.guest_uid(), files.network.is_some())
}

fn app_grant(uid: u32, granted: bool) -> Option<bool> {
    (uid % 100_000 >= FIRST_APPLICATION_UID).then_some(granted)
}

/// What `__sys_socket` and the policy of `untrusted_app` answer before the
/// family creates anything, in the order of the kernel.
fn app_refusal(family: u64, kind: u64, protocol: u64) -> Option<i64> {
    const FAMILIES: u64 = 46;
    const TYPES: u64 = 11;
    const TYPE_MASK: u64 = 0xf;
    const SOCK_RDM: u64 = 4;
    let flags = kind & !TYPE_MASK;
    let kind = kind & TYPE_MASK;
    if flags & !(SOCK_CLOEXEC | SOCK_NONBLOCK) != 0 {
        return Some(-EINVAL);
    }
    if family >= FAMILIES {
        return Some(-EAFNOSUPPORT);
    }
    if kind >= TYPES {
        return Some(-EINVAL);
    }
    match family {
        2 | AF_INET6 => None,
        AF_NETLINK if protocol != NETLINK_ROUTE => Some(-EACCES),
        AF_NETLINK if !matches!(kind, SOCK_DGRAM | SOCK_RAW) => Some(-94),
        AF_NETLINK => None,
        AF_UNIX if matches!(kind, 0 | SOCK_RDM..=10) && kind != packets::SOCK_SEQPACKET => {
            Some(-EACCES)
        }
        AF_UNIX if !matches!(protocol, 0 | AF_UNIX) => Some(-93),
        AF_UNIX => None,
        _ => Some(-EACCES),
    }
}

pub(super) fn create(args: [u64; 6]) -> Result<i64, Pending> {
    // The ABI passes three integers of 32 bits.
    let [family, kind, protocol] = [args[0], args[1], args[2]].map(|arg| u64::from(arg as u32));
    let app = app_network();
    if app.is_some()
        && let Some(errno) = app_refusal(family, kind, protocol)
    {
        return Ok(errno);
    }
    if app.is_some() && family == AF_NETLINK {
        let flags = kind & (SOCK_CLOEXEC | SOCK_NONBLOCK);
        return Ok(inet::publish(inet::Socket::new(family, false), flags));
    }
    // `unix_create` takes its family for a protocol, and a raw one for a datagram.
    let (kind, protocol) = match (app, family) {
        (Some(_), AF_UNIX) if kind & 0xf == SOCK_RAW => (kind & !0xf | SOCK_DGRAM, 0),
        (Some(_), AF_UNIX) => (kind, 0),
        _ => (kind, protocol),
    };
    const AF_KEY: u64 = 15;
    const PF_KEY_V2: u64 = 2;
    if (family, kind, protocol) == (AF_KEY, SOCK_RAW | SOCK_CLOEXEC, PF_KEY_V2) {
        return Ok(FILES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .open_stats_barrier());
    }
    // SkDestroyListener and the NSD address monitor use different Linux
    // multicast groups. Neither has a subscription in this profile. Darwin
    // routing events would expose addresses outside the session.
    // libhardware_legacy/uevent.c uses a plain datagram. The separate
    // libcutils subscription (CLOEXEC, kernel-assigned port) stays absent.
    if (family, kind, protocol) == (AF_NETLINK, SOCK_DGRAM, NETLINK_KOBJECT_UEVENT) {
        return Ok(FILES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .open_uevent()
            .map(i64::from)
            .unwrap_or_else(|errno| errno));
    }
    if family == AF_NETLINK
        && matches!(
            protocol,
            NETLINK_INET_DIAG | NETLINK_ROUTE | NETLINK_KOBJECT_UEVENT
        )
        && matches!(
            kind & !(SOCK_NONBLOCK | SOCK_CLOEXEC),
            // `getifaddrs` of Bionic uses a raw one, with the same meaning.
            SOCK_DGRAM | SOCK_RAW
        )
    {
        return Ok(-EAFNOSUPPORT);
    }
    // MulticastRoutingCoordinatorService probes ICMPv6 before MRT6_INIT.
    // The session does not expose IPv6. Reject before allocating a descriptor,
    // never forwarding Linux AF_INET6 to a Darwin socket.
    if family == AF_INET6
        && !admitted_family(family)
        && protocol == IPPROTO_ICMPV6
        && kind & !(SOCK_NONBLOCK | SOCK_CLOEXEC) == SOCK_RAW
    {
        return Ok(-EAFNOSUPPORT);
    }
    if matches!(family, 2 | AF_INET6)
        && !admitted_family(family)
        && let Some(granted) = app
    {
        return Ok(inet::create(family, kind, protocol, granted));
    }
    if !admitted_family(family) {
        return Err(Pending("família de socket fora do perfil"));
    }
    if family == AF_UNIX && kind & !(SOCK_CLOEXEC | SOCK_NONBLOCK) == SOCK_DGRAM && protocol == 0 {
        // logd is the only datagram socket there is. Without it the logs of
        // Bionic follow their own fallback.
        let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        if !files.has_log() {
            return Ok(-EAFNOSUPPORT);
        }
        let flags = kind & (SOCK_CLOEXEC | SOCK_NONBLOCK);
        return Ok(files
            .publish_unconnected_unix(SOCK_DGRAM, flags as u32)
            .map_or(-24, i64::from));
    }
    let flags = kind & (SOCK_CLOEXEC | SOCK_NONBLOCK);
    let kind = kind & !flags;
    let admitted = match kind {
        SOCK_STREAM => flags & SOCK_NONBLOCK == 0 || app.is_some(),
        packets::SOCK_SEQPACKET => true,
        _ => false,
    };
    if family == AF_UNIX && admitted && protocol == 0 {
        let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        // Reservar um descritor desconectado não abre um socket no host.
        return Ok(files
            .publish_unconnected_unix(kind, flags as u32)
            .map(i64::from)
            .unwrap_or(-24));
    }
    Err(Pending(
        "família, tipo ou protocolo de socket fora do perfil",
    ))
}

fn with_unix_name(
    address: u64,
    len: u64,
    operation: impl FnOnce(&[u8]) -> Result<i64, Pending>,
) -> Result<i64, Pending> {
    if !(3..=110).contains(&len) {
        return Ok(-EINVAL);
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut packed = [0; 110];
    let packed = &mut packed[..len as usize];
    if !space.accessible(address as usize, packed.len(), false)?
        || !copy::read(address as usize, packed)
    {
        return Ok(-EFAULT);
    }
    if u16::from_le_bytes([packed[0], packed[1]]) != AF_UNIX as u16 {
        return Ok(-EAFNOSUPPORT);
    }
    let path = &packed[2..];
    // An abstract name starts with a zero, and its length says where it ends.
    let end = match path.iter().position(|&byte| byte == 0) {
        Some(0) | None => path.len(),
        Some(end) => end,
    };
    let endpoint = &path[..end];
    drop(space);
    operation(endpoint)
}

fn bind_uevent(bound: &std::sync::atomic::AtomicBool, address: [u8; 12]) -> i64 {
    let [family, port, groups] =
        [0, 4, 8].map(|i| u32::from_le_bytes(address[i..i + 4].try_into().unwrap()));
    if family != AF_NETLINK as u32
        || port != crate::platforms::process::pid() as u32
        || groups != u32::MAX
    {
        return -EINVAL;
    }
    if bound.swap(true, Relaxed) {
        -EINVAL
    } else {
        0
    }
}

pub(super) fn bind(args: [u64; 6]) -> Result<i64, Pending> {
    if let Some(result) = inet::bind(args) {
        return result;
    }
    let [fd, address, len, ..] = args;
    let observer = FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .uevent(fd as i32)
        .cloned();
    if let Some(bound) = observer {
        let mut bytes = [0; 12];
        if len != bytes.len() as u64 {
            return Ok(-EINVAL);
        }
        if !read_guest(
            &SPACE.lock().unwrap_or_else(|e| e.into_inner()),
            address as usize,
            &mut bytes,
        )? {
            return Ok(-EFAULT);
        }
        return Ok(bind_uevent(&bound, bytes));
    }
    with_unix_name(address, len, |name| {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        let Some(socket) = files.unconnected_unix(fd as i32) else {
            return if files.fcntl(fd as i32, 1) == Ok(-EBADF) {
                Ok(-EBADF)
            } else if app_network_of(&files).is_some() {
                Ok(if files.unix_stream(fd as i32).is_some() {
                    -EINVAL
                } else {
                    -ENOTSOCK
                })
            } else {
                Err(Pending("bind sem socket Unix disponível"))
            };
        };
        if socket.kind == SOCK_STREAM && files.excludes_private_name(name) {
            if name == b"/data/system/ndebugsocket" {
                eprintln!("linux: bind ndebugsocket denied by directory grant");
            }
            return Ok(-EACCES);
        }
        // LocalServerSocket, for the clients in this process.
        if files.has_app_volume() && socket.kind == SOCK_STREAM && name.first() == Some(&0) {
            let token = files.unix_connect_token(fd as i32).expect("found above");
            drop(files);
            return Ok(match inet::Socket::named(name.to_vec()) {
                Ok(server) => (FILES.lock().unwrap_or_else(|e| e.into_inner()))
                    .become_server(fd as i32, &token, server),
                Err(errno) => errno,
            });
        }
        if files.has_app_volume() {
            eprintln!("linux: bind of a local socket refused: not supported yet");
            return Ok(-EACCES);
        }
        Err(Pending("bind fora do namespace Unix concedido"))
    })
}

pub(super) fn connect(args: [u64; 6]) -> Result<i64, Pending> {
    let [fd, address, len, ..] = args;
    if let Some(result) = inet::connect(args) {
        return result;
    }
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());

    if files.unconnected_unix(fd as i32).is_none() {
        if app_network_of(&files).is_some() {
            const EISCONN: i64 = 106;
            return Ok(match files.fcntl(fd as i32, 1)? {
                flags if flags < 0 => flags,
                _ if files.unix_stream(fd as i32).is_some() => -EISCONN,
                _ => -ENOTSOCK,
            });
        }
        return Err(Pending("connect fora do namespace Unix admitido"));
    }
    drop(files);
    with_unix_name(address, len, |endpoint| {
        connect_log(fd as i32, endpoint).unwrap_or_else(|| connect_endpoint(fd as i32, endpoint))
    })
}

/// A datagram socket, which only logd receives. liblog connects it again
/// after an error.
fn connect_log(number: i32, endpoint: &[u8]) -> Option<Result<i64, Pending>> {
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let socket = files.unconnected_unix(number)?;
    if socket.kind != SOCK_DGRAM {
        return None;
    }
    Some(Ok(if endpoint == b"/dev/socket/logdw" {
        socket.log.store(true, Relaxed);
        0
    } else {
        -ENOENT
    }))
}

/// A client of a server of this process.
fn connect_local(number: i32, name: &[u8]) -> Result<i64, Pending> {
    let token = match (FILES.lock().unwrap_or_else(|e| e.into_inner())).unix_connect_token(number) {
        Ok(token) => token,
        Err(error) => return Ok(error),
    };
    let Some(server) = local::listening(&local::Place::Name(name.to_vec())) else {
        return Ok(-ECONNREFUSED);
    };
    if token.kind != SOCK_STREAM {
        return Ok(-EPROTOTYPE);
    }
    let [own, other] = match Endpoint::pair() {
        Ok(pair) => pair,
        Err(error) => return Ok(-super::errno::of(&error)),
    };
    if !server.offer(local::Arrival::Unix(other)) {
        return Ok(-ECONNREFUSED);
    }
    (FILES.lock().unwrap_or_else(|e| e.into_inner()))
        .connect_stream_endpoint(number, &token, Some(own))
}

fn connect_endpoint(number: i32, endpoint: &[u8]) -> Result<i64, Pending> {
    let Some(name) = endpoint
        .strip_prefix(b"/dev/socket/")
        .filter(|name| !name.is_empty() && !name.contains(&b'/') && !matches!(*name, b"." | b".."))
    else {
        if app_network().is_some() {
            return if endpoint.first() == Some(&0) {
                connect_local(number, endpoint)
            } else {
                Ok(-ENOENT)
            };
        }
        return Err(Pending("endpoint Unix fora do namespace projetado"));
    };
    let expected = match name {
        b"property_service" | b"zygote" | b"aether_egl" | b"dnsproxyd" => SOCK_STREAM,
        b"lmkd" => packets::SOCK_SEQPACKET,
        _ => return Ok(-ENOENT),
    };
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let token = match files.unix_connect_token(number) {
        Ok(token) => token,
        Err(error) => return Ok(error),
    };
    if token.shutdown.load(Relaxed) != 0 {
        return Err(Pending("connect de socket após shutdown fora do perfil"));
    }
    if token.kind != expected {
        return Ok(-EPROTOTYPE);
    }
    if expected == packets::SOCK_SEQPACKET {
        let Some(domain) = files.binder_domain() else {
            return Ok(-ENOENT);
        };
        drop(files);
        let connection = match domain
            .connect_lmkd()
            .and_then(crate::platforms::packet_stream::PacketStream::new)
        {
            Ok(connection) => connection,
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => return Ok(-EACCES),
            Err(_) => return Ok(-ECONNREFUSED),
        };
        return FILES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .connect_packets(number, &token, connection);
    }
    if name == b"dnsproxyd" {
        // Without the permission Bionic falls back to its own resolver and
        // gets EPERM from `socket`.
        let Some(network) = files.network.clone() else {
            return Ok(-ENOENT);
        };
        drop(files);
        let resolver = match network.open(crate::subsystems::android::netd::Wanted::Resolver) {
            Ok(Ok(stream)) => crate::platforms::unix_stream::Connected::new(stream.into()),
            _ => return Ok(-ECONNREFUSED),
        };
        return match resolver {
            Ok(stream) => FILES
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .connect_stream_endpoint(number, &token, Some(Endpoint::pair_end(stream))),
            Err(_) => Ok(-ECONNREFUSED),
        };
    }
    if name == b"aether_egl" {
        let mut files = files;
        let Some(channel) = files.egl_display.take() else {
            return Ok(-ENOENT);
        };
        // The supervisor passes one end of a private socketpair. Plain read/write
        // use pair_io and carry no descriptor grants.
        let stream = crate::platforms::unix_stream::Connected::new(channel).map(Endpoint::pair_end);
        return match stream {
            Ok(connection) => files.connect_stream_endpoint(number, &token, Some(connection)),
            Err(_) => Ok(-ECONNREFUSED),
        };
    }
    if name == b"zygote" {
        let Some(domain) = files.binder_domain() else {
            return Ok(-ENOENT);
        };
        drop(files);
        let connection = match domain
            .connect_zygote()
            .and_then(crate::platforms::unix_stream::Connected::new)
            .and_then(|s| Endpoint::new(s, Vec::new()))
        {
            Ok(stream) => stream,
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => return Ok(-EACCES),
            Err(_) => return Ok(-ECONNREFUSED),
        };
        return FILES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .connect_stream_endpoint(number, &token, Some(connection));
    }
    let Some(client) = files.property_client() else {
        let mut files = files;
        return files.connect_stream_endpoint(number, &token, None);
    };
    drop(files);
    // The grant uses the private compositor channel. No guest address reaches Darwin.
    let connection = client
        .lock()
        .map_err(|_| Pending("property service connection lock"))?
        .connect()
        .and_then(crate::platforms::unix_stream::Connected::new);
    let connection = match connection {
        Ok(stream) => Endpoint::property_service(stream),
        Err(_) => return Ok(-ECONNREFUSED),
    };
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .connect_stream_endpoint(number, &token, Some(connection))
}

pub(super) fn shutdown(args: [u64; 6]) -> Result<i64, Pending> {
    if let Some(result) = inet::shutdown(args) {
        return result;
    }
    let fd = args[0] as i32;
    let how = args[1] as i32;
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((stream, _)) = files.unix_packets(fd) {
        drop(files);
        let direction = match how {
            0 => Shutdown::Read,
            1 => Shutdown::Write,
            2 => Shutdown::Both,
            _ => return Ok(-EINVAL),
        };
        return stream
            .shutdown(direction)
            .map(|()| 0)
            .or_else(transport_error);
    }
    if let Some(socket) = files.unconnected_unix(fd) {
        if !(0..=2).contains(&how) {
            return Ok(-EINVAL);
        }
        // Linux records the shutdown even when there is no Unix peer.
        socket.shutdown.fetch_or((how + 1) as u8, Relaxed);
        return Ok(0);
    }
    let Some(endpoint) = files.unix_stream(fd) else {
        if files.unix_packets(fd).is_some() || files.unix_listener(fd).is_some() {
            return Err(Pending("shutdown de socket fora do perfil de stream"));
        }
        return Ok(if files.fcntl(fd, 1) == Ok(-EBADF) {
            -EBADF
        } else {
            -ENOTSOCK
        });
    };
    drop(files);
    let direction = match how {
        0 => Shutdown::Read,
        1 => Shutdown::Write,
        2 => Shutdown::Both,
        _ => return Ok(-EINVAL),
    };
    (endpoint.connected.shutdown(direction))
        .map(|()| 0)
        .or_else(transport_error)
}

pub(super) fn accept(args: [u64; 6]) -> Result<i64, Pending> {
    if let Some(result) = inet::accept(args) {
        return result;
    }
    let [fd, address, _, flags, ..] = args;
    {
        // Another thread may have closed it since.
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        if files.unix_listener(fd as i32).is_none() {
            let unix = files.unix_stream(fd as i32).is_some()
                || files.unconnected_unix(fd as i32).is_some();
            return Ok(match files.fcntl(fd as i32, 1)? {
                errno if errno < 0 => errno,
                _ if unix => -EINVAL,
                _ => -ENOTSOCK,
            });
        }
    }
    if address != 0 || flags != (SOCK_CLOEXEC | SOCK_NONBLOCK) {
        return Err(Pending("accept4 fora do perfil de listener Unix concedido"));
    }
    let listener = {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        let Some(listener) = files.unix_listener(fd as i32) else {
            return Ok(if files.fcntl(fd as i32, 1) == Ok(-EBADF) {
                -EBADF
            } else {
                -ENOTSOCK
            });
        };
        listener
    };
    let connection = match listener.accept() {
        Ok(connection) => connection,
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => return Ok(-EACCES),
        Err(error) => return transport_error(error),
    };
    let endpoint = Endpoint::new(connection, Vec::new())
        .map_err(|_| Pending("endpoint recebido indisponível"))?;
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    Ok(files
        .publish_unix_stream(endpoint)
        .map(i64::from)
        .unwrap_or(-24))
}

pub(super) fn get_peer_name(args: [u64; 6]) -> Result<i64, Pending> {
    let [fd, output, length, ..] = args;
    if let Some(result) = inet::name(args, true) {
        return result;
    }
    let stream = match endpoint(fd as i32) {
        Ok(stream) => stream,
        Err(errno) => return Ok(errno),
    };
    match stream.connected.has_unnamed_peer() {
        Ok(true) => {}
        Ok(false) => return Err(Pending("getpeername: endereço não projetado no convidado")),
        Err(error) => return transport_error(error),
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut count = [0; 4];
    if !read_guest(&space, length as usize, &mut count)?
        || !space.accessible(length as usize, count.len(), true)?
    {
        return Ok(-EFAULT);
    }
    let count = i32::from_le_bytes(count);
    if count < 0 {
        return Ok(-EINVAL);
    }
    // The Linux address for an unnamed AF_UNIX peer contains just sa_family.
    let address = (AF_UNIX as u16).to_le_bytes();
    let written = (count as usize).min(address.len());
    if !write_guest(&space, output as usize, &address[..written])?
        || !write_guest(
            &space,
            length as usize,
            &(address.len() as u32).to_le_bytes(),
        )?
    {
        return Ok(-EFAULT);
    }
    Ok(0)
}

/// `getsockname`. Bionic's Java layer closes a socket that a thread waits on
/// by putting one end of a local pair in its place, and that thread then asks
/// here. The servers with a name are in [`inet`].
pub(super) fn get_own_name(args: [u64; 6]) -> Result<i64, Pending> {
    if let Some(result) = inet::name(args, false) {
        return result;
    }
    let [fd, output, length, ..] = args;
    let waiting = (FILES.lock().unwrap_or_else(|e| e.into_inner()))
        .unconnected_unix(fd as i32)
        .is_some();
    if !waiting && packets::find(fd as i32).is_none() {
        if let Err(errno) = endpoint(fd as i32) {
            return Ok(errno);
        }
    }
    inet::write_sized(output, length, &(AF_UNIX as u16).to_le_bytes())
}

pub(super) fn listen(args: [u64; 6]) -> Result<i64, Pending> {
    Ok(inet::listen(args))
}

pub(super) fn get_option(args: [u64; 6]) -> Result<i64, Pending> {
    if let Some(result) = inet::get_option(args) {
        return result;
    }
    const SO_LINGER: u64 = 13;
    const SO_TYPE: u64 = 3;
    const SO_ERROR: u64 = 4;
    const SO_DOMAIN: u64 = 39;
    let [fd, level, option, output, length, ..] = args;
    const SO_PEERCRED: u64 = 17;
    if (level, option) == (SOL_SOCKET, SO_PEERCRED)
        && app_network().is_some()
        && endpoint(fd as i32).is_ok()
    {
        // The services of the system aside, both ends are of this process.
        let uid = FILES.lock().unwrap_or_else(|e| e.into_inner()).guest_uid();
        let ids = [super::process::pid() as u32, uid, uid];
        let bytes: Vec<u8> = ids.iter().flat_map(|id| id.to_le_bytes()).collect();
        return inet::write_sized(output, length, &bytes);
    }
    if level != SOL_SOCKET
        || !matches!(
            option,
            SO_DOMAIN | SO_TYPE | SO_ERROR | SO_LINGER | SO_SNDBUF | SO_RCVBUF
        )
    {
        if app_network().is_some() {
            eprintln!("linux: getsockopt {level}/{option} of a local socket refused");
            return Ok(-92); // ENOPROTOOPT
        }
        return Err(Pending("getsockopt: opção fora do perfil"));
    }
    let mut value = SOCK_STREAM;
    if let Some((stream, _)) = packets::find(fd as i32) {
        value = packets::SOCK_SEQPACKET;
        if matches!(option, SO_SNDBUF | SO_RCVBUF) {
            value = stream.buffer(option == SO_SNDBUF) as u64;
        }
    } else if let Err(errno) = endpoint(fd as i32) {
        return Ok(errno);
    } else if matches!(option, SO_SNDBUF | SO_RCVBUF) {
        return Ok(-92); // ENOPROTOOPT
    }
    match option {
        SO_DOMAIN => value = AF_UNIX,
        // A failure here is told by the call that meets it, not kept.
        SO_ERROR => value = 0,
        _ => {}
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut count = [0; 4];
    let length = length as usize;
    if !read_guest(&space, length, &mut count)? || !space.accessible(length, 4, true)? {
        return Ok(-EFAULT);
    }
    let count = i32::from_le_bytes(count);
    if count < 0 {
        return Ok(-EINVAL);
    }
    // No socket here can be told to linger, so that is two zeros.
    let mut answer = [0; 8];
    let size = if option == SO_LINGER {
        8
    } else {
        answer[..4].copy_from_slice(&(value as u32).to_le_bytes());
        4
    };
    let count = count.min(size);
    Ok(
        if write_guest(&space, output as usize, &answer[..count as usize])?
            && write_guest(&space, length, &count.to_le_bytes())?
        {
            0
        } else {
            -EFAULT
        },
    )
}

pub(super) fn set_option(args: [u64; 6]) -> Result<i64, Pending> {
    if let Some(result) = inet::set_option(args) {
        return result;
    }
    let [fd, level, option, value, length, ..] = args;
    const SO_RCVBUFFORCE: u64 = 33;
    if level == SOL_SOCKET
        && option == SO_RCVBUFFORCE
        && FILES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .uevent(fd as i32)
            .is_some()
    {
        // No CAP_NET_ADMIN. r1 attempts this optimization before bind.
        return Ok(-1); // EPERM
    }
    let Some((socket, _)) = packets::find(fd as i32) else {
        return match endpoint(fd as i32) {
            Err(errno) => Ok(errno),
            Ok(_) => Ok(-92),
        };
    };
    if level != SOL_SOCKET || !matches!(option, SO_SNDBUF | SO_RCVBUF) {
        return Ok(-92);
    }
    if length < 4 {
        return Ok(-EINVAL);
    }
    let mut size = [0; 4];
    if !read_guest(
        &SPACE.lock().unwrap_or_else(|e| e.into_inner()),
        value as usize,
        &mut size,
    )? {
        return Ok(-EFAULT);
    }
    socket
        .set_buffer(option == SO_SNDBUF, i32::from_le_bytes(size))
        .map(|()| 0)
        .or_else(transport_error)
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
