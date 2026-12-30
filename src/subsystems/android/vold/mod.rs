//! IVold for the private directory provisioned by installd. Based on Android
//! 15 r1 system/vold/{VoldNativeService,Checkpoint,FsCrypt,IdleMaint}.cpp.
//! Copyright (C) The Android Open Source Project, Apache License 2.0.

use crate::core::constants::android::parcel::{
    EX_BAD_PARCELABLE as BAD_PARCEL, EX_SECURITY as SECURITY,
    EX_UNSUPPORTED_OPERATION as UNSUPPORTED,
};

mod endpoint;
mod session;

pub(crate) use endpoint::matches_storage_request;
pub use endpoint::{observe, serve};
use session::LaunchStorage;
#[cfg(test)]
use {endpoint::request, session::needs_checkpoint};

use super::binder::{
    Domain, FixturePrincipal, Parcel,
    host_service::{Call, HostClient, HostService, Service, Stability},
    refusal,
    wire::{Reader, Writer},
};
use std::{
    fs::File,
    io::{self, Read, Write},
    os::unix::{fs::MetadataExt, net::UnixStream},
};

const DESCRIPTOR: &str = "android.os.IVold";
const SET_LISTENER: u32 = 1;
const MONITOR: u32 = 3;
const RESET: u32 = 4;
const USER_ADDED: u32 = 6;
const USER_STARTED: u32 = 8;
const KEYGUARD_CHANGED: u32 = 12;
const FSTRIM: u32 = 28;
const SET_CE_STORAGE_PROTECTION: u32 = 44;
const GET_UNLOCKED_USERS: u32 = 45;
const PREPARE_USER_STORAGE: u32 = 48;
const NEEDS_CHECKPOINT: u32 = 53;
const COMMIT_CHANGES: u32 = 57;
const SUPPORTS_CHECKPOINT: u32 = 62;
const SUPPORTS_BLOCK_CHECKPOINT: u32 = 63;
use crate::core::constants::android::parcel::EX_ILLEGAL_STATE as ILLEGAL_STATE;

/// Inventory from the trusted supervisor, after the storage owner has
/// prepared or reopened the private directory. There are no mount or key
/// management operations on this endpoint. A changed inventory requires
/// admission again, never an implicit upgrade to device privileges.
#[doc(hidden)]
pub struct DirectoryBoot {
    prepared_ce: bool,
    launch: Option<LaunchStorage>,
    media: Option<File>,
    checkpoint: bool,
    block_mounts: usize,
    ce_policies: Vec<i32>,
}

// User 0, already provisioned, internal CE only. There is no volume
// publication or key material in this operation.
const OPEN_STORAGE: [u32; 4] = [SET_LISTENER, RESET, USER_ADDED, PREPARE_USER_STORAGE];

pub(crate) fn storage_request(code: u32) -> Option<Parcel> {
    let mut out = Writer::default();
    out.interface(DESCRIPTOR);
    let mut offsets = Vec::new();
    match code {
        SET_LISTENER => super::binder::host_service::push_binder(
            &mut out,
            &mut offsets,
            super::activity::authority::STORAGE_LISTENER_NODE,
        ),
        RESET => (),
        USER_ADDED => {
            out.i32(0).i32(0).i32(-1);
        }
        PREPARE_USER_STORAGE => {
            out.i32(-1).i32(0).i32(2);
        }
        _ => return None,
    }
    let mut request = Parcel::new(out.bytes, offsets);
    request.clear = true;
    Some(request)
}

/// EOF or a duplicate marker permanently invalidates this opening.
pub(crate) struct InternalStorage(UnixStream);

impl InternalStorage {
    #[cfg(test)]
    pub(super) fn test_session() -> io::Result<(Self, UnixStream)> {
        let (mut owner, client) = UnixStream::pair()?;
        owner.write_all(b"V")?;
        let live = Self::acquire(client, || owner.write_all(&[1]))?;
        Ok((live, owner))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_internal_ce_sequence_matches_the_private_operation() {
        for code in OPEN_STORAGE {
            let mut parcel = storage_request(code).unwrap();
            assert!(matches_storage_request(code, &parcel));
            for i in 0..parcel.bytes.len() {
                parcel.bytes[i] ^= 1;
                assert!(!matches_storage_request(code, &parcel));
                parcel.bytes[i] ^= 1;
            }
            parcel.offsets.push(0);
            assert!(!matches_storage_request(code, &parcel));
            parcel.offsets.pop();
            parcel.clear = false;
            assert!(!matches_storage_request(code, &parcel));
            parcel.clear = true;
            parcel.file = Some(std::sync::Arc::new(File::open("/dev/null").unwrap()));
            assert!(!matches_storage_request(code, &parcel));
        }
        for code in [
            MONITOR,
            USER_STARTED,
            FSTRIM,
            SET_CE_STORAGE_PROTECTION,
            KEYGUARD_CHANGED,
        ] {
            assert!(storage_request(code).is_none());
        }
    }

    #[test]
    fn internal_storage_requires_registration_and_one_live_preparation() -> io::Result<()> {
        for bad in [&b"X"[..], b"V\x01"] {
            let (mut owner, client) = UnixStream::pair()?;
            owner.write_all(bad)?;
            assert!(InternalStorage::acquire(client, || panic!("premature preparation")).is_err());
        }
        for bad in [&b""[..], b"X", b"\x01\x01"] {
            let (mut owner, client) = UnixStream::pair()?;
            owner.write_all(b"V")?;
            assert!(InternalStorage::acquire(client, || owner.write_all(bad)).is_err());
        }
        let (owner, client) = UnixStream::pair()?;
        let mut boot = DirectoryBoot::admit(None, None, 0, vec![])?
            .with_prepared_ce()
            .with_internal_storage(owner)?;
        let launch = boot.launch.as_mut().unwrap();
        launch.registered()?;
        let live = InternalStorage::acquire(client, || {
            launch.reset().unwrap();
            launch.prepare(Some(0)).unwrap();
            Ok(())
        })?;
        live.check()?;
        launch.revoke();
        assert_eq!(
            live.check().unwrap_err().kind(),
            io::ErrorKind::NotConnected
        );
        Ok(())
    }

    #[test]
    fn private_launch_requires_reset_and_replay_and_revokes_on_second_reset() {
        use std::io::Read;
        for (reset, serial) in [
            (false, Some(0)),
            (true, None),
            (true, Some(1)),
            (true, Some(0)),
        ] {
            let (tx, mut rx) = UnixStream::pair().unwrap();
            rx.set_nonblocking(true).unwrap();
            let mut launch = LaunchStorage::Pending(tx);
            if reset {
                launch.reset().unwrap();
            }
            let mut msg = [0];
            assert_eq!(
                rx.read(&mut msg).unwrap_err().kind(),
                io::ErrorKind::WouldBlock
            );
            if reset && serial == Some(0) {
                launch.prepare(serial).unwrap();
                rx.read_exact(&mut msg).unwrap();
                assert_eq!(msg, [1]);
                assert_eq!(launch.reset(), Err(ILLEGAL_STATE));
            } else {
                assert_eq!(launch.prepare(serial), Err(ILLEGAL_STATE));
            }
            assert_eq!(rx.read(&mut msg).unwrap(), 0);
            assert_eq!(launch.prepare(Some(0)), Err(ILLEGAL_STATE));
        }
    }

    #[test]
    fn checkpoint_uses_boot_state_and_exact_marker_bytes() {
        for (slot, marker, expected) in [
            (None, None, false),
            (Some(true), Some(b"0".as_slice()), false),
            (Some(false), Some(b"0"), true),
            (None, Some(b"0\n"), true),
            (Some(true), Some(b"-1"), true),
            (None, Some(b""), true),
        ] {
            assert_eq!(needs_checkpoint(slot, marker), expected);
        }
    }

    #[test]
    fn directory_boot_refuses_unverified_authorities() {
        assert!(DirectoryBoot::admit(Some(false), None, 0, vec![]).is_err());
        assert!(DirectoryBoot::admit(None, Some(b"1"), 0, vec![]).is_err());
        assert!(DirectoryBoot::admit(None, None, 1, vec![]).is_err());
        assert!(DirectoryBoot::admit(None, None, 0, vec![0]).is_err());
    }

    #[test]
    fn preparation_only_accepts_internal_user_zero_ce() {
        for (volume, user, flags, accepted) in [
            (-1, 0, 2, true),
            (-1, 1, 2, false),
            (-1, 0, 3, false),
            (-1, 0, 0, false),
            (0, 0, 2, false),
        ] {
            let mut w = Writer::default();
            w.interface(DESCRIPTOR);
            if volume == 0 {
                w.string("");
            } else {
                w.i32(-1);
            }
            w.i32(user).i32(flags);
            let mut call = Call {
                node: 1,
                pid: 7,
                code: PREPARE_USER_STORAGE,
                uid: 1000,
                security_context: b"u:r:system_server:s0\0",
                parcel: &w.bytes,
                objects: &[],
            };
            assert_eq!(request(&call).is_ok(), accepted);
            call.parcel = &w.bytes[..w.bytes.len() - 1];
            assert!(request(&call).is_err());
        }
    }

    #[test]
    fn ce_request_checks_user_vector_and_ownership_without_copying() {
        let mut writer = Writer::default();
        writer.interface(DESCRIPTOR).i32(0).i32(32);
        writer.bytes.extend([0; 32]);
        let mut call = Call {
            node: 1,
            pid: 7,
            code: SET_CE_STORAGE_PROTECTION,
            uid: 1000,
            security_context: b"u:r:system_server:s0\0",
            parcel: &writer.bytes,
            objects: &[],
        };
        assert_eq!(request(&call), Ok((0, None)));
        for n in 0..writer.bytes.len() {
            call.parcel = &writer.bytes[..n];
            assert!(request(&call).is_err());
        }
        for (user, length) in [(1, 0), (0, -1), (0, 1), (0, i32::MAX)] {
            let mut other = Writer::default();
            other.interface(DESCRIPTOR).i32(user).i32(length);
            assert!(
                request(&Call {
                    parcel: &other.bytes,
                    ..call
                })
                .is_err()
            );
        }
        call.parcel = &writer.bytes;
        call.uid = 2000;
        assert_eq!(request(&call), Err(SECURITY));
    }

    #[test]
    fn volume_inventory_is_limited_to_the_unshared_system_user() {
        let parse = |code, fields: &[i32], uid| {
            let mut writer = Writer::default();
            writer.interface(DESCRIPTOR);
            for &value in fields {
                writer.i32(value);
            }
            request(&Call {
                node: 1,
                pid: 77,
                code,
                uid,
                security_context: b"u:r:system_server:s0\0",
                parcel: &writer.bytes,
                objects: &[],
            })
        };
        assert_eq!(parse(RESET, &[], 1000), Ok((0, None)));
        assert_eq!(parse(RESET, &[0], 1000), Err(BAD_PARCEL));
        assert_eq!(parse(RESET, &[], 2000), Err(SECURITY));
        assert_eq!(parse(USER_ADDED, &[0, 0, -1], 1000), Ok((0, None)));
        assert_eq!(parse(USER_STARTED, &[0], 1000), Ok((0, None)));
        assert_eq!(parse(USER_STARTED, &[1], 1000), Err(UNSUPPORTED));
        assert_eq!(parse(USER_STARTED, &[], 1000), Err(BAD_PARCEL));
        assert_eq!(parse(USER_STARTED, &[0, 0], 1000), Err(BAD_PARCEL));
        assert_eq!(parse(USER_STARTED, &[0], 2000), Err(SECURITY));
        for invalid in [[1, 0, -1], [0, 1, -1], [0, 0, 1]] {
            assert_eq!(parse(USER_ADDED, &invalid, 1000), Err(UNSUPPORTED));
        }
        for state in [0, 1] {
            assert_eq!(parse(KEYGUARD_CHANGED, &[state], 1000), Ok((state, None)));
        }
        assert_eq!(parse(KEYGUARD_CHANGED, &[2], 1000), Err(BAD_PARCEL));
    }

    #[test]
    fn requests_require_the_admitted_server_and_real_binder_offsets() {
        let mut writer = Writer::default();
        writer.interface(DESCRIPTOR);
        let at = writer.bytes.len() as u64;
        writer.i32(0x73682a85).i32(0).i32(7).i32(0).i64(0).i32(12);
        let mut call = Call {
            node: 1,
            pid: 77,
            code: SET_LISTENER,
            uid: 1000,
            security_context: b"u:r:system_server:s0\0",
            parcel: &writer.bytes,
            objects: &[at],
        };
        assert_eq!(request(&call), Ok((0, Some(7))));
        call.uid = 2000;
        assert_eq!(request(&call), Err(SECURITY));
        call.uid = 1000;
        call.security_context = b"u:r:hal_health_default:s0\0";
        assert_eq!(request(&call), Err(SECURITY));
        call.security_context = b"u:r:system_server:s0\0";
        call.objects = &[];
        assert_eq!(request(&call), Err(BAD_PARCEL));
        call.code = NEEDS_CHECKPOINT;
        assert_eq!(request(&call), Err(BAD_PARCEL));
        call.parcel = &writer.bytes[..at as usize];
        assert_eq!(request(&call), Ok((0, None)));
        call.code = COMMIT_CHANGES;
        assert_eq!(request(&call), Ok((0, None)));
        call.uid = 2000;
        assert_eq!(request(&call), Err(SECURITY));
        call.uid = 1000;
        call.parcel = &writer.bytes;
        assert_eq!(request(&call), Err(BAD_PARCEL));
        call.parcel = &[];
        assert_eq!(request(&call), Err(SECURITY));
    }
}
