//! Logical player and session identities of the device-free AudioFlinger.
//! Android 15 r1 allocates these independently of tracks and hardware ports.

use crate::core::constants::android::binder::INVALID_OPERATION;

use super::{Call, Clients, Reader, Writer, app, note, parameters, system_server};
use std::{collections::BTreeMap, collections::btree_map::Entry, num::NonZeroU32};

pub(super) const ALLOCATE: u32 = 35;
pub(super) const ACQUIRE: u32 = 36;
pub(super) const RELEASE: u32 = 37;
use crate::core::constants::android::binder::PERMISSION_DENIED;
use crate::core::constants::android::status::BAD_VALUE;
const ID_STRIDE: u32 = 8;
const RESERVED_BASE: u32 = !(ID_STRIDE - 1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
enum Use {
    Session = 1,
    Client = 7,
}

impl Use {
    fn parse(value: i32) -> Result<Self, i32> {
        match value {
            1 => Ok(Self::Session),
            7 => Ok(Self::Client),
            // The other valid AIDL categories have no demonstrated consumer
            // in this control-plane profile.
            0 | 2..=6 => Err(INVALID_OPERATION),
            _ => Err(BAD_VALUE),
        }
    }
}

pub(super) fn handles(code: u32) -> bool {
    matches!(code, ALLOCATE | ACQUIRE | RELEASE)
}

pub(super) struct UniqueIds {
    session: u32,
    client: u32,
}

impl UniqueIds {
    pub(super) fn new(monotonic_seconds: i64) -> Self {
        // AudioFlinger r1 starts these two categories at a moving base.
        // Exhaustion must not recycle an ID in a live authority.
        let base = u32::try_from(monotonic_seconds.max(1))
            .ok()
            .and_then(|seconds| seconds.checked_mul(ID_STRIDE))
            .unwrap_or(RESERVED_BASE);
        Self {
            session: base,
            client: base,
        }
    }

    fn allocate(&mut self, kind: Use) -> Result<i32, i32> {
        let next = match kind {
            Use::Session => &mut self.session,
            Use::Client => &mut self.client,
        };
        // The original skips the reserved base and would abort or wrap. A
        // live hosted domain rejects exhaustion without reusing an identity.
        if *next == RESERVED_BASE {
            return Err(INVALID_OPERATION);
        }
        let id = (*next | kind as u32) as i32;
        *next += ID_STRIDE;
        Ok(id)
    }
}

/// References owned by one registered AudioFlinger notification client.
/// The same session can be referenced by different clients independently.
#[derive(Default)]
pub(super) struct Sessions(BTreeMap<i32, NonZeroU32>);

impl Sessions {
    fn acquire(&mut self, session: i32) -> Result<u32, i32> {
        let count = match self.0.entry(session) {
            Entry::Vacant(entry) => {
                entry.insert(NonZeroU32::MIN);
                NonZeroU32::MIN
            }
            Entry::Occupied(mut entry) => {
                // AudioFlinger::AudioSessionRef::mCnt is a signed int.
                let count = entry
                    .get()
                    .checked_add(1)
                    .filter(|count| count.get() <= i32::MAX as u32)
                    .ok_or(INVALID_OPERATION)?;
                entry.insert(count);
                count
            }
        };
        Ok(count.get())
    }

    fn release(&mut self, session: i32) -> Option<u32> {
        let Entry::Occupied(mut entry) = self.0.entry(session) else {
            return None;
        };
        let count = entry.get().get() - 1;
        if let Some(remaining) = NonZeroU32::new(count) {
            entry.insert(remaining);
        } else {
            entry.remove();
        }
        Some(count)
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Request {
    Allocate(Use),
    Acquire(i32),
    Release(i32),
}

fn request(call: &Call<'_>) -> Result<Request, i32> {
    if call.node != parameters::NODE || !(system_server(call) || app(call)) {
        return Err(PERMISSION_DENIED);
    }
    let mut input = Reader::new(call.parcel);
    input
        .interface(parameters::DESCRIPTOR)
        .map_err(|_| PERMISSION_DENIED)?;
    if !call.objects.is_empty() {
        return Err(BAD_VALUE);
    }
    let value = input.i32().map_err(|_| BAD_VALUE)?;
    // r1 only honors the explicit PID and UID for media/audio server
    // callers. Our authorized system_server calls always use Call identity.
    if matches!(call.code, ACQUIRE | RELEASE) {
        input.i32().map_err(|_| BAD_VALUE)?;
    }
    if call.code == ACQUIRE {
        input.i32().map_err(|_| BAD_VALUE)?;
    }
    if !input.is_empty() {
        return Err(BAD_VALUE);
    }
    match call.code {
        ALLOCATE => Ok(Request::Allocate(Use::parse(value)?)),
        ACQUIRE => Ok(Request::Acquire(value)),
        RELEASE => Ok(Request::Release(value)),
        _ => Err(INVALID_OPERATION),
    }
}

/// Drop only the session references of the revoked AudioFlinger node. Any
/// shared notification handle remains owned by its independent registrations.
pub(super) fn revoke_node(clients: &mut Clients) {
    for ((node, _, _), client) in clients.iter_mut() {
        if *node == parameters::NODE {
            client.sessions.clear();
        }
    }
}

/// Select the existing registration by its authenticated node, PID and UID.
/// Never acquire a client from an integer in a Parcel.
pub(super) fn answer(
    call: &Call<'_>,
    unique_ids: Option<&mut UniqueIds>,
    clients: &mut Clients,
) -> Result<Writer, i32> {
    let request = request(call)?;
    let unique_ids = unique_ids.ok_or(INVALID_OPERATION)?;
    // Allocation belongs to the live audio service. Only reference changes
    // need the authenticated client's session table.
    let sessions = match request {
        Request::Allocate(_) => None,
        Request::Acquire(_) | Request::Release(_) => clients
            .get_mut(&(call.node, call.uid, call.pid))
            .map(|client| &mut client.sessions),
    };
    let mut out = Writer::default();
    out.i32(0);
    match request {
        Request::Allocate(kind) => {
            let id = unique_ids.allocate(kind)?;
            out.i32(id);
            note(format_args!(
                "audio: unique id pid={} use={} id={id}",
                call.pid, kind as u32
            ));
        }
        Request::Acquire(session) => {
            // AudioFlinger::acquireAudioSessionId ignores requests without a
            // registered notification client. No ownership is created then.
            if let Some(sessions) = sessions {
                let refs = sessions.acquire(session)?;
                note(format_args!(
                    "audio: session acquired pid={} id={session} refs={refs}",
                    call.pid
                ));
            } else {
                note(format_args!(
                    "audio: session acquire ignored pid={} id={session}",
                    call.pid
                ));
            }
        }
        Request::Release(session) => {
            if let Some(refs) = sessions.and_then(|sessions| sessions.release(session)) {
                note(format_args!(
                    "audio: session released pid={} id={session} refs={refs}",
                    call.pid
                ));
            } else {
                note(format_args!(
                    "audio: session release ignored pid={} id={session}",
                    call.pid
                ));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::{Client, remove_clients_by_handle};
    use super::*;

    fn client(handle: u32) -> Client {
        Client {
            handle,
            ports: false,
            volumes: false,
            sessions: Sessions::default(),
        }
    }

    fn call(code: u32, parcel: &[u8]) -> Call<'_> {
        Call {
            node: parameters::NODE,
            pid: 12,
            uid: 1000,
            security_context: b"u:r:system_server:s0\0",
            code,
            parcel,
            objects: &[],
        }
    }

    fn parcel(values: &[i32]) -> Writer {
        let mut out = Writer::default();
        out.interface(parameters::DESCRIPTOR);
        for value in values {
            out.i32(*value);
        }
        out
    }

    #[test]
    fn allocation_keeps_types_and_counters_independent() {
        let mut ids = UniqueIds::new(7);
        let mut clients = Clients::new();
        for (kind, expected) in [(1, 57), (7, 63), (7, 71), (1, 65)] {
            let request = parcel(&[kind]);
            let reply = answer(
                &call(ALLOCATE, &request.bytes),
                Some(&mut ids),
                &mut clients,
            )
            .unwrap();
            let mut read = Reader::new(&reply.bytes);
            assert_eq!(read.i32().unwrap(), 0);
            assert_eq!(read.i32().unwrap(), expected);
            assert!(read.is_empty());
        }
        let mut initial = UniqueIds::new(0);
        assert_eq!(initial.allocate(Use::Session), Ok(9));
        assert_eq!(initial.allocate(Use::Client), Ok(15));
    }

    #[test]
    fn allocation_preserves_signed_ids_and_refuses_exhaustion() {
        let mut ids = UniqueIds::new((i32::MAX as i64) / i64::from(ID_STRIDE));
        assert_eq!(ids.allocate(Use::Session), Ok(i32::MAX - 6));
        assert_eq!(ids.allocate(Use::Client), Ok(i32::MAX));
        assert_eq!(ids.allocate(Use::Session), Ok(i32::MIN + 1));
        assert_eq!(ids.allocate(Use::Client), Ok(i32::MIN + 7));
        let mut exhausted = UniqueIds::new(i64::from(RESERVED_BASE - ID_STRIDE) / 8);
        assert_eq!(exhausted.allocate(Use::Client), Ok(-9));
        assert_eq!(exhausted.allocate(Use::Session), Ok(-15));
        for _ in 0..2 {
            assert_eq!(exhausted.allocate(Use::Session), Err(INVALID_OPERATION));
            assert_eq!(exhausted.allocate(Use::Client), Err(INVALID_OPERATION));
        }
        let mut invalid_base = UniqueIds::new(i64::MAX);
        assert_eq!(invalid_base.allocate(Use::Session), Err(INVALID_OPERATION));
    }

    #[test]
    fn invalid_categories_and_parcels_leave_counters_unchanged() {
        let mut ids = UniqueIds::new(7);
        let mut clients = Clients::new();
        for (kind, error) in [
            (-1, BAD_VALUE),
            (8, BAD_VALUE),
            (0, INVALID_OPERATION),
            (2, INVALID_OPERATION),
            (3, INVALID_OPERATION),
            (4, INVALID_OPERATION),
            (5, INVALID_OPERATION),
            (6, INVALID_OPERATION),
        ] {
            let request = parcel(&[kind]);
            assert_eq!(
                answer(
                    &call(ALLOCATE, &request.bytes),
                    Some(&mut ids),
                    &mut clients
                )
                .err(),
                Some(error)
            );
        }
        let request = parcel(&[7, 0]);
        assert_eq!(
            answer(
                &call(ALLOCATE, &request.bytes),
                Some(&mut ids),
                &mut clients
            )
            .err(),
            Some(BAD_VALUE)
        );
        let empty = parcel(&[]);
        assert_eq!(
            answer(&call(ALLOCATE, &empty.bytes), Some(&mut ids), &mut clients).err(),
            Some(BAD_VALUE)
        );
        let request = parcel(&[7]);
        let mut tx = call(ALLOCATE, &request.bytes);
        tx.objects = &[0];
        assert_eq!(
            answer(&tx, Some(&mut ids), &mut clients).err(),
            Some(BAD_VALUE)
        );
        tx.objects = &[];
        tx.uid = 10001;
        assert_eq!(
            answer(&tx, Some(&mut ids), &mut clients).err(),
            Some(PERMISSION_DENIED)
        );
        tx.uid = 1000;
        tx.security_context = b"u:r:untrusted_app:s0\0";
        assert_eq!(
            answer(&tx, Some(&mut ids), &mut clients).err(),
            Some(PERMISSION_DENIED)
        );
        tx.security_context = b"u:r:system_server:s0\0";
        tx.pid = 0;
        assert_eq!(
            answer(&tx, Some(&mut ids), &mut clients).err(),
            Some(PERMISSION_DENIED)
        );
        tx.pid = 12;
        tx.node = parameters::NODE - 1;
        assert_eq!(
            answer(&tx, Some(&mut ids), &mut clients).err(),
            Some(PERMISSION_DENIED)
        );
        let mut wrong = Writer::default();
        wrong.interface("android.media.IAudioPolicyService").i32(7);
        assert_eq!(
            answer(&call(ALLOCATE, &wrong.bytes), Some(&mut ids), &mut clients).err(),
            Some(PERMISSION_DENIED)
        );
        let reply = answer(
            &call(ALLOCATE, &request.bytes),
            Some(&mut ids),
            &mut clients,
        )
        .unwrap();
        assert_eq!(reply.bytes, [0, 0, 0, 0, 63, 0, 0, 0]);
    }

    #[test]
    fn references_belong_to_the_registered_client_and_are_counted() {
        let mut ids = UniqueIds::new(7);
        let first = (parameters::NODE, 1000, 12);
        let second = (parameters::NODE, 1000, 99);
        let mut clients = Clients::from([(first, client(1)), (second, client(2))]);
        let acquire = parcel(&[57, 99, 2000]);
        let release = parcel(&[57, 99]);
        for _ in 0..2 {
            let reply =
                answer(&call(ACQUIRE, &acquire.bytes), Some(&mut ids), &mut clients).unwrap();
            assert_eq!(reply.bytes, [0; 4]);
        }
        assert_eq!(clients[&first].sessions.0.get(&57).unwrap().get(), 2);
        assert!(clients[&second].sessions.0.is_empty());
        // A second authenticated client cannot release the first client's
        // references by claiming the first client's PID in its parcel.
        let claimed_first = parcel(&[57, 12]);
        let mut other = call(RELEASE, &claimed_first.bytes);
        other.pid = 99;
        answer(&other, Some(&mut ids), &mut clients).unwrap();
        assert_eq!(clients[&first].sessions.0.get(&57).unwrap().get(), 2);
        let acquire_other = parcel(&[57, 12, 1000]);
        let mut other = call(ACQUIRE, &acquire_other.bytes);
        other.pid = 99;
        answer(&other, Some(&mut ids), &mut clients).unwrap();
        let reply = answer(&call(RELEASE, &release.bytes), Some(&mut ids), &mut clients).unwrap();
        assert_eq!(reply.bytes, [0; 4]);
        assert_eq!(clients[&first].sessions.0.get(&57).unwrap().get(), 1);
        answer(&call(RELEASE, &release.bytes), Some(&mut ids), &mut clients).unwrap();
        answer(&call(RELEASE, &release.bytes), Some(&mut ids), &mut clients).unwrap();
        assert!(clients[&first].sessions.0.is_empty());
        assert_eq!(clients[&second].sessions.0.get(&57).unwrap().get(), 1);
    }

    #[test]
    fn death_and_node_revocation_drop_only_their_own_references() {
        let mut ids = UniqueIds::new(7);
        let first = (parameters::NODE, 1000, 12);
        let second = (parameters::NODE, 1000, 99);
        let policy = (1, 1000, 99);
        let mut clients =
            Clients::from([(first, client(1)), (second, client(2)), (policy, client(2))]);
        clients.get_mut(&policy).unwrap().ports = true;
        let acquire = parcel(&[57, -1, -1]);
        answer(&call(ACQUIRE, &acquire.bytes), Some(&mut ids), &mut clients).unwrap();
        let mut other = call(ACQUIRE, &acquire.bytes);
        other.pid = 99;
        answer(&other, Some(&mut ids), &mut clients).unwrap();
        // The real death handler removes the observed registration. Its map
        // and every reference in it are dropped together.
        assert!(remove_clients_by_handle(&mut clients, 1));
        assert!(!clients.contains_key(&first));
        assert_eq!(clients[&second].sessions.0.get(&57).unwrap().get(), 1);
        assert!(!remove_clients_by_handle(&mut clients, 1));
        answer(&call(ACQUIRE, &acquire.bytes), Some(&mut ids), &mut clients).unwrap();
        assert!(!clients.contains_key(&first));
        revoke_node(&mut clients);
        assert!(clients[&second].sessions.0.is_empty());
        assert!(clients[&policy].ports);
        assert_eq!(clients[&policy].handle, 2);
        assert_eq!(
            answer(&other, None, &mut clients).err(),
            Some(INVALID_OPERATION)
        );
        assert!(clients[&second].sessions.0.is_empty());
    }

    #[test]
    fn missing_client_revoked_authority_and_malformed_refs_do_not_acquire() {
        let mut ids = UniqueIds::new(1);
        let mut clients = Clients::new();
        let key = (parameters::NODE, 1000, 12);
        for (code, values) in [(ACQUIRE, &[9, -1, -1][..]), (RELEASE, &[9, -1][..])] {
            let request = parcel(values);
            let reply = answer(&call(code, &request.bytes), Some(&mut ids), &mut clients).unwrap();
            assert_eq!(reply.bytes, [0; 4]);
            assert!(clients.is_empty());
            clients.insert(key, client(1));
            assert_eq!(
                answer(&call(code, &request.bytes), None, &mut clients).err(),
                Some(INVALID_OPERATION)
            );
            let incomplete = parcel(&values[..values.len() - 1]);
            assert_eq!(
                answer(&call(code, &incomplete.bytes), Some(&mut ids), &mut clients).err(),
                Some(BAD_VALUE)
            );
            let mut extra = parcel(values);
            extra.i32(0);
            assert_eq!(
                answer(&call(code, &extra.bytes), Some(&mut ids), &mut clients).err(),
                Some(BAD_VALUE)
            );
            let mut tx = call(code, &request.bytes);
            tx.objects = &[0];
            assert_eq!(
                answer(&tx, Some(&mut ids), &mut clients).err(),
                Some(BAD_VALUE)
            );
            tx.objects = &[];
            tx.security_context = b"u:r:shell:s0\0";
            assert_eq!(
                answer(&tx, Some(&mut ids), &mut clients).err(),
                Some(PERMISSION_DENIED)
            );
            assert!(clients.remove(&key).unwrap().sessions.0.is_empty());
        }
        let mut sessions = Sessions::default();
        sessions
            .0
            .insert(9, NonZeroU32::new(i32::MAX as u32).unwrap());
        assert_eq!(sessions.acquire(9), Err(INVALID_OPERATION));
        assert_eq!(sessions.0.get(&9).unwrap().get(), i32::MAX as u32);
    }
}
