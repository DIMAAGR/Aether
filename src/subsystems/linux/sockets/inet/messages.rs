//! Validate guest ranges under SPACE and release it before waiting on a
//! socket. A blocked transfer must not prevent another thread mapping memory.
use super::super::{
    IOVEC_SIZE, MAX_IOVECS, MAX_PAYLOAD, MSG_CMSG_CLOEXEC, MSG_CTRUNC, MSG_NOSIGNAL, MSGHDR_SIZE,
    read_u64,
};
use super::{
    ADDRESS_SIZE, EAFNOSUPPORT, EFAULT, EISCONN, ENETDOWN, EOPNOTSUPP, Found, MSG_DONTWAIT,
    MSG_PEEK, MSG_TRUNC, MSG_WAITALL, Pending, SPACE, Socket, address_bytes, find, netlink,
    network, read_guest, socket_address, write_guest, write_sized,
};

use crate::subsystems::guest_abi::iovec;

const MSG_MORE: u64 = 0x8000;
/// What one call moves through the host at a time.
const PART: usize = crate::core::contracts::bytes::kibibytes(256) as usize;

/// `read` and `write` of a number that may be something else.
pub(in crate::subsystems::linux) fn buffer(
    args: [u64; 6],
    write: bool,
) -> Option<Result<i64, Pending>> {
    Some(exchange(&find(args[0])?, args, write))
}

/// The same, `recvfrom` and `sendto` on the socket that the caller found.
pub(in crate::subsystems::linux::sockets) fn exchange(
    found: &Found,
    args: [u64; 6],
    write: bool,
) -> Result<i64, Pending> {
    let [_, address, len, flags, name, name_len] = args;
    buffer_of(found, [address, len, flags, name, name_len], write)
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
        && let Err(errno) = destination(
            socket,
            address_bytes(name, name_len, &mut [0; ADDRESS_SIZE])?,
        )
    {
        return Ok(errno);
    }
    if !socket.stream && len > PART as u64 && write {
        return Ok(-90); // EMSGSIZE
    }
    // Only writes can iterate. Each successful read_guest replaces the
    // entire active prefix before it can reach the transport.
    let mut storage = vec![0; len.min(PART as u64) as usize];
    let mut total = 0;
    loop {
        let bytes = &mut storage[..(len - total).min(PART as u64) as usize];
        let at = (address + total) as usize;
        {
            let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
            let mapped = if write {
                read_guest(&space, at, bytes)?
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
        let count = socket.transfer(bytes, flags, *waits, write);
        if count < 0 {
            return Ok(if total > 0 { total as i64 } else { count });
        }
        if !write {
            let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
            let copied = bytes.len().min(count as usize);
            if !write_guest(&space, at, &bytes[..copied])? {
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
fn destination(socket: &Socket, bytes: Result<&[u8], i64>) -> Result<(), i64> {
    if socket.stream || socket.family == netlink::FAMILY {
        return Ok(()); // Linux ignores it, and netlink only has the kernel.
    }
    let Some(to) = socket.parse(bytes?)? else {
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
    found: &Found,
    args: [u64; 6],
    receiving: bool,
) -> Result<i64, Pending> {
    let [_, at, flags, ..] = args;
    message_of(found, at as usize, flags, receiving)
}

fn message_of(found: &Found, at: usize, flags: u64, receiving: bool) -> Result<i64, Pending> {
    let (socket, waits) = found;
    if !allowed(flags, !receiving) {
        return Ok(-EOPNOTSUPP);
    }
    let mut header = [0; MSGHDR_SIZE];
    // Snapshot the iovecs before I/O. Even the first output may overwrite
    // the guest table. Keep short lists on the stack (128 bytes total).
    const INLINE: usize = 4;
    let mut small_ranges = [(0, 0); INLINE];
    let mut large_ranges;
    let mut total = 0usize;
    let ranges = {
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        if !read_guest(&space, at, &mut header)? {
            return Ok(-EFAULT);
        }
        let count = read_u64(&header, 24) as usize;
        if count > MAX_IOVECS {
            return Ok(-90); // EMSGSIZE
        }
        let mut small_entries = [0; INLINE * IOVEC_SIZE];
        let mut large_entries;
        let entries = if count <= INLINE {
            &mut small_entries[..count * IOVEC_SIZE]
        } else {
            large_entries = vec![0; count * IOVEC_SIZE];
            &mut large_entries[..]
        };
        if !read_guest(&space, read_u64(&header, 16) as usize, entries)? {
            return Ok(-EFAULT);
        }
        let ranges = if count <= INLINE {
            &mut small_ranges[..count]
        } else {
            large_ranges = vec![(0, 0); count];
            &mut large_ranges[..]
        };
        for (range, (base, len)) in ranges.iter_mut().zip(iovec::entries(entries)) {
            // A stream may move less than asked, and says how much.
            let len = len.min(MAX_PAYLOAD - total);
            total += len;
            *range = (base, len);
        }
        &*ranges
    };
    let name = read_u64(&header, 0);
    let name_len = u64::from(u32::from_le_bytes(
        header[8..12].try_into().expect("msg_namelen"),
    ));
    let mut bytes = vec![0; total];
    if !receiving {
        if name != 0
            && let Err(errno) = destination(
                socket,
                address_bytes(name, name_len, &mut [0; ADDRESS_SIZE])?,
            )
        {
            return Ok(errno);
        }
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        let mut offset = 0;
        for &(base, len) in ranges {
            if !read_guest(&space, base, &mut bytes[offset..offset + len])? {
                return Ok(-EFAULT);
            }
            offset += len;
        }
        drop(space);
        return Ok(socket.transfer(&mut bytes, flags, *waits, true));
    }
    // Netlink knows the complete datagram length. Request it internally so
    // the output flag is independent of the caller's requested return value.
    let receive_flags = if socket.family == netlink::FAMILY {
        flags | MSG_TRUNC
    } else {
        flags
    };
    let count = socket.transfer(&mut bytes, receive_flags, *waits, false);
    if count < 0 {
        return Ok(count);
    }
    let copied = total.min(count as usize);
    let output_flags = u32::from(copied < count as usize) * MSG_TRUNC as u32;
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut offset = 0;
    for &(base, len) in ranges {
        let len = len.min(copied - offset);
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
            && write_guest(&space, at + 48, &output_flags.to_le_bytes())?
        {
            if flags & MSG_TRUNC != 0 {
                count
            } else {
                copied as i64
            }
        } else {
            -EFAULT
        },
    )
}
