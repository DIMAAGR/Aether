//! IVold for the private directory provisioned by installd. Based on Android
//! 15 r1 system/vold/{VoldNativeService,Checkpoint,FsCrypt,IdleMaint}.cpp.
//! Copyright (C) The Android Open Source Project, Apache License 2.0.
use super::binder::{
    Domain, FixturePrincipal, Parcel,
    host_service::{Call, HostClient, HostService, Service, Stability},
    wire::{Reader, Writer},
};
use std::{io, os::unix::net::UnixStream};

const DESCRIPTOR: &str = "android.os.IVold";
const SET_LISTENER: u32 = 1;
const MONITOR: u32 = 3;
const FSTRIM: u32 = 28;
const SET_CE_STORAGE_PROTECTION: u32 = 44;
const GET_UNLOCKED_USERS: u32 = 45;
const NEEDS_CHECKPOINT: u32 = 53;
const SUPPORTS_CHECKPOINT: u32 = 62;
const SUPPORTS_BLOCK_CHECKPOINT: u32 = 63;
const SECURITY: i32 = -1;
const BAD_PARCEL: i32 = -2;
const UNSUPPORTED: i32 = -7;
const ILLEGAL_STATE: i32 = -5;

// cp_needsCheckpoint evaluates these once per boot. Only an unsuccessful
// current slot or marker contents other than the exact byte '0' start a
// checkpoint in a fresh environment. A read failure is not proof of absence.
fn needs_checkpoint(slot_successful: Option<bool>, marker: Option<&[u8]>) -> bool {
    slot_successful == Some(false) || marker.is_some_and(|value| value != b"0")
}

/// Inventory from the trusted supervisor, after the storage owner has
/// prepared or reopened the private directory. There are no mount or key
/// management operations on this endpoint. A changed inventory requires
/// admission again, never an implicit upgrade to device privileges.
#[doc(hidden)]
pub struct DirectoryBoot {
    checkpoint: bool,
    block_mounts: usize,
    ce_policies: Vec<i32>,
}

impl DirectoryBoot {
    pub fn admit(
        slot_successful: Option<bool>,
        checkpoint_marker: Option<&[u8]>,
        block_mounts: usize,
        ce_policies: Vec<i32>,
    ) -> io::Result<Self> {
        // Checkpoint *need* and backend *support* are separate questions.
        // Never admit an active rollback on an ordinary host directory.
        let checkpoint = needs_checkpoint(slot_successful, checkpoint_marker);
        if checkpoint || block_mounts != 0 || !ce_policies.is_empty() {
            return Err(io::ErrorKind::Unsupported.into());
        }
        Ok(Self {
            checkpoint,
            block_mounts,
            ce_policies,
        })
    }
}

struct Vold<'a> {
    service: &'a HostService,
    boot: DirectoryBoot,
    listener: Option<u32>,
    failed: bool,
}

#[doc(hidden)]
pub fn serve(channel: UnixStream, boot: DirectoryBoot) -> io::Result<()> {
    let domain = Domain::remote(channel, FixturePrincipal::Vold)?;
    let service = HostService::register_with_security_context(domain, "vold", Stability::System)?;
    println!("vold: registered");
    service.run(&mut Vold {
        service: &service,
        boot,
        listener: None,
        failed: false,
    })
}

#[doc(hidden)]
pub fn observe(
    channel: UnixStream,
    principal: FixturePrincipal,
    code: u32,
) -> io::Result<Option<Vec<u8>>> {
    HostClient::new(Domain::remote(channel, principal)?).call_by_name("vold", DESCRIPTOR, code)
}

fn request(call: &Call<'_>) -> Result<(i32, Option<u32>), i32> {
    if call.pid == 0 || call.uid != 1000 || call.security_context != b"u:r:system_server:s0\0" {
        return Err(SECURITY);
    }
    let mut input = Reader::with_objects(call.parcel, call.objects);
    input.interface(DESCRIPTOR).map_err(|_| SECURITY)?;
    if call.code == SET_CE_STORAGE_PROTECTION {
        let user = input.i32().map_err(|_| BAD_PARCEL)?;
        if user != 0 {
            return Err(SECURITY);
        }
        // IVold takes a non-null byte vector. Check its complete extent
        // without copying, decoding or retaining the derived secret.
        let len = usize::try_from(input.i32().map_err(|_| BAD_PARCEL)?).map_err(|_| BAD_PARCEL)?;
        input.take(len).map_err(|_| BAD_PARCEL)?;
    }
    let flags = if call.code == FSTRIM {
        input.i32().map_err(|_| BAD_PARCEL)?
    } else {
        0
    };
    let handle = if matches!(call.code, SET_LISTENER | FSTRIM) {
        Some(input.handle().map_err(|_| BAD_PARCEL)?)
    } else {
        None
    };
    if !input.is_empty() || call.objects.len() != usize::from(handle.is_some()) {
        return Err(BAD_PARCEL);
    }
    Ok((flags, handle))
}

impl Vold<'_> {
    fn dispatch(&mut self, call: &Call<'_>) -> Result<Writer, i32> {
        let (flags, binder) = request(call)?;
        let mut out = Writer::default();
        match call.code {
            SET_LISTENER => {
                let handle = binder.ok_or(BAD_PARCEL)?;
                if self.listener != Some(handle) {
                    self.service
                        .watch(handle, u64::from(handle))
                        .map_err(|_| ILLEGAL_STATE)?;
                    if let Some(old) = self.listener.replace(handle)
                        && self.service.forget(old, u64::from(old), false).is_err()
                    {
                        self.failed = true;
                        return Err(ILLEGAL_STATE);
                    }
                }
                eprintln!("vold: listener {handle}");
            }
            // This call is serialized behind every operation on volume and
            // CE state by the single Binder receive loop (watchdog barrier).
            MONITOR => eprintln!("vold: monitor"),
            // Android 15 r1 FsCrypt.cpp:735 returns before reading the
            // secret when IsFbeEnabled() is false. Admission rejects an
            // Android crypto property, fstab, key store or block mounts.
            SET_CE_STORAGE_PROTECTION
                if self.boot.ce_policies.is_empty() && self.boot.block_mounts == 0 =>
            {
                eprintln!("vold: setCeStorageProtection user 0, Android FBE absent");
            }
            GET_UNLOCKED_USERS => {
                out.i32(self.boot.ce_policies.len() as i32);
                for user in &self.boot.ce_policies {
                    out.i32(*user);
                }
                eprintln!("vold: unlocked CE policies {}", self.boot.ce_policies.len());
            }
            NEEDS_CHECKPOINT => {
                out.i32(i32::from(self.boot.checkpoint));
                eprintln!("vold: needsCheckpoint {}", self.boot.checkpoint);
            }
            SUPPORTS_CHECKPOINT | SUPPORTS_BLOCK_CHECKPOINT if self.boot.block_mounts == 0 => {
                out.i32(0);
            }
            FSTRIM if flags == 0 && self.boot.block_mounts == 0 => {
                // IdleMaint::Trim skips mounts without a block device. With
                // no eligible targets there are no onStatus events, bytes or
                // durations. onFinished(0, empty PersistableBundle) is one-way.
                let mut done = Writer::default();
                done.interface("android.os.IVoldTaskListener")
                    .i32(0)
                    .i32(1)
                    .i32(0);
                self.service
                    .notify(binder.ok_or(BAD_PARCEL)?, 2, done.bytes)
                    .map_err(|_| ILLEGAL_STATE)?;
                eprintln!("vold: fstrim finished without block targets");
            }
            _ => return Err(UNSUPPORTED),
        }
        Ok(out)
    }
}

impl Service for Vold<'_> {
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        let mut reply = Writer::default();
        match call.code {
            0x5f50_4e47 => {}
            0x5f4e_5446 => {
                reply.string(DESCRIPTOR);
            }
            _ => match self.dispatch(call) {
                Ok(out) => {
                    reply.i32(0);
                    reply.bytes.extend(out.bytes);
                }
                Err(exception) => {
                    eprintln!("vold: rejected code={} exception={exception}", call.code);
                    reply.i32(exception).string("IVold").i32(0);
                }
            },
        }
        Parcel::new(reply.bytes, vec![])
    }

    fn active(&self) -> bool {
        !self.failed
    }

    fn died(&mut self, cookie: u64) {
        if let Some(handle) = self.listener
            && u64::from(handle) == cookie
        {
            self.listener = None;
            self.failed = self.service.forget(handle, cookie, true).is_err();
            eprintln!("vold: listener died");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        call.parcel = &[];
        assert_eq!(request(&call), Err(SECURITY));
    }
}
