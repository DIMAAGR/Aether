//! Binder Android. A descrição aberta pertence ao processo convidado.

pub(crate) mod bridge;
pub(crate) mod bundle;
mod context_transport;
mod domain;
mod first_use;
pub(crate) mod kept;
pub(crate) mod host_service;
mod members;
mod node_refs;
mod observation;
mod offers;
mod parcel;
#[cfg(feature = "keystore")]
mod startup;
pub(crate) use node_refs::{STRONG, WEAK};
mod policy;
mod reference_capture;
pub(crate) mod refusal;
mod transaction_count;
#[cfg(feature = "keystore")]
pub(crate) use policy::visual_property_policy;
pub(crate) mod wire;

pub(crate) use context_transport::{
    Arrival, ManagerChannel, SessionControl, hosted_visual_app, supervise, supervise_observed,
};
pub(crate) use domain::{ContextError, ContextNode, Domain};
pub(crate) use parcel::{
    CLEAR_BUF, Delivery, FAILED_TRANSACTION, MAX_OFFSETS, MAX_PARCEL, Parcel, STATUS_CODE,
    SharedRegion, TYPE_FD, valid_transaction_flags,
};
pub use policy::FixturePrincipal;
pub(crate) use policy::PeerIdentity;

mod buffers;
mod device;

use buffers::{BROKER_SLOTS, RECEIVER_BYTES};
pub(crate) use buffers::Receiver;
pub(crate) use device::{DEVICE, HW_DEVICE, LooperCommand, OpenFile, Submission, VERSION};

#[cfg(test)]
use std::{fs::File, os::unix::fs::FileExt, sync::Arc};

#[cfg(test)]
mod arena_tests {
    use super::*;

    #[test]
    fn binder_pool_requests_one_thread_only_when_no_idle_looper_remains() {
        use LooperCommand::*;
        let mut file = OpenFile::default();
        file.looper_command(7, Enter);
        assert!(!file.request_looper(7));
        file.set_max_threads(1);
        file.looper_command(8, Register);
        assert!(!file.request_looper(8));
        assert!(file.request_looper(7));
        file.cancel_spawn();
        assert!(file.request_looper(7));
        assert!(!file.request_looper(7));
        file.looper_command(7, Register);
        assert!(!file.request_looper(7));
        file.looper_command(9, Register);
        assert!(!file.request_looper(9));
        file.set_max_threads(2);
        file.waiting(9, true);
        assert!(!file.request_looper(7));
        file.waiting(9, false);
        assert!(file.request_looper(7));
        file.looper_command(10, Register);
        assert!(!file.request_looper(7));
        file.thread_exit(9);
        file.looper_command(10, Exit);
        assert!(!file.request_looper(10));
        assert!(file.request_looper(7));
    }
    use crate::subsystems::linux::PAGE_SIZE;

    #[test]
    fn compositor_parcel_preserves_live_neighbors_and_exact_release() {
        let path = std::env::temp_dir().join(format!("aether-binder-arena-{}", std::process::id()));
        let file = File::options()
            .create_new(true)
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        std::fs::remove_file(path).unwrap();
        let mut arena = Receiver {
            base: PAGE_SIZE,
            file: Arc::new(file),
            capacity: 4,
            active: Default::default(),
            reserved: Default::default(),
        };
        let small = arena.reserve().unwrap();
        let first = arena.publish(small, &[7; 12], |_| true).unwrap();
        arena.unreserve(small);
        let large = arena.reserve().unwrap();
        let bytes = vec![0x5a; 21272 + 42 * 8 + 21];
        assert!(
            arena
                .publish(large, &bytes, |address| address != first + 2 * PAGE_SIZE)
                .is_err()
        );
        let next = arena.reserve().unwrap();
        assert!(arena.publish(large, &bytes, |_| true).is_err());
        arena.unreserve(next);
        let base = arena.publish(large, &bytes, |_| true).unwrap();
        arena.unreserve(large);
        assert!(arena.free_pointer(base + PAGE_SIZE).is_err());
        let last = arena.reserve().unwrap();
        let end = arena.publish(last, &[9; 12], |_| true).unwrap();
        arena.unreserve(last);
        assert!(arena.full());
        let file = arena.file.clone();
        let read = |at: usize, n: usize| {
            let mut data = vec![0; n];
            file.read_exact_at(&mut data, (at - PAGE_SIZE) as u64)
                .unwrap();
            data
        };
        assert_eq!(read(base, bytes.len()), bytes);
        assert_eq!(arena.free_pointer(base).unwrap(), large);
        assert!(arena.free_pointer(base).is_err());
        assert_eq!(read(base, 2 * PAGE_SIZE), vec![0; 2 * PAGE_SIZE]);
        assert_eq!(read(first, 12), [7; 12]);
        assert_eq!(read(end, 12), [9; 12]);
        let again = arena.reserve().unwrap();
        assert_eq!(arena.publish(again, &bytes, |_| true).unwrap(), base);
        arena.unreserve(again);
        for ptr in [end, base, first] {
            arena.free_pointer(ptr).unwrap();
        }
        assert_eq!(file.metadata().unwrap().len(), 0);
    }

    #[test]
    fn fragmented_receiver_places_large_reply_after_live_neighbor() {
        let path =
            std::env::temp_dir().join(format!("aether-binder-fragment-{}", std::process::id()));
        let file = File::options()
            .create_new(true)
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        std::fs::remove_file(path).unwrap();
        let mut binder = OpenFile::default();
        binder.register_receiver_mapping(PAGE_SIZE, 62 * PAGE_SIZE, Arc::new(file));
        let arena = binder.receiver().unwrap();
        let mut send = |bytes: &[u8]| {
            let slot = arena.reserve().unwrap();
            let pointer = arena.publish(slot, bytes, |_| true).unwrap();
            arena.unreserve(slot);
            (slot, pointer)
        };
        let (first, hole) = send(&[1]);
        let (second, neighbor) = send(&[2]);
        assert_eq!(arena.free_pointer(hole).unwrap(), first);
        let large = arena.reserve().unwrap();
        let bytes = vec![3; 5 * PAGE_SIZE];
        let ptr = arena.publish(large, &bytes, |_| true).unwrap();
        arena.unreserve(large);
        assert!(ptr > neighbor);
        assert!(arena.free_pointer(ptr + PAGE_SIZE).is_err());
        assert_eq!(arena.free_pointer(neighbor).unwrap(), second);
        let mut data = vec![0; bytes.len()];
        arena
            .file
            .read_exact_at(&mut data, (ptr - arena.base) as u64)
            .unwrap();
        assert_eq!(data, bytes);
        assert_eq!(arena.free_pointer(ptr).unwrap(), large);
        assert_eq!(arena.file.metadata().unwrap().len(), 0);

        // Fill all 62 pages with four deliveries, crossing the slot count.
        let mut deliveries = Vec::new();
        for pages in [16, 16, 16, 14] {
            let slot = arena.reserve().unwrap();
            let ptr = arena
                .publish(slot, &vec![1; pages * PAGE_SIZE], |_| true)
                .unwrap();
            arena.unreserve(slot);
            deliveries.push((slot, ptr));
        }
        assert!(arena.full());
        assert!(arena.reserve().is_none());
        for (slot, ptr) in deliveries {
            assert_eq!(arena.free_pointer(ptr).unwrap(), slot);
        }
        assert_eq!(arena.file.metadata().unwrap().len(), 0);
        for _ in 0..BROKER_SLOTS {
            arena.reserve().unwrap();
        }
        assert!(arena.reserve().is_none());
    }
}
