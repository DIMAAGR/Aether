//! Connected `SOCK_SEQPACKET` sockets: each call moves one packet, whole.
use super::{
    EFAULT, EINVAL, FILES, IOVEC_SIZE, MAX_IOVECS, MSG_CMSG_CLOEXEC, MSG_DONTWAIT, MSG_NOSIGNAL,
    MSG_PEEK, MSGHDR_SIZE, Pending, SPACE, read_guest, read_u64, rights, transport_error,
    write_guest,
};
use crate::platforms::packet_stream::{MAX_PACKET, Packet, PacketStream};
use std::{
    io,
    os::fd::{AsFd, BorrowedFd},
    sync::Arc,
};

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

fn send(socket: &Socket, packet: &[u8], flags: u64) -> Result<i64, Pending> {
    send_with_files(socket, packet, flags, &[])
}

fn send_with_files(
    socket: &Socket,
    packet: &[u8],
    flags: u64,
    files: &[BorrowedFd<'_>],
) -> Result<i64, Pending> {
    loop {
        let error = match socket.0.send_files(packet, files) {
            Ok(count) => return Ok(count as i64),
            Err(error) => error,
        };
        if error.kind() != io::ErrorKind::WouldBlock {
            #[cfg(feature = "runner-diagnostics")]
            eprintln!(
                "seqpacket send error: bytes={} kind={:?} errno={:?}",
                packet.len(),
                error.kind(),
                error.raw_os_error()
            );
            return transport_error(error);
        }
        if let Err(error) = super::wait(&socket.0, socket.1, flags, true) {
            #[cfg(feature = "runner-diagnostics")]
            eprintln!(
                "seqpacket send wait error: bytes={} kind={:?} errno={:?}",
                packet.len(),
                error.kind(),
                error.raw_os_error()
            );
            return transport_error(error);
        }
    }
}

/// None once the other side is gone.
fn receive(socket: &Socket, packet: &mut [u8], flags: u64) -> io::Result<Option<Packet>> {
    loop {
        match socket.0.receive(packet, flags & MSG_PEEK != 0) {
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                super::wait(&socket.0, socket.1, flags, false)?
            }
            result => return result,
        }
    }
}

pub(in crate::subsystems::linux) fn try_read(
    fd: i32,
    address: usize,
    len: usize,
) -> Option<Result<i64, Pending>> {
    Some(receive_buffer(&find(fd)?, address, len, 0))
}

pub(super) fn receive_buffer(
    socket: &Socket,
    address: usize,
    len: usize,
    flags: u64,
) -> Result<i64, Pending> {
    if flags & !(MSG_DONTWAIT | MSG_PEEK | MSG_TRUNC) != 0 {
        return Err(Pending("flags de recebimento de pacote fora do perfil"));
    }
    let ready = SPACE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .accessible(address, len, true)?;
    if len != 0 && !ready {
        return Ok(-EFAULT);
    }
    let mut bytes = vec![0; len.min(MAX_PACKET)];
    let result = match receive(socket, &mut bytes, flags) {
        Ok(result) => result.unwrap_or_default(),
        Err(error) => return transport_error(error),
    };
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    Ok(if write_guest(&space, address, &bytes[..result.count])? {
        (if flags & MSG_TRUNC != 0 {
            result.size
        } else {
            result.count
        }) as i64
    } else {
        -EFAULT
    })
}

pub(in crate::subsystems::linux) fn try_write(
    fd: i32,
    address: usize,
    count: u64,
) -> Option<Result<i64, Pending>> {
    Some(send_buffer(&find(fd)?, address, count, 0))
}

pub(super) fn send_buffer(
    socket: &Socket,
    address: usize,
    count: u64,
    flags: u64,
) -> Result<i64, Pending> {
    if flags & !(MSG_DONTWAIT | MSG_NOSIGNAL) != 0 {
        return Err(Pending("flags de envio de pacote fora do perfil"));
    }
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
    send(socket, &packet, flags)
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
    if flags & !allowed != 0 || (!receiving && !socket.0.local() && flags & MSG_NOSIGNAL == 0) {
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
    let control_at = read_u64(&header, 32) as usize;
    let control_len = read_u64(&header, 40) as usize;
    let mut resources = Vec::new();
    if !receiving && control_len != 0 {
        if control_len > rights::MAX_CONTROL + 7 {
            return Ok(-EINVAL);
        }
        let mut control = vec![0; control_len];
        if !read_guest(&space, control_at, &mut control)? {
            return Ok(-EFAULT);
        }
        let Some(fds) = rights::decode(&control) else {
            return Ok(-EINVAL);
        };
        if !fds.is_empty() && !socket.0.local() {
            return Ok(-super::EACCES);
        }
        if fds.len() > rights::LIMIT {
            return Ok(-EINVAL);
        }
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        for fd in fds {
            let Some(file) = files.transferable_file(fd) else {
                return Ok(if files.fcntl(fd, 1) == Ok(-super::EBADF) {
                    -super::EBADF
                } else {
                    -super::EACCES
                });
            };
            resources.push(file);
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
        let files: Vec<_> = resources.iter().map(|file| file.as_ref().as_fd()).collect();
        return send_with_files(socket, &packet, flags, &files);
    }
    if !space.accessible(at, MSGHDR_SIZE, true)? {
        return Ok(-EFAULT);
    }
    let capacity = control_len.min(rights::MAX_CONTROL);
    if capacity != 0 && !space.accessible(control_at, capacity, true)? {
        return Ok(-EFAULT);
    }
    if socket.0.local() && capacity != 0 && flags & MSG_PEEK != 0 {
        return Err(Pending("MSG_PEEK com descritores no canal de pacotes"));
    }
    drop(space);
    let mut packet = vec![0; total.min(MAX_PACKET)];
    let (received, native_files, mut truncated) = loop {
        match socket
            .0
            .receive_record(&mut packet, flags & MSG_PEEK != 0, capacity != 0)
        {
            Ok(received) => break received.unwrap_or_default(),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                if let Err(error) = super::wait(&socket.0, socket.1, flags, false) {
                    return transport_error(error);
                }
            }
            Err(error) => return transport_error(error),
        }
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
    let slots = capacity.saturating_sub(rights::HEADER) / 4;
    let mut accepted = Vec::new();
    for file in native_files {
        if accepted.len() < slots
            && crate::platforms::unix_rights::read_only_regular(&file).unwrap_or(false)
        {
            accepted.push(file);
        } else {
            truncated = true;
        }
    }
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let fds = files
        .publish_transferred(accepted, flags & MSG_CMSG_CLOEXEC != 0)
        .unwrap_or_else(|| {
            truncated = true;
            Vec::new()
        });
    let control = rights::encode(&fds, capacity);
    let result = (u32::from(received.count < received.size) * MSG_TRUNC as u32)
        | (u32::from(truncated) * MSG_CTRUNC as u32);
    let copied = (|| -> Result<bool, Pending> {
        Ok(write_guest(&space, at + 8, &0u32.to_le_bytes())?
            && write_guest(&space, at + 40, &(control.len() as u64).to_le_bytes())?
            && write_guest(&space, at + 48, &result.to_le_bytes())?
            && write_guest(&space, control_at, &control)?)
    })();
    if copied != Ok(true) {
        for fd in fds {
            files.close(fd);
        }
        return copied.map(|_| -EFAULT);
    }
    Ok((if flags & MSG_TRUNC != 0 {
        received.size
    } else {
        received.count
    }) as i64)
}
