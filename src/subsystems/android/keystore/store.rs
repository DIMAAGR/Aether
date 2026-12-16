//! One supervisor-locked environment. Only opaque records enter this directory.
use super::import::Import;
use crate::platforms::{key_wrapping as crypto, private_files as files, process};
use std::{
    fs::File,
    io::{self, ErrorKind},
    os::unix::fs::MetadataExt,
    time::{SystemTime, UNIX_EPOCH},
};

const OWNER: &[u8] = b"owner";
const USER_KEYS: &[u8] = b"user-0";
const HEADER: usize = 16;
const LENGTH: usize = HEADER + size_of::<crypto::Envelope>();

pub(super) struct Store {
    directory: File,
    identity: [u8; 16],
    owner: Vec<u8>,
    owner_inode: u64,
    revoked: bool,
    user: Option<crypto::UserKeys>,
    pub(super) issued: Option<(u32, i64, String)>,
    pub(super) operation: Option<super::operation::Operation>,
    pub(super) next_operation: u64,
}

impl Store {
    pub fn open(directory: File, identity: [u8; 16], provision: bool) -> io::Result<Self> {
        let meta = directory.metadata()?;
        // SAFETY: geteuid takes no arguments and borrows no memory.
        let uid = unsafe { libc::geteuid() };
        if !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o7777 != 0o700 {
            return Err(ErrorKind::PermissionDenied.into());
        }
        if provision {
            if !files::entries(&directory)?.is_empty() {
                return Err(ErrorKind::AlreadyExists.into());
            }
            let mut bytes = identity.to_vec();
            bytes.extend(crypto::create()?);
            files::publish(&directory, OWNER, &bytes, false)?;
        }
        let (bytes, owner_inode) = files::read_object(&directory, OWNER, 16 + crypto::MAX_OWNER)?;
        let owner = bytes
            .strip_prefix(identity.as_slice())
            .filter(|o| !o.is_empty())
            .ok_or(ErrorKind::InvalidData)?
            .to_vec();
        let store = Self {
            directory,
            identity,
            owner,
            owner_inode,
            revoked: false,
            user: None,
            issued: None,
            operation: None,
            next_operation: 4,
        };
        // The supervisor owns the environment lock. An interrupted publish
        // leaves an uncommitted sibling, never a recovery candidate. Validate
        // the entire directory before retiring any of those private files.
        let mut abandoned = Vec::new();
        for (name, _) in files::entries(&store.directory)? {
            if let Some(suffix) = name.strip_prefix(b"stage-") {
                if suffix.len() != 32
                    || !suffix
                        .iter()
                        .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
                {
                    return Err(ErrorKind::InvalidData.into());
                }
                let limit = LENGTH
                    .max(size_of::<crypto::UserRecord>())
                    .max(16 + crypto::MAX_OWNER);
                files::read_object(&store.directory, &name, limit)?;
                abandoned.push(name);
                continue;
            }
            if name == OWNER {
                continue;
            }
            if name == USER_KEYS {
                store.user_record()?;
                continue;
            }
            let alias = std::str::from_utf8(&name).map_err(|_| ErrorKind::InvalidData)?;
            super::import::validate_alias(alias)?;
            store.read(alias)?;
        }
        if !abandoned.is_empty() {
            for name in abandoned {
                files::remove(&store.directory, &name)?;
            }
            store.directory.sync_all()?;
        }
        Ok(store)
    }

    // The supervisor serializes writes under the environment lock. Check the
    // pinned owner at each authenticated Binder boundary, including finish.
    // Once retired, even restoring the original file requires a new service.
    pub(super) fn require_owner(&mut self) -> Result<(), i32> {
        if !self.revoked
            && files::read_object(&self.directory, OWNER, 16 + crypto::MAX_OWNER).is_ok_and(
                |(record, inode)| {
                    inode == self.owner_inode
                        && record.strip_prefix(self.identity.as_slice())
                            == Some(self.owner.as_slice())
                },
            )
        {
            return Ok(());
        }
        self.revoked = true;
        self.issued = None;
        self.operation = None;
        self.user = None;
        Err(super::PERMISSION_DENIED)
    }

    fn user_record(&self) -> io::Result<crypto::UserRecord> {
        let (bytes, _) =
            files::read_object(&self.directory, USER_KEYS, size_of::<crypto::UserRecord>())?;
        bytes.try_into().map_err(|_| ErrorKind::InvalidData.into())
    }

    pub fn initialize_user(&mut self, password: &[u8], allow_existing: bool) -> io::Result<()> {
        let (mut record, create) = match self.user_record() {
            Ok(bytes) if allow_existing => (bytes, false),
            Ok(_) => return Err(ErrorKind::AlreadyExists.into()),
            Err(e) if e.kind() == ErrorKind::NotFound && self.user.is_none() => ([0; 174], true),
            Err(e) => return Err(e),
        };
        let binding = [
            b"Aether/superkeys/v1/user-0/".as_slice(),
            &self.identity,
            &self.owner,
        ]
        .concat();
        let keys = crypto::UserKeys::acquire(password, &binding, &mut record, create)?;
        if create {
            files::publish(&self.directory, USER_KEYS, &record, false)?;
        }
        self.user = Some(keys);
        Ok(())
    }

    fn binding(&self, alias: &str, header: &[u8]) -> Vec<u8> {
        [
            b"LockSettings/v1/SELINUX/103/1000/AES256-GCM96/decrypt/noauth/critical/".as_slice(),
            &self.identity,
            header,
            alias.as_bytes(),
        ]
        .concat()
    }

    pub fn read(&self, alias: &str) -> io::Result<(i64, i64)> {
        let (data, _) = files::read_object(&self.directory, alias.as_bytes(), LENGTH)?;
        if data.len() != LENGTH {
            return Err(ErrorKind::InvalidData.into());
        }
        let (header, sealed) = data.split_at(HEADER);
        crypto::verify(
            &self.owner,
            &self.binding(alias, header),
            sealed.try_into().unwrap(),
        )?;
        Ok((
            i64::from_le_bytes(header[..8].try_into().unwrap()),
            i64::from_le_bytes(header[8..].try_into().unwrap()),
        ))
    }

    pub(super) fn open_message(
        &self,
        alias: &str,
        id: i64,
        combined: &[u8],
        out: &mut [u8],
    ) -> io::Result<()> {
        let (data, _) = files::read_object(&self.directory, alias.as_bytes(), LENGTH)?;
        if data.len() != LENGTH || data[..8] != id.to_le_bytes() {
            return Err(ErrorKind::InvalidData.into());
        }
        let (header, sealed) = data.split_at(HEADER);
        crypto::open_message(
            &self.owner,
            &self.binding(alias, header),
            sealed.try_into().unwrap(),
            combined,
            out,
        )
    }

    pub fn install(&self, request: &Import<'_>) -> io::Result<(i64, i64)> {
        if request.rollback {
            return Err(ErrorKind::Unsupported.into());
        }
        let alias = &request.alias;
        let replace = match self.read(alias) {
            Ok(_) => true,
            Err(e) if e.kind() == ErrorKind::NotFound => false,
            Err(e) => return Err(e),
        };
        let mut random = [0; 8];
        process::entropy(&mut random)?;
        let id = i64::from_le_bytes(random);
        if matches!(id, -1 | 0) {
            return Err(ErrorKind::InvalidData.into());
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?;
        let ms = i64::try_from(now.as_millis()).map_err(io::Error::other)?;
        let mut bytes = random.to_vec();
        bytes.extend(ms.to_le_bytes());
        let binding = self.binding(alias, &bytes);
        bytes.extend(crypto::seal(&self.owner, &binding, request.material)?);
        files::publish(&self.directory, alias.as_bytes(), &bytes, replace)?;
        Ok((id, ms))
    }

    pub fn delete(&self, alias: &str) -> io::Result<()> {
        self.read(alias)?;
        files::remove(&self.directory, alias.as_bytes())?;
        self.directory.sync_all()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::DirBuilderExt};
    #[test]
    fn sealed_record_reopens_and_rejects_rebinding_or_corruption() {
        let mut random = [0; 16];
        process::entropy(&mut random).unwrap();
        let path =
            std::env::temp_dir().join(format!("aether-keystore-{:x}", u128::from_ne_bytes(random)));
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                fs::remove_dir_all(&self.0).unwrap();
            }
        }
        let _cleanup = Cleanup(path.clone());
        let open = |id, create| Store::open(File::open(&path).unwrap(), id, create);
        assert!(open(random, false).is_err());
        let mut store = open(random, true).unwrap();
        let mut password = [0; 64];
        process::entropy(&mut password).unwrap();
        store.initialize_user(&password, false).unwrap();
        assert!(store.initialize_user(&password, false).is_err());
        let committed = store.user_record().unwrap();
        assert!(store.initialize_user(&[0; 64], true).is_err());
        assert_eq!(store.user_record().unwrap(), committed);
        use super::super::{Call, NODE, PERMISSION_DENIED, SERVICE, Writer};
        let mut request = Writer::default();
        request.interface(SERVICE).i32(1);
        let mut call = Call {
            node: NODE,
            pid: 42,
            uid: 1000,
            security_context: b"u:r:system_server:s0\0",
            code: 1,
            parcel: &request.bytes,
            objects: &[],
        };
        assert_eq!(store.dispatch(&call).unwrap().offsets, vec![4]);
        call.uid = 2000;
        assert_eq!(store.dispatch(&call).err(), Some(PERMISSION_DENIED));
        call.uid = 1000;
        call.security_context = b"u:r:gatekeeperd:s0\0";
        assert_eq!(store.dispatch(&call).err(), Some(PERMISSION_DENIED));
        call.security_context = b"u:r:system_server:s0\0";
        call.pid = 0;
        assert_eq!(store.dispatch(&call).err(), Some(PERMISSION_DENIED));
        call.pid = 42;
        let mut strong = Writer::default();
        strong.interface(SERVICE).i32(2);
        call.parcel = &strong.bytes;
        assert_eq!(store.dispatch(&call).err(), Some(-68));
        let mut key = [0; 32];
        process::entropy(&mut key).unwrap();
        let mut req = Import {
            alias: "synthetic_password_abc".into(),
            material: &key,
            rollback: true,
        };
        assert!(store.install(&req).is_err());
        assert!(!path.join(&req.alias).exists());
        req.rollback = false;
        let first = store.install(&req).unwrap();
        let bytes = fs::read(path.join(&req.alias)).unwrap();
        assert!(!bytes.windows(32).any(|w| w == key));
        drop(store);
        assert!(open(random, true).is_err());
        let mut wrong = random;
        wrong[0] ^= 1;
        assert!(open(wrong, false).is_err());
        // Simulate a partial write and a crash after fsync, before rename.
        let dir = File::open(&path).unwrap();
        let stage = b"stage-0123456789abcdef0123456789abcdef";
        for size in [0, HEADER, bytes.len()] {
            use std::io::Write;
            let mut pending = files::open(&dir, stage, false, true, true).unwrap();
            pending.write_all(&bytes[..size]).unwrap();
            pending.sync_all().unwrap();
            drop(pending);
            assert_eq!(
                open(random, false).unwrap().read(&req.alias).unwrap(),
                first
            );
            assert_eq!(
                files::open(&dir, stage, true, false, false)
                    .unwrap_err()
                    .kind(),
                ErrorKind::NotFound
            );
        }
        let invalid = path.join("stage-foreign");
        fs::write(&invalid, []).unwrap();
        assert!(open(random, false).is_err());
        fs::remove_file(invalid).unwrap();
        let second_path = path.with_extension("independent");
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&second_path)
            .unwrap();
        let _second_cleanup = Cleanup(second_path.clone());
        let other = Store::open(File::open(&second_path).unwrap(), wrong, true).unwrap();
        other.install(&req).unwrap();
        let foreign = fs::read(second_path.join(&req.alias)).unwrap();
        fs::write(second_path.join(&req.alias), &bytes).unwrap();
        assert!(other.read(&req.alias).is_err());
        fs::write(second_path.join(&req.alias), foreign).unwrap();
        assert!(other.read(&req.alias).is_ok());
        let mut store = open(random, false).unwrap();
        store.initialize_user(&password, true).unwrap();
        assert_eq!(store.user_record().unwrap(), committed);
        assert_eq!(store.read(&req.alias).unwrap(), first);
        let second = store.install(&req).unwrap();
        assert_ne!(first.0, second.0);
        let file = path.join(&req.alias);
        let renamed = path.join("synthetic_password_123");
        fs::rename(&file, &renamed).unwrap();
        assert!(open(random, false).is_err());
        fs::rename(&renamed, &file).unwrap();
        let good = fs::read(&file).unwrap();
        for pos in [0, 8, 16, LENGTH - 1] {
            let mut corrupt = good.clone();
            corrupt[pos] ^= 1;
            fs::write(&file, corrupt).unwrap();
            assert!(store.read(&req.alias).is_err());
            assert!(store.install(&req).is_err());
            assert!(store.delete(&req.alias).is_err());
        }
        fs::write(&file, good).unwrap();
        store.delete(&req.alias).unwrap();
        let vector = Import {
            alias: req.alias.clone(),
            material: &[0; 32],
            rollback: false,
        };
        let (id, _) = store.install(&vector).unwrap();
        drop(store);
        let mut store = open(random, false).unwrap();
        super::super::operation::exercise(&mut store, &req.alias, id, || {
            // Replace only the owner of the first disposable environment
            // between two Binder calls. The independent store remains usable.
            let replacement = fs::read(second_path.join("owner")).unwrap();
            std::thread::scope(|scope| {
                scope.spawn(|| files::publish(&dir, OWNER, &replacement, true).unwrap());
            });
        });
        assert!(store.revoked && store.operation.is_none() && store.issued.is_none());
        assert!(other.read(&req.alias).is_ok());
        let mut restored = random.to_vec();
        restored.extend_from_slice(&store.owner);
        files::publish(&dir, OWNER, &restored, true).unwrap();
        assert!(store.require_owner().is_err());
        drop(store);
        let store = open(random, false).unwrap();
        store.delete(&req.alias).unwrap();
        assert_eq!(
            open(random, false)
                .unwrap()
                .read(&req.alias)
                .unwrap_err()
                .kind(),
            ErrorKind::NotFound
        );
    }
}
