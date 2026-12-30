//! Creation, removal and inspection share the descriptor-based authority.
//! Installed probes must never call the creation or repair paths.
use super::*;
use crate::core::constants::android::apk::BASE_APK;
use crate::core::constants::android::storage as storage_paths;

impl AppData<'_> {
    pub(in super::super) fn remove_stage(&self, name: &str, path: &str) -> Result<(), Failure> {
        // A canonical positive session ID has no sign or leading zero.
        let id = name
            .strip_prefix("vmdl")
            .and_then(|s| s.strip_suffix(".tmp"))
            .filter(|s| matches!(s.as_bytes().first(), Some(b'1'..=b'9')))
            .and_then(|s| s.parse::<i32>().ok());
        if id.is_none() || path.strip_prefix(storage_paths::APP_DIR_PREFIX) != Some(name) {
            return Err(Failure::argument("expected private PackageInstaller stage"));
        }
        self.remove_stage_locked(name)
            .map_err(|e| Failure::io(&e, path))
    }

    fn remove_stage_locked(&self, name: &str) -> io::Result<()> {
        use crate::core::constants::android::storage::{APK_DATA as DATA, APK_TEMP as TEMP};
        const LIST: u32 = (1 << 1) | (1 << 4) | (1 << 18) | (1 << 28);
        const FILE: u16 = 6;
        const GETATTR_UNLINK: u32 = (1 << 4) | (1 << 11);
        let system = |i: &Identity| i.uid == AID_SYSTEM && i.gid == AID_SYSTEM;
        let parent = self.data.walk("app")?;
        let owner = parent.identity()?;
        if !system(&owner) || owner.label != DATA {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.require(DATA, REMOVE_NAME)?;
        // Android 15 rm_package_dir uses ignore_if_missing=true. The
        // installer can already have renamed this exact stage into place.
        // Only the initial lookup under the authorized parent is idempotent.
        let stage = match parent.open(name) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            other => other?,
        };
        let owner = stage.identity()?;
        if !system(&owner) || !matches!(owner.label.as_str(), DATA | TEMP) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.require(&owner.label, LIST | RMDIR)?;
        let apk = match stage.entries()?.as_slice() {
            [] => None,
            [(file, false)] if file == BASE_APK && owner.label == TEMP => {
                self.require(TEMP, REMOVE_NAME)?;
                let (identity, inode) = stage.single_file(file)?;
                if !system(&identity) || identity.label != TEMP {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
                (self.authorize)(TEMP, FILE, GETATTR_UNLINK)?;
                Some(inode)
            }
            _ => return Err(io::ErrorKind::PermissionDenied.into()),
        };
        parent.remove_stage(name, &stage, apk)
    }

    // Opening installed code never repairs ownership, walks app contents
    // or reconciles SDK sandboxes. Both roots must already be usable.
    pub(in super::super) fn installed_inodes(&self, app: AdmittedApp) -> io::Result<(u64, u64)> {
        let uid = FixturePrincipal::VisualProbe(app).uid();
        let sdk = i32::from(app.target_sdk());
        let seinfo = format!("{}:complete", default_se_info(sdk));
        let expected = Identity {
            uid,
            gid: uid,
            mode: home_mode(sdk),
            label: self.contexts.data_label(uid, &seinfo, app.package())?,
        };
        self.require(&expected.label, GETATTR_SEARCH)?;
        let inspect = |path: &str| -> io::Result<u64> {
            let parent = self.data.walk(path)?;
            self.require(&parent.identity()?.label, GETATTR_SEARCH)?;
            let dir = parent.open(app.package())?;
            if dir.identity()? != expected {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            dir.inode()
        };
        let ce = inspect(&ce_path(0))?;
        let de = inspect(&de_path(0))?;
        if ce == 0 || de == 0 || ce == de {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok((ce, de))
    }

    pub(in super::super) fn create_app_data(&self, args: &CreateArgs) -> Created {
        let mut created = Created {
            ce_inode: -1,
            de_inode: -1,
            status: Ok(()),
        };
        created.status = self.create_locked(args, &mut created);
        created
    }

    fn create_locked(&self, args: &CreateArgs, created: &mut Created) -> Result<(), Failure> {
        let user = check_user(args.user)?;
        check_volume(&args.uuid)?;
        check_package(&args.package)?;
        let app = u32::try_from(args.app)
            .ok()
            .filter(|app| *app < USER_RANGE)
            .ok_or_else(|| Failure::argument(format!("appId {} is malformed", args.app)))?;
        let uid = uid(user, app);
        if args.previous_app > 0 && args.previous_app != args.app {
            // Changing the owner of existing files is a path of its own.
            return Err(Failure::service(
                super::ENOSYS,
                "changing the app ID of existing data is not ported",
            ));
        }
        let package = args.package.as_str();

        if args.flags & STORAGE_CE != 0 {
            let directory = self
                .create_data_directory(&ce_path(user), uid, args)
                .and_then(|(directory, caches)| {
                    // Caches can then be found while names are encrypted.
                    let names = [(c"cache", INODE_CACHE), (c"code_cache", INODE_CODE_CACHE)];
                    for (cache, (name, attribute)) in caches.iter().zip(names) {
                        let inode = directory.named_inode(name, cache)?;
                        if directory.noted_inode(attribute)? != Some(inode) {
                            directory.note_inode(attribute, inode)?;
                        }
                    }
                    Ok(directory.inode()? as i64)
                });
            created.ce_inode =
                directory.map_err(|e| Failure::io(&e, format!("CE data of {package}")))?;
        }
        if args.flags & STORAGE_DE != 0 {
            let (directory, _) = self
                .create_data_directory(&de_path(user), uid, args)
                .map_err(|e| Failure::io(&e, format!("DE data of {package}")))?;
            self.prepare_profiles(package, user, app)
                .map_err(|e| Failure::io(&e, format!("profiles of {package}")))?;
            created.de_inode = directory
                .inode()
                .map_err(|e| Failure::io(&e, format!("DE data of {package}")))?
                as i64;
        }
        // Upstream retries both through reconcileSdkData, so neither fails the call.
        for path in sandbox_paths(user, args.flags) {
            let result = if args.flags & STORAGE_SDK == 0 {
                self.destroy(&path, package)
            } else if (FIRST_APP..=LAST_APP).contains(&app) {
                self.data
                    .walk(&path)
                    .and_then(|parent| {
                        self.prepare(&parent, package, 0o751, AID_SYSTEM, AID_SYSTEM)
                    })
                    .map(|_| ())
            } else {
                Ok(()) // no SDK sandbox runs for this app
            };
            if let Err(error) = result {
                // Preserve the successful inodes even if the warning cannot be written.
                use std::io::Write;
                let _ = writeln!(
                    io::stderr(),
                    "level=WARN event=installd.io operation=sdk-sandbox kind={:?}",
                    error.kind()
                );
            }
        }
        Ok(())
    }

    /// `createAppDataDirs`: the home, then its `cache` and `code_cache`.
    fn create_data_directory(
        &self,
        parent: &str,
        uid: u32,
        args: &CreateArgs,
    ) -> io::Result<(Directory, [Directory; 2])> {
        let parent = self.data.walk(parent)?;
        let label = self.contexts.data_label(uid, &args.seinfo, &args.package)?;
        let mode = home_mode(args.target_sdk);
        let (directory, expected, created) =
            self.prepare(&parent, &args.package, mode, uid, uid)?;
        // Each cache with whether this call created it.
        let cache = |name: &str| -> io::Result<(Directory, bool)> {
            if let Some(cache) = open_optional(&directory, name)? {
                self.repair_cache(&cache, uid)?;
                return Ok((cache, false));
            }
            self.create_directory(&directory, name, CACHE_MODE, uid, cache_gid(uid))
                .map(|(cache, _)| (cache, true))
        };
        let caches = [cache("cache")?, cache("code_cache")?];
        // Cache repair can walk descendants. The handle pins the home, but
        // its Android identity can change independently of the inode.
        directory.verify_identity(&expected)?;
        // Only a changed label costs a walk over the contents.
        if created || expected.label != label {
            self.relabel_tree(&directory, &label)?;
        } else {
            for (cache, _) in caches.iter().filter(|(_, fresh)| *fresh) {
                self.relabel_tree(cache, &label)?;
            }
        }
        Ok((directory, caches.map(|(cache, _)| cache)))
    }

    /// `fs_prepare_dir_strict`: the pinned directory, identity and whether
    /// this operation created it. A new one needs a full relabel pass.
    pub(super) fn prepare(
        &self,
        parent: &Directory,
        name: &str,
        mode: u32,
        uid: u32,
        gid: u32,
    ) -> io::Result<(Directory, Identity, bool)> {
        if let Some(existing) = open_optional(parent, name)? {
            let found = existing.identity()?;
            if (found.uid, found.gid) != (uid, gid) {
                return Err(io::Error::from_raw_os_error(EPERM));
            }
            return Ok((existing, found, false));
        }
        let (directory, identity) = self.create_directory(parent, name, mode, uid, gid)?;
        Ok((directory, identity, true))
    }

    /// Called after an absent lookup. The exclusive rename still refuses
    /// a name that has appeared since the lookup, without adopting it.
    fn create_directory(
        &self,
        parent: &Directory,
        name: &str,
        mode: u32,
        uid: u32,
        gid: u32,
    ) -> io::Result<(Directory, Identity)> {
        // A new directory takes the label of its parent.
        let label = parent.identity()?.label;
        self.require(&label, ADD_NAME)?;
        self.require(&label, CREATE)?;
        let identity = Identity {
            uid,
            gid,
            mode,
            label,
        };
        Ok((parent.create(name, &identity)?, identity))
    }

    /// `prepare_app_cache_dir` for a cache that already exists.
    fn repair_cache(&self, cache: &Directory, uid: u32) -> io::Result<()> {
        let mut identity = cache.identity()?;
        if identity.uid != uid {
            return Err(io::Error::from_raw_os_error(EPERM));
        }
        let gid = cache_gid(uid);
        if (identity.gid, identity.mode) == (gid, CACHE_MODE) {
            return Ok(());
        }
        for name in subdirectories(cache)? {
            self.force_cache_group(&cache.open(&name)?, gid)?;
        }
        self.require(&identity.label, SETATTR)?;
        (identity.gid, identity.mode) = (gid, CACHE_MODE);
        cache.set_identity(&identity)
    }

    fn force_cache_group(&self, directory: &Directory, gid: u32) -> io::Result<()> {
        for name in subdirectories(directory)? {
            self.force_cache_group(&directory.open(&name)?, gid)?;
        }
        let mut identity = directory.identity()?;
        self.require(&identity.label, SETATTR)?;
        (identity.gid, identity.mode) = (gid, CACHE_MODE);
        directory.set_identity(&identity)
    }

    /// The top directory changes last, so an interrupted walk starts again.
    fn relabel_tree(&self, directory: &Directory, label: &str) -> io::Result<()> {
        for name in subdirectories(directory)? {
            self.relabel_tree(&directory.open(&name)?, label)?;
        }
        self.relabel(directory, label)
    }

    fn relabel(&self, directory: &Directory, label: &str) -> io::Result<()> {
        let mut identity = directory.identity()?;
        if identity.label == label {
            return Ok(());
        }
        self.require(&identity.label, RELABEL_FROM)?;
        self.require(label, RELABEL_TO)?;
        identity.label = label.into();
        directory.set_identity(&identity)
    }

    /// `prepare_app_profile_dir`.
    fn prepare_profiles(&self, package: &str, user: u32, app: u32) -> io::Result<()> {
        let Some(shared) = shared_gid(app) else {
            return Ok(());
        };
        let uid = uid(user, app);
        let current = self.data.walk(&format!("misc/profiles/cur/{user}"))?;
        let (current, ..) = self.prepare(&current, package, 0o700, uid, uid)?;
        self.relabel(&current, PROFILE_LABEL)?;

        // The reference profile is repaired rather than refused.
        let parent = self.data.walk(storage_paths::REFERENCE_PROFILES)?;
        let Some(reference) = open_optional(&parent, package)? else {
            return self
                .create_directory(&parent, package, 0o770, AID_SYSTEM, shared)
                .map(|_| ());
        };
        let mut identity = reference.identity()?;
        if (identity.uid, identity.gid, identity.mode) != (AID_SYSTEM, shared, 0o770) {
            self.require(&identity.label, SETATTR)?;
            (identity.uid, identity.gid, identity.mode) = (AID_SYSTEM, shared, 0o770);
            reference.set_identity(&identity)?;
        }
        Ok(())
    }

    /// Delete one directory of `parent`, if it exists.
    fn destroy(&self, parent: &str, name: &str) -> io::Result<()> {
        let parent = match self.data.walk(parent) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            parent => parent?,
        };
        match open_optional(&parent, name)? {
            Some(directory) => self.delete(&parent, name, &directory),
            None => Ok(()),
        }
    }

    pub(super) fn delete(
        &self,
        parent: &Directory,
        name: &str,
        directory: &Directory,
    ) -> io::Result<()> {
        let from = parent.identity()?;
        self.require(&from.label, REMOVE_NAME)?;
        let target = directory.identity()?;
        self.require(&target.label, RMDIR)?;
        // Both policy calls may have waited on another process.
        parent.verify_identity(&from)?;
        directory.verify_identity(&target)?;
        parent.remove_pinned(name, directory)
    }
}
