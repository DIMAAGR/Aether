//! IVold for the private directory provisioned by installd. Based on Android
//! 15 r1 system/vold/{VoldNativeService,Checkpoint,FsCrypt,IdleMaint}.cpp.
//! Copyright (C) The Android Open Source Project, Apache License 2.0.
use super::binder::{
    Domain, FixturePrincipal, Parcel,
    host_service::{Call, HostClient, HostService, Service, Stability},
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
    prepared_ce: bool,
    launch: Option<LaunchStorage>,
    media: Option<File>,
    checkpoint: bool,
    block_mounts: usize,
    ce_policies: Vec<i32>,
}

impl DirectoryBoot {
    /// Dedicated media/0, pinned after installd verifies this environment.
    /// No mount, FUSE grant or external storage path is exported.
    pub fn with_media_directory(mut self, directory: File) -> io::Result<Self> {
        let meta = directory.metadata()?;
        if !self.prepared_ce
            || self.launch.is_none()
            || !meta.is_dir()
            || meta.nlink() == 0
            || meta.mode() & 0o7777 != 0o700
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.media = Some(directory);
        Ok(self)
    }

    /// Supervisor inventory after installd verified the preprovisioned
    /// layout under the environment lock. No filesystem authority in vold.
    pub fn with_prepared_ce(mut self) -> Self {
        self.prepared_ce = true;
        self
    }

    /// A fresh, single-consumer channel per supervised application session.
    /// This attests only to the local layout, never user authentication.
    pub fn with_launch_storage(mut self, channel: UnixStream) -> Self {
        self.launch = Some(LaunchStorage::Pending(channel));
        self
    }

    /// Signal registration before the one-shot CE preparation. No media grant.
    pub fn with_internal_storage(mut self, channel: UnixStream) -> io::Result<Self> {
        if !self.prepared_ce || self.launch.is_some() || self.media.is_some() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.launch = Some(LaunchStorage::Registering(channel));
        Ok(self)
    }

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
            prepared_ce: false,
            launch: None,
            media: None,
            checkpoint,
            block_mounts,
            ce_policies,
        })
    }
}

// The synchronous Binder receiver serializes all transitions. A second
// reset cannot reuse a prior admission. EOF revokes the consumer even if
// the service crashes. No path, identity or secret travels on this channel.
enum LaunchStorage {
    Registering(UnixStream),
    Pending(UnixStream),
    Reset(UnixStream),
    Prepared(UnixStream),
    Restoring,
    Revoked,
}

impl LaunchStorage {
    fn registered(&mut self) -> io::Result<()> {
        *self = match std::mem::replace(self, Self::Revoked) {
            Self::Registering(mut channel) => {
                channel.write_all(b"V")?;
                Self::Pending(channel)
            }
            other => other,
        };
        Ok(())
    }

    fn reset(&mut self) -> Result<(), i32> {
        match std::mem::replace(self, Self::Revoked) {
            Self::Pending(channel) => {
                *self = Self::Reset(channel);
                Ok(())
            }
            _ => Err(ILLEGAL_STATE),
        }
    }

    fn prepare(&mut self, serial: Option<i32>) -> Result<(), i32> {
        match std::mem::replace(self, Self::Revoked) {
            Self::Reset(mut channel) if serial == Some(0) => {
                channel.write_all(&[1]).map_err(|_| ILLEGAL_STATE)?;
                *self = Self::Prepared(channel);
                Ok(())
            }
            _ => Err(ILLEGAL_STATE),
        }
    }

    fn revoke(&mut self) {
        if let Self::Prepared(channel) = std::mem::replace(self, Self::Revoked) {
            drop(channel);
        }
    }
}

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

    pub(crate) fn prepare(host: &HostService, channel: UnixStream) -> io::Result<Self> {
        Self::acquire(channel, || {
            let service = host.lookup("vold")?;
            for code in OPEN_STORAGE {
                let request = storage_request(code).ok_or(io::ErrorKind::InvalidInput)?;
                host.call_void(&service, code, &request)?;
            }
            Ok(())
        })
    }

    fn acquire(
        mut channel: UnixStream,
        prepare: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<Self> {
        channel.set_read_timeout(Some(std::time::Duration::from_secs(12)))?;
        let mut marker = [0];
        channel.read_exact(&mut marker)?;
        if marker != *b"V" {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        channel.set_nonblocking(true)?;
        let storage = Self(channel);
        storage.check()?;
        prepare()?;
        // The local owner writes before replying to prepareUserStorage.
        (&storage.0).read_exact(&mut marker)?;
        if marker != [1] {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        storage.check()?;
        Ok(storage)
    }

    pub(crate) fn signal(&self) -> std::os::fd::BorrowedFd<'_> {
        std::os::fd::AsFd::as_fd(&self.0)
    }

    pub(crate) fn check(&self) -> io::Result<()> {
        loop {
            match (&self.0).read(&mut [0]) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
                Ok(0) => return Err(io::ErrorKind::NotConnected.into()),
                Ok(_) => {
                    let _ = self.0.shutdown(std::net::Shutdown::Both);
                    return Err(io::ErrorKind::InvalidData.into());
                }
            }
        }
    }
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

fn request(call: &Call<'_>) -> Result<(i32, Option<u32>), i32> {
    if call.pid == 0 || call.uid != 1000 || call.security_context != b"u:r:system_server:s0\0" {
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
        eprintln!(
            "vold: emulated;0 {}",
            if create {
                "created unmounted"
            } else {
                "removed"
            }
        );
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
                eprintln!("vold: listener {handle}");
            }
            // This call is serialized behind every operation on volume and
            // CE state by the single Binder receive loop (watchdog barrier).
            MONITOR => eprintln!("vold: monitor"),
            // VolumeManager::reset clears users, preserving CE and keyguard.
            // A prepared application loses its lease permanently. Replaying
            // the user's storage state cannot reauthorize the retired APK.
            RESET if self.listener.is_some() && self.boot.block_mounts == 0 => {
                if let Some(launch) = &mut self.boot.launch {
                    if self.boot.media.is_some() && matches!(launch, LaunchStorage::Prepared(_)) {
                        *launch = LaunchStorage::Restoring;
                        eprintln!("vold: application storage retired before replay");
                    } else {
                        launch.reset()?;
                    }
                }
                self.volume(false)?;
                self.user_zero_serial = None;
                eprintln!("vold: reset user inventory, no volumes");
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
                eprintln!("vold: started user 0");
            }
            USER_ADDED => {
                self.user_zero_serial = Some(flags);
                eprintln!("vold: added user 0 serial={flags}");
            }
            KEYGUARD_CHANGED => {
                // No pending disks can be created by this endpoint.
                self.secure_keyguard = flags != 0;
                if self.started && matches!(self.boot.launch, Some(LaunchStorage::Restoring)) {
                    eprintln!("vold: restored user 0 after keyguard replay");
                }
                eprintln!("vold: secure keyguard showing={}", self.secure_keyguard);
            }
            // Android 15 r1 FsCrypt.cpp:735 returns before reading the
            // secret when IsFbeEnabled() is false. Admission rejects an
            // Android crypto property, fstab, key store or block mounts.
            SET_CE_STORAGE_PROTECTION
                if self.boot.ce_policies.is_empty() && self.boot.block_mounts == 0 =>
            {
                eprintln!("vold: setCeStorageProtection user 0, Android FBE absent");
            }
            PREPARE_USER_STORAGE if self.boot.prepared_ce => {
                if let Some(launch) = &mut self.boot.launch {
                    launch.prepare(self.user_zero_serial)?;
                }
                eprintln!("vold: prepareUserStorage internal CE user 0, layout verified");
            }
            GET_UNLOCKED_USERS => {
                out.i32(self.boot.ce_policies.len() as i32);
                for user in &self.boot.ce_policies {
                    out.i32(*user);
                }
                eprintln!("vold: unlocked CE policies {}", self.boot.ce_policies.len());
            }
            // Checkpoint.cpp cp_commitChanges returns Status::ok before
            // touching BootControl or metadata when !isCheckpointing.
            // Admission rejects active checkpoints and this profile has no
            // operation that can start one. The service loop serializes calls.
            COMMIT_CHANGES if !self.boot.checkpoint && self.boot.block_mounts == 0 => {
                eprintln!("vold: commitChanges without active checkpoint");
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
        Ok(())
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
            _ => {
                if let Err(exception) = self.dispatch(call, &mut reply) {
                    // Discard the success header and any partial output before
                    // serializing the exception in the same allocation.
                    reply.bytes.clear();
                    eprintln!("vold: rejected code={} exception={exception}", call.code);
                    reply.i32(exception).string("IVold").i32(0);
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
            eprintln!("vold: listener died");
        }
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
