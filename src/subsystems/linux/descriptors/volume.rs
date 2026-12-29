//! The `/data` volume of the session, shared with the services that prepare it.
//!
//! Each inode carries its Android identity. Every call is checked against it
//! the way Linux does: permission bits first, then the session's SELinux
//! policy. The paths other grants own keep their own rules and come first.
mod recovery;
mod shared;
use super::{
    Content, Descriptor, Descriptors, FileResource, O_CLOEXEC, O_DIRECTORY, O_LARGEFILE,
    O_NOFOLLOW, O_PATH,
};
use crate::{
    platforms::private_files::{self, Entry, LockKind, RecordLock},
    subsystems::{
        android::inode::{Identity, deleted_name, is_deleted_name},
        linux::{Pending, errno, inotify, memory::MappingSource},
    },
};
use std::{
    borrow::Cow,
    cell::RefCell,
    collections::BTreeMap,
    fs::{File, Metadata},
    io,
    os::unix::fs::MetadataExt,
    sync::{Arc, Mutex},
};

const ROOT: &[u8] = b"/data/";
// The reference binds the credential storage of the first user here.
const USER_BIND: (&[u8], &[u8]) = (b"user/0", b"data");

const UID: u32 = 1000;
// What ZygoteInit gives system_server.
const GROUPS: [u32; 26] = [
    1001, 1002, 1003, 1004, 1005, 1006, 1007, 1008, 1009, 1010, 1018, 1021, 1023, 1024, 1032, 1065,
    3001, 3002, 3003, 3005, 3006, 3007, 3009, 3010, 3011, 3012,
];
const UMASK: u32 = 0o077;
// Shared user, cache and shared app gids, as ProcessList.computeGidsForProcess.
const EVERYBODY: u32 = 9997;

/// Who acts on the volume: the DAC identity of the process and the MLS level
/// SELinux gives the inodes it creates.
struct Credentials {
    uid: u32,
    groups: Vec<u32>,
    level: String,
}

impl Credentials {
    fn system() -> Self {
        Self {
            uid: UID,
            groups: GROUPS.to_vec(),
            level: "s0".into(),
        }
    }

    /// An app of user 0. Its primary gid is its uid.
    fn app(uid: u32, level: &str) -> Self {
        Self {
            uid,
            groups: vec![uid + 10000, uid + 40000, EVERYBODY],
            level: level.into(),
        }
    }

    fn member(&self, gid: u32) -> bool {
        gid == self.uid || self.groups.contains(&gid)
    }
}

/// Guest prefixes of an app volume and the private directory each names.
type Scope = Vec<(Vec<u8>, ScopeRoot)>;

// Both credential aliases and the shared mount already have a pin in
// their respective Volume. Only device storage names a different root.
enum ScopeRoot {
    Volume,
    Device(File),
}

impl ScopeRoot {
    fn directory<'a>(&'a self, volume: &'a File) -> &'a File {
        match self {
            Self::Volume => volume,
            Self::Device(file) => file,
        }
    }
}

// SELinux classes and permission numbers minus one, as the reference selinuxfs.
const FILE: u16 = 6;
const DIRECTORY: u16 = 8;
const READ: u32 = 1 << 1;
const WRITE: u32 = 1 << 2;
const CREATE: u32 = 1 << 3;
const GETATTR: u32 = 1 << 4;
const SETATTR: u32 = 1 << 5;
const LOCK: u32 = 1 << 6;
const RELABEL_FROM: u32 = 1 << 7;
const RELABEL_TO: u32 = 1 << 8;
const APPEND: u32 = 1 << 9;
const MAP: u32 = 1 << 10;
const UNLINK: u32 = 1 << 11;
const RENAME: u32 = 1 << 13;
const OPEN: u32 = 1 << 18;
const ADD_NAME: u32 = 1 << 25;
const REMOVE_NAME: u32 = 1 << 26;
const REPARENT: u32 = 1 << 27;
const SEARCH: u32 = 1 << 28;
const RMDIR: u32 = 1 << 29;

const SETGID: u32 = 0o2000;
const STICKY: u32 = 0o1000;
// A session file never grows past this, whatever the host has left.
const MAX_FILE_SIZE: u64 = 1 << 30;

const O_CREAT: u32 = 0x40;
const O_EXCL: u32 = 0x80;
const O_TRUNC: u32 = 0x200;
const O_APPEND: u32 = 0x400;
const O_NONBLOCK: u32 = 0x800;
const O_SYNC: u32 = 0x10_1000;

const EPERM: i64 = -1;
const ENOENT: i64 = -2;
const EIO: i64 = -5;
const EBADF: i64 = -9;
const EACCES: i64 = -13;
const EEXIST: i64 = -17;
const ENOTDIR: i64 = -20;
const EISDIR: i64 = -21;
const EINVAL: i64 = -22;
const EFBIG: i64 = -27;
const ELOOP: i64 = -40;

/// A result or the negative errno the guest sees.
type Outcome<T> = Result<T, i64>;
/// The access vector of the caller over a label and class.
type Policy = Box<dyn Fn(&str, u16) -> io::Result<u32> + Send>;

/// What an open file of the volume remembers: the names of a directory, read
/// once so that removing them does not move the ones still to be listed.
pub(super) type Listing = Arc<Mutex<Option<Vec<(Vec<u8>, bool)>>>>;

#[derive(Clone)]
pub(super) enum Backing {
    Direct(Listing),
    // A file of the storage that the apps share.
    Shared(Listing),
    // The exported directory owns selected names. SQLite journals live in
    // the volume. Pin the other directory for sync only, never for getdents,
    // fchmod, transfer, or relative path resolution.
    SystemDirectory(Arc<File>),
}

pub(super) struct Volume {
    root: File,
    credentials: Credentials,
    // Some for an app: only its own private directories are reachable.
    scope: Option<Scope>,
    // Some for the storage that the apps share.
    shared: Option<shared::Access>,
    // Where the writer locks of an app live, when not in `root`.
    locks: Option<File>,
    recovery: RefCell<recovery::Index>,
    apk_reader: bool,
    filesystem: [u8; 120],
    policy: Policy,
    vectors: RefCell<[BTreeMap<String, u32>; 2]>,
}

impl Volume {
    /// `struct statfs` of arm64: the type and flags of the reference, over the
    /// room that this Mac has now.
    fn filesystem(&self) -> [u8; 120] {
        let mut info = self.filesystem;
        match private_files::space(&self.root) {
            Ok(space) => {
                for (at, value) in [
                    (8, space.block),
                    (16, space.blocks),
                    (24, space.free),
                    (32, space.available),
                    (40, space.files),
                    (48, space.free_files),
                    (72, space.block),
                ] {
                    info[at..at + 8].copy_from_slice(&value.to_le_bytes());
                }
            }
            // No room, rather than the room of another machine.
            Err(error) => {
                eprintln!("linux: statfs do volume: {error}");
                info[16..56].fill(0);
            }
        }
        info
    }
}

struct Directory<'a> {
    file: DirectoryFile<'a>,
    identity: Identity,
}

// A volume root or an open APK directory already has an owner throughout
// lookup. Borrow that pin without touching its cursor. Each descended
// directory must instead outlive the drop of the preceding component.
enum DirectoryFile<'a> {
    Borrowed(&'a File),
    Owned(File),
}

impl std::ops::Deref for DirectoryFile<'_> {
    type Target = File;

    fn deref(&self) -> &File {
        match self {
            Self::Borrowed(file) => file,
            Self::Owned(file) => file,
        }
    }
}

struct Found {
    entry: Entry,
    identity: Identity,
}

impl Found {
    fn is_directory(&self) -> bool {
        self.entry.metadata.is_dir()
    }

    fn class(&self) -> u16 {
        if self.is_directory() { DIRECTORY } else { FILE }
    }
}

/// What stat reports of an inode of the volume.
pub(in crate::subsystems::linux) struct Status {
    pub(in crate::subsystems::linux) metadata: Metadata,
    pub(in crate::subsystems::linux) owner: (u32, u32),
    /// With the type bits.
    pub(in crate::subsystems::linux) mode: u32,
}

fn status(metadata: Metadata, identity: &Identity) -> Status {
    let kind = if metadata.is_dir() { 0o40000 } else { 0o100000 };
    Status {
        owner: (identity.uid, identity.gid),
        mode: kind | identity.mode,
        metadata,
    }
}

fn host(error: io::Error) -> i64 {
    // Another spelling of a name is a name Android does not have.
    if error.kind() == io::ErrorKind::AlreadyExists && error.raw_os_error().is_none() {
        return ENOENT;
    }
    -errno::of(&error)
}

/// Linux answers with the outcome either way.
fn settle(outcome: Outcome<i64>) -> i64 {
    outcome.unwrap_or_else(|errno| errno)
}

impl Volume {
    fn require(&self, label: &str, class: u16, access: u32) -> Outcome<()> {
        // artd may inspect installed code only. Even an upstream allow
        // for creating oat directories does not grant mutations here.
        if self.apk_reader {
            let available = match (label, class) {
                ("u:object_r:system_data_root_file:s0" | APK_DATA, DIRECTORY) => SEARCH | GETATTR,
                (APK_DATA, FILE) => READ | GETATTR | OPEN | MAP,
                _ => 0,
            };
            if available == 0 || access & !available != 0 {
                return Err(EACCES);
            }
        }
        // Keep label lookups borrowed and scoped to this volume. The two
        // classes used here must never share a vector. Ask the policy
        // directly for any other class, without caching an ambiguous key.
        let slot = match class {
            FILE => Some(0),
            DIRECTORY => Some(1),
            _ => None,
        };
        let known = slot.and_then(|i| self.vectors.borrow()[i].get(label).copied());
        let vector = match known {
            Some(vector) => vector,
            None => {
                let vector = (self.policy)(label, class).map_err(|_| EIO)?;
                if let Some(i) = slot {
                    self.vectors.borrow_mut()[i].insert(label.to_owned(), vector);
                }
                vector
            }
        };
        if vector & access == access {
            return Ok(());
        }
        if crate::linux::trace_enabled() {
            eprintln!("linux: policy denies {access:#x} of class {class} on {label}");
        }
        Err(EACCES)
    }

    /// `wanted` in the rwx bits of the caller's class of the owner.
    fn permit(&self, identity: &Identity, wanted: u32) -> Outcome<()> {
        // The FUSE daemon of r1 decides by path, not by the mode it reports.
        if self.shared.is_some() {
            return Ok(());
        }
        // No DAC_OVERRIDE for artd. Require traversal/read as other.
        let shift = if self.apk_reader {
            0
        } else if identity.uid == self.credentials.uid {
            6
        } else if self.credentials.member(identity.gid) {
            3
        } else {
            0
        };
        if identity.mode >> shift & wanted == wanted {
            Ok(())
        } else {
            Err(EACCES)
        }
    }

    /// What Android sees of an open inode: what it recorded, or what FUSE
    /// reports for everything.
    fn identity(&self, file: &File) -> Outcome<Identity> {
        if self.shared.is_some() {
            return Ok(shared::identity(file.metadata().map_err(host)?.is_dir()));
        }
        Identity::of(file).map_err(host)
    }

    // A pin preserves inode identity, not credentials or access rights.
    // Both borrowed and freshly opened directories pass through these checks.
    fn enter<'a>(&self, file: DirectoryFile<'a>) -> Outcome<Directory<'a>> {
        let identity = self.identity(&file)?;
        self.permit(&identity, 1)?;
        self.require(&identity.label, DIRECTORY, SEARCH)?;
        Ok(Directory { file, identity })
    }

    /// The directory that holds the last component of a path, and that name.
    fn parent<'a>(&self, path: &'a [u8]) -> Outcome<(Directory<'_>, Cow<'a, [u8]>)> {
        if let Some(access) = &self.shared {
            let path = shared::resolve(path).ok_or(ENOENT)?;
            if access.reach(&path) == shared::Reach::Nothing {
                return Err(EACCES);
            }
            let (directory, name) = self.parent_below(&path)?;
            return Ok((directory, name.to_vec().into()));
        }
        let (directory, name) = self.parent_below(path)?;
        Ok((directory, name.into()))
    }

    /// Refuse a change of a shared directory that the app only goes through.
    fn beyond_passage(&self, path: &[u8]) -> Outcome<()> {
        match &self.shared {
            Some(access)
                if shared::resolve(path).map(|path| access.reach(&path))
                    != Some(shared::Reach::Everything) =>
            {
                Err(EACCES)
            }
            _ => Ok(()),
        }
    }

    fn parent_below<'a>(&self, path: &'a [u8]) -> Outcome<(Directory<'_>, &'a [u8])> {
        let (root, mut rest) = match &self.scope {
            Some(scope) => scope
                .iter()
                .find_map(|(prefix, target)| {
                    scoped(path, prefix).map(|rest| (target.directory(&self.root), rest))
                })
                .ok_or(ENOENT)?,
            None => (&self.root, path.strip_prefix(ROOT).ok_or(ENOENT)?),
        };
        while let Some(shorter) = rest.strip_suffix(b"/") {
            rest = shorter;
        }
        let mut directory = self.enter(DirectoryFile::Borrowed(root))?;
        let (bind, target) = USER_BIND;
        if self.scope.is_some() {
            // The private directory is the root. Nothing above it is named.
        } else if let Some(inner) = rest.strip_prefix(bind) {
            match inner {
                b"" => rest = target,
                [b'/', inner @ ..] => {
                    directory = self.descend(&directory, target)?;
                    rest = inner;
                }
                _ => {}
            }
        }
        let (parents, name) = match rest.iter().rposition(|byte| *byte == b'/') {
            Some(at) => (&rest[..at], &rest[at + 1..]),
            None => (&b""[..], rest),
        };
        for part in parents.split(|byte| *byte == b'/') {
            match part {
                b"" | b"." => {}
                part => directory = self.descend(&directory, part)?,
            }
        }
        if name.len() > 255 {
            return Err(-36);
        }
        Ok((directory, name))
    }

    fn descend(&self, parent: &Directory, name: &[u8]) -> Outcome<Directory<'_>> {
        let next = private_files::open_directory(&parent.file, name).map_err(host)?;
        self.enter(DirectoryFile::Owned(next))
    }

    fn find(&self, parent: &Directory, name: &[u8]) -> Outcome<Found> {
        let entry = private_files::entry(&parent.file, name).map_err(host)?;
        if entry.metadata.is_symlink() {
            return Err(ELOOP);
        }
        let identity = if self.shared.is_some() {
            shared::identity(entry.metadata.is_dir())
        } else {
            Identity::of_entry(&entry).map_err(host)?
        };
        if self.apk_reader
            && (!entry.metadata.is_file()
                || entry.metadata.nlink() != 1
                || identity.uid != UID
                || identity.gid != UID
                || identity.label != APK_DATA)
        {
            return Err(EACCES);
        }
        Ok(Found { entry, identity })
    }

    /// May the caller put an inode under a name here, or take one away?
    fn change(&self, parent: &Directory, access: u32) -> Outcome<()> {
        self.permit(&parent.identity, 3)?;
        self.require(&parent.identity.label, DIRECTORY, WRITE | access)
    }

    /// Only the owner takes a name away from a sticky directory.
    fn release(&self, parent: &Directory, found: &Found) -> Outcome<()> {
        self.change(parent, REMOVE_NAME)?;
        if parent.identity.mode & STICKY != 0
            && ![parent.identity.uid, found.identity.uid].contains(&self.credentials.uid)
        {
            return Err(EPERM);
        }
        Ok(())
    }

    /// The identity of a new inode. SELinux keeps the type of the directory
    /// and takes the level of the process.
    /// The kernel asks about the label that the type transition gives, which
    /// carries the level of the process, and not about the one that a mount
    /// such as FUSE then shows.
    fn may_create(&self, identity: &Identity, class: u16) -> Outcome<()> {
        if self.shared.is_some() {
            return self.require(
                &shared::created_label(&self.credentials.level),
                class,
                CREATE,
            );
        }
        self.require(&identity.label, class, CREATE)
    }

    fn newborn(&self, parent: &Directory, mode: u32, directory: bool) -> Identity {
        if self.shared.is_some() {
            return shared::identity(directory);
        }
        let inherited = parent.identity.mode & SETGID;
        let credentials = &self.credentials;
        let kind = parent.identity.label.splitn(4, ':').take(3);
        Identity {
            uid: credentials.uid,
            gid: if inherited != 0 {
                parent.identity.gid
            } else {
                credentials.uid
            },
            mode: (mode & !UMASK & 0o1777) | if directory { inherited } else { 0 },
            label: kind
                .chain([credentials.level.as_str()])
                .collect::<Vec<_>>()
                .join(":"),
        }
    }

    /// An inode only appears under its name once it has an identity.
    fn publish(
        &self,
        parent: &Directory,
        name: &[u8],
        identity: &Identity,
        make: impl FnOnce(&[u8]) -> io::Result<File>,
        remove: impl FnOnce(&[u8]) -> io::Result<()>,
    ) -> Outcome<File> {
        let staging = deleted_name().map_err(host)?;
        let staging = staging.as_bytes();
        let publish = || {
            let file = make(staging)?;
            if self.shared.is_none() {
                identity.record(&file)?;
            }
            private_files::rename(&parent.file, staging, &parent.file, name, false)?;
            Ok(file)
        };
        publish().map_err(|error: io::Error| {
            let _ = remove(staging);
            -errno::of(&error)
        })
    }

    fn make_directory(&self, path: &[u8], mode: u32) -> Outcome<i64> {
        let (parent, name) = self.parent(path)?;
        let name = &*name;
        match self.find(&parent, name) {
            Ok(_) => return Err(EEXIST),
            Err(ENOENT) => {}
            Err(errno) => return Err(errno),
        }
        self.beyond_passage(path)?;
        self.change(&parent, ADD_NAME)?;
        let identity = self.newborn(&parent, mode, true);
        self.may_create(&identity, DIRECTORY)?;
        self.publish(
            &parent,
            name,
            &identity,
            |name| {
                private_files::make_directory(&parent.file, name)?;
                private_files::open_directory(&parent.file, name)
            },
            |name| private_files::remove_directory(&parent.file, name),
        )?;
        Ok(0)
    }

    fn create_file(&self, parent: &Directory, name: &[u8], flags: u32, mode: u32) -> Outcome<File> {
        self.change(parent, ADD_NAME)?;
        let identity = self.newborn(parent, mode, false);
        self.may_create(&identity, FILE)?;
        self.require(&identity.label, FILE, file_access(flags))?;
        let made = self.publish(
            parent,
            name,
            &identity,
            |name| private_files::open(&parent.file, name, true, true, true),
            |name| private_files::remove(&parent.file, name),
        )?;
        if flags & O_APPEND != 0 || flags & 3 != 2 {
            return open_host(parent, name, flags);
        }
        Ok(made)
    }

    /// The host file of an open the caller may make.
    fn open_found(&self, parent: &Directory, name: &[u8], flags: u32) -> Outcome<File> {
        let found = self.find(parent, name)?;
        if found.is_directory() {
            if flags & 3 != 0 || flags & (O_CREAT | O_TRUNC) != 0 {
                return Err(EISDIR);
            }
            if flags & O_PATH == 0 {
                self.permit(&found.identity, 4)?;
                self.require(&found.identity.label, DIRECTORY, READ | OPEN)?;
            }
            return private_files::open_directory(&parent.file, name).map_err(host);
        }
        if flags & O_DIRECTORY != 0 {
            return Err(ENOTDIR);
        }
        if flags & O_PATH != 0 {
            return private_files::open(&parent.file, name, true, false, false).map_err(host);
        }
        self.permit(
            &found.identity,
            [4, 2, 6][(flags & 3) as usize] | if flags & O_TRUNC != 0 { 2 } else { 0 },
        )?;
        let truncation = if flags & O_TRUNC != 0 {
            WRITE | SETATTR
        } else {
            0
        };
        self.require(
            &found.identity.label,
            FILE,
            OPEN | truncation | file_access(flags),
        )?;
        let file = open_host(parent, name, flags)?;
        if flags & O_TRUNC != 0 {
            let _guard = self.resize_guard(&file)?;
            self.recovery.borrow().allow_resize(&file, 0)?;
            file.set_len(0).map_err(host)?;
        }
        Ok(file)
    }

    fn open(&self, path: &[u8], flags: u32, mode: u32) -> Outcome<File> {
        let (parent, name) = self.parent(path)?;
        let name = &*name;
        if flags & O_PATH == 0 {
            self.beyond_passage(path)?;
        }
        match self.find(&parent, name) {
            Err(ENOENT) if flags & O_CREAT != 0 && path.ends_with(b"/") => Err(EISDIR),
            Err(ENOENT) if flags & O_CREAT != 0 => self.create_file(&parent, name, flags, mode),
            Ok(_) if flags & (O_CREAT | O_EXCL) == O_CREAT | O_EXCL => Err(EEXIST),
            Ok(_) => self.open_found(&parent, name, flags),
            Err(errno) => Err(errno),
        }
    }

    fn status(&self, path: &[u8]) -> Outcome<Status> {
        let (parent, name) = self.parent(path)?;
        let found = self.find(&parent, &name)?;
        self.require(&found.identity.label, found.class(), GETATTR)?;
        Ok(status(found.entry.metadata, &found.identity))
    }

    fn access(&self, path: &[u8], wanted: u32) -> Outcome<i64> {
        let (parent, name) = self.parent(path)?;
        let found = self.find(&parent, &name)?;
        if wanted & 6 != 0 {
            self.beyond_passage(path)?;
        }
        self.permit(&found.identity, wanted)?;
        let mut access = 0;
        if wanted & 4 != 0 {
            access |= READ;
        }
        if wanted & 2 != 0 {
            access |= WRITE;
        }
        if wanted & 1 != 0 {
            access |= if found.is_directory() {
                SEARCH
            } else {
                1 << 14
            };
        }
        self.require(&found.identity.label, found.class(), access)?;
        Ok(0)
    }

    // UserDataPreparer uses a create-only inode attribute, independently
    // of the user id in the path. Never expose arbitrary Darwin attributes.
    fn user_serial(&self, path: &[u8], create: Option<&[u8]>) -> Outcome<Vec<u8>> {
        const SERIAL: &std::ffi::CStr = c"aether.android.user.serial";
        let (parent, name) = self.parent(path)?;
        let file = private_files::open_directory(&parent.file, &name).map_err(host)?;
        let identity = Identity::of(&file).map_err(host)?;
        if let Some(value) = create {
            self.permit(&identity, 2)?;
            self.may_set_attributes(&identity, DIRECTORY)?;
            private_files::create_attribute(&file, SERIAL, value).map_err(host)?;
            Ok(Vec::new())
        } else {
            self.permit(&identity, 4)?;
            self.require(&identity.label, DIRECTORY, GETATTR)?;
            private_files::attribute(&file, SERIAL)
                .map_err(host)?
                .ok_or(-61) // ENODATA
        }
    }

    fn set_times(&self, path: &[u8], times: std::fs::FileTimes) -> Outcome<i64> {
        let (parent, name) = self.parent(path)?;
        let found = self.find(&parent, &name)?;
        let expected = &found.entry.metadata;
        // JobStore timestamps its directory after committing split job files.
        if path == b"/data/system/job" && !expected.is_dir() {
            return Err(ENOTDIR);
        }
        let file = if expected.is_dir() {
            private_files::open_directory(&parent.file, &name).map_err(host)?
        } else {
            if !expected.is_file() || expected.nlink() != 1 {
                return Err(EACCES);
            }
            private_files::open(&parent.file, &name, true, false, false).map_err(host)?
        };
        // Pin the exact inode before authorizing and updating its metadata.
        if inode(&file)? != (expected.dev(), expected.ino()) {
            return Err(EACCES);
        }
        self.beyond_passage(path)?;
        self.may_set_attributes(&self.identity(&file)?, found.class())?;
        file.set_times(times).map_err(host)?;
        Ok(0)
    }

    fn set_mode(&self, path: &[u8], mode: u32) -> Outcome<i64> {
        let (parent, name) = self.parent(path)?;
        let mut found = self.find(&parent, &name)?;
        if self.shared.is_some() {
            // r1 answers and changes nothing.
            return Ok(0);
        }
        self.may_set_attributes(&found.identity, found.class())?;
        found.identity.mode = mode & 0o7777;
        found.identity.record_entry(&found.entry).map_err(host)?;
        Ok(0)
    }

    fn shown_label(&self, identity: &Identity) -> Option<Vec<u8>> {
        (self.shared.is_none()).then(|| [identity.label.as_bytes(), b"\0"].concat())
    }

    fn may_set_attributes(&self, identity: &Identity, class: u16) -> Outcome<()> {
        if identity.uid != self.credentials.uid && self.shared.is_none() {
            return Err(EPERM);
        }
        self.require(&identity.label, class, SETATTR)
    }

    fn remove(&self, path: &[u8], directory: bool) -> Outcome<i64> {
        let (parent, name) = self.parent(path)?;
        let found = self.find(&parent, &name)?;
        self.beyond_passage(path)?;
        self.release(&parent, &found)?;
        match (found.is_directory(), directory) {
            (true, true) => {
                self.require(&found.identity.label, DIRECTORY, RMDIR)?;
                private_files::remove_directory(&parent.file, &name).map_err(host)?;
            }
            (false, false) => {
                self.require(&found.identity.label, FILE, UNLINK)?;
                private_files::remove(&parent.file, &name).map_err(host)?;
            }
            (true, false) => return Err(EISDIR),
            (false, true) => return Err(ENOTDIR),
        }
        Ok(0)
    }

    /// Move a name. The answer is the inode that moved.
    fn rename(&self, old: &[u8], new: &[u8], replace: bool) -> Outcome<(u64, u64)> {
        let (from, old_name) = self.parent(old)?;
        let (to, new_name) = self.parent(new)?;
        self.beyond_passage(old)?;
        self.beyond_passage(new)?;
        let found = self.find(&from, &old_name)?;
        let moved = (found.entry.metadata.dev(), found.entry.metadata.ino());
        self.release(&from, &found)?;
        let same_parent = inode(&from.file)? == inode(&to.file)?;
        let reparent = if found.is_directory() && !same_parent {
            REPARENT
        } else {
            0
        };
        self.require(&found.identity.label, found.class(), RENAME | reparent)?;
        match self.find(&to, &new_name) {
            Err(ENOENT) => self.change(&to, ADD_NAME)?,
            Err(errno) => return Err(errno),
            Ok(_) if !replace => return Err(EEXIST),
            Ok(target) => {
                self.release(&to, &target)?;
                match (found.is_directory(), target.is_directory()) {
                    (true, false) => return Err(ENOTDIR),
                    (false, true) => return Err(EISDIR),
                    (true, true) => self.require(&target.identity.label, DIRECTORY, RMDIR)?,
                    (false, false) => self.require(&target.identity.label, FILE, UNLINK)?,
                }
            }
        }
        private_files::rename(&from.file, &old_name, &to.file, &new_name, replace).map_err(host)?;
        Ok(moved)
    }
}

/// The mount point itself.
const APK_DATA: &str = "u:object_r:apk_data_file:s0";
const APK_TEMP: &str = "u:object_r:apk_tmp_file:s0";

// One name inside an APK directory, as libselinux's fts walk sees it:
// base.apk and the native library tree NativeLibraryHelper creates, lib/<abi>
// and the libraries extracted into it. Labels and policy still decide access.
fn apk_tree_child(directory: &[u8], name: &[u8]) -> bool {
    let plain = !name.is_empty()
        && name.len() <= 255
        && !matches!(name, b"." | b"..")
        && !name.contains(&b'/')
        && !name.contains(&0);
    let parent = directory.rsplit(|b| *b == b'/').next().unwrap_or_default();
    let grandparent = directory
        .rsplitn(3, |b| *b == b'/')
        .nth(1)
        .unwrap_or_default();
    plain
        && match (grandparent, parent) {
            (_, b"lib") => ABIS.contains(&name),
            (b"lib", abi) if ABIS.contains(&abi) => name.ends_with(b".so"),
            _ => name == b"base.apk" || name == b"lib",
        }
}

// The class of a published package entry restoreconRecursive may relabel:
// the package directory, base.apk and the native library tree.
fn published_apk_entry(path: &[u8]) -> Option<u16> {
    if package_directory(path) {
        return Some(DIRECTORY);
    }
    let (directory, name) = split_last(path)?;
    if package_directory(directory) {
        return match name {
            b"base.apk" => Some(FILE),
            b"lib" => Some(DIRECTORY),
            _ => None,
        };
    }
    let lib_of_package = |p: &[u8]| p.strip_suffix(b"/lib").is_some_and(package_directory);
    if lib_of_package(directory) {
        return apk_tree_child(directory, name).then_some(DIRECTORY);
    }
    let (lib, _) = split_last(directory)?;
    (lib_of_package(lib) && apk_tree_child(directory, name)).then_some(FILE)
}

fn split_last(path: &[u8]) -> Option<(&[u8], &[u8])> {
    let slash = path.iter().rposition(|b| *b == b'/')?;
    Some((&path[..slash], &path[slash + 1..]))
}

// The ABI directories NativeLibraryHelper may create under lib/.
const ABIS: [&[u8]; 4] = [b"arm64", b"arm", b"x86_64", b"x86"];

// The external storage mount points of Android 15 init.rc. Without the grant
// of the shared storage nothing exists below them.
fn external_storage(path: &[u8]) -> bool {
    [b"/sdcard".as_slice(), b"/storage", b"/mnt/user"]
        .iter()
        .any(|root| {
            path.strip_prefix(*root)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(b"/"))
        })
        && !path[1..]
            .split(|b| *b == b'/')
            .any(|part| matches!(part, b"" | b"." | b".."))
}

// Android 15 PackageManagerServiceUtils.getNextCodePath uses two independent
// 16-byte URL-safe base64 suffixes. Names restrict scope, never grant access.
fn package_directory(path: &[u8]) -> bool {
    fn suffix(s: &[u8]) -> bool {
        s.len() == 24
            && s.ends_with(b"==")
            && s[..22]
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    }
    let Some(rest) = path.strip_prefix(b"/data/app/~~") else {
        return false;
    };
    let mut parts = rest.split(|b| *b == b'/');
    let (Some(level), Some(package), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    suffix(level)
        && package.len() > 25
        && package[package.len() - 25] == b'-'
        && suffix(&package[package.len() - 24..])
}

// What follows a scope prefix, if the path lies strictly below it.
fn scoped<'a>(path: &'a [u8], prefix: &[u8]) -> Option<&'a [u8]> {
    let rest = path.strip_prefix(prefix)?.strip_prefix(b"/")?;
    (!rest.iter().all(|b| *b == b'/')).then_some(rest)
}

fn is_root(path: &[u8]) -> bool {
    path == ROOT || path == ROOT.strip_suffix(b"/").unwrap_or(ROOT)
}

fn inode(file: &File) -> Outcome<(u64, u64)> {
    let metadata = file.metadata().map_err(host)?;
    Ok((metadata.dev(), metadata.ino()))
}

fn file_access(flags: u32) -> u32 {
    let write = if flags & O_APPEND != 0 { APPEND } else { WRITE };
    match flags & 3 {
        0 => READ,
        1 => write,
        _ => READ | write,
    }
}

fn open_host(parent: &Directory, name: &[u8], flags: u32) -> Outcome<File> {
    let (read, write) = (flags & 3 != 1, flags & 3 != 0);
    if write && flags & O_APPEND != 0 {
        return private_files::open_for_append(&parent.file, name, read).map_err(host);
    }
    private_files::open(&parent.file, name, read, write, false).map_err(host)
}

impl FileResource {
    pub(in crate::subsystems::linux) fn in_volume(&self) -> bool {
        self.volume_listing().is_some()
    }

    fn in_shared_storage(&self) -> bool {
        matches!(self.volume, Some(Backing::Shared(_)))
    }

    fn unlinked(&self) -> bool {
        self.file.metadata().is_ok_and(|now| now.nlink() == 0)
    }

    pub(super) fn volume_listing(&self) -> Option<&Listing> {
        match &self.volume {
            Some(Backing::Direct(listing) | Backing::Shared(listing)) => Some(listing),
            _ => None,
        }
    }

    /// What fstat reports, as any process of the session left it.
    pub(in crate::subsystems::linux) fn volume_status(&self) -> Result<Status, i64> {
        let metadata = self.file.metadata().map_err(host)?;
        let identity = if self.in_shared_storage() {
            shared::identity(metadata.is_dir())
        } else {
            Identity::of(&self.file).map_err(host)?
        };
        Ok(status(metadata, &identity))
    }
}

impl Descriptors {
    // Only the pre-existing directories of the signed fixture. No volume,
    // child lookup, write grant or mount is handed to the app.
    pub(in crate::subsystems::linux) fn publish_probe_cache(
        &mut self,
        dir: File,
        path: &[u8],
    ) -> io::Result<()> {
        let domain = self
            .binder_domain()
            .ok_or(io::ErrorKind::PermissionDenied)?;
        let id = Identity::of(&dir)?;
        let (package, label) = match domain.uid() {
            10009 => (
                domain
                    .probe_package()
                    .ok_or(io::ErrorKind::PermissionDenied)?,
                "u:object_r:app_data_file:s0:c9,c256,c512,c768",
            ),
            10010 => (
                "dev.aether.home",
                "u:object_r:app_data_file:s0:c10,c256,c512,c768",
            ),
            _ => return Err(io::ErrorKind::PermissionDenied.into()),
        };
        if (domain.uid() == 10010 && !path.starts_with(b"/data/user_de/"))
            || id.gid != domain.uid() + 10000
            || !dir.metadata()?.is_dir()
            || id.uid != domain.uid()
            || id.mode != 0o2771
            || id.label != label
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        domain.require_initial_access(&id.label, DIRECTORY, SEARCH | GETATTR)?;
        if !["user", "user_de"].iter().any(|root| {
            ["cache", "code_cache"]
                .iter()
                .any(|name| path == format!("/data/{root}/0/{package}/{name}").as_bytes())
        }) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.publish(path, dir, Some((id.uid, id.gid)))?;
        self.exports
            .get_mut(path)
            .expect("published cache")
            .system_mode = Some(0o40000 | id.mode);
        Ok(())
    }

    /// The whole /data volume, not an app's private directories.
    pub(super) fn has_data_volume(&self) -> bool {
        self.volume
            .as_ref()
            .is_some_and(|volume| volume.scope.is_none())
    }

    /// Admit system_server or restrict the artd endpoint to published code.
    pub(in crate::subsystems::linux) fn grant_volume(&mut self, root: File) -> io::Result<()> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let domain = self
            .binder_domain()
            .filter(|domain| (domain.is_system_server() && domain.uid() == UID) || domain.is_artd())
            .ok_or_else(denied)?;
        let apk_reader = domain.is_artd();
        let mut filesystem = self
            .filesystem_by_path(b"/data/system")
            .map_err(|_| io::ErrorKind::InvalidData)?
            .ok_or(io::ErrorKind::NotFound)?;
        filesystem[80] &= !1; // The same volume, no longer read-only.
        let policy: Policy = Box::new(move |label, class| {
            let tid = crate::subsystems::linux::threads::tid()
                .map_err(|_| io::ErrorKind::PermissionDenied)?;
            domain.access_vector(tid, label, class)
        });
        if !apk_reader {
            // An old writer may still own mapped fragments. All writable
            // admissions (including fallback profiles) honor the same lock.
            crate::platforms::memory::file::lock_exclusive(std::os::fd::AsFd::as_fd(&root))?;
        }
        self.attach_volume(root, filesystem, policy, apk_reader)
    }

    /// The credential and device private directories of the admitted app,
    /// under its own uid, groups and MLS level. No other path of /data
    /// becomes reachable through them, and the policy still decides.
    pub(in crate::subsystems::linux) fn grant_app_data(
        &mut self,
        credential: File,
        device: File,
        filesystem: [u8; 120],
    ) -> io::Result<()> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let domain = self
            .binder_domain()
            .filter(|domain| domain.is_activity_probe())
            .ok_or_else(denied)?;
        let package = domain.probe_package().ok_or_else(denied)?;
        let uid = domain.uid();
        let level = domain
            .security_context()
            .splitn(4, ':')
            .nth(3)
            .ok_or_else(denied)?;
        let label = format!("u:object_r:app_data_file:{level}");
        for directory in [&credential, &device] {
            let metadata = directory.metadata()?;
            let id = Identity::of(directory)?;
            if !metadata.is_dir()
                || metadata.mode() & 0o7777 != 0o700
                || (id.uid, id.gid, id.mode) != (uid, uid, 0o700)
                || id.label != label
            {
                return Err(denied());
            }
        }
        domain.require_initial_access(&label, DIRECTORY, SEARCH | GETATTR | WRITE | ADD_NAME)?;
        let credentials = Credentials::app(uid, level);
        let policy: Policy = Box::new(move |label, class| {
            let tid = crate::subsystems::linux::threads::tid()
                .map_err(|_| io::ErrorKind::PermissionDenied)?;
            domain.access_vector(tid, label, class)
        });
        self.attach_app_volume(credential, device, package, credentials, filesystem, policy)
    }

    #[cfg(test)]
    pub(super) fn attach_test_app_volume(
        &mut self,
        credential: File,
        device: File,
        package: &str,
        rights: u32,
    ) {
        let credentials = Credentials::app(10009, "s0:c9,c256,c512,c768");
        let policy: Policy = Box::new(move |_, _| Ok(rights));
        self.attach_app_volume(credential, device, package, credentials, [0; 120], policy)
            .unwrap();
    }

    // The credential directory answers for both of its Android names.
    fn attach_app_volume(
        &mut self,
        credential: File,
        device: File,
        package: &str,
        credentials: Credentials,
        filesystem: [u8; 120],
        policy: Policy,
    ) -> io::Result<()> {
        let scope = vec![
            (
                format!("/data/user/0/{package}").into_bytes(),
                ScopeRoot::Volume,
            ),
            (
                format!("/data/data/{package}").into_bytes(),
                ScopeRoot::Volume,
            ),
            (
                format!("/data/user_de/0/{package}").into_bytes(),
                ScopeRoot::Device(device),
            ),
        ];
        self.attach_volume(credential, filesystem, policy, false)?;
        let volume = self.volume.as_mut().expect("attached app volume");
        volume.credentials = credentials;
        volume.scope = Some(scope);
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn attach_test_volume(&mut self, root: File, rights: u32) {
        self.attach_volume(root, [0; 120], Box::new(move |_, _| Ok(rights)), false)
            .unwrap();
    }

    #[cfg(test)]
    pub(super) fn attach_test_apk_reader(&mut self, root: File) {
        self.attach_volume(root, [0; 120], Box::new(|_, _| Ok(u32::MAX)), true)
            .unwrap();
    }

    fn attach_volume(
        &mut self,
        root: File,
        filesystem: [u8; 120],
        policy: Policy,
        apk_reader: bool,
    ) -> io::Result<()> {
        let metadata = root.metadata()?;
        if self.volume.is_some() || !metadata.is_dir() || metadata.mode() & 0o7777 != 0o700 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Identity::of(&root)?;
        self.volume = Some(Volume {
            root,
            credentials: Credentials::system(),
            scope: None,
            shared: None,
            locks: None,
            recovery: RefCell::default(),
            apk_reader,
            filesystem,
            policy,
            vectors: RefCell::default(),
        });
        Ok(())
    }

    // Called only on a non-O_PATH open of the canonical /data/system export.
    // Resolve under the admitted volume root at open time so that renaming
    // a directory or reusing a guest fd cannot redirect a later flush.
    pub(super) fn bind_system_sync(&self, resource: &mut FileResource) -> Outcome<()> {
        use super::private_directory::SYSTEM;
        let Some(volume) = &self.volume else {
            return Ok(());
        };
        if !self.private_directories.contains_key(SYSTEM) {
            return Ok(());
        }
        let directory = volume.open(SYSTEM, O_DIRECTORY | O_NOFOLLOW, 0)?;
        let identity = Identity::of(&directory).map_err(host)?;
        if (identity.uid, identity.gid) != (UID, UID) || resource.owner != Some((UID, UID)) {
            return Err(EACCES);
        }
        resource.volume = Some(Backing::SystemDirectory(Arc::new(directory)));
        Ok(())
    }

    /// The volume, for a path that no other grant owns.
    fn volume_at(&self, path: &[u8]) -> Result<Option<&Volume>, Pending> {
        if let Some(volume) = &self.shared
            && !path.contains(&0)
            && shared::resolve(path).is_some()
        {
            return Ok(Some(volume));
        }
        if !path.starts_with(ROOT) || path.contains(&0) {
            return Ok(None);
        }
        let Some(volume) = &self.volume else {
            return Ok(None);
        };
        if self.has_path(path) || self.private_child(path).is_some() {
            return Ok(None);
        }
        // An app volume answers only below its own private directories.
        if let Some(scope) = &volume.scope
            && !scope
                .iter()
                .any(|(prefix, _)| scoped(path, prefix).is_some())
        {
            return Ok(None);
        }
        if path.split(|byte| *byte == b'/').any(|part| part == b"..") {
            return Err(Pending("caminho com .. no volume de dados"));
        }
        if volume.apk_reader
            && !path
                .strip_suffix(b"/base.apk")
                .is_some_and(package_directory)
        {
            return Ok(None);
        }
        Ok(Some(volume))
    }

    pub(in crate::subsystems::linux) fn volume_open(
        &mut self,
        path: &[u8],
        flags: u32,
        mode: u32,
    ) -> Result<Option<i64>, Pending> {
        const KNOWN: u32 = 3
            | O_CREAT
            | O_EXCL
            | O_TRUNC
            | O_APPEND
            | O_NONBLOCK
            | O_SYNC
            | O_CLOEXEC
            | O_LARGEFILE
            | O_NOFOLLOW
            | O_DIRECTORY
            | O_PATH;
        let Some(volume) = self.volume_at(path)? else {
            return Ok(None);
        };
        if volume.apk_reader && flags & !(O_CLOEXEC | O_NOFOLLOW | O_LARGEFILE) != 0 {
            return Ok(Some(EACCES));
        }
        if flags & !KNOWN != 0 {
            return Err(Pending("openat: flags fora do volume de dados"));
        }
        let flags = if flags & O_PATH != 0 {
            flags & (O_PATH | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC)
        } else {
            flags
        };
        if flags & 3 == 3 || flags & (O_CREAT | O_DIRECTORY) == O_CREAT | O_DIRECTORY {
            return Ok(Some(EINVAL));
        }
        let Some(fd) = self.next_fd() else {
            return Ok(Some(-24));
        };
        let open = || -> Outcome<FileResource> {
            let file = volume.open(path, flags, mode)?;
            let metadata = file.metadata().map_err(host)?;
            let identity = volume.identity(&file)?;
            let status = status(metadata, &identity);
            Ok(FileResource {
                observed_inode: Some((status.metadata.dev(), status.metadata.ino())),
                owner: Some(status.owner),
                private_mode: Some(status.mode),
                file: Arc::new(file),
                system_mode: None,
                sealed: None,
                transferable: false,
                volume: Some(if volume.shared.is_some() {
                    Backing::Shared(Listing::default())
                } else {
                    Backing::Direct(Listing::default())
                }),
            })
        };
        let watched = self.watched();
        let existed = watched && self.volume_key(path).is_some();
        let resource = match open() {
            Ok(resource) => resource,
            Err(errno) => return Ok(Some(errno)),
        };
        // /proc/self/fd names the file by the path of the mount.
        let name = match volume.shared {
            Some(_) => shared::resolve(path).unwrap_or_default(),
            None => path.to_vec(),
        };
        self.opened.insert(
            fd,
            Descriptor {
                content: Content::File(resource),
                name,
                offset: 0,
                cloexec: flags & O_CLOEXEC != 0,
                status_flags: O_LARGEFILE
                    | flags & !(O_CREAT | O_EXCL | O_TRUNC | O_CLOEXEC | O_LARGEFILE),
            },
        );
        if watched {
            if !existed {
                self.volume_notify_parent(path, inotify::CREATE, 0);
            }
            self.notify_file(&self.opened[&fd], inotify::OPEN);
            if existed && flags & O_TRUNC != 0 {
                self.notify_file(&self.opened[&fd], inotify::MODIFY);
            }
        }
        Ok(Some(i64::from(fd)))
    }

    // PackageManagerServiceUtils checks each relative prefix before mkdir.
    // Resolve only metadata queries at the guest root, never at the host cwd.
    pub(in crate::subsystems::linux) fn data_lookup<'a>(&self, path: &'a [u8]) -> Cow<'a, [u8]> {
        if self.volume.is_some()
            && (path == b"data" || path.starts_with(b"data/"))
            && super::super::runtime::child_of_cwd(b"data").as_deref() == Some(b"/data")
        {
            return [b"/".as_slice(), path].concat().into();
        }
        path.into()
    }

    pub(in crate::subsystems::linux) fn volume_status(
        &self,
        path: &[u8],
    ) -> Result<Option<Result<Status, i64>>, Pending> {
        Ok(self.volume_at(path)?.map(|volume| volume.status(path)))
    }

    pub(in crate::subsystems::linux) fn volume_access(
        &self,
        path: &[u8],
        wanted: u32,
    ) -> Result<Option<i64>, Pending> {
        Ok(self
            .volume_at(path)?
            .map(|volume| settle(volume.access(path, wanted))))
    }

    pub(in crate::subsystems::linux) fn volume_filesystem(
        &self,
        path: &[u8],
    ) -> Result<Option<Result<[u8; 120], i64>>, Pending> {
        // The mount point, which other grants may list, is on the volume too,
        // and so is a directory below it that the session published itself,
        // such as the cache of the app.
        if (is_root(path) || path.starts_with(ROOT) && self.has_path(path))
            && let Some(volume) = &self.volume
        {
            return Ok(Some(Ok(volume.filesystem())));
        }
        Ok(self
            .volume_at(path)?
            .map(|volume| volume.status(path).map(|_| volume.filesystem())))
    }

    fn volume_of(&self, resource: &FileResource) -> Option<&Volume> {
        if resource.in_shared_storage() {
            self.shared.as_ref()
        } else {
            self.volume.as_ref()
        }
    }

    /// statfs of an open file of the volume.
    pub(super) fn filesystem_of(&self, resource: &FileResource) -> Option<[u8; 120]> {
        let volume = self.volume_of(resource)?;
        resource.in_volume().then(|| volume.filesystem())
    }

    /// The file that a watch follows, when it is on a volume. Watching needs
    /// the right to read it.
    pub(in crate::subsystems::linux) fn volume_watch(
        &self,
        path: &[u8],
        only_directory: bool,
    ) -> Result<Option<Outcome<(u64, u64)>>, Pending> {
        const READ: u32 = 4;
        let Some(volume) = self.volume_at(path)? else {
            return Ok(None);
        };
        let watched = || {
            volume.beyond_passage(path)?;
            volume.access(path, READ)?;
            let metadata = volume.status(path)?.metadata;
            if only_directory && !metadata.is_dir() {
                return Err(-20); // ENOTDIR
            }
            Ok((metadata.dev(), metadata.ino()))
        };
        Ok(Some(watched()))
    }

    fn watched(&self) -> bool {
        (self.opened.values())
            .any(|fd| matches!(&fd.content, Content::Observer(observer) if observer.watching()))
    }

    fn volume_key(&self, path: &[u8]) -> Option<((u64, u64), u32)> {
        let metadata = self.volume_status(path).ok()??.ok()?.metadata;
        let kind = if metadata.is_dir() { inotify::ISDIR } else { 0 };
        Some(((metadata.dev(), metadata.ino()), kind))
    }

    /// Tell who watches the directory of `path` what happened to that name.
    fn volume_notify_parent(&self, path: &[u8], mask: u32, cookie: u32) {
        let path = path.strip_suffix(b"/").unwrap_or(path);
        let Some(slash) = path.iter().rposition(|&byte| byte == b'/') else {
            return;
        };
        if let Some((parent, _)) = self.volume_key(&path[..slash]) {
            self.notify_observers(parent, mask, &path[slash + 1..], cookie);
        }
    }

    /// The same for an open file, while the name is still its own or, as on
    /// Linux, after the file lost it.
    pub(super) fn volume_notify_name(
        &self,
        path: &[u8],
        file: &FileResource,
        key: (u64, u64),
        mask: u32,
    ) {
        if self.watched()
            && (self.volume_key(path).is_some_and(|(now, _)| now == key) || file.unlinked())
        {
            self.volume_notify_parent(path, mask, 0);
        }
    }

    /// A removed file ends its watches when nobody has it open any more.
    pub(super) fn volume_closed(&self, descriptor: &Descriptor) {
        if let Content::File(resource) = &descriptor.content
            && resource.in_volume()
            && self.watched()
            && resource.unlinked()
            && let Some(key) = resource.observed_inode
        {
            self.volume_forget(key);
        }
    }

    /// The directory of a watch that others may also change.
    pub(in crate::subsystems::linux) fn volume_followed(&self, path: &[u8]) -> Option<File> {
        let volume = self.volume_at(path).ok()??;
        volume.shared.as_ref()?;
        volume.open(path, O_DIRECTORY, 0).ok()
    }

    /// The name of this file is gone.
    fn volume_unlinked(&self, key: (u64, u64), kind: u32) {
        if kind == 0 {
            self.notify_observers(key, inotify::ATTRIB, &[], 0);
        }
        self.volume_forget(key);
    }

    fn volume_forget(&self, key: (u64, u64)) {
        if (self.opened.values()).any(|fd| {
            matches!(&fd.content, Content::File(file)
                if file.in_volume() && file.observed_inode == Some(key))
        }) {
            return;
        }
        for descriptor in self.opened.values() {
            if let Content::Observer(observer) = &descriptor.content {
                observer.forget(key);
            }
        }
    }

    fn volume_attributes_changed(&self, path: &[u8]) {
        if self.watched()
            && let Some((key, kind)) = self.volume_key(path)
        {
            self.volume_notify_parent(path, inotify::ATTRIB | kind, 0);
            self.notify_observers(key, inotify::ATTRIB | kind, &[], 0);
        }
    }

    pub(in crate::subsystems::linux) fn volume_make_directory(
        &self,
        path: &[u8],
        mode: u32,
    ) -> Result<Option<i64>, Pending> {
        // ActivityThread.setupGraphicsSupport also tries the default cache
        // before unlock. This Direct Boot worker only holds DE capabilities.
        if self.guest_uid() == 10010 && path == b"/data/user/0/dev.aether.home/cache" {
            return Ok(Some(EACCES));
        }
        if matches!(self.guest_uid(), 10009 | 10010)
            && self.by_path(path).is_some_and(|resource| {
                resource.owner == Some((self.guest_uid(), self.guest_uid() + 10000))
                    && resource.system_mode == Some(0o42771)
            })
        {
            return Ok(Some(-17)); // EEXIST on the pinned cache directory.
        }
        // artd is a read-only consumer of published APKs. Reject its
        // sibling oat directory without probing existence or granting
        // traversal. The caller handles the normal mkdirat error.
        if self.volume.as_ref().is_some_and(|v| v.apk_reader)
            && path.strip_suffix(b"/oat").is_some_and(package_directory)
        {
            return Ok(Some(EACCES));
        }
        // Whoever creates a whole path one component at a time, as VLC's media
        // library does, goes on only if what already exists says EEXIST.
        let named = path.strip_suffix(b"/").unwrap_or(path);
        if named == b"/storage" || self.shared.is_some() && shared::above_user(named) {
            return Ok(Some(EEXIST));
        }
        // Linux answers a mkdirat below an absent mount point with ENOENT.
        // ContextImpl.ensureExternalDirsExistOrFilter then reports the app's
        // external directory as unavailable, as on a device without that
        // volume. No host path is consulted.
        let mounted = self.shared.is_some() && shared::resolve(path).is_some();
        if external_storage(path) && !mounted && !self.has_path(path) {
            return Ok(Some(-errno::ENOENT));
        }
        // File.mkdirs climbs to the root after that failure; the root
        // always exists.
        if path == b"/" {
            return Ok(Some(-17)); // EEXIST
        }
        let made = (self.volume_at(path)?).map(|volume| settle(volume.make_directory(path, mode)));
        if made == Some(0) && self.watched() {
            self.volume_notify_parent(path, inotify::CREATE | inotify::ISDIR, 0);
        }
        Ok(made)
    }

    // libselinux walks the renamed package using fts and fstatat. Use the
    // pinned directory even if its original name has since been replaced.
    pub(in crate::subsystems::linux) fn apk_child_status(
        &self,
        fd: i32,
        name: &[u8],
    ) -> Result<Outcome<Status>, Pending> {
        let Some(descriptor) = self.opened.get(&fd) else {
            return Ok(Err(EBADF));
        };
        if !descriptor.name.starts_with(b"/data/app/") || !apk_tree_child(&descriptor.name, name) {
            return Err(Pending("relative stat outside APK directory"));
        }
        Ok((|| {
            let volume = self.volume.as_ref().ok_or(EACCES)?;
            let file = self.volume_file(fd, false).ok_or(EBADF)??;
            let directory = volume.enter(DirectoryFile::Borrowed(&file.file))?;
            if directory.identity.uid != UID
                || !matches!(directory.identity.label.as_str(), APK_DATA | APK_TEMP)
            {
                return Err(EACCES);
            }
            let found = volume.find(&directory, name)?;
            let metadata = &found.entry.metadata;
            if !(metadata.is_file() && metadata.nlink() == 1
                || metadata.is_dir() && name == b"lib"
                || metadata.is_dir() && descriptor.name.ends_with(b"/lib"))
                || found.identity.uid != UID
                || !matches!(found.identity.label.as_str(), APK_DATA | APK_TEMP)
            {
                return Err(EACCES);
            }
            volume.require(&found.identity.label, found.class(), GETATTR)?;
            Ok(status(found.entry.metadata, &found.identity))
        })())
    }

    // prepareStageDir and restoreconRecursive perform opposite transitions.
    pub(in crate::subsystems::linux) fn label_apk_stage(
        &self,
        path: &[u8],
        label: &[u8],
    ) -> Result<i64, Pending> {
        let stage = path
            .strip_prefix(b"/data/app/vmdl")
            .and_then(|s| s.strip_suffix(b".tmp"))
            .is_some_and(|s| !s.is_empty() && s.iter().all(u8::is_ascii_digit));
        let (source, target, class) = if stage {
            (APK_DATA, APK_TEMP, DIRECTORY)
        } else if let Some(class) = published_apk_entry(path) {
            (APK_TEMP, APK_DATA, class)
        } else {
            return Ok(EACCES);
        };
        if label.strip_suffix(&[0]) != Some(target.as_bytes()) {
            return Ok(EACCES);
        }
        let Some(volume) = self.volume_at(path)? else {
            return Ok(EACCES);
        };
        Ok(settle((|| {
            let (parent, name) = volume.parent(path)?;
            let found = volume.find(&parent, &name)?;
            let observed = &found.entry.metadata;
            if found.class() != class
                || parent.identity.uid != UID
                || parent.identity.label != APK_DATA
            {
                return Err(EACCES);
            }
            let file = if class == DIRECTORY {
                private_files::open_directory(&parent.file, &name).map_err(host)?
            } else {
                if !observed.is_file() || observed.nlink() != 1 {
                    return Err(EACCES);
                }
                private_files::open(&parent.file, &name, true, false, false).map_err(host)?
            };
            if inode(&file)? != (observed.dev(), observed.ino()) {
                return Err(EACCES);
            }
            let mut identity = Identity::of(&file).map_err(host)?;
            if identity.uid != UID || identity.gid != UID || identity.label != source {
                return Err(EACCES);
            }
            volume.require(source, class, RELABEL_FROM)?;
            volume.require(target, class, RELABEL_TO)?;
            identity.label = target.into();
            identity.record(&file).map_err(host)?;
            Ok(0)
        })()))
    }

    pub(in crate::subsystems::linux) fn apk_label(
        &self,
        path: &[u8],
    ) -> Result<Outcome<Vec<u8>>, Pending> {
        if !path.starts_with(b"/data/app/") {
            return Err(Pending("lgetxattr beyond APK directory"));
        }
        let volume = self
            .volume_at(path)?
            .ok_or(Pending("no private APK volume"))?;
        Ok((|| {
            let (parent, name) = volume.parent(path)?;
            let found = volume.find(&parent, &name)?;
            volume.require(&found.identity.label, found.class(), GETATTR)?;
            let mut bytes = found.identity.label.into_bytes();
            bytes.push(0);
            Ok(bytes)
        })())
    }

    pub(in crate::subsystems::linux) fn volume_user_serial(
        &self,
        path: &[u8],
        create: Option<&[u8]>,
    ) -> Result<Outcome<Vec<u8>>, Pending> {
        if !matches!(
            path,
            b"/data/user/0"
                | b"/data/user_de/0"
                | b"/data/system_de/0"
                | b"/data/system_ce/0"
                | b"/data/misc_ce/0"
        ) {
            return Err(Pending("user.serial fora dos diretórios do usuário"));
        }
        let volume = self
            .volume_at(path)?
            .ok_or(Pending("user.serial sem volume autorizado"))?;
        Ok(volume.user_serial(path, create))
    }

    pub(in crate::subsystems::linux) fn volume_set_times(
        &self,
        path: &[u8],
        times: std::fs::FileTimes,
    ) -> Result<i64, Pending> {
        let volume = self
            .volume_at(path)?
            .ok_or(Pending("utimensat sem volume autorizado"))?;
        // An app sets the times of any file of its own.
        if volume.scope.is_none()
            && volume.shared.is_none()
            && !matches!(path, b"/data/system/last-fstrim" | b"/data/system/job")
        {
            return Err(Pending(
                "utimensat fora dos registros de manutenção e JobStore",
            ));
        }
        let outcome = settle(volume.set_times(path, times));
        if outcome == 0 {
            self.volume_attributes_changed(path);
        }
        Ok(outcome)
    }

    /// futimens of an open file of the volume.
    pub(in crate::subsystems::linux) fn volume_set_open_times(
        &self,
        fd: i32,
        times: std::fs::FileTimes,
    ) -> Option<i64> {
        let resource = match self.volume_file(fd, false)? {
            Ok(resource) => resource,
            Err(errno) => return Some(errno),
        };
        let change = || {
            let class = if resource.private_regular() {
                FILE
            } else {
                DIRECTORY
            };
            let volume = self.volume_of(resource).ok_or(EIO)?;
            volume.may_set_attributes(&volume.identity(&resource.file)?, class)?;
            resource.file.set_times(times).map_err(host)?;
            self.notify_file(&self.opened[&fd], inotify::ATTRIB);
            Ok(0)
        };
        Some(settle(change()))
    }

    pub(in crate::subsystems::linux) fn volume_set_mode(
        &self,
        path: &[u8],
        mode: u32,
    ) -> Result<Option<i64>, Pending> {
        let set = (self.volume_at(path)?).map(|volume| settle(volume.set_mode(path, mode)));
        // The shared storage keeps the mode it computes.
        if set == Some(0) && shared::resolve(path).is_none() {
            self.volume_attributes_changed(path);
        }
        Ok(set)
    }

    pub(in crate::subsystems::linux) fn volume_remove(
        &self,
        path: &[u8],
        directory: bool,
    ) -> Result<Option<i64>, Pending> {
        let watched = (self.watched()).then(|| self.volume_key(path)).flatten();
        let removed = (self.volume_at(path)?).map(|volume| settle(volume.remove(path, directory)));
        if removed == Some(0)
            && let Some((key, kind)) = watched
        {
            self.volume_unlinked(key, kind);
            self.volume_notify_parent(path, inotify::DELETE | kind, 0);
        }
        Ok(removed)
    }

    /// A new link. Android refuses it in the shared storage. The private
    /// volume answers as a filesystem without links, because following one
    /// would need every path here to be resolved again.
    pub(in crate::subsystems::linux) fn volume_link(
        &self,
        path: &[u8],
    ) -> Result<Option<i64>, Pending> {
        Ok(self.volume_at(path)?.map(|volume| {
            if volume.shared.is_some() {
                EACCES
            } else if volume.status(path).is_ok() {
                EEXIST
            } else {
                EPERM
            }
        }))
    }

    pub(in crate::subsystems::linux) fn volume_rename(
        &mut self,
        old: &[u8],
        new: &[u8],
        replace: bool,
    ) -> Result<Option<i64>, Pending> {
        let watched = self.watched();
        let kind = (watched.then(|| self.volume_key(old)).flatten()).map_or(0, |(_, kind)| kind);
        let replaced = watched.then(|| self.volume_key(new)).flatten();
        let moved = match (self.volume_at(old)?, self.volume_at(new)?) {
            (None, None) => return Ok(None),
            (Some(from), Some(to)) if from.shared.is_some() != to.shared.is_some() => {
                return Ok(Some(-18)); // EXDEV
            }
            (Some(volume), Some(_)) => match volume.rename(old, new, replace) {
                Ok(moved) => moved,
                Err(errno) => return Ok(Some(errno)),
            },
            // What another grant owns never leaves it.
            _ => return Ok(Some(-18)), // EXDEV
        };
        let old = shared::resolve(old).map_or(Cow::Borrowed(old), Cow::Owned);
        let new = shared::resolve(new).map_or(Cow::Borrowed(new), Cow::Owned);
        for descriptor in self.opened.values_mut() {
            if descriptor.name == *old
                && matches!(&descriptor.content, Content::File(f)
                    if f.in_volume() && f.observed_inode == Some(moved))
            {
                descriptor.name = new.to_vec();
            }
        }
        if watched {
            self.move_cookie = self.move_cookie.wrapping_add(1).max(1);
            self.volume_notify_parent(&old, inotify::MOVED_FROM | kind, self.move_cookie);
            self.volume_notify_parent(&new, inotify::MOVED_TO | kind, self.move_cookie);
            let replaced = replaced.filter(|(key, _)| *key != moved);
            if let Some((key, 0)) = replaced {
                self.notify_observers(key, inotify::ATTRIB, &[], 0);
            }
            self.notify_observers(moved, inotify::MOVE_SELF, &[], 0);
            if let Some((key, _)) = replaced {
                self.volume_forget(key);
            }
        }
        Ok(Some(0))
    }

    fn volume_file(&self, fd: i32, writable: bool) -> Option<Outcome<&FileResource>> {
        let descriptor = self.opened.get(&fd)?;
        let Content::File(resource) = &descriptor.content else {
            return None;
        };
        if !resource.in_volume() {
            return None;
        }
        let flags = descriptor.status_flags;
        Some(if flags & O_PATH != 0 || (writable && flags & 3 == 0) {
            Err(EBADF)
        } else {
            Ok(resource)
        })
    }

    /// fchmod of an open file of the volume.
    pub(in crate::subsystems::linux) fn volume_set_open_mode(
        &self,
        fd: i32,
        mode: u32,
    ) -> Option<i64> {
        let resource = match self.volume_file(fd, false)? {
            Ok(resource) => resource,
            Err(errno) => return Some(errno),
        };
        if resource.in_shared_storage() {
            return Some(0);
        }
        let change = || {
            let mut identity = Identity::of(&resource.file).map_err(host)?;
            let class = if resource.private_regular() {
                FILE
            } else {
                DIRECTORY
            };
            self.volume
                .as_ref()
                .ok_or(EIO)?
                .may_set_attributes(&identity, class)?;
            identity.mode = mode & 0o7777;
            identity.record(&resource.file).map_err(host)?;
            self.notify_file(&self.opened[&fd], inotify::ATTRIB);
            Ok(0)
        };
        Some(settle(change()))
    }

    /// An app maps its own files, as MappedByteBuffer does. The index of a
    /// SQLite log keeps its own rules.
    pub(super) fn data_mapping(&self, fd: i32) -> Option<MappingSource> {
        let resource = self.volume_file(fd, false)?.ok()?;
        let descriptor = &self.opened[&fd];
        let volume = self.volume_of(resource)?;
        if (volume.scope.is_none() && volume.shared.is_none())
            || !resource.private_regular()
            || descriptor.name.ends_with(b"-shm")
        {
            return None;
        }
        let identity = volume.identity(&resource.file).ok()?;
        volume.require(&identity.label, FILE, MAP).ok()?;
        Some(MappingSource::Data {
            file: Arc::clone(&resource.file),
            name: Arc::from(descriptor.name.as_slice()),
            access: descriptor.status_flags & 3,
        })
    }

    pub(super) fn volume_sync(&self, fd: i32) -> Option<i64> {
        let descriptor = self.opened.get(&fd)?;
        if let Content::File(resource) = &descriptor.content
            && let Some(Backing::SystemDirectory(directory)) = &resource.volume
        {
            return Some(settle(
                private_files::flush(directory)
                    .and_then(|()| private_files::flush(&resource.file))
                    .map(|()| 0)
                    .map_err(host),
            ));
        }
        Some(settle(self.volume_file(fd, false)?.and_then(|resource| {
            private_files::flush(&resource.file).map_err(host)?;
            Ok(0)
        })))
    }

    /// Write at the cursor, or at an offset that leaves it alone.
    pub(in crate::subsystems::linux) fn volume_write(
        &self,
        fd: i32,
        bytes: &[u8],
        offset: Option<u64>,
    ) -> Option<i64> {
        use std::{
            io::{Seek, Write},
            os::unix::fs::FileExt,
        };
        let resource = match self.volume_file(fd, true)? {
            Ok(resource) => resource,
            Err(errno) => return Some(errno),
        };
        let write = || {
            let mut file = &*resource.file;
            let append = self.opened[&fd].status_flags & O_APPEND != 0;
            let at = match (append, offset) {
                (true, _) => file.metadata().map_err(host)?.len(),
                (false, Some(offset)) => offset,
                (false, None) => file.stream_position().map_err(host)?,
            };
            if at.saturating_add(bytes.len() as u64) > MAX_FILE_SIZE {
                return Err(EFBIG);
            }
            let written = match offset {
                // Linux pwrite64 on O_APPEND appends without moving the
                // shared cursor. Darwin pwrite honors its explicit offset.
                // Keep the host append atomic. FILES excludes concurrent use
                // of this private open description, including guest dup aliases.
                Some(_) if append => {
                    let saved = file.stream_position().map_err(host)?;
                    let n = file.write(bytes).map_err(host)?;
                    file.seek(io::SeekFrom::Start(saved)).map_err(host)?;
                    Ok(n)
                }
                Some(offset) => file.write_at(bytes, offset),
                None => file.write(bytes),
            };
            written.map(|count| count as i64).map_err(host)
        };
        let outcome = settle(write());
        #[cfg(feature = "recovery-fault")]
        if outcome == 24 && bytes.len() == 24 {
            self.interrupt_recovery_frame(fd, offset);
        }
        if outcome > 0 {
            self.notify_file(&self.opened[&fd], inotify::MODIFY);
        }
        Some(outcome)
    }

    pub(super) fn apk_snapshot(&self, fd: i32) -> Outcome<super::super::memory::FileMapping> {
        let resource = self.volume_file(fd, false).ok_or(EBADF)??;
        let descriptor = &self.opened[&fd];
        if descriptor.status_flags & 3 != 0
            || !resource.private_regular()
            || resource.sealed.is_some()
            || !descriptor.name.starts_with(b"/data/app/")
            || !descriptor.name.ends_with(b".apk")
        {
            return Err(EACCES);
        }
        let identity = Identity::of(&resource.file).map_err(host)?;
        let published = descriptor
            .name
            .strip_suffix(b"/base.apk")
            .is_some_and(package_directory);
        if identity.uid != UID
            || identity.gid != UID
            || !(identity.label == APK_TEMP || published && identity.label == APK_DATA)
        {
            return Err(EACCES);
        }
        let volume = self.volume.as_ref().ok_or(EACCES)?;
        volume.require(&identity.label, FILE, READ | MAP)?;
        let file = private_files::readonly_clone(
            &volume.root,
            &resource.file,
            &deleted_name().map_err(host)?,
        )
        .map_err(host)?;
        Ok(super::super::memory::FileMapping {
            file: Arc::new(file),
            name: Arc::from(descriptor.name.as_slice()),
            relro: None,
            late: None,
        })
    }

    pub(super) fn writable_stage(&self, fd: i32) -> Outcome<&FileResource> {
        let resource = self.volume_file(fd, true).ok_or(EBADF)??;
        if !resource.private_regular() || resource.sealed.is_some() {
            return Err(EACCES);
        }
        let identity = Identity::of(&resource.file).map_err(host)?;
        if identity.uid != UID || identity.label != "u:object_r:apk_tmp_file:s0" {
            return Err(EACCES);
        }
        self.volume
            .as_ref()
            .ok_or(EACCES)?
            .require(&identity.label, FILE, WRITE)?;
        Ok(resource)
    }

    /// The label of a file with its final NUL, and nothing in place of the one
    /// that every shared file has.
    pub(in crate::subsystems::linux) fn volume_label(
        &self,
        path: &[u8],
    ) -> Result<Option<Outcome<Option<Vec<u8>>>>, Pending> {
        let Some(volume) = self.volume_at(path)? else {
            return Ok(None);
        };
        let label = || {
            let (parent, name) = volume.parent(path)?;
            Ok(volume.shown_label(&volume.find(&parent, &name)?.identity))
        };
        Ok(Some(label()))
    }

    pub(in crate::subsystems::linux) fn volume_open_label(
        &self,
        fd: i32,
    ) -> Option<Outcome<Option<Vec<u8>>>> {
        let resource = match self.volume_file(fd, false)? {
            Ok(resource) => resource,
            Err(errno) => return Some(Err(errno)),
        };
        let volume = self.volume_of(resource)?;
        let identity = volume.identity(&resource.file);
        Some(identity.map(|identity| volume.shown_label(&identity)))
    }

    /// fchown by an app. It has no capability to give a file away, so only
    /// the owner and group that the file already has are accepted.
    pub(super) fn volume_set_open_owner(&self, fd: i32, uid: u32, gid: u32) -> Option<i64> {
        const KEEP: u32 = u32::MAX;
        let resource = self.volume_file(fd, false)?.ok()?;
        let volume = self.volume_of(resource)?;
        volume.scope.as_ref()?;
        let change = || {
            let now = volume.identity(&resource.file)?;
            if ![KEEP, now.uid].contains(&uid) || ![KEEP, now.gid].contains(&gid) {
                return Err(EPERM);
            }
            Ok(0)
        };
        Some(settle(change()))
    }

    /// posix_fallocate of a data file of the app. `None` for the other files.
    pub(in crate::subsystems::linux) fn volume_allocate(
        &self,
        fd: i32,
        mode: u32,
        offset: i64,
        length: i64,
    ) -> Option<i64> {
        const ENOSPC: i64 = -28;
        const EOPNOTSUPP: i64 = -95;
        let resource = self.volume_file(fd, true)?.ok()?;
        let volume = self.volume_of(resource)?;
        volume.scope.as_ref()?;
        let allocate = || {
            let end = u64::try_from(offset)
                .ok()
                .zip(u64::try_from(length).ok().filter(|length| *length > 0))
                .and_then(|(offset, length)| offset.checked_add(length))
                .ok_or(EINVAL)?;
            if !resource.private_regular() {
                return Err(EINVAL);
            }
            if mode != 0 {
                return Err(EOPNOTSUPP);
            }
            if end > MAX_FILE_SIZE {
                return Err(EFBIG);
            }
            let _guard = volume.resize_guard(&resource.file)?;
            let size = resource.file.metadata().map_err(host)?.len();
            if end > size {
                let space = private_files::space(&volume.root).map_err(host)?;
                if end - size > space.available.saturating_mul(space.block) {
                    return Err(ENOSPC);
                }
                volume.recovery.borrow().allow_resize(&resource.file, end)?;
                resource.file.set_len(end).map_err(host)?;
                self.notify_file(&self.opened[&fd], inotify::MODIFY);
            }
            Ok(0)
        };
        Some(settle(allocate()))
    }

    /// Whether this process is an app with its own private directories.
    pub(in crate::subsystems::linux) fn has_app_volume(&self) -> bool {
        (self.volume.as_ref()).is_some_and(|volume| volume.scope.is_some())
    }

    /// PackageInstaller requests mode zero, offset zero on a new staging file.
    pub(in crate::subsystems::linux) fn allocate_stage(
        &self,
        fd: i32,
        mode: u32,
        offset: i64,
        length: i64,
    ) -> i64 {
        if let Some(outcome) = self.volume_allocate(fd, mode, offset, length) {
            return outcome;
        }
        if offset < 0 || length <= 0 {
            return EINVAL;
        }
        if mode != 0 || offset != 0 {
            return -95;
        }
        if length as u64 > MAX_FILE_SIZE {
            return EFBIG;
        }
        let allocate = || {
            let resource = self.writable_stage(fd)?;
            private_files::allocate_empty(&resource.file, length).map_err(host)?;
            self.notify_file(&self.opened[&fd], inotify::MODIFY);
            Ok(0)
        };
        settle(allocate())
    }

    pub(in crate::subsystems::linux) fn volume_truncate(
        &self,
        fd: i32,
        length: i64,
    ) -> Option<i64> {
        let resource = match self.volume_file(fd, true)? {
            Ok(resource) if resource.private_regular() => resource,
            Ok(_) => return Some(EINVAL),
            // A descriptor open only for reading.
            Err(_) if self.resource(fd).is_some() => return Some(EINVAL),
            Err(errno) => return Some(errno),
        };
        let truncate = || {
            let length = u64::try_from(length).map_err(|_| EINVAL)?;
            if length > MAX_FILE_SIZE {
                return Err(EFBIG);
            }
            let volume = self.volume_of(resource).ok_or(EIO)?;
            let _guard = volume.resize_guard(&resource.file)?;
            volume.recovery.borrow().allow_resize(&resource.file, length)?;
            resource.file.set_len(length).map_err(host)?;
            Ok(0)
        };
        let outcome = settle(truncate());
        if outcome == 0 {
            self.notify_file(&self.opened[&fd], inotify::MODIFY);
        }
        Some(outcome)
    }

    /// F_SETLK, or F_GETLK when the caller only asks.
    pub(in crate::subsystems::linux) fn volume_lock(
        &self,
        fd: i32,
        lock: RecordLock,
        ask: bool,
    ) -> Option<Result<RecordLock, i64>> {
        let resource = match self.volume_file(fd, false)? {
            Ok(resource) => resource,
            Err(errno) => return Some(Err(errno)),
        };
        let access = self.opened[&fd].status_flags & 3;
        let refused = match lock.kind {
            LockKind::Shared => access == 1,
            LockKind::Exclusive => access == 0,
            LockKind::None => false,
        };
        let apply = || {
            if refused && !ask {
                return Err(EBADF);
            }
            let volume = self.volume_of(resource).ok_or(EIO)?;
            let identity = volume.identity(&resource.file)?;
            volume.require(&identity.label, FILE, LOCK)?;
            if ask {
                return lock.conflict(&resource.file).map_err(host);
            }
            lock.set(&resource.file).map_err(host)?;
            Ok(lock)
        };
        Some(apply())
    }

    /// Start the listing of a directory of the volume again.
    pub(super) fn volume_rewind(&mut self, fd: i32) -> Option<i64> {
        let descriptor = self.opened.get_mut(&fd)?;
        let Content::File(resource) = &descriptor.content else {
            return None;
        };
        let listing = resource
            .volume_listing()
            .filter(|_| !resource.private_regular())?;
        *listing.lock().unwrap_or_else(|e| e.into_inner()) = None;
        descriptor.offset = 0;
        Some(0)
    }
}

/// The names of an open directory, as they were when the listing started.
pub(super) fn listed(file: &File, listing: &Listing) -> Result<Vec<(Vec<u8>, bool)>, i64> {
    let mut listing = listing.lock().unwrap_or_else(|e| e.into_inner());
    if listing.is_none() {
        let mut names = private_files::entries(file).map_err(host)?;
        names.retain(|(name, _)| !is_deleted_name(name));
        *listing = Some(names);
    }
    Ok(listing.clone().unwrap_or_default())
}

#[cfg(test)]
mod apk_tree_tests {
    use super::*;

    #[test]
    fn apk_tree_admits_only_the_native_library_layout() {
        let package: &[u8] =
            b"/data/app/~~AAAAAAAAAAAAAAAAAAAAAA==/dev.example.app-BBBBBBBBBBBBBBBBBBBBBB==";
        let join = |rest: &[u8]| [package, rest].concat();
        assert_eq!(published_apk_entry(package), Some(DIRECTORY));
        assert_eq!(published_apk_entry(&join(b"/base.apk")), Some(FILE));
        assert_eq!(published_apk_entry(&join(b"/lib")), Some(DIRECTORY));
        assert_eq!(published_apk_entry(&join(b"/lib/arm64")), Some(DIRECTORY));
        assert_eq!(
            published_apk_entry(&join(b"/lib/arm64/libx.so")),
            Some(FILE)
        );
        for other in [
            b"/oat".as_slice(),
            b"/lib/mips",
            b"/lib/arm64/libx.txt",
            b"/lib/arm64/sub/libx.so",
            b"/other.apk",
        ] {
            assert_eq!(published_apk_entry(&join(other)), None);
        }
        assert!(apk_tree_child(b"/data/app/vmdl1.tmp", b"lib"));
        assert!(apk_tree_child(b"/data/app/vmdl1.tmp/lib", b"arm64"));
        assert!(apk_tree_child(b"/data/app/vmdl1.tmp/lib/arm64", b"liba.so"));
        for (directory, name) in [
            (b"/data/app/vmdl1.tmp".as_slice(), b"oat".as_slice()),
            (b"/data/app/vmdl1.tmp/lib", b".."),
            (b"/data/app/vmdl1.tmp/lib/arm64", b"a/b.so"),
            (b"/data/app/vmdl1.tmp/lib/arm64", b"liba"),
        ] {
            assert!(!apk_tree_child(directory, name));
        }
    }
}

#[cfg(test)]
mod external_storage_tests {
    use super::external_storage;

    #[test]
    fn only_canonical_paths_below_the_external_mount_points_are_absent() {
        for path in [
            b"/sdcard".as_slice(),
            b"/sdcard/Android/data/org.example/files",
            b"/storage/emulated/0",
            b"/mnt/user/0",
        ] {
            assert!(external_storage(path), "{}", String::from_utf8_lossy(path));
        }
        for path in [
            b"/".as_slice(),
            b"/sdcardx",
            b"/storagex/a",
            b"/data/system",
            b"/sdcard/../data/system",
            b"/sdcard/./a",
            b"/sdcard//a",
            b"/storage/",
            b"/mnt/media_rw",
        ] {
            assert!(!external_storage(path), "{}", String::from_utf8_lossy(path));
        }
    }
}
