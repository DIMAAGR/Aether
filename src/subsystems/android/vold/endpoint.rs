//! A single Binder receiver serializes listener changes, resets and volume events.
use crate::core::constants::android::identity::{SYSTEM_SERVER_CONTEXT, SYSTEM_UID};
use crate::core::constants::android::binder::{INTERFACE, PING};
use super::*;

struct Vold<'a> {
    user_zero_serial: Option<i32>,
    started: bool,
    secure_keyguard: bool,
    service: &'a HostService,
    boot: DirectoryBoot,
    listener: Option<u32>,
    failed: bool,
}

#[doc(hidden)]
pub fn serve(channel: UnixStream, mut boot: DirectoryBoot) -> io::Result<()> {
    let domain = Domain::remote(channel, FixturePrincipal::Vold)?;
    let service = HostService::register_with_security_context(domain, "vold", Stability::System)?;
    if let Some(launch) = &mut boot.launch {
        launch.registered()?;
    }
    println!("vold: registered");
    service.run(&mut Vold {
        user_zero_serial: None,
        started: false,
        secure_keyguard: true,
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

// Before object translation, only the original local listener is valid.
pub(crate) fn matches_storage_request(code: u32, parcel: &Parcel) -> bool {
    OPEN_STORAGE.contains(&code)
        && parcel.clear
        && parcel.file.is_none()
        && parcel.region.is_none()
        && parcel.tube.is_none()
        && !parcel.input_channel
        && storage_request(code).is_some_and(|expected| {
            expected.bytes == parcel.bytes && expected.offsets == parcel.offsets
        })
}

pub(super) fn request(call: &Call<'_>) -> Result<(i32, Option<u32>), i32> {
    if call.pid == 0 || call.uid != SYSTEM_UID || call.security_context != SYSTEM_SERVER_CONTEXT {
        return Err(SECURITY);
    }
    let mut input = Reader::with_objects(call.parcel, call.objects);
    input.interface(DESCRIPTOR).map_err(|_| SECURITY)?;
    if call.code == PREPARE_USER_STORAGE
        && (input.nullable_string().map_err(|_| BAD_PARCEL)?.is_some()
            || input.i32().map_err(|_| BAD_PARCEL)? != 0
            || input.i32().map_err(|_| BAD_PARCEL)? != 2)
    {
        return Err(UNSUPPORTED);
    }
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
    if call.code == USER_STARTED && input.i32().map_err(|_| BAD_PARCEL)? != 0 {
        return Err(UNSUPPORTED);
    }
    let flags = if call.code == USER_ADDED {
        let user = input.i32().map_err(|_| BAD_PARCEL)?;
        let serial = input.i32().map_err(|_| BAD_PARCEL)?;
        let shared = input.i32().map_err(|_| BAD_PARCEL)?;
        if (user, serial, shared) != (0, 0, -1) {
            return Err(UNSUPPORTED);
        }
        serial
    } else if call.code == KEYGUARD_CHANGED {
        match input.i32().map_err(|_| BAD_PARCEL)? {
            value @ (0 | 1) => value,
            _ => return Err(BAD_PARCEL),
        }
    } else if call.code == FSTRIM {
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
    // VolumeBase::{create,destroy} and IVoldListener r1. The emulated
    // volume is backed by the pinned directory but remains unmounted.
    fn volume(&mut self, create: bool) -> Result<(), i32> {
        if self.started == create {
            return Ok(());
        }
        let handle = self.listener.ok_or(ILLEGAL_STATE)?;
        let send = |code, values: &[i32]| {
            let mut out = Writer::default();
            out.interface("android.os.IVoldListener")
                .string("emulated;0");
            if code == 5 {
                out.i32(2).string("").string("").i32(0);
            }
            for value in values {
                out.i32(*value);
            }
            self.service
                .notify(handle, code, out.bytes)
                .map_err(|_| ILLEGAL_STATE)
        };
        if create {
            send(5, &[])?;
            send(6, &[0, 0])?;
        } else {
            send(6, &[7, 0])?;
            send(10, &[])?;
        }
        self.started = create;
        refusal::note(format_args!(
            "vold: emulated;0 {}",
            if create {
                "created unmounted"
            } else {
                "removed"
            }
        ));
        Ok(())
    }

    fn dispatch(&mut self, call: &Call<'_>, out: &mut Writer) -> Result<(), i32> {
        let (flags, binder) = request(call)?;
        out.i32(0);
        match call.code {
            SET_LISTENER => {
                let handle = binder.ok_or(BAD_PARCEL)?;
                if self.listener != Some(handle) {
                    self.service
                        .watch(handle, u64::from(handle))
                        .map_err(|_| ILLEGAL_STATE)?;
                    if self.listener.is_some()
                        && let Some(launch) = &mut self.boot.launch
                    {
                        launch.revoke();
                    }
                    if let Some(old) = self.listener.replace(handle)
                        && self.service.forget(old, u64::from(old), false).is_err()
                    {
                        self.failed = true;
                        return Err(ILLEGAL_STATE);
                    }
                }
                refusal::note(format_args!("vold: listener {handle}"));
            }
            // This call is serialized behind every operation on volume and
            // CE state by the single Binder receive loop (watchdog barrier).
            MONITOR => refusal::note(format_args!("vold: monitor")),
            // VolumeManager::reset clears users, preserving CE and keyguard.
            // A prepared application loses its lease permanently. Replaying
            // the user's storage state cannot reauthorize the retired APK.
            RESET if self.listener.is_some() && self.boot.block_mounts == 0 => {
                if let Some(launch) = &mut self.boot.launch {
                    if self.boot.media.is_some() && matches!(launch, LaunchStorage::Prepared(_)) {
                        *launch = LaunchStorage::Restoring;
                        refusal::note(format_args!(
                            "vold: application storage retired before replay"
                        ));
                    } else {
                        launch.reset()?;
                    }
                }
                self.volume(false)?;
                self.user_zero_serial = None;
                refusal::note(format_args!("vold: reset user inventory, no volumes"));
            }
            USER_STARTED => {
                let directory = self.boot.media.as_ref().ok_or(UNSUPPORTED)?;
                if self.user_zero_serial != Some(0)
                    || !matches!(
                        self.boot.launch,
                        Some(LaunchStorage::Prepared(_) | LaunchStorage::Restoring)
                    )
                    || directory.metadata().map_err(|_| ILLEGAL_STATE)?.nlink() == 0
                {
                    return Err(ILLEGAL_STATE);
                }
                self.volume(true)?;
                refusal::note(format_args!("vold: started user 0"));
            }
            USER_ADDED => {
                self.user_zero_serial = Some(flags);
                refusal::note(format_args!("vold: added user 0 serial={flags}"));
            }
            KEYGUARD_CHANGED => {
                // No pending disks can be created by this endpoint.
                self.secure_keyguard = flags != 0;
                if self.started && matches!(self.boot.launch, Some(LaunchStorage::Restoring)) {
                    refusal::note(format_args!("vold: restored user 0 after keyguard replay"));
                }
                refusal::note(format_args!(
                    "vold: secure keyguard showing={}",
                    self.secure_keyguard
                ));
            }
            // Android 15 r1 FsCrypt.cpp:735 returns before reading the
            // secret when IsFbeEnabled() is false. Admission rejects an
            // Android crypto property, fstab, key store or block mounts.
            SET_CE_STORAGE_PROTECTION
                if self.boot.ce_policies.is_empty() && self.boot.block_mounts == 0 =>
            {
                refusal::note(format_args!(
                    "vold: setCeStorageProtection user 0, Android FBE absent"
                ));
            }
            PREPARE_USER_STORAGE if self.boot.prepared_ce => {
                if let Some(launch) = &mut self.boot.launch {
                    launch.prepare(self.user_zero_serial)?;
                }
                refusal::note(format_args!(
                    "vold: prepareUserStorage internal CE user 0, layout verified"
                ));
            }
            GET_UNLOCKED_USERS => {
                out.i32(self.boot.ce_policies.len() as i32);
                for user in &self.boot.ce_policies {
                    out.i32(*user);
                }
                refusal::note(format_args!(
                    "vold: unlocked CE policies {}",
                    self.boot.ce_policies.len()
                ));
            }
            // Checkpoint.cpp cp_commitChanges returns Status::ok before
            // touching BootControl or metadata when !isCheckpointing.
            // Admission rejects active checkpoints and this profile has no
            // operation that can start one. The service loop serializes calls.
            COMMIT_CHANGES if !self.boot.checkpoint && self.boot.block_mounts == 0 => {
                refusal::note(format_args!(
                    "vold: commitChanges without active checkpoint"
                ));
            }
            NEEDS_CHECKPOINT => {
                out.i32(i32::from(self.boot.checkpoint));
                refusal::note(format_args!(
                    "vold: needsCheckpoint {}",
                    self.boot.checkpoint
                ));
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
                refusal::note(format_args!("vold: fstrim finished without block targets"));
            }
            _ => return Err(UNSUPPORTED),
        }
        Ok(())
    }
}

impl Service for Vold<'_> {
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        let mut reply = Writer::default();
        match call.code {
            PING => {}
            INTERFACE => {
                reply.string(DESCRIPTOR);
            }
            _ => {
                if let Err(exception) = self.dispatch(call, &mut reply) {
                    refusal::reject(
                        &mut reply,
                        "IVold",
                        exception,
                        format_args!("vold: rejected code={} exception={exception}", call.code),
                    );
                }
            }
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
            self.started = false;
            self.listener = None;
            if let Some(launch) = &mut self.boot.launch {
                launch.revoke();
            }
            self.failed = self.service.forget(handle, cookie, true).is_err();
            refusal::note(format_args!("vold: listener died"));
        }
    }
}
