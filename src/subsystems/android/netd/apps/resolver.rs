//! One dnsproxyd question per private socket. The per-process reservation
//! follows the worker through completion, early EOF and failed publication.
use crate::platforms::inet;
use crate::subsystems::guest_abi::network::socket_address;
use std::{
    io::{self, Read, Write},
    os::{fd::OwnedFd, unix::net::UnixStream},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
    time::Duration,
};

/// Names of one app resolved at the same time.
const MAX_QUERIES: usize = 64;
const QUERY_TIMEOUT: Duration = Duration::from_secs(10);
/// A name has 255 bytes. The rest is a service and six numbers.
const MAX_QUERY: usize = 1024;

struct Slot(Arc<AtomicUsize>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Relaxed);
    }
}

/// `dnsproxyd` takes one question per connection.
pub(super) fn resolver(queries: &Arc<AtomicUsize>) -> io::Result<OwnedFd> {
    let slot = Slot(Arc::clone(queries));
    if queries.fetch_add(1, Relaxed) >= MAX_QUERIES {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    let (app, mut own) = UnixStream::pair()?;
    own.set_read_timeout(Some(QUERY_TIMEOUT))?;
    own.set_write_timeout(Some(QUERY_TIMEOUT))?;
    std::thread::Builder::new()
        .name("app-resolver".into())
        .spawn(move || {
            let _slot = slot;
            // An app that went away gets no answer, and needs none.
            let _ = answer_query(&mut own);
        })?;
    Ok(app.into())
}

/// DnsProxyListener.cpp. The question ends in NUL.
fn answer_query(channel: &mut UnixStream) -> io::Result<()> {
    // DnsProxyOperationFailed. Bionic consumes a four-byte value after
    // the NUL and reports EAI_NODATA regardless of its contents.
    const FAILED: &[u8; 8] = b"401\0\0\0\0\0";
    // Even at MAX_QUERY without a terminator, read the next full chunk
    // before rejecting overflow. Never pass that extra space to resolve.
    const CHUNK: usize = 256;
    let mut question = [0; MAX_QUERY + CHUNK];
    let mut len = 0;
    loop {
        let count = channel.read(&mut question[len..len + CHUNK])?;
        len += count;
        if count == 0 || len > MAX_QUERY {
            return Ok(());
        }
        if question[len - 1] == 0 {
            break;
        }
    }
    let answer = std::str::from_utf8(&question[..len - 1])
        .ok()
        .and_then(resolve);
    channel.write_all(answer.as_deref().unwrap_or(FAILED))
}

/// `getaddrinfo host service flags family socktype protocol netid`, with `^`
/// for none and -1 for no hints.
fn resolve(question: &str) -> Option<Vec<u8>> {
    const AF_INET6: i32 = 10;
    const NUMERIC_SERVICE: i32 = 8;
    // AI_PASSIVE, AI_CANONNAME, AI_NUMERICHOST and AI_ADDRCONFIG have the
    // same number on both sides.
    const SAME: i32 = 1 | 2 | 4 | 0x400;
    let mut words = question.split(' ');
    if words.next() != Some("getaddrinfo") {
        return None;
    }
    let mut text = || words.next().map(|word| (word != "^").then_some(word));
    let (host, service) = (text()?, text()?);
    let mut number = || words.next()?.parse::<i32>().ok().map(|value| value.max(0));
    let [flags, family, kind, protocol] = [number()?, number()?, number()?, number()?];
    let answers = inet::resolve(&inet::Query {
        host,
        service,
        flags: flags & SAME
            | if flags & NUMERIC_SERVICE != 0 {
                libc::AI_NUMERICSERV
            } else {
                0
            },
        family: match family {
            0 | 2 => family,
            AF_INET6 => libc::AF_INET6,
            _ => return None,
        },
        kind,
        protocol,
    })?;
    let mut bytes = b"222\0".to_vec();
    let int = |bytes: &mut Vec<u8>, value: i32| bytes.extend_from_slice(&value.to_be_bytes());
    for answer in answers {
        let address = socket_address(&answer.address);
        int(&mut bytes, 1);
        int(&mut bytes, flags);
        int(
            &mut bytes,
            if answer.address.is_ipv4() {
                2
            } else {
                AF_INET6
            },
        );
        int(&mut bytes, answer.kind);
        int(&mut bytes, answer.protocol);
        int(&mut bytes, address.len() as i32);
        bytes.extend_from_slice(&address);
        let name = answer.canonical_name.map(|name| name.into_bytes_with_nul());
        let name = name.unwrap_or_default();
        int(&mut bytes, name.len() as i32);
        bytes.extend_from_slice(&name);
    }
    int(&mut bytes, 0);
    Some(bytes)
}
