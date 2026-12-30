//! Existing data can move or be repaired only after fresh policy checks.
//! A successful removal does not imply that the subsequent transfer succeeded.
use super::*;

impl AppData<'_> {
    /// Move an app's data to the storage it asks for by default. PackageManager
    /// only calls this where the two storages share one encryption key.
    pub(in super::super) fn migrate_app_data(
        &self,
        uuid: &Option<String>,
        package: &str,
        user: i32,
        flags: i32,
    ) -> Result<(), Failure> {
        let user = check_user(user)?;
        check_volume(uuid)?;
        check_package(package)?;
        self.migrate(
            package,
            &ce_path(user),
            &de_path(user),
            flags & STORAGE_DE != 0,
        )
        .map_err(|e| Failure::io(&e, format!("default storage of {package}")))
    }

    pub(super) fn migrate(&self, package: &str, ce: &str, de: &str, to_de: bool) -> io::Result<()> {
        let inspect = |path: &str| {
            let parent = self.data.walk(path)?;
            let home = open_optional(&parent, package)?;
            let marked = home
                .as_ref()
                .map_or(Ok(false), |d| d.has_mark(DEFAULT_STORAGE))?;
            Ok::<_, io::Error>((parent, home, marked))
        };
        let (ce_parent, ce_home, ce_marked) = inspect(ce)?;
        if ce_marked && !to_de {
            return Ok(());
        }
        let (de_parent, de_home, de_marked) = inspect(de)?;
        if de_marked && to_de {
            return Ok(());
        }
        let ce_home = ce_home.ok_or(io::ErrorKind::NotFound)?;
        // Without a mark on either, the data has always been in CE storage.
        if !ce_marked && !de_marked {
            let initial = ce_home.identity()?;
            self.require(&initial.label, SETATTR)?;
            // A concurrent selection of DE invalidates the assumption that
            // neither storage has a default. Never add a second mark then.
            let (current, home, marked) = inspect(de)?;
            current.verify_same(&de_parent)?;
            match (&home, &de_home) {
                (Some(now), Some(held)) if !marked => now.verify_same(held)?,
                (None, None) => {}
                _ => return Err(io::ErrorKind::PermissionDenied.into()),
            }
            self.data.walk(ce)?.verify_same(&ce_parent)?;
            ce_parent.open(package)?.verify_same(&ce_home)?;
            ce_home.verify_identity(&initial)?;
            ce_home.mark(DEFAULT_STORAGE)?;
            if !to_de {
                return Ok(());
            }
        }
        let ce = (ce, ce_parent, ce_home);
        let de = (de, de_parent, de_home.ok_or(io::ErrorKind::NotFound)?);
        let ((from, source, moved), (to, target, replaced)) =
            if to_de { (ce, de) } else { (de, ce) };

        // All five decisions must refer to one set of identities. Calling
        // delete here would authorize the destination against a later read.
        let moving = moved.identity()?;
        let leaving = source.identity()?;
        let entering = target.identity()?;
        let retiring = replaced.identity()?;
        self.require(&moving.label, MOVE)?;
        self.require(&leaving.label, REMOVE_NAME)?;
        self.require(&entering.label, ADD_NAME)?;
        self.require(&entering.label, REMOVE_NAME)?;
        self.require(&retiring.label, RMDIR)?;

        let verify_transfer = || {
            self.data.walk(from)?.verify_same(&source)?;
            self.data.walk(to)?.verify_same(&target)?;
            source.verify_identity(&leaving)?;
            target.verify_identity(&entering)?;
            moved.verify_identity(&moving)?;
            if !moved.has_mark(DEFAULT_STORAGE)? {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            Ok::<_, io::Error>(())
        };
        verify_transfer()?;
        replaced.verify_identity(&retiring)?;
        if replaced.has_mark(DEFAULT_STORAGE)? {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        source.open(package)?.verify_same(&moved)?;
        target.remove_pinned(package, &replaced)?;
        verify_transfer()?;
        source.hand_over(package, &target, &moved)
    }

    /// Delete what a crash left halfway and any name no package can have. Like
    /// upstream, a directory that resists is reported and left.
    pub(in super::super) fn cleanup_invalid_package_dirs(
        &self,
        uuid: &Option<String>,
        user: i32,
        flags: i32,
    ) -> Result<(), Failure> {
        let user = check_user(user)?;
        check_volume(uuid)?;
        let homes = [STORAGE_CE, STORAGE_DE]
            .into_iter()
            .filter(|flag| flags & flag != 0)
            .map(|flag| {
                if flag == STORAGE_CE {
                    ce_path(user)
                } else {
                    de_path(user)
                }
            });
        for path in sandbox_paths(user, flags).chain(homes) {
            let Ok(parent) = self.data.walk(&path) else {
                continue;
            };
            let entries = parent.entries().map_err(|e| Failure::io(&e, path))?;
            for (name, is_directory) in entries {
                if !is_directory || (!is_deleted_name(name.as_bytes()) && valid_package(&name)) {
                    continue;
                }
                let deleted = parent
                    .open(&name)
                    .and_then(|directory| self.delete(&parent, &name, &directory));
                if let Err(error) = deleted {
                    // Rejected entry names can contain arbitrary text. Continue cleanup.
                    use std::io::Write;
                    let _ = writeln!(
                        io::stderr(),
                        "level=WARN event=installd.io operation=cleanup-invalid kind={:?}",
                        error.kind()
                    );
                }
            }
        }
        Ok(())
    }

    /// Give each cache the group its quota is counted against.
    pub(in super::super) fn fixup_app_data(
        &self,
        uuid: &Option<String>,
        flags: i32,
    ) -> Result<(), Failure> {
        check_volume(uuid)?;
        // The only user of the session.
        for path in [ce_path(0), de_path(0)] {
            self.fixup_user(&path, flags & FORCE != 0)
                .map_err(|e| Failure::io(&e, path))?;
        }
        Ok(())
    }

    fn fixup_user(&self, path: &str, force: bool) -> io::Result<()> {
        let user = self.data.walk(path)?;
        for package in subdirectories(&user)? {
            let package = user.open(&package)?;
            let owner = package.identity()?.uid;
            let noted = [
                package.noted_inode(INODE_CACHE)?,
                package.noted_inode(INODE_CODE_CACHE)?,
            ];
            for name in subdirectories(&package)? {
                let child = package.open(&name)?;
                let cache = matches!(name.as_str(), "cache" | "code_cache")
                    || noted.contains(&Some(child.inode()?));
                let expected = if cache { cache_gid(owner) } else { owner };
                self.fixup_group(&child, owner, expected, force)?;
            }
        }
        Ok(())
    }

    fn fixup_group(
        &self,
        directory: &Directory,
        owner: u32,
        expected: u32,
        force: bool,
    ) -> io::Result<()> {
        let mut identity = directory.identity()?;
        let belongs = identity.gid == owner || identity.gid == cache_gid(owner);
        let change = identity.gid != expected && belongs;
        // Any other group is nothing installd gave.
        if !change && !force {
            return Ok(());
        }
        for name in subdirectories(directory)? {
            self.fixup_group(&directory.open(&name)?, identity.uid, expected, force)?;
        }
        if change {
            self.require(&identity.label, SETATTR)?;
            identity.gid = expected;
            if expected == cache_gid(owner) {
                identity.mode = CACHE_MODE;
            }
            directory.set_identity(&identity)?;
        }
        Ok(())
    }
}
