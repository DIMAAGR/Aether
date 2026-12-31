//! Two sessions, one app calling the other. In each session the other app is
//! a participant of its own, with its own UID, and this module moves what
//! reaches one participant to the other.
//!
//! A conversation keeps to one pair of threads, one on each side, joined by a
//! stream. A call back in the middle of another call therefore returns by the
//! same pair, as the Binder driver returns it to the thread that waits.
//!
//! An object of one side is a node of the participant on the other side:
//! `FIRST_NODE` plus the reference that the first side holds. References are
//! never issued twice, so neither are the nodes.

use crate::core::constants::android::binder::{TYPE_BINDER, TYPE_HANDLE};

mod lifecycle;
mod outgoing;
use wire::object;
mod wire;

use super::{
    Delivery, Domain, Parcel, STRONG,
    host_service::HostEvent,
    parcel::{
        ACCEPT_FDS, FAILED_TRANSACTION, MAX_OFFSETS, MAX_PARCEL, ONE_WAY, ReceivedParcel,
        STATUS_CODE, TYPE_FD, encode_offsets, read_offsets, write_parts,
    },
};
use crate::platforms::unix_rights;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, ErrorKind, IoSlice, Read, Write},
    net::Shutdown,
    os::{fd::AsFd, unix::net::UnixStream},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
};

/// The node that stands for the root of the other side.
pub(crate) const ROOT_NODE: u64 = 1;
const FIRST_NODE: u64 = 1 << 40;

/// ROOT_NODE is outside this range. Callers decide how to handle it.
fn node_handle(node: u64) -> Option<u32> {
    u32::try_from(node.checked_sub(FIRST_NODE)?).ok()
}

/// The root of the receiving side, where a reference is expected.
const ROOT: u32 = 0;
/// Pairs that start in each direction.
const PAIRS: usize = 3;
/// How far calls nest inside one pair. The broker has 32 buffers.
const DEPTH: u32 = 5;
/// Twice what `android_util_Binder.GC_INTERVAL` lets the framework of the other
/// side create before it asks for a collection, which lets go of the unused.
const MAX_PINS: usize = 2048;
/// One stream for each pair and one for what belongs to no conversation.
pub(crate) const STREAMS: usize = 2 * PAIRS + 1;

const ACCEPTS_FDS: u32 = 0x100;
use crate::core::constants::android::binder::OBJECT_SIZE as OBJECT;
use crate::core::constants::android::binder::RELEASE;
use crate::core::constants::android::binder::RETAIN;
use crate::core::constants::android::interfaces::CONTENT_PROVIDER as PROVIDER;
const DEAD_OBJECT: i32 = -32;

const CALL: u8 = 1;
const REPLY: u8 = 2;
/// A one-way call reached its queue, or did not. Also follows a reply that
/// returns objects to their own side: until then the sender keeps them alive.
const TAKEN: u8 = 3;
const RELEASED: u8 = 4;
const DIED: u8 = 5;

const HEADER: usize = 22;

struct Frame {
    kind: u8,
    /// The object called, or the reference released or dead.
    target: u32,
    /// The code of a call, or how many times a reference had arrived.
    code: u32,
    flags: u32,
    bytes: Vec<u8>,
    offsets: Vec<u64>,
    file: Option<Arc<File>>,
}

#[derive(Default)]
struct Table {
    /// References of this side that the other one holds, and how many times
    /// each was sent.
    pinned: BTreeMap<u32, u32>,
    /// The nodes here that stand for references of the other side, and how
    /// many times each arrived.
    arrived: BTreeMap<u32, u32>,
}

pub(crate) struct Bridge {
    domain: Domain,
    /// What the other side reaches without having received it.
    root: Option<u32>,
    streams: Vec<UnixStream>,
    table: Mutex<Table>,
    control: Mutex<()>,
    ended: AtomicBool,
    /// Closes with the bridge and wakes who waits for the broker.
    stop: (UnixStream, UnixStream),
}

/// Name the caller of a content provider as this session knows it, as the
/// driver translates the identity it reports between namespaces. The provider
/// refuses an attribution that is not of its caller. No other call names it.
fn present(bytes: &mut [u8], uid: u32) {
    let mut request = super::wire::Reader::new(bytes);
    if request.interface(PROVIDER).is_err() {
        return;
    }
    let at = bytes.len() - request.remaining();
    // `AttributionSourceState`: its size, the PID and the UID. A call without
    // one starts with the type of a `Uri`, which is less than any size.
    let word = |at: usize| (bytes.get(at..at + 4)?.try_into().ok()).map(i32::from_le_bytes);
    if word(at).is_none_or(|size| size < 12) || word(at + 8).is_none() {
        return;
    }
    bytes[at + 4..at + 8].copy_from_slice(&(-1i32).to_le_bytes());
    bytes[at + 8..at + 12].copy_from_slice(&uid.to_le_bytes());
}

/// The thread that speaks before the bridge runs.
const FIRST_THREAD: i64 = 1;

/// Give the root of the other side to a service of this one.
pub(crate) fn offer(domain: &Domain, service: u32, interface: &str, code: u32) -> io::Result<()> {
    let (mut writer, mut offsets) = (super::wire::Writer::default(), Vec::new());
    writer.interface(interface);
    super::host_service::push_binder(&mut writer, &mut offsets, ROOT_NODE);
    let parcel = Parcel::new(writer.bytes, offsets);
    domain.submit_parcel(FIRST_THREAD, false, service, code, ONE_WAY, &parcel)?;
    // Only the thread that exported it hears of the first reference.
    while let Some(delivery) = domain.receive_parcel(FIRST_THREAD, 0, true)? {
        if let Delivery::Node {
            binder,
            cookie,
            acquire,
            ..
        } = delivery
        {
            domain.acknowledge_acquired(binder, cookie, acquire)?;
        }
    }
    Ok(())
}

#[cfg(test)]
use super::WEAK;
#[cfg(test)]
mod tests;
