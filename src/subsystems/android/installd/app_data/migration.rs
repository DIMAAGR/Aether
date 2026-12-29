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
        let (ce, de) = (ce_path(user), de_path(user));
        let (target, source) = match flags & STORAGE_DE != 0 {
            true => (&de, &ce),
            false => (&ce, &de),
        };
        self.migrate(package, &ce, &de, target, source)
            .map_err(|e| Failure::io(&e, format!("default storage of {package}")))
    }

    pub(super) fn migrate(
        &self,
        package: &str,
        ce: &str,
        de: &str,
        target: &str,
        source: &str,
    ) -> io::Result<()> {
        let marked = |path: &str| -> io::Result<bool> {
            open_optional(&self.data.walk(path)?, package)?
                .map_or(Ok(false), |directory| directory.has_mark(DEFAULT_STORAGE))
        };
        // Without a mark on either, the data has always been in CE storage.
        if !marked(ce)? && !marked(de)? {
            let directory = self.data.walk(ce)?.open(package)?;
            self.require(&directory.identity()?.label, SETATTR)?;
            directory.mark(DEFAULT_STORAGE)?;
        }
        if marked(target)? {
            return Ok(());
        }
        let (target, source) = (self.data.walk(target)?, self.data.walk(source)?);
        let replaced = target.open(package)?;
        let moved = source.open(package)?;
        self.require(&moved.identity()?.label, MOVE)?;
        self.require(&source.identity()?.label, REMOVE_NAME)?;
        self.require(&target.identity()?.label, ADD_NAME)?;
        self.delete(&target, package, &replaced)?;
        source.hand_over(package, &target)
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
        let mut paths: Vec<String> = sandbox_paths(user, flags).collect();
        if flags & STORAGE_CE != 0 {
            paths.push(ce_path(user));
        }
        if flags & STORAGE_DE != 0 {
            paths.push(de_path(user));
        }
        for path in paths {
            let Ok(parent) = self.data.walk(&path) else {
                continue;
            };
            let entries = parent
                .entries()
                .map_err(|e| Failure::io(&e, path.clone()))?;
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
    pub(in super::super) fn fixup_app_data(&self, uuid: &Option<String>, flags: i32) -> Result<(), Failure> {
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
