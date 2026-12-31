//! Admission and publication share the descriptor table. Callers that already
//! hold FILES use app_network_of so they never acquire the same lock twice.
use super::{
    AF_NETLINK, AF_UNIX, EACCES, EAFNOSUPPORT, EBADF, EFAULT, EINVAL, ENOTSOCK, Endpoint, FILES,
    Pending, Route, SOCK_CLOEXEC, SOCK_DGRAM, SOCK_NONBLOCK, SOCK_RAW, SOCK_STREAM, SPACE, inet,
    local, look_up, packets, read_guest, route, transport_error, write_guest,
};
use crate::platforms::{memory::copy, packet_stream::PacketStream};
use crate::subsystems::{
    guest_abi::network::{AF_INET, AF_INET6, admitted_family},
    linux::{descriptors::Descriptors, errno},
};
use std::{io, net::Shutdown, sync::atomic::Ordering::Relaxed};

const IPPROTO_ICMPV6: u64 = 58;
const NETLINK_ROUTE: u64 = 0;
const NETLINK_INET_DIAG: u64 = 4;
const NETLINK_KOBJECT_UEVENT: u64 = 15;
const ENOENT: i64 = 2;
const EPROTOTYPE: i64 = 91;
const ECONNREFUSED: i64 = 111;

pub(in crate::subsystems::linux) fn pair(args: [u64; 6]) -> Result<i64, Pending> {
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
        Err(error) => return Ok(-errno::of(&error)),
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

// The first app uid, Process.FIRST_APPLICATION_UID.
use crate::core::contracts::guest_files::at_or_above_app_uid;

/// Whether the process is of an app, and whether it holds INTERNET.
fn app_network() -> Option<bool> {
    app_network_of(&FILES.lock().unwrap_or_else(|e| e.into_inner()))
}

pub(super) fn app_network_of(files: &Descriptors) -> Option<bool> {
    app_grant(files.guest_uid(), files.network.is_some())
}

pub(super) fn app_grant(uid: u32, granted: bool) -> Option<bool> {
    at_or_above_app_uid(uid).then_some(granted)
}

/// What `__sys_socket` and the policy of `untrusted_app` answer before the
/// family creates anything, in the order of the kernel.
pub(super) fn app_refusal(family: u64, kind: u64, protocol: u64) -> Option<i64> {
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
        AF_INET | AF_INET6 => None,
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

pub(in crate::subsystems::linux) fn create(args: [u64; 6]) -> Result<i64, Pending> {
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
    if matches!(family, AF_INET | AF_INET6)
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

pub(super) fn bind_uevent(bound: &std::sync::atomic::AtomicBool, address: [u8; 12]) -> i64 {
    use crate::shared::codecs::binary::little_endian::u32_at;
    let [family, port, groups] = [0, 4, 8].map(|i| u32_at(&address, i));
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

pub(in crate::subsystems::linux) fn bind(args: [u64; 6]) -> Result<i64, Pending> {
    let [fd, address, len, ..] = args;
    let observer = {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((socket, _)) = files.inet(fd as i32) {
            drop(files);
            return inet::bind(&socket, args);
        }
        files.uevent(fd as i32).cloned()
    };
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

pub(in crate::subsystems::linux) fn connect(args: [u64; 6]) -> Result<i64, Pending> {
    let [fd, address, len, ..] = args;
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(found) = files.inet(fd as i32)
        && let Some(network) = files.network.clone()
    {
        drop(files);
        return inet::connect(&found, &network, args);
    }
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
        Err(error) => return Ok(-errno::of(&error)),
    };
    if !server.offer(local::Arrival::Unix(other)) {
        return Ok(-ECONNREFUSED);
    }
    (FILES.lock().unwrap_or_else(|e| e.into_inner())).connect_stream_endpoint(
        number,
        &token,
        Some(own),
    )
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

pub(in crate::subsystems::linux) fn shutdown(args: [u64; 6]) -> Result<i64, Pending> {
    let fd = args[0] as i32;
    let how = args[1] as i32;
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((socket, _)) = files.inet(fd) {
        drop(files);
        return Ok(inet::shutdown(&socket, args[1]));
    }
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
        if files.unix_listener(fd).is_some() {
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

pub(in crate::subsystems::linux) fn accept(args: [u64; 6]) -> Result<i64, Pending> {
    let [fd, address, _, flags, ..] = args;
    let listener = {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(found) = files.inet(fd as i32) {
            drop(files);
            return inet::accept(&found, args);
        }
        let Some(listener) = files.unix_listener(fd as i32) else {
            let unix = files.unix_stream(fd as i32).is_some()
                || files.unconnected_unix(fd as i32).is_some();
            return Ok(match files.fcntl(fd as i32, 1)? {
                errno if errno < 0 => errno,
                _ if unix => -EINVAL,
                _ => -ENOTSOCK,
            });
        };
        listener
    };
    if address != 0 || flags != (SOCK_CLOEXEC | SOCK_NONBLOCK) {
        return Err(Pending("accept4 fora do perfil de listener Unix concedido"));
    }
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

pub(in crate::subsystems::linux) fn get_peer_name(args: [u64; 6]) -> Result<i64, Pending> {
    let [fd, output, length, ..] = args;
    let stream = match look_up(fd as i32) {
        Ok(Route::Inet((socket, _))) => return inet::name(&socket, args, true),
        Ok(Route::Stream(stream, _)) => stream,
        Ok(Route::Packets(_)) => return Ok(-ENOTSOCK),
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
pub(in crate::subsystems::linux) fn get_own_name(args: [u64; 6]) -> Result<i64, Pending> {
    let [fd, output, length, ..] = args;
    {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        match route(&files, fd as i32) {
            Ok(Route::Inet((socket, _))) => {
                drop(files);
                return inet::name(&socket, args, false);
            }
            Err(errno) if files.unconnected_unix(fd as i32).is_none() => return Ok(errno),
            _ => {}
        }
    }
    inet::write_sized(output, length, &(AF_UNIX as u16).to_le_bytes())
}

pub(in crate::subsystems::linux) fn listen(args: [u64; 6]) -> Result<i64, Pending> {
    Ok(inet::listen(args))
}
