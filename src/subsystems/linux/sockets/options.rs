//! Socket options for local and packet endpoints. IP descriptors are handled first.
use super::{
    AF_UNIX, DEFAULT_SOCKET_BUFFER, EFAULT, EINVAL, FILES, Pending, Route, SO_DOMAIN, SO_ERROR,
    SO_LINGER, SO_RCVBUF, SO_SNDBUF, SO_TYPE, SOCK_STREAM, SOL_SOCKET, SPACE,
    endpoints::app_network_of, inet, packets, read_guest, route, transport_error, write_guest,
};
use crate::subsystems::linux::process;

pub(in crate::subsystems::linux) fn get_option(args: [u64; 6]) -> Result<i64, Pending> {
    let [fd, level, option, output, length, ..] = args;
    // The kind of the number and the identity told below are of one moment.
    let (found, uid, app) = {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        (
            route(&files, fd as i32),
            files.guest_uid(),
            app_network_of(&files).is_some(),
        )
    };
    if let Ok(Route::Inet((socket, _))) = &found {
        return inet::get_option(socket, args);
    }
    const SO_PEERCRED: u64 = 17;
    if (level, option) == (SOL_SOCKET, SO_PEERCRED) && app && matches!(found, Ok(Route::Stream(..)))
    {
        // The services of the system aside, both ends are of this process.
        let uid = uid.to_le_bytes();
        let mut bytes = [0; 12];
        bytes[..4].copy_from_slice(&(process::pid() as u32).to_le_bytes());
        bytes[4..8].copy_from_slice(&uid);
        bytes[8..].copy_from_slice(&uid);
        return inet::write_sized(output, length, &bytes);
    }
    if level != SOL_SOCKET
        || !matches!(
            option,
            SO_DOMAIN | SO_TYPE | SO_ERROR | SO_LINGER | SO_SNDBUF | SO_RCVBUF
        )
    {
        if app {
            eprintln!("linux: getsockopt {level}/{option} of a local socket refused");
            return Ok(-92); // ENOPROTOOPT
        }
        return Err(Pending("getsockopt: opção fora do perfil"));
    }
    let mut value = SOCK_STREAM;
    match found {
        Ok(Route::Packets((stream, _))) => {
            value = packets::SOCK_SEQPACKET;
            if matches!(option, SO_SNDBUF | SO_RCVBUF) {
                value = stream.buffer(option == SO_SNDBUF).unwrap_or(DEFAULT_SOCKET_BUFFER) as u64;
            }
        }
        Err(errno) => return Ok(errno),
        Ok(_) if matches!(option, SO_SNDBUF | SO_RCVBUF) => return Ok(-92), // ENOPROTOOPT
        Ok(_) => {}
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

pub(in crate::subsystems::linux) fn set_option(args: [u64; 6]) -> Result<i64, Pending> {
    let [fd, level, option, value, length, ..] = args;
    const SO_RCVBUFFORCE: u64 = 33;
    let found = {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        if (level, option) == (SOL_SOCKET, SO_RCVBUFFORCE) && files.uevent(fd as i32).is_some() {
            // No CAP_NET_ADMIN. r1 attempts this optimization before bind.
            return Ok(-1); // EPERM
        }
        route(&files, fd as i32)
    };
    let socket = match found {
        Ok(Route::Inet((socket, _))) => return inet::set_option(&socket, args),
        Ok(Route::Packets((socket, _))) => socket,
        Ok(Route::Stream(..)) => return Ok(-92),
        Err(errno) => return Ok(errno),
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
    // Linux doubles the requested size for accounting and applies Unix minima.
    let send = option == SO_SNDBUF;
    let capacity = i32::from_le_bytes(size)
        .clamp(0, DEFAULT_SOCKET_BUFFER)
        .saturating_mul(2)
        .max(if send { 2048 } else { 256 });
    let capacity = std::num::NonZeroI32::new(capacity).expect("positive socket capacity");
    socket
        .set_buffer(send, capacity)
        .map(|()| 0)
        .or_else(transport_error)
}
