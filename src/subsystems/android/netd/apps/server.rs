//! One supervisor channel per granted process. Apply the destination policy
//! before asking the host to connect. A denial transfers no descriptor.
use super::{
    resolver::resolver,
    wire::{REQUEST, Wanted, write_address},
};
use crate::platforms::{inet, unix_rights};
use crate::subsystems::guest_abi::errno;
use std::{
    io::{self, Read, Write},
    net::IpAddr,
    os::{
        fd::{AsFd, OwnedFd},
        unix::net::UnixStream,
    },
    sync::{Arc, atomic::AtomicUsize},
};

pub(super) const ECONNREFUSED: i32 = 111;
pub(super) const ENETUNREACH: i32 = 101;

fn addresses() -> io::Result<OwnedFd> {
    let (app, mut own) = UnixStream::pair()?;
    for address in inet::outgoing() {
        write_address(&mut own, address)?;
    }
    Ok(app.into())
}

/// Serve one process of an app until it closes the channel.
pub(crate) fn serve(channel: UnixStream) -> io::Result<()> {
    serve_where(channel, refusal)
}

pub(super) fn serve_where(
    mut channel: UnixStream,
    refusal: fn(IpAddr) -> Option<i32>,
) -> io::Result<()> {
    let queries = Arc::new(AtomicUsize::new(0));
    std::thread::Builder::new()
        .name("app-network".into())
        .spawn(move || {
            let mut request = [0; REQUEST];
            while channel.read_exact(&mut request).is_ok() {
                let done = Wanted::decode(&request)
                    .and_then(|wanted| reply(&mut channel, open(wanted, &queries, refusal)));
                if let Err(error) = done {
                    let _ = writeln!(io::stderr(), "network: app channel ended: {error}");
                    return;
                }
            }
        })?;
    Ok(())
}

fn reply(channel: &mut UnixStream, opened: Result<OwnedFd, i32>) -> io::Result<()> {
    match opened {
        Ok(socket) => {
            channel.write_all(&0i32.to_le_bytes())?;
            unix_rights::send_marked_file(channel.as_fd(), &socket.into())
        }
        Err(errno) => channel.write_all(&errno.to_le_bytes()),
    }
}

/// None when the app may go there. The session has no services of its own, so
/// an address of this Mac is a closed port and never a service of the Mac.
fn refusal(address: IpAddr) -> Option<i32> {
    let multicast = match address {
        IpAddr::V4(v4) => {
            if v4.is_loopback() || v4.octets()[0] == 0 {
                return Some(ECONNREFUSED);
            }
            v4.is_multicast() || v4.is_broadcast()
        }
        IpAddr::V6(v6) => {
            if v6.is_loopback() || v6.is_unspecified() {
                return Some(ECONNREFUSED);
            }
            // `::a.b.c.d`, which no route has. It must not name an IPv4 host.
            if v6.octets()[..12] == [0; 12] {
                return Some(ENETUNREACH);
            }
            v6.is_multicast()
        }
    };
    if multicast {
        return Some(ENETUNREACH);
    }
    match inet::is_own(address) {
        Ok(false) => None,
        Ok(true) => Some(ECONNREFUSED),
        // Without the list the address may be of this Mac.
        Err(_) => Some(ENETUNREACH),
    }
}

fn open(
    wanted: Wanted,
    queries: &Arc<AtomicUsize>,
    refusal: fn(IpAddr) -> Option<i32>,
) -> Result<OwnedFd, i32> {
    let (stream, address) = match wanted {
        Wanted::Stream(address) => (true, address),
        Wanted::Datagram(address) => (false, address),
        Wanted::Resolver => return resolver(queries).map_err(|_| ECONNREFUSED),
        Wanted::Addresses => return addresses().map_err(|_| ENETUNREACH),
    };
    if let Some(errno) = refusal(address.ip()) {
        return Err(errno);
    }
    inet::connect(stream, &address).map_err(|error| errno::of(&error) as i32)
}
