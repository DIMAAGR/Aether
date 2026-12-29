//! Linux IP options and their host equivalents, reused when a socket is adopted.
use super::super::{
    SO_DOMAIN, SO_ERROR, SO_LINGER, SO_RCVBUF, SO_SNDBUF, SO_TYPE, SOL_SOCKET, read_u64,
};
use super::{
    EINVAL, EPERM, IPPROTO_TCP, IPPROTO_UDP, Pending, SOCK_DGRAM, SOCK_STREAM, address_bytes, find,
    write_sized,
};
use crate::{
    platforms::inet::{self, Setting},
    subsystems::linux::errno,
};
use std::{os::fd::AsFd, time::Duration};

const ENOPROTOOPT: i64 = 92;
const SO_RCVTIMEO: u64 = 20;
const SO_SNDTIMEO: u64 = 21;
const SO_ACCEPTCONN: u64 = 30;
const SO_PROTOCOL: u64 = 38;

/// The host side of an option, for the ones that have an effect.
pub(super) fn setting(option: (u64, u64)) -> Option<Setting> {
    Some(match option {
        (SOL_SOCKET, SO_SNDBUF) => Setting::SendBuffer,
        (SOL_SOCKET, SO_RCVBUF) => Setting::ReceiveBuffer,
        (SOL_SOCKET, 9) => Setting::KeepAlive,
        (IPPROTO_TCP, 1) => Setting::NoDelay,
        (IPPROTO_TCP, 4) => Setting::KeepIdle,
        (IPPROTO_TCP, 5) => Setting::KeepInterval,
        (IPPROTO_TCP, 6) => Setting::KeepCount,
        _ => return None,
    })
}

/// The integer options an app may set. Those without a host side are kept and
/// read back: they are hints, or about addresses that cannot be bound.
fn known(stream: bool, option: (u64, u64)) -> bool {
    match option {
        // REUSEADDR, DONTROUTE, BROADCAST, buffers, KEEPALIVE, OOBINLINE,
        // PRIORITY and REUSEPORT.
        (SOL_SOCKET, option) => matches!(option, 2 | 5..=10 | 12 | 15),
        // NODELAY, MAXSEG, CORK, the three of keep alive, QUICKACK and
        // USER_TIMEOUT.
        (IPPROTO_TCP, option) => stream && matches!(option, 1..=6 | 12 | 18),
        // TOS, TTL, MTU_DISCOVER, RECVERR and RECVTOS.
        // MULTICAST_IF, TTL, LOOP and ALL.
        (0, option) => matches!(option, 1 | 2 | 10 | 11 | 13 | 32..=34 | 49),
        // UNICAST_HOPS, MTU_DISCOVER, RECVERR, V6ONLY, RECVTCLASS and TCLASS.
        // MULTICAST_IF, HOPS, LOOP and ALL.
        (41, option) => matches!(option, 16..=19 | 23 | 25 | 26 | 29 | 66 | 67),
        _ => false,
    }
}

pub(in crate::subsystems::linux::sockets) fn get_option(
    args: [u64; 6],
) -> Option<Result<i64, Pending>> {
    let [fd, level, option, output, length, ..] = args;
    let (socket, _) = find(fd)?;
    let mut state = socket.state();
    let duration = |timeout: Option<Duration>| {
        let timeout = timeout.unwrap_or_default();
        let mut bytes = (timeout.as_secs() as i64).to_le_bytes().to_vec();
        bytes.extend_from_slice(&i64::from(timeout.subsec_micros()).to_le_bytes());
        bytes
    };
    let kept = state.options.get(&(level, option)).copied();
    let value: i32 = match (level, option) {
        (SOL_SOCKET, SO_RCVTIMEO | SO_SNDTIMEO) => {
            let bytes = duration(if option == SO_RCVTIMEO {
                state.receive_timeout
            } else {
                state.send_timeout
            });
            drop(state);
            return Some(write_sized(output, length, &bytes));
        }
        (SOL_SOCKET, SO_LINGER) => {
            let mut bytes = i32::from(kept.is_some()).to_le_bytes().to_vec();
            bytes.extend_from_slice(&kept.unwrap_or(0).to_le_bytes());
            drop(state);
            return Some(write_sized(output, length, &bytes));
        }
        (SOL_SOCKET, SO_TYPE) if socket.stream => SOCK_STREAM as i32,
        (SOL_SOCKET, SO_TYPE) => SOCK_DGRAM as i32,
        (SOL_SOCKET, SO_DOMAIN) => socket.family as i32,
        (SOL_SOCKET, SO_PROTOCOL) if socket.stream => IPPROTO_TCP as i32,
        (SOL_SOCKET, SO_PROTOCOL) => IPPROTO_UDP as i32,
        (SOL_SOCKET, SO_ACCEPTCONN) => {
            let bound = state.bound.as_ref();
            i32::from(bound.is_some_and(|bound| bound.ready().is_some()))
        }
        (SOL_SOCKET, SO_ERROR) => {
            let result = if state.connecting {
                socket.settled(&mut state).unwrap_or(0)
            } else {
                (state.host.as_ref())
                    .and_then(|host| inet::take_error(host.as_fd()).ok().flatten())
                    .map_or(0, |error| -errno::of(&error))
            };
            -result as i32
        }
        // Linux reports twice what was asked, to count its own structures.
        (SOL_SOCKET, SO_SNDBUF | SO_RCVBUF) => kept.map_or(212_992, |v| v.saturating_mul(2)),
        (0, 2) | (41, 16) => kept.unwrap_or(64),
        (0, 33 | 34 | 49) | (41, 18 | 19 | 29) => kept.unwrap_or(1),
        other if known(socket.stream, other) => kept.unwrap_or(0),
        _ => return Some(Ok(-ENOPROTOOPT)),
    };
    drop(state);
    Some(write_sized(output, length, &value.to_le_bytes()))
}

pub(in crate::subsystems::linux::sockets) fn set_option(
    args: [u64; 6],
) -> Option<Result<i64, Pending>> {
    const SO_BINDTODEVICE: u64 = 25;
    const SO_SNDBUFFORCE: u64 = 32;
    const SO_RCVBUFFORCE: u64 = 33;
    const SO_MARK: u64 = 36;
    let [fd, level, option, value, length, ..] = args;
    let (socket, _) = find(fd)?;
    let timeout = matches!((level, option), (SOL_SOCKET, SO_RCVTIMEO | SO_SNDTIMEO));
    let linger = (level, option) == (SOL_SOCKET, SO_LINGER);
    if level == SOL_SOCKET
        && matches!(
            option,
            SO_BINDTODEVICE | SO_SNDBUFFORCE | SO_RCVBUFFORCE | SO_MARK
        )
    {
        return Some(Ok(-EPERM));
    }
    if !timeout && !linger && !known(socket.stream, (level, option)) {
        return Some(Ok(-ENOPROTOOPT));
    }
    // The options of IP also come in one byte.
    let byte = level == 0 && (1..4).contains(&length);
    let size = match (timeout, linger) {
        _ if byte => 1,
        (true, _) => 16,
        (_, true) => 8,
        _ => 4,
    };
    if length < size {
        return Some(Ok(-EINVAL));
    }
    // A one-byte IP option is zero-extended when int(0) reads four bytes.
    let mut bytes = [0; 16];
    match address_bytes(value, size, &mut bytes) {
        Ok(Ok(_)) => {}
        Ok(Err(errno)) => return Some(Ok(errno)),
        Err(pending) => return Some(Err(pending)),
    }
    let int = |at: usize| i32::from_le_bytes(bytes[at..at + 4].try_into().expect("option"));
    let mut state = socket.state();
    if timeout {
        let seconds = read_u64(&bytes, 0) as i64;
        let micros = read_u64(&bytes, 8) as i64;
        if !(0..1_000_000).contains(&micros) {
            return Some(Ok(-33)); // EDOM
        }
        let timeout = Duration::new(seconds.max(0) as u64, micros as u32 * 1000);
        let timeout = (!timeout.is_zero()).then_some(timeout);
        if option == SO_RCVTIMEO {
            state.receive_timeout = timeout;
        } else {
            state.send_timeout = timeout;
        }
        return Some(Ok(0));
    }
    if linger {
        // The host closes on its own time. The value is only read back.
        if int(0) != 0 {
            state.options.insert((level, option), int(4));
        } else {
            state.options.remove(&(level, option));
        }
        return Some(Ok(0));
    }
    state.options.insert((level, option), int(0));
    if let (Some(host), Some(setting)) = (&state.host, setting((level, option))) {
        // A size above the limit of the Mac is a hint, as on Linux.
        let _ = inet::set_option(host.as_fd(), setting, int(0));
    }
    Some(Ok(0))
}
