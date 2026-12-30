//! Android 15 NetworkController::mUsers. Full UID membership for selecting
//! restricted networks is separate from INTERNET / UPDATE_DEVICE_STATS by
//! appId in control::Lease. It never confers a host socket or network.

use crate::core::constants::android::identity::FIRST_APPLICATION_UID as FIRST_APP;
use crate::core::constants::android::parcel::EX_ILLEGAL_ARGUMENT;

use super::{
    Call, DESCRIPTOR, EX_BAD_PARCELABLE, EX_ILLEGAL_STATE, EX_SECURITY, Reader, authorize, refusal,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const SET: u32 = 70;
pub(super) const CLEAR: u32 = 71;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Access {
    None,
    Network,
    System,
}

fn default_access(uid: u32) -> Access {
    if uid < FIRST_APP {
        Access::System
    } else {
        Access::None
    }
}

#[derive(Default)]
pub(super) struct Permissions(BTreeMap<u32, Access>);

impl Permissions {
    // HostService serializes Binder transactions. Check the entire array
    // and the session budget before committing any part of the batch.
    pub(super) fn update(&mut self, call: &Call<'_>) -> Result<(), i32> {
        authorize(call)?;
        let mut input = Reader::new(call.parcel);
        input.interface(DESCRIPTOR).map_err(|_| EX_SECURITY)?;
        let access = match call.code {
            SET => match input.i32().map_err(|_| EX_BAD_PARCELABLE)? {
                0 => Access::None,
                1 => Access::Network,
                2 => Access::System,
                _ => return Err(EX_ILLEGAL_ARGUMENT),
            },
            CLEAR => Access::None,
            _ => return Err(super::EX_UNSUPPORTED_OPERATION),
        };
        let count = input.i32().map_err(|_| EX_BAD_PARCELABLE)?;
        if count < 0 || !call.objects.is_empty() {
            return Err(EX_BAD_PARCELABLE);
        }
        let mut uids = BTreeSet::new();
        for _ in 0..count {
            let uid = input.i32().map_err(|_| EX_BAD_PARCELABLE)?;
            uids.insert(u32::try_from(uid).map_err(|_| EX_ILLEGAL_ARGUMENT)?);
        }
        if !input.is_empty() {
            return Err(EX_BAD_PARCELABLE);
        }
        let mut size = self.0.len();
        for uid in &uids {
            size -= usize::from(self.0.contains_key(uid));
            size += usize::from(access != default_access(*uid));
        }
        if size > super::control::OWNER_LIMIT {
            return Err(EX_ILLEGAL_STATE);
        }
        for uid in uids {
            if access == default_access(uid) {
                self.0.remove(&uid);
            } else {
                self.0.insert(uid, access);
            }
        }
        refusal::note(format_args!(
            "netd: uid network access {access:?} count={count} overrides={size}"
        ));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subsystems::android::binder::wire::Writer;

    fn apply(store: &mut Permissions, role: u32, code: u32, args: &[i32]) -> Result<(), i32> {
        let mut writer = Writer::default();
        writer.interface(DESCRIPTOR);
        for value in args {
            writer.i32(*value);
        }
        store.update(&Call {
            node: 1,
            pid: 7,
            uid: role,
            security_context: b"u:r:system_server:s0\0",
            code,
            parcel: &writer.bytes,
            objects: &[],
        })
    }

    #[test]
    fn capacity_failure_preserves_all_previous_network_decisions() {
        let mut store = Permissions::default();
        let count = super::super::control::OWNER_LIMIT as i32;
        let mut batch = vec![1, count];
        batch.extend(10000..10000 + count);
        apply(&mut store, 1000, SET, &batch).unwrap();
        let before = store.0.clone();
        assert_eq!(
            apply(&mut store, 1000, SET, &[2, 2, 10000, 110000]),
            Err(EX_ILLEGAL_STATE)
        );
        assert_eq!(store.0, before);
        apply(&mut store, 1000, CLEAR, &[1, 10000]).unwrap();
        apply(&mut store, 1000, SET, &[2, 1, 110000]).unwrap();
        assert_eq!(store.0[&110000], Access::System);
        assert_eq!(store.0.len(), count as usize);
    }

    #[test]
    fn permissions_are_atomic_per_full_uid_and_per_session() {
        let mut left = Permissions::default();
        let right = Permissions::default();
        let batch = [2, 2, 10001, 110001];
        assert_eq!(apply(&mut left, 2000, SET, &batch), Err(EX_SECURITY));
        assert_eq!(
            apply(&mut left, 1000, SET, &[4, 1, 10001]),
            Err(EX_ILLEGAL_ARGUMENT)
        );
        assert_eq!(
            apply(&mut left, 1000, SET, &[1, 2, 10001, -1]),
            Err(EX_ILLEGAL_ARGUMENT)
        );
        assert_eq!(
            apply(&mut left, 1000, SET, &batch[..3]),
            Err(EX_BAD_PARCELABLE)
        );
        assert!(left.0.is_empty());
        apply(&mut left, 1000, SET, &batch).unwrap();
        apply(&mut left, 1000, SET, &[1, 2, 10001, 10001]).unwrap();
        assert_eq!(left.0[&10001], Access::Network);
        assert_eq!(left.0[&110001], Access::System);
        assert!(right.0.is_empty());
        apply(&mut left, 1000, CLEAR, &[2, 10001, 1000]).unwrap();
        assert!(!left.0.contains_key(&10001));
        assert_eq!(left.0[&1000], Access::None);
        assert_eq!(left.0[&110001], Access::System);
        assert!(!crate::subsystems::linux::ip_available());
    }
}
