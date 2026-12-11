//! The `/data` tree of one session, reached only through open directories.
//!
//! macOS does not let an ordinary process give a file to another user. Every
//! host directory stays 0700 for the person running Aether, and the identity
//! Android sees is recorded with the inode.
use crate::platforms::{private_files, process};
use std::{fs::File, io, os::unix::fs::MetadataExt};

const IDENTITY: &std::ffi::CStr = c"aether.android.inode";
const DELETED: &str = "==deleted==";

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Identity {
    pub(super) uid: u32,
    pub(super) gid: u32,
    /// Permission bits, with set-group-ID.
    pub(super) mode: u32,
    pub(super) label: String,
}

impl Identity {
    fn encode(&self) -> Vec<u8> {
        let Self {
            uid,
            gid,
            mode,
            label,
        } = self;
        format!("{uid} {gid} {mode:o} {label}").into_bytes()
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let mut words = std::str::from_utf8(bytes).ok()?.split(' ');
        let identity = Self {
            uid: words.next()?.parse().ok()?,
            gid: words.next()?.parse().ok()?,
            mode: u32::from_str_radix(words.next()?, 8).ok()?,
            label: words.next()?.to_owned(),
        };
        words.next().is_none().then_some(identity)
    }
}

/// A name upstream gives to a directory on its way out.
pub(super) fn is_deleted_name(name: &str) -> bool {
    name.ends_with(DELETED)
}

fn deleted_name() -> io::Result<String> {
    let mut nonce = [0; 16];
    process::entropy(&mut nonce)?;
    Ok(format!("{:032x}{DELETED}", u128::from_ne_bytes(nonce)))
}

pub(super) struct Directory(File);

impl Directory {
    /// Adopt the private directory the compositor hands over as `/data`.
    pub(super) fn root(file: File, identity: &Identity) -> io::Result<Self> {
        let metadata = file.metadata()?;
        // The handle already proves access; nobody else may share the directory.
        if !metadata.is_dir() || metadata.mode() & 0o7777 != 0o700 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let root = Self(file);
        root.set_identity(identity)?;
        Ok(root)
    }

    pub(super) fn open(&self, name: &str) -> io::Result<Self> {
        private_files::open_directory(&self.0, name.as_bytes()).map(Self)
    }

    pub(super) fn walk(&self, path: &str) -> io::Result<Self> {
        let mut directory = Self(self.0.try_clone()?);
        for name in path.split('/') {
            directory = directory.open(name)?;
        }
        Ok(directory)
    }

    /// Create a directory. It only appears under its name with an identity.
    pub(super) fn create(&self, name: &str, identity: &Identity) -> io::Result<Self> {
        let staging = deleted_name()?;
        private_files::make_directory(&self.0, staging.as_bytes())?;
        let publish = || {
            let directory = self.open(&staging)?;
            directory.set_identity(identity)?;
            private_files::rename(&self.0, staging.as_bytes(), &self.0, name.as_bytes(), false)?;
            Ok(directory)
        };
        publish().inspect_err(|_| {
            // A leftover carries the name cleanupInvalidPackageDirs removes.
            let _ = private_files::remove_directory(&self.0, staging.as_bytes());
        })
    }

    pub(super) fn identity(&self) -> io::Result<Identity> {
        private_files::attribute(&self.0, IDENTITY)?
            .and_then(|bytes| Identity::decode(&bytes))
            .ok_or_else(|| io::ErrorKind::InvalidData.into())
    }

    pub(super) fn set_identity(&self, identity: &Identity) -> io::Result<()> {
        private_files::set_attribute(&self.0, IDENTITY, &identity.encode())
    }

    pub(super) fn inode(&self) -> io::Result<u64> {
        Ok(self.0.metadata()?.ino())
    }

    /// Inode of a cache directory, kept on its parent.
    pub(super) fn noted_inode(&self, attribute: &std::ffi::CStr) -> io::Result<Option<u64>> {
        Ok(private_files::attribute(&self.0, attribute)?
            .and_then(|bytes| Some(u64::from_le_bytes(bytes.try_into().ok()?))))
    }

    pub(super) fn note_inode(&self, attribute: &std::ffi::CStr, inode: u64) -> io::Result<()> {
        private_files::set_attribute(&self.0, attribute, &inode.to_le_bytes())
    }

    pub(super) fn has_mark(&self, attribute: &std::ffi::CStr) -> io::Result<bool> {
        Ok(private_files::attribute(&self.0, attribute)?.is_some())
    }

    pub(super) fn mark(&self, attribute: &std::ffi::CStr) -> io::Result<()> {
        private_files::set_attribute(&self.0, attribute, &[])
    }

    /// Move one directory, under the same name, where nothing has that name.
    pub(super) fn hand_over(&self, name: &str, to: &Self) -> io::Result<()> {
        self.open(name)?;
        private_files::rename(&self.0, name.as_bytes(), &to.0, name.as_bytes(), false)
    }

    /// Names in the directory, and whether each is a directory. A name outside
    /// UTF-8 cannot have been created through this service.
    pub(super) fn entries(&self) -> io::Result<Vec<(String, bool)>> {
        private_files::entries(&self.0)?
            .into_iter()
            .map(|(name, directory)| {
                let name = String::from_utf8(name).map_err(|_| io::ErrorKind::InvalidData)?;
                Ok((name, directory))
            })
            .collect()
    }

    /// Take the directory out of its name at once, then delete the contents.
    pub(super) fn remove(&self, name: &str) -> io::Result<()> {
        self.open(name)?;
        let staging = deleted_name()?;
        private_files::rename(&self.0, name.as_bytes(), &self.0, staging.as_bytes(), false)?;
        remove_tree(&self.0, staging.as_bytes())
    }
}

/// Links are removed, never followed.
fn remove_tree(parent: &File, name: &[u8]) -> io::Result<()> {
    let directory = private_files::open_directory(parent, name)?;
    for (name, is_directory) in private_files::entries(&directory)? {
        if is_directory {
            remove_tree(&directory, &name)?;
        } else {
            private_files::remove(&directory, &name)?;
        }
    }
    private_files::remove_directory(parent, name)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::{DirBuilderExt, symlink},
        path::PathBuf,
    };

    pub(in super::super) struct Sandbox(pub(in super::super) PathBuf);

    impl Sandbox {
        pub(in super::super) fn new() -> Self {
            let mut nonce = [0; 8];
            process::entropy(&mut nonce).unwrap();
            let path = std::env::temp_dir().join(format!(
                "aether-installd-{:016x}",
                u64::from_ne_bytes(nonce)
            ));
            let mut builder = fs::DirBuilder::new();
            builder.mode(0o700).create(&path).unwrap();
            // The session directory and a neighbor that must stay out of reach.
            builder.create(path.join("data")).unwrap();
            builder.create(path.join("outside")).unwrap();
            fs::write(path.join("outside/secret"), b"host").unwrap();
            Self(path)
        }

        pub(in super::super) fn open(&self) -> File {
            File::open(self.0.join("data")).unwrap()
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            assert_eq!(fs::read(self.0.join("outside/secret")).unwrap(), b"host");
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    fn identity() -> Identity {
        Identity {
            uid: 1000,
            gid: 1000,
            mode: 0o2771,
            label: "u:object_r:system_data_file:s0:c512,c768".into(),
        }
    }

    #[test]
    fn identity_is_recorded_while_the_host_directory_stays_private() {
        let sandbox = Sandbox::new();
        let root = Directory::root(sandbox.open(), &identity()).unwrap();
        let made = root.create("com.example", &identity()).unwrap();
        assert_eq!(made.identity().unwrap(), identity());
        let reopened = root.open("com.example").unwrap();
        assert_eq!(reopened.identity().unwrap(), identity());
        assert_eq!(reopened.inode().unwrap(), made.inode().unwrap());
        assert_eq!(reopened.0.metadata().unwrap().mode() & 0o7777, 0o700);
        // Without a record the directory has no Android identity to report.
        fs::create_dir(sandbox.0.join("data/foreign")).unwrap();
        assert_eq!(
            root.open("foreign").unwrap().identity().unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        for bad in ["", "1 2 3", "1 2 8 x", "1 2 3 x y", "-1 2 3 x"] {
            assert_eq!(Identity::decode(bad.as_bytes()), None, "{bad}");
        }
    }

    #[test]
    fn names_and_links_never_leave_the_session() {
        let sandbox = Sandbox::new();
        let root = Directory::root(sandbox.open(), &identity()).unwrap();
        for name in ["", ".", "..", "../outside", "/etc", "a/b", "nul\0name"] {
            assert!(root.open(name).is_err(), "{name:?}");
            assert!(root.create(name, &identity()).is_err(), "{name:?}");
            assert!(root.remove(name).is_err(), "{name:?}");
        }
        // Failed creations leave nothing behind.
        assert!(root.entries().unwrap().is_empty());

        symlink("../outside", sandbox.0.join("data/link")).unwrap();
        assert!(root.open("link").is_err());
        assert!(root.create("link", &identity()).is_err());
        assert!(root.remove("link").is_err());
        assert!(root.walk("link/secret").is_err());

        let app = root.create("app", &identity()).unwrap();
        app.create("cache", &identity()).unwrap();
        symlink("../../outside", sandbox.0.join("data/app/out")).unwrap();
        symlink("/etc", sandbox.0.join("data/app/cache/etc")).unwrap();
        fs::write(sandbox.0.join("data/app/cache/file"), b"x").unwrap();
        root.remove("app").unwrap();
        assert_eq!(root.entries().unwrap(), [("link".to_owned(), false)]);
    }

    #[test]
    fn another_spelling_never_reaches_an_existing_directory() {
        let sandbox = Sandbox::new();
        let root = Directory::root(sandbox.open(), &identity()).unwrap();
        root.create("com.example", &identity()).unwrap();
        // On a case-sensitive volume the second name is simply free.
        let folded = sandbox.0.join("data/COM.EXAMPLE").exists();
        assert!(root.open("COM.EXAMPLE").is_err());
        assert!(root.remove("COM.EXAMPLE").is_err());
        assert_eq!(root.create("COM.EXAMPLE", &identity()).is_err(), folded);
        assert!(root.open("com.example").is_ok());
    }

    #[test]
    fn a_shared_directory_is_not_session_storage() {
        use std::os::unix::fs::PermissionsExt;
        let sandbox = Sandbox::new();
        fs::set_permissions(sandbox.0.join("data"), fs::Permissions::from_mode(0o755)).unwrap();
        assert!(Directory::root(sandbox.open(), &identity()).is_err());
        let file = File::open(sandbox.0.join("outside/secret")).unwrap();
        assert!(Directory::root(file, &identity()).is_err());
    }
}
