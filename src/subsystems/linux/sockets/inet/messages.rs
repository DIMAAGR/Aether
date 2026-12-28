//! Validate guest ranges under SPACE and release it before waiting on a
//! socket. A blocked transfer must not prevent another thread mapping memory.
use super::super::{
    IOVEC_SIZE, MAX_IOVECS, MAX_PAYLOAD, MSG_CMSG_CLOEXEC, MSG_CTRUNC, MSG_NOSIGNAL, MSGHDR_SIZE,
    read_u64,
};
use super::{
    EAFNOSUPPORT, EFAULT, EISCONN, ENETDOWN, EOPNOTSUPP, Found, MSG_DONTWAIT, MSG_PEEK, MSG_TRUNC,
    MSG_WAITALL, Pending, SPACE, Socket, address_bytes, find, netlink, network, read_guest,
    socket_address, write_guest, write_sized,
};

const MSG_MORE: u64 = 0x8000;
/// What one call moves through the host at a time.
const PART: usize = 256 * 1024;

/// `read` and `write`, `recvfrom` and `sendto`.
pub(in crate::subsystems::linux) fn buffer(
    args: [u64; 6],
    write: bool,
) -> Option<Result<i64, Pending>> {
    let [fd, address, len, flags, name, name_len] = args;
    let found = find(fd)?;
    Some(buffer_of(
        &found,
        [address, len, flags, name, name_len],
        write,
    ))
}

fn allowed(flags: u64, write: bool) -> bool {
    let mask = MSG_DONTWAIT
        | MSG_NOSIGNAL
        | if write {
            MSG_MORE
        } else {
            MSG_PEEK | MSG_WAITALL | MSG_TRUNC | MSG_CTRUNC | MSG_CMSG_CLOEXEC
        };
    flags & !mask == 0
}

fn buffer_of(found: &Found, args: [u64; 5], write: bool) -> Result<i64, Pending> {
    let [address, len, flags, name, name_len] = args;
    let (socket, waits) = found;
    if !allowed(flags, write) {
        return Ok(-EOPNOTSUPP);
    }
    if write
        && name != 0
        && let Err(errno) = destination(socket, address_bytes(name, name_len)?)
    {
        return Ok(errno);
    }
    let mut total = 0;
    loop {
        let mut bytes = vec![0; (len - total).min(PART as u64) as usize];
        let at = (address + total) as usize;
        if !socket.stream && len > PART as u64 && write {
            return Ok(-90); // EMSGSIZE
        }
        {
            let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
            let mapped = if write {
                read_guest(&space, at, &mut bytes)?
            } else {
                bytes.is_empty() || space.accessible(at, bytes.len(), true)?
            };
            if !mapped {
                return Ok(if total > 0 { total as i64 } else { -EFAULT });
            }
        }
        if socket.stream && bytes.is_empty() {
            return Ok(total as i64);
        }
        let count = socket.transfer(&mut bytes, flags, *waits, write);
        if count < 0 {
            return Ok(if total > 0 { total as i64 } else { count });
        }
        if !write {
            let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
            if !write_guest(&space, at, &bytes[..count as usize])? {
                return Ok(-EFAULT);
            }
        }
        total += count as u64;
        // Only a writer that waits has to go on.
        if !(write && socket.stream && *waits && total < len && count as usize == bytes.len()) {
            break;
        }
    }
    if !write && name != 0 {
        let source = source(socket);
        let written = write_sized(name, name_len, &source)?;
        if written < 0 {
            return Ok(written);
        }
    }
    Ok(total as i64)
}

/// Where a datagram comes from: the only peer it can have. A stream has none.
pub(super) fn source(socket: &Socket) -> Vec<u8> {
    let peer = socket.state().peer.filter(|_| !socket.stream);
    peer.map_or_else(Vec::new, |peer| socket_address(&socket.seen(peer)))
}

/// A datagram with its own address. The socket keeps the last destination and
/// receives only from it.
fn destination(socket: &Socket, bytes: Result<Vec<u8>, i64>) -> Result<(), i64> {
    if socket.stream || socket.family == netlink::FAMILY {
        return Ok(()); // Linux ignores it, and netlink only has the kernel.
    }
    let Some(to) = socket.parse(&bytes?)? else {
        return Err(-EAFNOSUPPORT);
    };
    {
        let state = socket.state();
        if state.host.is_some() && state.peer == Some(to) {
            return Ok(());
        }
        if state.connected {
            return Err(-EISCONN);
        }
    }
    let network = network().ok_or(-ENETDOWN)?;
    let host = socket.open(&network, to)?;
    socket.adopt(&mut socket.state(), host, to);
    Ok(())
}

/// `sendmsg` and `recvmsg`. Control data for the host is dropped on the way
/// out, and there is none on the way in.
pub(in crate::subsystems::linux::sockets) fn message(
    args: [u64; 6],
    receiving: bool,
) -> Option<Result<i64, Pending>> {
    let [fd, at, flags, ..] = args;
    let found = find(fd)?;
    Some(message_of(&found, at as usize, flags, receiving))
}

fn message_of(found: &Found, at: usize, flags: u64, receiving: bool) -> Result<i64, Pending> {
    let (socket, waits) = found;
    if !allowed(flags, !receiving) {
        return Ok(-EOPNOTSUPP);
    }
    let mut header = [0; MSGHDR_SIZE];
    let mut ranges = Vec::new();
    let mut total = 0usize;
    {
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        if !read_guest(&space, at, &mut header)? {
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
        for entry in entries.chunks_exact(IOVEC_SIZE) {
            let (base, len) = (read_u64(entry, 0) as usize, read_u64(entry, 8) as usize);
            // A stream may move less than asked, and says how much.
            let len = len.min(MAX_PAYLOAD - total);
            total += len;
            ranges.push((base, len));
        }
    }
    let name = read_u64(&header, 0);
    let name_len = u64::from(u32::from_le_bytes(
        header[8..12].try_into().expect("msg_namelen"),
    ));
    let mut bytes = vec![0; total];
    if !receiving {
        if name != 0
            && let Err(errno) = destination(socket, address_bytes(name, name_len)?)
        {
            return Ok(errno);
        }
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        let mut offset = 0;
        for (base, len) in ranges {
            if !read_guest(&space, base, &mut bytes[offset..offset + len])? {
                return Ok(-EFAULT);
            }
            offset += len;
        }
        drop(space);
        return Ok(socket.transfer(&mut bytes, flags, *waits, true));
    }
    let count = socket.transfer(&mut bytes, flags, *waits, false);
    if count < 0 {
        return Ok(count);
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut offset = 0;
    for (base, len) in ranges {
        let len = len.min(count as usize - offset);
        if !write_guest(&space, base, &bytes[offset..offset + len])? {
            return Ok(-EFAULT);
        }
        offset += len;
    }
    let source = if name == 0 {
        Vec::new()
    } else {
        source(socket)
    };
    let written = source.len().min(name_len as usize);
    Ok(
        if write_guest(&space, name as usize, &source[..written])?
            && write_guest(&space, at + 8, &(source.len() as u32).to_le_bytes())?
            && write_guest(&space, at + 40, &0u64.to_le_bytes())?
            && write_guest(&space, at + 48, &0u32.to_le_bytes())?
        {
            count
        } else {
            -EFAULT
        },
    )
}
