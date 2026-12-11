//! Connected `SOCK_SEQPACKET` sockets: each call moves one packet, whole.
use super::{
    EFAULT, EINVAL, FILES, IOVEC_SIZE, MAX_IOVECS, MSG_CMSG_CLOEXEC, MSG_DONTWAIT, MSG_NOSIGNAL,
    MSG_PEEK, MSGHDR_SIZE, Pending, SPACE, read_guest, read_u64, rights, transport_error,
    write_guest,
};
use crate::platforms::{
    fd_events::{self, Interest},
    packet_stream::{MAX_PACKET, Packet, PacketStream},
};
use std::{io, os::fd::AsFd, sync::Arc};

pub(in crate::subsystems::linux) const SOCK_SEQPACKET: u64 = 5;
const MSG_CTRUNC: u64 = 8;
const MSG_TRUNC: u64 = 0x20;

/// A guest descriptor, and whether its calls wait.
type Socket = (Arc<PacketStream>, bool);

pub(super) fn find(fd: i32) -> Option<Socket> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .unix_packets(fd)
}

fn wait((stream, waits): &Socket, flags: u64, write: bool) -> io::Result<()> {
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

fn send(socket: &Socket, packet: &[u8], flags: u64) -> Result<i64, Pending> {
    loop {
        let error = match socket.0.send(packet) {
            Ok(count) => return Ok(count as i64),
            Err(error) => error,
        };
        if error.kind() != io::ErrorKind::WouldBlock {
            return transport_error(error);
        }
        if let Err(error) = wait(socket, flags, true) {
            return transport_error(error);
        }
    }
}

/// None once the other side is gone.
fn receive(socket: &Socket, packet: &mut [u8], flags: u64) -> io::Result<Option<Packet>> {
    loop {
        match socket.0.receive(packet, flags & MSG_PEEK != 0) {
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => wait(socket, flags, false)?,
            result => return result,
        }
    }
}

pub(in crate::subsystems::linux) fn try_read(
    fd: i32,
    address: usize,
    len: usize,
) -> Option<Result<i64, Pending>> {
    let socket = find(fd)?;
    let read = || {
        let ready = SPACE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .accessible(address, len, true)?;
        if len != 0 && !ready {
            return Ok(-EFAULT);
        }
        let mut packet = vec![0; len.min(MAX_PACKET)];
        let count = match receive(&socket, &mut packet, 0) {
            Ok(received) => received.map_or(0, |packet| packet.count),
            Err(error) => return transport_error(error),
        };
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        Ok(if write_guest(&space, address, &packet[..count])? {
            count as i64
        } else {
            -EFAULT
        })
    };
    Some(read())
}

pub(in crate::subsystems::linux) fn try_write(
    fd: i32,
    address: usize,
    count: u64,
) -> Option<Result<i64, Pending>> {
    let socket = find(fd)?;
    let write = || {
        if count > MAX_PACKET as u64 {
            return Ok(-90); // EMSGSIZE
        }
        let mut packet = vec![0; count as usize];
        if !read_guest(
            &SPACE.lock().unwrap_or_else(|e| e.into_inner()),
            address,
            &mut packet,
        )? {
            return Ok(-EFAULT);
        }
        send(&socket, &packet, 0)
    };
    Some(write())
}

pub(super) fn message(
    socket: &Socket,
    at: usize,
    flags: u64,
    receiving: bool,
) -> Result<i64, Pending> {
    let allowed = MSG_DONTWAIT
        | MSG_NOSIGNAL
        | if receiving {
            // MSG_CTRUNC only comes out of a call, but libbase also passes it in.
            MSG_PEEK | MSG_CMSG_CLOEXEC | MSG_TRUNC | MSG_CTRUNC
        } else {
            0
        };
    if flags & !allowed != 0 || (!receiving && flags & MSG_NOSIGNAL == 0) {
        return Err(Pending("flags da mensagem de pacote fora do perfil"));
    }
    let mut header = [0; MSGHDR_SIZE];
    let mut ranges = Vec::new();
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !read_guest(&space, at, &mut header)? {
        return Ok(-EFAULT);
    }
    if read_u64(&header, 0) != 0 {
        return Err(Pending("mensagem de pacote com endereço"));
    }
    if !receiving && read_u64(&header, 40) != 0 {
        let mut control = vec![0; (read_u64(&header, 40) as usize).min(rights::MAX_CONTROL + 1)];
        if !read_guest(&space, read_u64(&header, 32) as usize, &mut control)? {
            return Ok(-EFAULT);
        }
        // libbase writes every packet with rights over no descriptor.
        if rights::decode(&control).is_none_or(|fds| !fds.is_empty()) {
            return Err(Pending("mensagem de pacote com descritores"));
        }
    }
    let count = read_u64(&header, 24) as usize;
    if count > MAX_IOVECS {
        return Ok(-90); // EMSGSIZE
    }
    let mut entries = vec![0; count * IOVEC_SIZE];
    if !read_guest(&space, read_u64(&header, 16) as usize, &mut entries)? {
        return Ok(-EFAULT);
    }
    let mut total = 0usize;
    for entry in entries.chunks_exact(IOVEC_SIZE) {
        let (address, len) = (read_u64(entry, 0) as usize, read_u64(entry, 8) as usize);
        if receiving && len != 0 && !space.accessible(address, len, true)? {
            return Ok(-EFAULT);
        }
        let Some(sum) = total.checked_add(len) else {
            return Ok(-EINVAL);
        };
        total = sum;
        ranges.push((address, len));
    }
    if !receiving {
        if total > MAX_PACKET {
            return Ok(-90); // EMSGSIZE
        }
        let mut packet = vec![0; total];
        let mut offset = 0;
        for (address, len) in ranges {
            if !read_guest(&space, address, &mut packet[offset..offset + len])? {
                return Ok(-EFAULT);
            }
            offset += len;
        }
        drop(space);
        return send(socket, &packet, flags);
    }
    if !space.accessible(at, MSGHDR_SIZE, true)? {
        return Ok(-EFAULT);
    }
    drop(space);
    let mut packet = vec![0; total.min(MAX_PACKET)];
    let received = match receive(socket, &mut packet, flags) {
        Ok(received) => received.unwrap_or_default(),
        Err(error) => return transport_error(error),
    };
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut offset = 0;
    for (address, capacity) in ranges {
        let len = capacity.min(received.count - offset);
        if !write_guest(&space, address, &packet[offset..offset + len])? {
            return Ok(-EFAULT);
        }
        offset += len;
    }
    // No address and no ancillary data come with a packet of this profile.
    let truncated = received.count < received.size;
    let result = if truncated { MSG_TRUNC as u32 } else { 0 };
    Ok(
        if write_guest(&space, at + 8, &0u32.to_le_bytes())?
            && write_guest(&space, at + 40, &0u64.to_le_bytes())?
            && write_guest(&space, at + 48, &result.to_le_bytes())?
        {
            // The caller may ask for the length the packet had.
            (if flags & MSG_TRUNC != 0 {
                received.size
            } else {
                received.count
            }) as i64
        } else {
            -EFAULT
        },
    )
}
