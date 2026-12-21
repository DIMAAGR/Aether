use super::digest::{Hash, measure};
use crate::platforms::private_files::{publish, read_object};
use crate::platforms::{memory, private_files as native, process};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::File,
    io,
    os::{fd::AsFd, unix::fs::MetadataExt},
};

const MAX_BYTES: usize = 1024 * 1024;
const MAX_ENTRIES: usize = 128;
const MAX_NAME: usize = 1024;
const MAGIC: &[u8; 8] = b"AETVRT01";
const HEAD: &[u8] = b"head";
type Entries = BTreeMap<Vec<u8>, Record>;

#[derive(Clone)]
struct Record {
    object: SealedObject,
    mode: u32,
}

/// Pinned identity of committed bytes, retained by open handles across unlink.
#[derive(Clone, Copy)]
pub(in crate::subsystems::linux) struct SealedObject {
    measurement: Hash,
    inode: u64,
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn valid_name(name: &[u8]) -> bool {
    name.len() <= MAX_NAME
        && name.first() == Some(&b'/')
        && name[1..]
            .split(|&b| b == b'/')
            .all(|p| !matches!(p, b"" | b"." | b"..") && !p.contains(&0))
}

fn hex(bytes: &[u8]) -> Vec<u8> {
    const HEX: &[u8] = b"0123456789abcdef";
    bytes
        .iter()
        .flat_map(|b| [HEX[(b >> 4) as usize], HEX[(b & 15) as usize]])
        .collect()
}

fn object_name(prefix: &[u8], hash: &Hash) -> Vec<u8> {
    [prefix, &hex(hash)].concat()
}

fn encode(identity: &[u8; 16], generation: u64, entries: &Entries) -> Vec<u8> {
    let mut bytes = MAGIC.to_vec();
    bytes.extend(identity);
    bytes.extend(generation.to_le_bytes());
    for (name, record) in entries {
        bytes.extend((name.len() as u16).to_le_bytes());
        bytes.extend(name);
        bytes.extend(record.object.measurement);
        bytes.extend(record.object.inode.to_le_bytes());
        bytes.extend(record.mode.to_le_bytes());
    }
    bytes
}

fn field<'a>(input: &mut &'a [u8], size: usize) -> io::Result<&'a [u8]> {
    let (bytes, rest) = input.split_at_checked(size).ok_or_else(invalid)?;
    *input = rest;
    Ok(bytes)
}

fn fixed<const N: usize>(input: &mut &[u8]) -> io::Result<[u8; N]> {
    field(input, N)?.try_into().map_err(|_| invalid())
}

fn decode(mut input: &[u8], identity: &[u8; 16], generation: u64) -> io::Result<Entries> {
    if field(&mut input, 8)? != MAGIC
        || field(&mut input, 16)? != identity
        || u64::from_le_bytes(fixed(&mut input)?) != generation
    {
        return Err(invalid());
    }
    let mut entries = Entries::new();
    while !input.is_empty() {
        let len = u16::from_le_bytes(fixed(&mut input)?) as usize;
        let name = field(&mut input, len)?;
        let record = Record {
            object: SealedObject {
                measurement: fixed(&mut input)?,
                inode: u64::from_le_bytes(fixed(&mut input)?),
            },
            mode: u32::from_le_bytes(fixed(&mut input)?),
        };
        if !valid_name(name)
            || record.mode & !0o777 != 0
            || entries.len() >= MAX_ENTRIES
            || entries.insert(name.to_vec(), record).is_some()
        {
            return Err(invalid());
        }
    }
    Ok(entries)
}

/// Environment-scoped authority. Both directories must be exclusively owned by the
/// compositor and omitted from every guest export. The caller retains the returned
/// identity outside guest storage for subsequent sessions.
pub struct IntegrityEnvironment {
    anchor: File,
    objects: File,
    identity: [u8; 16],
    generation: u64,
    entries: Entries,
    usable: bool,
}

impl IntegrityEnvironment {
    fn acquire(anchor: File, objects: File, identity: [u8; 16]) -> io::Result<Self> {
        let a = anchor.metadata()?;
        let o = objects.metadata()?;
        // SAFETY: geteuid has no arguments or ownership requirements.
        let uid = unsafe { libc::geteuid() };
        if [&a, &o]
            .iter()
            .any(|m| !m.is_dir() || m.uid() != uid || m.mode() & 0o7777 != 0o700)
            || (a.dev(), a.ino()) == (o.dev(), o.ino())
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        memory::file::lock_exclusive(anchor.as_fd())?;
        memory::file::lock_exclusive(objects.as_fd())?;
        Ok(Self {
            anchor,
            objects,
            identity,
            generation: 0,
            entries: Entries::new(),
            usable: true,
        })
    }

    fn vacant(anchor: File, objects: File) -> io::Result<Self> {
        let mut identity = [0; 16];
        process::entropy(&mut identity)?;
        let store = Self::acquire(anchor, objects, identity)?;
        match native::open(&store.anchor, HEAD, true, false, false) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
            Ok(_) => return Err(io::ErrorKind::AlreadyExists.into()),
        }
        Ok(store)
    }

    /// Explicit creation cannot overwrite the head of an existing environment.
    pub fn create(anchor: File, objects: File) -> io::Result<Self> {
        let mut store = Self::vacant(anchor, objects)?;
        store.commit(Entries::new())?;
        Ok(store)
    }

    /// Initialize an unpublished volume in one generation. The namespace
    /// owner supplies each primary and reserve name. Never adopt orphaned data.
    #[cfg(feature = "keystore")]
    pub(crate) fn create_replicas(
        anchor: File,
        objects: File,
        pairs: &[(&[u8], &[u8], &[u8])],
        mode: u32,
    ) -> io::Result<Self> {
        if pairs.is_empty() || pairs.len() > MAX_ENTRIES / 2 || mode & !0o777 != 0 {
            return Err(invalid());
        }
        let mut names = std::collections::BTreeSet::new();
        for &(a, b, data) in pairs {
            if data.len() > MAX_BYTES
                || [a, b]
                    .into_iter()
                    .any(|key| !valid_name(key) || !names.insert(key))
            {
                return Err(invalid());
            }
        }
        let mut store = Self::vacant(anchor, objects)?;
        if !native::entries(&store.anchor)?.is_empty()
            || !native::entries(&store.objects)?.is_empty()
        {
            return Err(io::ErrorKind::DirectoryNotEmpty.into());
        }
        let mut entries = Entries::new();
        for &(a, b, data) in pairs {
            let object = store.seal(data)?;
            for key in [a, b] {
                entries.insert(key.to_vec(), Record { object, mode });
            }
        }
        store.commit(entries)?;
        Ok(store)
    }

    pub fn identity(&self) -> [u8; 16] {
        self.identity
    }

    /// Admit the environment only after checking all reachable records.
    pub fn open(anchor: File, objects: File, identity: [u8; 16]) -> io::Result<Self> {
        let mut store = Self::acquire(anchor, objects, identity)?;
        let (head, _) = read_object(&store.anchor, HEAD, 80)?;
        let mut head = head.as_slice();
        let meta = store.objects.metadata()?;
        // The recorded device number is not compared: APFS assigns it at
        // mount time, and a restart can change it (AET-171). The objects must
        // share the anchor's file system, and their inode still binds them.
        if field(&mut head, 8)? != MAGIC || field(&mut head, 16)? != identity {
            return Err(invalid());
        }
        let _device: [u8; 8] = fixed(&mut head)?;
        if meta.dev() != store.anchor.metadata()?.dev()
            || u64::from_le_bytes(fixed(&mut head)?) != meta.ino()
        {
            return Err(invalid());
        }
        store.generation = u64::from_le_bytes(fixed(&mut head)?);
        let hash: Hash = fixed(&mut head)?;
        if !head.is_empty() || store.generation == 0 {
            return Err(invalid());
        }
        let (manifest, _) = read_object(
            &store.objects,
            &object_name(b"m-", &hash),
            32 + MAX_ENTRIES * (46 + MAX_NAME),
        )?;
        if Hash::from(Sha256::digest(&manifest)) != hash {
            return Err(invalid());
        }
        store.entries = decode(&manifest, &identity, store.generation)?;
        for record in store.entries.values() {
            store.verified(record.object)?;
        }
        Ok(store)
    }

    fn commit(&mut self, entries: Entries) -> io::Result<()> {
        self.check()?;
        let generation = self.generation.checked_add(1).ok_or_else(invalid)?;
        let bytes = encode(&self.identity, generation, &entries);
        let hash = Sha256::digest(&bytes).into();
        self.install_object(&object_name(b"m-", &hash), &bytes)?;
        let mut head = MAGIC.to_vec();
        head.extend(self.identity);
        let object_meta = self.objects.metadata()?;
        head.extend(object_meta.dev().to_le_bytes());
        head.extend(object_meta.ino().to_le_bytes());
        head.extend(generation.to_le_bytes());
        head.extend(hash);
        // An error after rename can leave either complete generation on disk.
        // The owner must reopen it before performing any further operation.
        self.usable = false;
        publish(&self.anchor, HEAD, &head, self.generation != 0)?;
        self.entries = entries;
        self.generation = generation;
        self.usable = true;
        Ok(())
    }

    fn install_object(&self, name: &[u8], data: &[u8]) -> io::Result<u64> {
        match publish(&self.objects, name, data, false) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                let (existing, ino) = read_object(&self.objects, name, data.len())?;
                if existing != data {
                    return Err(invalid());
                }
                self.objects.sync_all()?;
                Ok(ino)
            }
            other => other,
        }
    }

    fn check(&self) -> io::Result<()> {
        if self.usable { Ok(()) } else { Err(invalid()) }
    }

    pub(in crate::subsystems::linux) fn verified(
        &self,
        object: SealedObject,
    ) -> io::Result<Vec<u8>> {
        self.check()?;
        let (data, inode) = read_object(
            &self.objects,
            &object_name(b"b-", &object.measurement),
            MAX_BYTES,
        )?;
        if inode != object.inode || measure(&data) != object.measurement {
            return Err(invalid());
        }
        Ok(data)
    }

    fn seal(&self, data: &[u8]) -> io::Result<SealedObject> {
        if data.len() > MAX_BYTES {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let measurement = measure(data);
        let inode = self.install_object(&object_name(b"b-", &measurement), data)?;
        Ok(SealedObject { measurement, inode })
    }

    /// Host-only replacement after the caller has checked write/namespace authority.
    pub fn replace(&mut self, name: &[u8], data: &[u8], mode: u32) -> io::Result<[u8; 32]> {
        self.replace_and_retire(name, data, mode, None)
            .map(|object| object.measurement)
    }

    /// Publish the replacement and retire its recovery name in one generation.
    pub(in crate::subsystems::linux) fn replace_and_retire(
        &mut self,
        name: &[u8],
        data: &[u8],
        mode: u32,
        retire: Option<&[u8]>,
    ) -> io::Result<SealedObject> {
        self.check()?;
        if !valid_name(name)
            || retire.is_some_and(|old| !valid_name(old) || old == name)
            || mode & !0o777 != 0
            || (self.entries.len() >= MAX_ENTRIES && !self.entries.contains_key(name))
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let object = self.seal(data)?;
        let mut entries = self.entries.clone();
        if let Some(old) = retire {
            entries.remove(old);
        }
        entries.insert(name.to_vec(), Record { object, mode });
        self.commit(entries)?;
        Ok(object)
    }

    pub(in crate::subsystems::linux) fn change_name(
        &mut self,
        old: &[u8],
        new: Option<&[u8]>,
    ) -> io::Result<()> {
        self.check()?;
        if !valid_name(old) || new.is_some_and(|n| !valid_name(n)) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if new == Some(old) {
            return Ok(());
        }
        let mut entries = self.entries.clone();
        let record = entries.remove(old);
        match (record, new) {
            (Some(r), Some(n)) => {
                entries.insert(n.to_vec(), r);
            }
            (Some(_), None) => (),
            (None, Some(n)) if entries.remove(n).is_some() => (),
            _ => return Ok(()),
        }
        self.commit(entries)
    }

    pub(in crate::subsystems::linux) fn records(
        &self,
    ) -> impl Iterator<Item = (&[u8], SealedObject, u32)> {
        self.entries
            .iter()
            .map(|(name, record)| (name.as_slice(), record.object, record.mode))
    }

    /// Require the same committed object under both names. An in-flight
    /// recovery copy prevents reuse even if the bytes happen to be equal.
    #[cfg(feature = "keystore")]
    pub(crate) fn check_replicas(
        &self,
        name: &[u8],
        reserve: &[u8],
        backup: &[u8],
        mode: u32,
    ) -> io::Result<()> {
        let first = self.entries.get(name).ok_or_else(invalid)?;
        let other = self.entries.get(reserve).ok_or_else(invalid)?;
        if first.mode != mode
            || other.mode != mode
            || first.object.inode != other.object.inode
            || first.object.measurement != other.object.measurement
            || self.entries.contains_key(backup)
        {
            return Err(invalid());
        }
        Ok(())
    }

    /// Replace an existing, consistent pair in one generation. The owner
    /// must hold the volume lease and authorize the namespace. Never create
    /// a missing replica or disturb an in-flight recovery.
    #[cfg(feature = "keystore")]
    pub(crate) fn replace_replicas(
        &mut self,
        name: &[u8],
        reserve: &[u8],
        backup: &[u8],
        mode: u32,
        data: &[u8],
    ) -> io::Result<()> {
        self.check()?;
        if name == reserve || !valid_name(backup) {
            return Err(invalid());
        }
        self.check_replicas(name, reserve, backup, mode)?;
        let object = self.seal(data)?;
        let mut entries = self.entries.clone();
        for key in [name, reserve] {
            entries.get_mut(key).ok_or_else(invalid)?.object = object;
        }
        self.commit(entries)
    }

    /// Returns only bytes that were verified in the same buffer.
    pub fn read(&self, name: &[u8]) -> io::Result<Vec<u8>> {
        let record = self.entries.get(name).ok_or(io::ErrorKind::NotFound)?;
        self.verified(record.object)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::DirBuilderExt, path::PathBuf};

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let mut random = [0; 16];
            process::entropy(&mut random).unwrap();
            let root = std::env::temp_dir().join(String::from_utf8(hex(&random)).unwrap());
            for dir in [&root, &root.join("anchor"), &root.join("objects")] {
                fs::DirBuilder::new().mode(0o700).create(dir).unwrap();
            }
            Self(root)
        }
        fn dir(&self, name: &str) -> File {
            File::open(self.0.join(name)).unwrap()
        }
        fn create(&self) -> io::Result<IntegrityEnvironment> {
            IntegrityEnvironment::create(self.dir("anchor"), self.dir("objects"))
        }
        fn open(&self, id: [u8; 16]) -> io::Result<IntegrityEnvironment> {
            IntegrityEnvironment::open(self.dir("anchor"), self.dir("objects"), id)
        }
        fn object(&self, name: Vec<u8>) -> PathBuf {
            self.0
                .join("objects")
                .join(String::from_utf8(name).unwrap())
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[cfg(feature = "keystore")]
    #[test]
    fn first_generation_requires_disjoint_pairs_and_clean_storage() -> io::Result<()> {
        let f = Fixture::new();
        let create = |pairs: &[(&[u8], &[u8], &[u8])]| {
            IntegrityEnvironment::create_replicas(f.dir("anchor"), f.dir("objects"), pairs, 0o660)
        };
        let first = (
            b"/one".as_slice(),
            b"/backup-one".as_slice(),
            b"first".as_slice(),
        );
        assert!(create(&[]).is_err());
        assert!(create(&[first, (b"/two", first.1, b"other")]).is_err());
        assert!(create(&[(b"/../one", first.1, first.2)]).is_err());
        assert!(native::entries(&f.dir("objects"))?.is_empty());
        let store = create(&[first, (b"/two", b"/backup-two", b"second")])?;
        assert_eq!(store.generation, 1);
        assert_eq!(store.entries.len(), 4);
        for key in [first.0, first.1] {
            assert_eq!(store.read(key)?, first.2);
        }
        store.check_replicas(b"/two", b"/backup-two", b"/temp", 0o660)?;
        drop(store);
        assert!(create(&[first]).is_err());
        let dirty = Fixture::new();
        publish(&dirty.dir("objects"), b"unowned", b"stale", false)?;
        assert!(
            IntegrityEnvironment::create_replicas(
                dirty.dir("anchor"),
                dirty.dir("objects"),
                &[first],
                0o660
            )
            .is_err()
        );
        assert!(native::entries(&dirty.dir("anchor"))?.is_empty());
        Ok(())
    }

    #[cfg(feature = "keystore")]
    #[test]
    fn replica_publication_advances_one_generation_and_preserves_open_objects() -> io::Result<()> {
        let fixture = Fixture::new();
        let mut store = fixture.create()?;
        let id = store.identity();
        let main = b"/data/system/test.xml".as_slice();
        let reserve = b"/data/system/test.xml.reservecopy".as_slice();
        let backup = b"/data/system/test-backup.xml".as_slice();
        let other = b"/data/system/other.xml";
        for path in [main, reserve, other] {
            store.replace(path, b"old", 0o660)?;
        }
        let generation = store.generation;
        let pinned = store.entries[main].object;
        store.replace_replicas(main, reserve, backup, 0o660, b"new")?;
        assert_eq!(store.verified(pinned)?, b"old");
        drop(store);
        let reopened = fixture.open(id)?;
        assert_eq!(reopened.generation, generation + 1);
        reopened.check_replicas(main, reserve, backup, 0o660)?;
        assert_eq!(reopened.read(main)?, b"new");
        assert_eq!(reopened.read(reserve)?, b"new");
        assert_eq!(reopened.read(other)?, b"old");
        Ok(())
    }

    #[cfg(feature = "keystore")]
    #[test]
    fn replica_replacement_never_repairs_or_overrides_recovery() -> io::Result<()> {
        let fixture = Fixture::new();
        let mut store = fixture.create()?;
        let main = b"/data/system/test.xml".as_slice();
        let reserve = b"/data/system/test.xml.reservecopy".as_slice();
        let backup = b"/data/system/test-backup.xml".as_slice();
        let refuse = |store: &mut IntegrityEnvironment, second: &[u8], data: &[u8]| {
            let generation = store.generation;
            assert!(
                store
                    .replace_replicas(main, second, backup, 0o660, data)
                    .is_err()
            );
            assert_eq!(store.generation, generation);
            assert_eq!(store.read(main).unwrap(), b"old");
        };
        store.replace(main, b"old", 0o660)?;
        refuse(&mut store, main, b"new");
        refuse(&mut store, reserve, b"new");
        store.replace(reserve, b"different", 0o660)?;
        refuse(&mut store, reserve, b"new");
        store.replace(reserve, b"old", 0o600)?;
        refuse(&mut store, reserve, b"new");
        store.replace(reserve, b"old", 0o660)?;
        refuse(&mut store, reserve, &vec![0; MAX_BYTES + 1]);
        store.replace(backup, b"recovery", 0o660)?;
        refuse(&mut store, reserve, b"new");
        assert_eq!(store.read(backup)?, b"recovery");
        Ok(())
    }

    #[test]
    fn rejects_corruption_substitution_and_metadata_rollback() {
        let fixture = Fixture::new();
        let mut authority = fixture.create().unwrap();
        let id = authority.identity();
        let path = b"/system/private/entry";
        let old = authority.replace(path, b"first", 0o700).unwrap();
        let old_manifest = encode(&id, authority.generation, &authority.entries);
        let new = authority.replace(path, b"other", 0o600).unwrap();
        let object = fixture.object(object_name(b"b-", &new));
        let manifest = fixture.object(object_name(
            b"m-",
            &Sha256::digest(encode(&id, authority.generation, &authority.entries)).into(),
        ));
        let new_manifest = fs::read(&manifest).unwrap();
        assert_ne!(old, new);
        fs::write(&object, b"first").unwrap();
        assert!(authority.read(path).is_err());
        drop(authority);
        assert!(fixture.open(id).is_err());
        fs::write(&object, b"other").unwrap();
        assert_eq!(fixture.open(id).unwrap().read(path).unwrap(), b"other");
        fs::write(&manifest, old_manifest).unwrap();
        assert!(fixture.open(id).is_err());
        fs::write(&manifest, new_manifest).unwrap();
        // A new inode with identical content and permissions is a different object.
        let other = fixture.object(b"replacement".to_vec());
        fs::copy(&object, &other).unwrap();
        fs::rename(other, &object).unwrap();
        assert!(fixture.open(id).is_err());
    }

    #[test]
    fn requires_environment_identity_exclusion_and_explicit_creation() {
        let one = Fixture::new();
        let two = Fixture::new();
        let mut a = one.create().unwrap();
        let mut b = two.create().unwrap();
        let id = a.identity();
        let other = b.identity();
        assert_ne!(id, other);
        assert!(one.open(id).is_err());
        assert!(a.replace(b"/a/../b", b"bad", 0o700).is_err());
        assert!(a.replace(b"/a", b"bad", 0o4777).is_err());
        a.replace(b"/entry", b"session A", 0o771).unwrap();
        b.replace(b"/entry", b"session B", 0o771).unwrap();
        drop(a);
        assert!(one.create().is_err());
        assert!(one.open(other).is_err());
        assert_eq!(b.read(b"/entry").unwrap(), b"session B");
        drop(b);
        assert!(IntegrityEnvironment::open(one.dir("anchor"), two.dir("objects"), id).is_err());
        // Unpublished objects and staging names from an interrupted transaction
        // cannot change the snapshot selected on reopen.
        fs::write(one.object(b"stage-interrupted".to_vec()), b"truncated").unwrap();
        assert_eq!(one.open(id).unwrap().read(b"/entry").unwrap(), b"session A");
        // A restart may renumber the device (AET-171); the inode still binds.
        let head = one.0.join("anchor/head");
        let original = fs::read(&head).unwrap();
        let mut renumbered = original.clone();
        renumbered[24] ^= 1;
        fs::write(&head, &renumbered).unwrap();
        assert_eq!(one.open(id).unwrap().read(b"/entry").unwrap(), b"session A");
        let mut moved = original.clone();
        moved[32] ^= 1;
        fs::write(&head, &moved).unwrap();
        assert!(one.open(id).is_err());
        fs::write(&head, &original).unwrap();
        fs::remove_file(&head).unwrap();
        assert!(one.open(id).is_err());
    }
}
