//! Revocable shared writable mappings of SQLite WAL indexes: the
//! SystemServer recovery database, and an app's own `*-shm` sidecars.
//! The descriptor table serializes admission with both ways to truncate.
//! Descriptor closure retires POSIX locks, but not an existing VMA.
use super::*;
use crate::platforms::memory::file::WriterLease;
use crate::subsystems::linux::memory::{IndexPin, MappingSource, RECOVERY_INDEX_BYTES};
use std::sync::Weak;

const PATH: &[u8] = b"/data/system/recoverablekeystore.db-shm";
const LABEL: &str = "u:object_r:system_data_file:s0";
const EBUSY: i64 = -16;
// An app index may grow to 64 regions (about 260 thousand WAL frames).
const APP_INDEX_BYTES: u64 = 64 * RECOVERY_INDEX_BYTES;

#[derive(Default)]
pub(super) struct Index {
    inode: (u64, u64),
    lease: Option<Arc<WriterLease>>,
    pins: Vec<((u64, u64), Weak<IndexPin>)>,
}

impl Index {
    pub(super) fn allow_resize(&self, file: &File, length: u64) -> Outcome<()> {
        if !self.pins.iter().any(|(_, pin)| pin.strong_count() > 0) {
            return Ok(());
        }
        let key = inode(file)?;
        if self.pins.iter().any(|(pinned, pin)| {
            *pinned == key && pin.upgrade().is_some_and(|pin| length < pin.end)
        }) {
            return Err(EBUSY);
        }
        Ok(())
    }

    fn pin(&mut self, key: (u64, u64), lease: Arc<WriterLease>, end: u64) -> Arc<IndexPin> {
        self.pins.retain(|(_, pin)| pin.strong_count() > 0);
        let pin = Arc::new(IndexPin { _lease: lease, end });
        self.pins.push((key, Arc::downgrade(&pin)));
        pin
    }
}

impl Volume {
    fn index_lease(&self, resource: &FileResource) -> Outcome<Arc<IndexPin>> {
        let entry = self.status(PATH)?;
        let file = &resource.file;
        let metadata = file.metadata().map_err(host)?;
        let key = (metadata.dev(), metadata.ino());
        let id = Identity::of(file).map_err(host)?;
        if std::env::var_os("AETHER_TEST_ACTIVATION_TRACE").is_some() {
            eprintln!(
                "recovery-index: bytes={} links={} mode={:o} owner={} label={} binding={}",
                metadata.len(),
                metadata.nlink(),
                id.mode,
                id.uid == UID && id.gid == UID,
                id.label == LABEL,
                (entry.metadata.dev(), entry.metadata.ino()) == key
                    && resource.observed_inode == Some(key)
            );
        }
        if !metadata.is_file()
            || metadata.nlink() != 1
            || metadata.len() != RECOVERY_INDEX_BYTES
            || entry.metadata.dev() != key.0
            || entry.metadata.ino() != key.1
            || resource.observed_inode != Some(key)
            || id.uid != UID
            || id.gid != UID
            // Android creates the sidecar with umask 077, then reopens it
            // with the database group bits. Both principals must be system.
            || !matches!(id.mode, 0o600 | 0o660)
            || metadata.mode() & 0o077 != 0
            || metadata.uid() != self.root.metadata().map_err(host)?.uid()
            || id.label != LABEL
        {
            return Err(EACCES);
        }
        self.require(LABEL, FILE, READ | WRITE | OPEN | MAP | GETATTR | LOCK)?;
        let mut state = self.recovery.borrow_mut();
        let lease = state.lease.as_ref().ok_or(EACCES)?;
        if Arc::strong_count(lease) > 1 && key != state.inode {
            return Err(EBUSY);
        }
        let lease = Arc::clone(lease);
        state.inode = key;
        Ok(state.pin(key, lease, RECOVERY_INDEX_BYTES))
    }

    /// An app's own WAL index, under its private directories only. The
    /// writer lease on its credential directory is taken on first use.
    fn app_index(&self, path: &[u8], resource: &FileResource) -> Outcome<Arc<IndexPin>> {
        let scope = self.scope.as_ref().ok_or(EACCES)?;
        let name = path.rsplit(|b| *b == b'/').next().unwrap_or_default();
        if self.apk_reader
            || name.len() <= 4
            || !name.ends_with(b"-shm")
            || !scope
                .iter()
                .any(|(prefix, _)| scoped(path, prefix).is_some())
        {
            return Err(EACCES);
        }
        let entry = self.status(path)?;
        let file = &resource.file;
        let metadata = file.metadata().map_err(host)?;
        let key = (metadata.dev(), metadata.ino());
        let id = Identity::of(file).map_err(host)?;
        let uid = self.credentials.uid;
        let end = metadata.len() / RECOVERY_INDEX_BYTES * RECOVERY_INDEX_BYTES;
        if !metadata.is_file()
            || metadata.nlink() != 1
            || end == 0
            || metadata.len() > APP_INDEX_BYTES
            || (entry.metadata.dev(), entry.metadata.ino()) != key
            || resource.observed_inode != Some(key)
            || (id.uid, id.gid) != (uid, uid)
            || !matches!(id.mode, 0o600 | 0o660)
            || metadata.mode() & 0o077 != 0
            || metadata.uid() != self.root.metadata().map_err(host)?.uid()
            || id.label != format!("u:object_r:app_data_file:{}", self.credentials.level)
        {
            return Err(EACCES);
        }
        self.require(&id.label, FILE, READ | WRITE | OPEN | MAP | GETATTR | LOCK)?;
        let mut state = self.recovery.borrow_mut();
        let lease = match &state.lease {
            Some(lease) => Arc::clone(lease),
            None => {
                let lease = Arc::new(WriterLease::acquire(&self.root).map_err(|_| EBUSY)?);
                state.lease = Some(Arc::clone(&lease));
                lease
            }
        };
        Ok(state.pin(key, lease, end))
    }
}

impl Descriptors {
    #[cfg(feature = "recovery-fault")]
    pub(super) fn interrupt_recovery_frame(&self, fd: i32, offset: Option<u64>) {
        let Some(at) = offset else { return };
        if self.opened[&fd].name != b"/data/system/recoverablekeystore.db-wal"
            || !self
                .volume
                .as_ref()
                .is_some_and(|v| v.recovery.borrow().lease.is_some())
            || std::env::var_os("AETHER_TEST_RECOVERY_FAULT").as_deref()
                != Some(std::ffi::OsStr::new("1"))
        {
            return;
        }
        eprintln!("recovery-index: interrupt after frame header offset={at}");
        // SAFETY: Darwin _exit takes only an integer, terminates every thread in
        // this disposable worker and deliberately skips SQLite and Rust cleanup.
        unsafe { libc::_exit(43) }
    }

    pub(in crate::subsystems::linux) fn grant_recovery_index(&mut self) -> io::Result<()> {
        let volume = self.volume.as_mut().ok_or(io::ErrorKind::NotFound)?;
        if volume.apk_reader || volume.scope.is_some() || volume.recovery.get_mut().lease.is_some()
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        // Only grant_volume can install a non-artd volume outside unit tests.
        // No second writer generation, even if the first FD table is gone.
        volume.recovery.get_mut().lease = Some(Arc::new(WriterLease::acquire(&volume.root)?));
        Ok(())
    }

    pub(in crate::subsystems::linux::descriptors) fn recovery_mapping(
        &self,
        number: i32,
    ) -> Option<MappingSource> {
        let descriptor = self.opened.get(&number)?;
        if descriptor.name == PATH && std::env::var_os("AETHER_TEST_ACTIVATION_TRACE").is_some() {
            eprintln!(
                "recovery-index: descriptor flags={:x} granted={}",
                descriptor.status_flags,
                self.volume
                    .as_ref()
                    .is_some_and(|v| v.recovery.borrow().lease.is_some())
            );
        }
        if descriptor.status_flags & (3 | O_APPEND | O_PATH) != 2 {
            return None;
        }
        let volume = self.volume.as_ref()?;
        let app = volume.scope.is_some();
        if !app && (descriptor.name != PATH || volume.recovery.borrow().lease.is_none()) {
            return None;
        }
        let resource = self.volume_file(number, true)?.ok()?;
        let pin = if app {
            volume.app_index(&descriptor.name, resource)
        } else {
            volume.index_lease(resource)
        }
        .inspect_err(|errno| {
            if std::env::var_os("AETHER_TEST_ACTIVATION_TRACE").is_some() {
                eprintln!("recovery-index: rejected errno={errno}");
            }
        })
        .ok()?;
        Some(MappingSource::RecoveryIndex {
            key: resource.observed_inode?,
            file: Arc::clone(&resource.file),
            pin,
            name: Arc::from(descriptor.name.as_slice()),
        })
    }

    pub(in crate::subsystems::linux::descriptors) fn release_recovery_locks(
        &self,
        descriptor: &Descriptor,
    ) {
        if descriptor.name != PATH || descriptor.status_flags & O_PATH != 0 {
            return;
        }
        let Content::File(resource) = &descriptor.content else {
            return;
        };
        if !resource.in_volume()
            || !self
                .volume
                .as_ref()
                .is_some_and(|v| v.recovery.borrow().lease.is_some())
        {
            return;
        }
        // F_SETLK locks belong to the process, so closing *any* guest
        // descriptor for the inode must release them, even when mapped.
        let _ = RecordLock {
            kind: LockKind::None,
            whence: 0,
            start: 0,
            length: 0,
            pid: 0,
        }
        .set(&resource.file);
    }
}
