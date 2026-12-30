//! The `/data` tree of one session, reached only through open directories.
//!
//! Every host directory stays 0700 for the person running Aether. Its inode
//! carries the identity Android sees.
use crate::core::constants::android::apk::BASE_APK;
use crate::{
    platforms::private_files,
    subsystems::android::inode::{Identity, deleted_name},
};
use std::{fs::File, io, os::unix::fs::MetadataExt};

pub(super) struct Directory(File);

impl Directory {
    /// Adopt the private directory the compositor hands over as `/data`.
    pub(super) fn root(file: File, identity: &Identity) -> io::Result<Self> {
        let root = Self::private(file)?;
        // Both the installer and the new-session worker enter here. Refusing
        // an occupied lease must not overwrite its Android identity xattr.
        root.require_empty()?;
        root.set_identity(identity)?;
        Ok(root)
    }

    pub(super) fn private(file: File) -> io::Result<Self> {
        let metadata = file.metadata()?;
        // The handle already proves access; nobody else may share the directory.
        if !metadata.is_dir() || metadata.mode() & 0o7777 != 0o700 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(Self(file))
    }

    pub(super) fn require_empty(&self) -> io::Result<()> {
        if !self.entries()?.is_empty() {
            return Err(io::ErrorKind::DirectoryNotEmpty.into());
        }
        Ok(())
    }

    pub(super) fn open(&self, name: &str) -> io::Result<Self> {
        private_files::open_directory(&self.0, name.as_bytes()).map(Self)
    }

    pub(super) fn walk(&self, path: &str) -> io::Result<Self> {
        // The caller pins the root for the first open. Empty components
        // still go through the same strict per-component validation.
        let mut names = path.split('/');
        let mut directory = self.open(names.next().unwrap_or_default())?;
        for name in names {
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
        Identity::of(&self.0)
    }

    pub(super) fn verify_identity(&self, expected: &Identity) -> io::Result<()> {
        expected.verify(&self.0)
    }

    pub(super) fn set_identity(&self, identity: &Identity) -> io::Result<()> {
        identity.record(&self.0)
    }

    pub(super) fn inode(&self) -> io::Result<u64> {
        Ok(self.0.metadata()?.ino())
    }

    /// The open handle survives a rename. Check the current name without
    /// following links before publishing a cache inode or removing a tree.
    pub(super) fn named_inode(&self, name: &std::ffi::CStr, child: &Self) -> io::Result<u64> {
        let pinned = child.0.metadata()?;
        let current = private_files::status_of_component(&self.0, name)?;
        if !pinned.is_dir()
            || current.st_dev as u64 != pinned.dev()
            || current.st_ino != pinned.ino()
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(pinned.ino())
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

    /// Compare open directories, including their device. Directory::open
    /// also enforces exact spelling on a case-insensitive volume.
    pub(super) fn verify_same(&self, held: &Self) -> io::Result<()> {
        let expected = held.0.metadata()?;
        let current = self.0.metadata()?;
        if (current.dev(), current.ino()) != (expected.dev(), expected.ino()) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }

    /// Removal of the old destination can take time. Check the source again
    /// and never report a different directory as successfully transferred.
    pub(super) fn hand_over(&self, name: &str, to: &Self, held: &Self) -> io::Result<()> {
        self.open(name)?.verify_same(held)?;
        private_files::rename(&self.0, name.as_bytes(), &to.0, name.as_bytes(), false)?;
        to.open(name)?.verify_same(held)
    }

    pub(super) fn single_file(&self, name: &str) -> io::Result<(Identity, u64)> {
        let entry = private_files::entry(&self.0, name.as_bytes())?;
        if !entry.metadata.is_file() || entry.metadata.nlink() != 1 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok((Identity::of_entry(&entry)?, entry.metadata.ino()))
    }

    // Never recurse into a package tree. An unexpected entry must leave
    // the directory present, even if added after enumeration.
    pub(super) fn remove_stage(
        &self,
        name: &str,
        stage: &Self,
        apk: Option<u64>,
    ) -> io::Result<()> {
        let inode = stage.inode()?;
        if self.open(name)?.inode()? != inode {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if let Some(expected) = apk {
            if stage.single_file(BASE_APK)?.1 != expected {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            private_files::remove(&stage.0, BASE_APK.as_bytes())?;
        }
        if self.open(name)?.inode()? != inode {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        private_files::remove_directory(&self.0, name.as_bytes())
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

    #[cfg(test)]
    pub(super) fn remove(&self, name: &str) -> io::Result<()> {
        self.remove_pinned(name, &self.open(name)?)
    }

    /// Only the directory checked by the policy may be retired. Preserve
    /// the exact-spelling check even on case-insensitive volumes.
    pub(super) fn remove_pinned(&self, name: &str, held: &Self) -> io::Result<()> {
        self.open(name)?.verify_same(held)?;
        let staging = deleted_name()?;
        private_files::rename(&self.0, name.as_bytes(), &self.0, staging.as_bytes(), false)?;
        self.finish_removal(name, &staging, held)
    }

    fn finish_removal(&self, name: &str, staging: &str, held: &Self) -> io::Result<()> {
        // The source name could have changed just before rename. Never
        // traverse a replacement or overwrite a newly occupied source.
        if let Err(error) = self.check_retired(staging.as_bytes(), held) {
            private_files::rename(&self.0, staging.as_bytes(), &self.0, name.as_bytes(), false)?;
            return Err(error);
        }
        self.remove_tree(staging.as_bytes(), held)
    }

    fn check_retired(&self, name: &[u8], held: &Self) -> io::Result<()> {
        let component = std::ffi::CString::new(name)?;
        self.named_inode(&component, held).map(drop)
    }

    /// Walk only pinned directories. Links are removed, never followed.
    fn remove_tree(&self, name: &[u8], directory: &Self) -> io::Result<()> {
        for (child, is_directory) in private_files::entries(&directory.0)? {
            if is_directory {
                let opened = Self(private_files::open_directory(&directory.0, &child)?);
                directory.remove_tree(&child, &opened)?;
            } else {
                private_files::remove(&directory.0, &child)?;
            }
        }
        self.check_retired(name, directory)?;
        private_files::remove_directory(&self.0, name)
    }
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
            crate::platforms::process::entropy(&mut nonce).unwrap();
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

    mod reconstrucao {
        use super::*;

        #[test]
        fn retirement_preserves_a_replacement_and_an_occupied_source() {
            for occupied in [false, true] {
                let sandbox = Sandbox::new();
                let parent = Directory(sandbox.open());
                let data = sandbox.0.join("data");
                let create = |name: &str, marker: &[u8]| {
                    fs::DirBuilder::new()
                        .mode(0o700)
                        .create(data.join(name))
                        .unwrap();
                    fs::write(data.join(name).join("marker"), marker).unwrap();
                };
                create("source", b"authorized");
                let held = parent.open("source").unwrap();
                fs::rename(data.join("source"), data.join("held")).unwrap();
                create("source", b"replacement");
                fs::rename(data.join("source"), data.join("staging")).unwrap();
                if occupied {
                    create("source", b"new");
                }
                assert!(parent.finish_removal("source", "staging", &held).is_err());
                assert_eq!(fs::read(data.join("held/marker")).unwrap(), b"authorized");
                if occupied {
                    assert_eq!(fs::read(data.join("source/marker")).unwrap(), b"new");
                    assert_eq!(
                        fs::read(data.join("staging/marker")).unwrap(),
                        b"replacement"
                    );
                } else {
                    assert_eq!(
                        fs::read(data.join("source/marker")).unwrap(),
                        b"replacement"
                    );
                    assert!(!data.join("staging").exists());
                }
            }
        }

        #[test]
        fn cache_must_still_name_the_pinned_directory() {
            let sandbox = Sandbox::new();
            let parent = Directory(sandbox.open());
            let path = sandbox.0.join("data/cache");
            fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
            let cache = parent.open("cache").unwrap();
            let held = cache.inode().unwrap();
            assert_eq!(parent.named_inode(c"cache", &cache).unwrap(), held);
            fs::rename(&path, sandbox.0.join("data/old")).unwrap();
            assert!(parent.named_inode(c"cache", &cache).is_err());
            symlink("old", &path).unwrap();
            assert!(parent.named_inode(c"cache", &cache).is_err());
            fs::remove_file(&path).unwrap();
            fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
            assert!(parent.named_inode(c"cache", &cache).is_err());
            let replacement = parent.open("cache").unwrap();
            assert_ne!(parent.named_inode(c"cache", &replacement).unwrap(), held);
        }

        #[test]
        fn home_identity_must_survive_cache_preparation() {
            let sandbox = Sandbox::new();
            let home = Directory(sandbox.open());
            let expected = identity();
            assert!(home.verify_identity(&expected).is_err());
            home.set_identity(&expected).unwrap();
            let other_writer = Directory(sandbox.open());
            for changed in [
                Identity {
                    uid: 1001,
                    ..expected.clone()
                },
                Identity {
                    gid: 1001,
                    ..expected.clone()
                },
                Identity {
                    mode: 0o700,
                    ..expected.clone()
                },
                Identity {
                    label: "u:object_r:other:s0".into(),
                    ..expected.clone()
                },
            ] {
                home.verify_identity(&expected).unwrap();
                other_writer.set_identity(&changed).unwrap();
                assert_eq!(
                    home.verify_identity(&expected).unwrap_err().kind(),
                    io::ErrorKind::PermissionDenied
                );
                assert_eq!(home.identity().unwrap(), changed);
                other_writer.set_identity(&expected).unwrap();
            }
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
