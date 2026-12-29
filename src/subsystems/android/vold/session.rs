//! A launch borrows one prepared CE lifetime. Reset and EOF revoke the grant.
use super::*;

// cp_needsCheckpoint evaluates these once per boot. Only an unsuccessful
// current slot or marker contents other than the exact byte '0' start a
// checkpoint in a fresh environment. A read failure is not proof of absence.
pub(super) fn needs_checkpoint(slot_successful: Option<bool>, marker: Option<&[u8]>) -> bool {
    slot_successful == Some(false) || marker.is_some_and(|value| value != b"0")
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
pub(super) enum LaunchStorage {
    Registering(UnixStream),
    Pending(UnixStream),
    Reset(UnixStream),
    Prepared(UnixStream),
    Restoring,
    Revoked,
}

impl LaunchStorage {
    pub(super) fn registered(&mut self) -> io::Result<()> {
        *self = match std::mem::replace(self, Self::Revoked) {
            Self::Registering(mut channel) => {
                channel.write_all(b"V")?;
                Self::Pending(channel)
            }
            other => other,
        };
        Ok(())
    }

    pub(super) fn reset(&mut self) -> Result<(), i32> {
        match std::mem::replace(self, Self::Revoked) {
            Self::Pending(channel) => {
                *self = Self::Reset(channel);
                Ok(())
            }
            _ => Err(ILLEGAL_STATE),
        }
    }

    pub(super) fn prepare(&mut self, serial: Option<i32>) -> Result<(), i32> {
        match std::mem::replace(self, Self::Revoked) {
            Self::Reset(mut channel) if serial == Some(0) => {
                channel.write_all(&[1]).map_err(|_| ILLEGAL_STATE)?;
                *self = Self::Prepared(channel);
                Ok(())
            }
            _ => Err(ILLEGAL_STATE),
        }
    }

    pub(super) fn revoke(&mut self) {
        if let Self::Prepared(channel) = std::mem::replace(self, Self::Revoked) {
            drop(channel);
        }
    }
}

impl InternalStorage {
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

    pub(super) fn acquire(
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
