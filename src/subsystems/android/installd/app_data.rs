//! Data directories of each app. Ported from `InstalldNativeService.cpp`,
//! `utils.cpp` and `fs.cpp` of Android 15 r1.
use super::{EPERM, Failure, seapp::SeappContexts, storage::Directory};
use crate::android::{
    admission::AdmittedApp, binder::FixturePrincipal, package::app_info::default_se_info,
};
use crate::subsystems::android::inode::{Identity, is_deleted_name};
use std::{ffi::CStr, io};

pub(super) const STORAGE_DE: i32 = 1;
pub(super) const STORAGE_CE: i32 = 2;
const STORAGE_SDK: i32 = 8;
const FORCE: i32 = 1 << 13;

const USER_RANGE: u32 = 100_000;
const AID_SYSTEM: u32 = 1000;
const FIRST_APP: u32 = 10_000;
const LAST_APP: u32 = 19_999;
const FIRST_CACHE_GID: u32 = 20_000;
const FIRST_SHARED_GID: u32 = 50_000;

const CACHE_MODE: u32 = 0o2771;
const MIN_RESTRICTED_HOME_SDK: i32 = 24;

const INODE_CACHE: &CStr = c"user.inode_cache";
const INODE_CODE_CACHE: &CStr = c"user.inode_code_cache";
const DEFAULT_STORAGE: &CStr = c"user.default";

/// `file_contexts` entry for `/data/misc/profiles/cur/<user>/<package>`.
const PROFILE_LABEL: &str = "u:object_r:user_profile_data_file:s0";

// SELinux directory class, by permission number minus one.
const DIRECTORY: u16 = 8;
const GETATTR_SEARCH: u32 = (1 << 4) | (1 << 28);
const CREATE: u32 = (1 << 3) | (1 << 4) | (1 << 5); // create, getattr, setattr
const ADD_NAME: u32 = (1 << 2) | (1 << 25) | (1 << 28); // write, add_name, search
const REMOVE_NAME: u32 = (1 << 2) | (1 << 26) | (1 << 28); // write, remove_name, search
const RMDIR: u32 = 1 << 29;
const MOVE: u32 = (1 << 13) | (1 << 27); // rename, reparent
const RELABEL_FROM: u32 = (1 << 4) | (1 << 7);
const RELABEL_TO: u32 = 1 << 8;
const SETATTR: u32 = (1 << 4) | (1 << 5);

#[derive(Debug, Default, PartialEq)]
pub(super) struct CreateArgs {
    pub(super) uuid: Option<String>,
    pub(super) package: String,
    pub(super) user: i32,
    pub(super) flags: i32,
    pub(super) app: i32,
    pub(super) previous_app: i32,
    pub(super) seinfo: String,
    pub(super) target_sdk: i32,
}

/// Each inode stays -1 until its storage is ready, even if a later step fails.
#[derive(Debug, PartialEq)]
pub(super) struct Created {
    pub(super) ce_inode: i64,
    pub(super) de_inode: i64,
    pub(super) status: Result<(), Failure>,
}

/// The rule upstream takes from PackageParser.java.
pub(super) fn valid_package(name: &str) -> bool {
    let (package, suffix) = match name.find('-') {
        Some(at) => name.split_at(at),
        None => (name, ""),
    };
    package.split('.').all(|segment| {
        segment.starts_with(|c: char| c.is_ascii_alphabetic())
            && segment
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
    }) && suffix
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '='))
}

fn check_package(name: &str) -> Result<(), Failure> {
    if valid_package(name) {
        return Ok(());
    }
    Err(Failure::argument(format!(
        "Package name {name} is malformed"
    )))
}

pub(super) fn check_user(user: i32) -> Result<u32, Failure> {
    match user as u32 {
        id if id < u32::MAX / USER_RANGE => Ok(id),
        _ => Err(Failure::service(
            super::EINVAL,
            format!("userId invalid: {user}"),
        )),
    }
}

/// The session has no adopted storage: only the internal volume exists.
fn check_volume(uuid: &Option<String>) -> Result<(), Failure> {
    match uuid.as_deref() {
        None => Ok(()),
        Some(uuid) if uuid.is_empty() || matches!(uuid, "." | "..") || uuid.contains('/') => {
            Err(Failure::argument(format!("UUID {uuid} is malformed")))
        }
        Some(uuid) => Err(Failure::service(
            super::ENOENT,
            format!("volume {uuid} is not in the session"),
        )),
    }
}

fn uid(user: u32, app: u32) -> u32 {
    user * USER_RANGE + app % USER_RANGE
}

/// Group of an app's cache. Without one of its own it is the app's UID.
fn cache_gid(uid: u32) -> u32 {
    match uid % USER_RANGE {
        app @ FIRST_APP..=LAST_APP => uid - app + (app - FIRST_APP + FIRST_CACHE_GID),
        _ => uid,
    }
}

/// Group dex2oat and profman run under.
fn shared_gid(app: u32) -> Option<u32> {
    match app {
        FIRST_APP..=LAST_APP => Some(app - FIRST_APP + FIRST_SHARED_GID),
        0..FIRST_APP => Some(app),
        _ => None,
    }
}

fn home_mode(target_sdk: i32) -> u32 {
    if target_sdk >= MIN_RESTRICTED_HOME_SDK {
        0o700
    } else {
        0o751
    }
}

fn ce_path(user: u32) -> String {
    match user {
        0 => "data".into(),
        user => format!("user/{user}"),
    }
}

fn de_path(user: u32) -> String {
    format!("user_de/{user}")
}

/// SDK sandbox data of device-encrypted or credential-encrypted storage.
fn sandbox_paths(user: u32, flags: i32) -> impl Iterator<Item = String> {
    [(STORAGE_CE, "misc_ce"), (STORAGE_DE, "misc_de")]
        .into_iter()
        .filter(move |(flag, _)| flags & flag != 0)
        .map(move |(_, storage)| format!("{storage}/{user}/sdksandbox"))
}

fn open_optional(directory: &Directory, name: &str) -> io::Result<Option<Directory>> {
    match directory.open(name) {
        Ok(found) => Ok(Some(found)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Subdirectories. Only installd writes here until an app process receives its
/// own storage, so anything else is refused instead of guessed.
fn subdirectories(directory: &Directory) -> io::Result<Vec<String>> {
    directory
        .entries()?
        .into_iter()
        .map(|(name, is_directory)| match is_directory {
            true => Ok(name),
            false => Err(io::ErrorKind::Unsupported.into()),
        })
        .collect()
}

pub(super) struct AppData<'a> {
    pub(super) data: Directory,
    pub(super) contexts: SeappContexts,
    /// Asks the session policy what the `installd` domain may do:
    /// target context, class, permissions.
    #[allow(clippy::type_complexity)]
    pub(super) authorize: Box<dyn Fn(&str, u16, u32) -> io::Result<()> + 'a>,
}

impl AppData<'_> {
    fn require(&self, label: &str, permissions: u32) -> io::Result<()> {
        (self.authorize)(label, DIRECTORY, permissions)
    }

    pub(super) fn remove_stage(&self, name: &str, path: &str) -> Result<(), Failure> {
        let id = name
            .strip_prefix("vmdl")
            .and_then(|s| s.strip_suffix(".tmp"))
            .and_then(|s| s.parse::<i32>().ok())
            .filter(|&id| id > 0);
        if !id.is_some_and(|id| name == format!("vmdl{id}.tmp"))
            || path != format!("/data/app/{name}")
        {
            return Err(Failure::argument("expected private PackageInstaller stage"));
        }
        self.remove_stage_locked(name)
            .map_err(|e| Failure::io(&e, path))
    }

    fn remove_stage_locked(&self, name: &str) -> io::Result<()> {
        const DATA: &str = "u:object_r:apk_data_file:s0";
        const TEMP: &str = "u:object_r:apk_tmp_file:s0";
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
            [(file, false)] if file == "base.apk" && owner.label == TEMP => {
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
    pub(super) fn installed_inodes(&self, app: AdmittedApp) -> io::Result<(u64, u64)> {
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

    pub(super) fn create_app_data(&self, args: &CreateArgs) -> Created {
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
                .and_then(|directory| {
                    // Caches can then be found while names are encrypted.
                    for (name, attribute) in
                        [("cache", INODE_CACHE), ("code_cache", INODE_CODE_CACHE)]
                    {
                        let inode = directory.open(name)?.inode()?;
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
            let directory = self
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
                eprintln!("installd: {path}/{package}: {error}");
            }
        }
        Ok(())
    }

    /// `createAppDataDirs`.
    fn create_data_directory(
        &self,
        parent: &str,
        uid: u32,
        args: &CreateArgs,
    ) -> io::Result<Directory> {
        let parent = self.data.walk(parent)?;
        let label = self.contexts.data_label(uid, &args.seinfo, &args.package)?;
        let mode = home_mode(args.target_sdk);
        let (directory, existing) = self.prepare(&parent, &args.package, mode, uid, uid)?;
        let mut fresh = Vec::new();
        for name in ["cache", "code_cache"] {
            match open_optional(&directory, name)? {
                Some(cache) => self.repair_cache(&cache, uid)?,
                None => fresh.push(self.create_directory(
                    &directory,
                    name,
                    CACHE_MODE,
                    uid,
                    cache_gid(uid),
                )?),
            }
        }
        // Only a changed label costs a walk over the contents.
        if !existing || directory.identity()?.label != label {
            self.relabel_tree(&directory, &label)?;
        } else {
            for cache in fresh {
                self.relabel_tree(&cache, &label)?;
            }
        }
        Ok(directory)
    }

    /// `fs_prepare_dir_strict`: return the pinned directory and whether
    /// it already existed. A new directory needs a full relabel pass.
    fn prepare(
        &self,
        parent: &Directory,
        name: &str,
        mode: u32,
        uid: u32,
        gid: u32,
    ) -> io::Result<(Directory, bool)> {
        if let Some(existing) = open_optional(parent, name)? {
            let found = existing.identity()?;
            if (found.uid, found.gid) != (uid, gid) {
                return Err(io::Error::from_raw_os_error(EPERM));
            }
            return Ok((existing, true));
        }
        Ok((self.create_directory(parent, name, mode, uid, gid)?, false))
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
    ) -> io::Result<Directory> {
        // A new directory takes the label of its parent.
        let label = parent.identity()?.label;
        self.require(&label, ADD_NAME)?;
        self.require(&label, CREATE)?;
        parent.create(
            name,
            &Identity {
                uid,
                gid,
                mode,
                label,
            },
        )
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
        let (current, _) = self.prepare(&current, package, 0o700, uid, uid)?;
        self.relabel(&current, PROFILE_LABEL)?;

        // The reference profile is repaired rather than refused.
        let parent = self.data.walk("misc/profiles/ref")?;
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

    fn delete(&self, parent: &Directory, name: &str, directory: &Directory) -> io::Result<()> {
        self.require(&parent.identity()?.label, REMOVE_NAME)?;
        self.require(&directory.identity()?.label, RMDIR)?;
        parent.remove(name)
    }

    /// Move an app's data to the storage it asks for by default. PackageManager
    /// only calls this where the two storages share one encryption key.
    pub(super) fn migrate_app_data(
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

    fn migrate(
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
    pub(super) fn cleanup_invalid_package_dirs(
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
                    eprintln!("installd: {path}/{name}: {error}");
                }
            }
        }
        Ok(())
    }

    /// Give each cache the group its quota is counted against.
    pub(super) fn fixup_app_data(&self, uuid: &Option<String>, flags: i32) -> Result<(), Failure> {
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

#[cfg(test)]
mod tests {
    use super::{
        super::{EX_ILLEGAL_ARGUMENT, EX_SERVICE_SPECIFIC, layout, seapp, storage::tests::Sandbox},
        *,
    };
    use std::{
        cell::{Cell, RefCell},
        fs,
        rc::Rc,
    };

    const CONTROLLER: &str = "com.google.android.permissioncontroller";
    const PRIVILEGED: &str = "default:privapp:targetSdkVersion=35:partition=system:complete";

    fn app_data(sandbox: &Sandbox) -> AppData<'static> {
        AppData {
            data: layout::prepare(sandbox.open()).unwrap(),
            contexts: SeappContexts::parse(seapp::tests::REFERENCE).unwrap(),
            authorize: Box::new(|_, _, _| Ok(())),
        }
    }

    #[test]
    fn only_the_named_system_stage_and_its_single_private_apk_are_removed() {
        use std::{fs, os::unix::fs::symlink};
        let sandbox = Sandbox::new();
        let other = Sandbox::new();
        let mut data = app_data(&sandbox);
        let name = "vmdl42.tmp";
        let path = "/data/app/vmdl42.tmp";
        let mut identity = Identity {
            uid: AID_SYSTEM,
            gid: AID_SYSTEM,
            mode: 0o775,
            label: "u:object_r:apk_tmp_file:s0".into(),
        };
        for env in [&data, &app_data(&other)] {
            env.data
                .walk("app")
                .unwrap()
                .create(name, &identity)
                .unwrap();
        }
        for invalid in [
            "vmdl0.tmp",
            "vmdl042.tmp",
            "../vmdl42.tmp",
            "vmdl2147483648.tmp",
            "real.apk",
        ] {
            assert!(
                data.remove_stage(invalid, &format!("/data/app/{invalid}"))
                    .is_err()
            );
        }
        assert!(
            data.remove_stage(name, "/data/app/../app/vmdl42.tmp")
                .is_err()
        );
        let stage = sandbox.0.join("data/app/vmdl42.tmp");
        let apk = stage.join("base.apk");
        symlink(sandbox.0.join("outside/secret"), &apk).unwrap();
        assert!(data.remove_stage(name, path).is_err());
        fs::remove_file(&apk).unwrap();
        let file = fs::File::create(&apk).unwrap();
        identity.uid = 2000;
        identity.record(&file).unwrap();
        assert!(data.remove_stage(name, path).is_err());
        identity.uid = AID_SYSTEM;
        identity.record(&file).unwrap();
        let extra = stage.join("unknown");
        fs::write(&extra, b"keep").unwrap();
        assert!(data.remove_stage(name, path).is_err());
        fs::remove_file(&extra).unwrap();
        fs::hard_link(&apk, &extra).unwrap();
        fs::rename(&extra, sandbox.0.join("alias")).unwrap();
        assert!(data.remove_stage(name, path).is_err());
        fs::remove_file(sandbox.0.join("alias")).unwrap();
        data.authorize = Box::new(|_, class, _| {
            if class == 6 {
                Err(io::ErrorKind::PermissionDenied.into())
            } else {
                Ok(())
            }
        });
        assert!(data.remove_stage(name, path).is_err());
        assert!(apk.exists());
        let mut reopened = data;
        reopened.data = layout::reopen(sandbox.open()).unwrap();
        reopened.authorize = Box::new(|_, _, _| Ok(()));
        reopened.remove_stage(name, path).unwrap();
        assert!(!stage.exists());
        reopened.remove_stage(name, path).unwrap();
        symlink(sandbox.0.join("missing"), &stage).unwrap();
        assert!(reopened.remove_stage(name, path).is_err());
        fs::remove_file(&stage).unwrap();
        reopened.authorize = Box::new(|_, _, _| Err(io::ErrorKind::PermissionDenied.into()));
        assert!(reopened.remove_stage(name, path).is_err());
        reopened.authorize = Box::new(|_, _, _| Ok(()));
        assert!(other.0.join("data/app/vmdl42.tmp").exists());
        reopened.data = layout::reopen(other.open()).unwrap();
        reopened.remove_stage(name, path).unwrap();
    }

    #[test]
    fn installed_open_checks_both_existing_roots_without_repair() -> io::Result<()> {
        let sandbox = Sandbox::new();
        let mut service = app_data(&sandbox);
        let app = crate::android::visual_fixture::VisualFixture::Counter.app();
        let uid = FixturePrincipal::VisualProbe(app).uid();
        let sdk = i32::from(app.target_sdk());
        assert_eq!(
            service.installed_inodes(app).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
        let args = CreateArgs {
            package: app.package().into(),
            app: uid as i32,
            target_sdk: sdk,
            flags: STORAGE_DE | STORAGE_CE,
            seinfo: format!("{}:complete", default_se_info(sdk)),
            ..CreateArgs::default()
        };
        let created = service.create_app_data(&args);
        created.status.unwrap();
        let expected = (created.ce_inode as u64, created.de_inode as u64);
        assert_eq!(service.installed_inodes(app)?, expected);
        for path in [ce_path(0), de_path(0)] {
            let dir = service.data.walk(&path)?.open(app.package())?;
            let original = dir.identity()?;
            for change in [
                (|v: &mut Identity| v.uid += 1) as fn(&mut Identity),
                |v| v.gid += 1,
                |v| v.mode ^= 1,
                |v| v.label.push_str(":c1"),
            ] {
                let mut invalid = original.clone();
                change(&mut invalid);
                dir.set_identity(&invalid)?;
                assert_eq!(
                    service.installed_inodes(app).unwrap_err().kind(),
                    io::ErrorKind::PermissionDenied
                );
                assert_eq!(dir.identity()?, invalid);
                dir.set_identity(&original)?;
            }
        }
        for path in sandbox_paths(0, args.flags) {
            let parent = service.data.walk(&path)?;
            let dir = parent.create(app.package(), &parent.identity()?)?;
            assert_eq!(service.installed_inodes(app)?, expected);
            assert_eq!(parent.open(app.package())?.inode()?, dir.inode()?);
        }
        service.authorize = Box::new(|_, class, access| {
            assert_eq!((class, access), (DIRECTORY, GETATTR_SEARCH));
            Err(io::ErrorKind::PermissionDenied.into())
        });
        assert_eq!(
            service.installed_inodes(app).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        Ok(())
    }

    fn args() -> CreateArgs {
        CreateArgs {
            package: CONTROLLER.into(),
            flags: STORAGE_CE | STORAGE_DE,
            app: 10_189,
            seinfo: PRIVILEGED.into(),
            target_sdk: 35,
            ..CreateArgs::default()
        }
    }

    fn describe(app_data: &AppData, path: &str) -> String {
        let Identity {
            uid,
            gid,
            mode,
            label,
        } = app_data.data.walk(path).unwrap().identity().unwrap();
        format!("{uid}:{gid} {mode:04o} {label}")
    }

    #[test]
    fn directories_match_the_reference_android() {
        let sandbox = Sandbox::new();
        let service = app_data(&sandbox);
        let created = service.create_app_data(&args());
        assert_eq!(created.status, Ok(()));
        // Observed with ls -ldZn on the pinned reference image.
        let label = "u:object_r:privapp_data_file:s0:c189,c256,c512,c768";
        for root in ["data", "user_de/0"] {
            let path = format!("{root}/{CONTROLLER}");
            assert_eq!(
                describe(&service, &path),
                format!("10189:10189 0700 {label}")
            );
            for cache in ["cache", "code_cache"] {
                assert_eq!(
                    describe(&service, &format!("{path}/{cache}")),
                    format!("10189:20189 2771 {label}")
                );
            }
        }
        assert_eq!(
            describe(&service, &format!("misc/profiles/cur/0/{CONTROLLER}")),
            "10189:10189 0700 u:object_r:user_profile_data_file:s0"
        );
        assert_eq!(
            describe(&service, &format!("misc/profiles/ref/{CONTROLLER}")),
            "1000:50189 0770 u:object_r:user_profile_data_file:s0"
        );
        let inode = |path: &str| service.data.walk(path).unwrap().inode().unwrap() as i64;
        assert_eq!(created.ce_inode, inode(&format!("data/{CONTROLLER}")));
        assert_eq!(created.de_inode, inode(&format!("user_de/0/{CONTROLLER}")));
        // A second call keeps the same data.
        assert_eq!(service.create_app_data(&args()), created);
    }

    #[test]
    fn every_listed_reference_app_is_reproduced() {
        // From ls -ldZn on the pinned image: app, caches and reference profile.
        for (package, app, seinfo, owner, caches, reference, label) in [
            (
                "android",
                1000,
                "platform",
                "1000:1000",
                "1000:1000",
                "1000:1000",
                "system_app_data_file:s0",
            ),
            (
                "com.android.shell",
                2000,
                "platform",
                "2000:2000",
                "2000:2000",
                "1000:2000",
                "shell_data_file:s0",
            ),
            (
                "com.google.android.packageinstaller",
                10_102,
                "default",
                "10102:10102",
                "10102:20102",
                "1000:50102",
                "privapp_data_file:s0:c512,c768",
            ),
        ] {
            let sandbox = Sandbox::new();
            let service = app_data(&sandbox);
            let created = service.create_app_data(&CreateArgs {
                package: package.into(),
                app,
                seinfo: format!("{seinfo}:privapp:targetSdkVersion=35:complete"),
                ..args()
            });
            assert_eq!(created.status, Ok(()));
            let label = format!("u:object_r:{label}");
            let profile = "u:object_r:user_profile_data_file:s0";
            for root in ["data", "user_de/0"] {
                let path = format!("{root}/{package}");
                assert_eq!(describe(&service, &path), format!("{owner} 0700 {label}"));
                for cache in ["cache", "code_cache"] {
                    assert_eq!(
                        describe(&service, &format!("{path}/{cache}")),
                        format!("{caches} 2771 {label}")
                    );
                }
            }
            assert_eq!(
                describe(&service, &format!("misc/profiles/cur/0/{package}")),
                format!("{owner} 0700 {profile}")
            );
            assert_eq!(
                describe(&service, &format!("misc/profiles/ref/{package}")),
                format!("{reference} 0770 {profile}")
            );
        }
    }

    #[test]
    fn apps_for_old_releases_stay_searchable_by_others() {
        let sandbox = Sandbox::new();
        let service = app_data(&sandbox);
        let old = CreateArgs {
            target_sdk: 23,
            ..args()
        };
        assert_eq!(service.create_app_data(&old).status, Ok(()));
        assert!(describe(&service, &format!("data/{CONTROLLER}")).contains(" 0751 "));
    }

    #[test]
    fn invalid_arguments_create_nothing() {
        let sandbox = Sandbox::new();
        let service = app_data(&sandbox);
        let before = service.data.walk("data").unwrap().entries().unwrap();
        let cases = [
            (
                CreateArgs {
                    package: "../outside".into(),
                    ..args()
                },
                EX_ILLEGAL_ARGUMENT,
            ),
            (
                CreateArgs {
                    package: "..".into(),
                    ..args()
                },
                EX_ILLEGAL_ARGUMENT,
            ),
            (
                CreateArgs {
                    package: "".into(),
                    ..args()
                },
                EX_ILLEGAL_ARGUMENT,
            ),
            (
                CreateArgs {
                    package: "a..b".into(),
                    ..args()
                },
                EX_ILLEGAL_ARGUMENT,
            ),
            (
                CreateArgs {
                    package: "a.1b".into(),
                    ..args()
                },
                EX_ILLEGAL_ARGUMENT,
            ),
            (
                CreateArgs {
                    package: "a/b".into(),
                    ..args()
                },
                EX_ILLEGAL_ARGUMENT,
            ),
            (
                CreateArgs {
                    package: "a.b-c/d".into(),
                    ..args()
                },
                EX_ILLEGAL_ARGUMENT,
            ),
            (
                CreateArgs {
                    uuid: Some("../x".into()),
                    ..args()
                },
                EX_ILLEGAL_ARGUMENT,
            ),
            (
                CreateArgs {
                    uuid: Some("volume".into()),
                    ..args()
                },
                EX_SERVICE_SPECIFIC,
            ),
            (CreateArgs { user: -1, ..args() }, EX_SERVICE_SPECIFIC),
            (
                CreateArgs {
                    user: 42_949,
                    ..args()
                },
                EX_SERVICE_SPECIFIC,
            ),
            (CreateArgs { user: 10, ..args() }, EX_SERVICE_SPECIFIC),
            (CreateArgs { app: -1, ..args() }, EX_ILLEGAL_ARGUMENT),
            (
                CreateArgs {
                    app: 100_000,
                    ..args()
                },
                EX_ILLEGAL_ARGUMENT,
            ),
            (
                CreateArgs {
                    seinfo: "default:bad".into(),
                    ..args()
                },
                EX_SERVICE_SPECIFIC,
            ),
            (
                CreateArgs {
                    previous_app: 10_001,
                    ..args()
                },
                EX_SERVICE_SPECIFIC,
            ),
        ];
        for (args, exception) in cases {
            let created = service.create_app_data(&args);
            assert_eq!((created.ce_inode, created.de_inode), (-1, -1), "{args:?}");
            assert_eq!(created.status.unwrap_err().exception, exception, "{args:?}");
        }
        assert_eq!(
            service.data.walk("data").unwrap().entries().unwrap(),
            before
        );
        for name in ["a", "a.b", "A.b_1", "com.example-_=1", "a.b-"] {
            assert!(valid_package(name), "{name}");
        }
    }

    #[test]
    fn data_of_another_app_is_not_taken_over() {
        let sandbox = Sandbox::new();
        let service = app_data(&sandbox);
        assert_eq!(service.create_app_data(&args()).status, Ok(()));
        let other = service.create_app_data(&CreateArgs {
            app: 10_190,
            ..args()
        });
        assert_eq!(other.status.unwrap_err().code, EPERM);
        assert!(describe(&service, &format!("data/{CONTROLLER}")).starts_with("10189:10189"));

        std::os::unix::fs::symlink("../../outside", sandbox.0.join("data/data/com.linked"))
            .unwrap();
        let linked = service.create_app_data(&CreateArgs {
            package: "com.linked".into(),
            ..args()
        });
        assert!(linked.status.is_err());
        assert_eq!(linked.ce_inode, -1);
    }

    #[test]
    fn the_session_policy_decides_every_change() {
        let sandbox = Sandbox::new();
        let mut service = app_data(&sandbox);
        service.authorize = Box::new(|label, class, _| {
            assert_eq!(class, DIRECTORY);
            match label.contains("privapp_data_file") {
                true => Err(io::ErrorKind::PermissionDenied.into()),
                false => Ok(()),
            }
        });
        let created = service.create_app_data(&args());
        assert_eq!(created.ce_inode, -1);
        assert_eq!(created.status.unwrap_err().code, 13);
        // The label that was refused was not applied.
        assert!(!describe(&service, &format!("data/{CONTROLLER}")).contains("privapp"));

        // Every permission needed for a first installation is asked for once denied.
        for denied in 0.. {
            let sandbox = Sandbox::new();
            let mut service = app_data(&sandbox);
            let step = Rc::new(Cell::new(0));
            let seen = step.clone();
            service.authorize = Box::new(move |_, _, _| {
                seen.set(seen.get() + 1);
                match seen.get() - 1 == denied {
                    true => Err(io::ErrorKind::PermissionDenied.into()),
                    false => Ok(()),
                }
            });
            let status = service.create_app_data(&args()).status;
            if step.get() <= denied {
                assert_eq!(status, Ok(()));
                assert!(denied > 10);
                break;
            }
            assert!(status.is_err(), "step {denied} was not enforced");
        }
    }

    #[test]
    fn a_changed_label_reaches_the_contents() {
        let sandbox = Sandbox::new();
        let mut service = app_data(&sandbox);
        assert_eq!(service.create_app_data(&args()).status, Ok(()));
        let asked = Rc::new(RefCell::new(Vec::new()));
        let log = asked.clone();
        service.authorize = Box::new(move |label, _, permissions| {
            log.borrow_mut().push((label.to_owned(), permissions));
            Ok(())
        });
        assert_eq!(service.create_app_data(&args()).status, Ok(()));
        assert!(
            asked.borrow().is_empty(),
            "an unchanged app needs no change"
        );

        let updated = CreateArgs {
            seinfo: "default:targetSdkVersion=34:complete".into(),
            ..args()
        };
        assert_eq!(service.create_app_data(&updated).status, Ok(()));
        for path in ["", "/cache", "/code_cache"] {
            assert!(
                describe(&service, &format!("data/{CONTROLLER}{path}"))
                    .ends_with("app_data_file:s0:c189,c256,c512,c768")
            );
        }
        assert!(asked.borrow().iter().any(|(_, p)| *p == RELABEL_TO));
    }

    #[test]
    fn sdk_sandbox_storage_follows_the_flag() {
        let sandbox = Sandbox::new();
        let service = app_data(&sandbox);
        let with_sdk = CreateArgs {
            flags: STORAGE_CE | STORAGE_DE | STORAGE_SDK,
            ..args()
        };
        assert_eq!(service.create_app_data(&with_sdk).status, Ok(()));
        for storage in ["misc_ce", "misc_de"] {
            assert_eq!(
                describe(&service, &format!("{storage}/0/sdksandbox/{CONTROLLER}")),
                "1000:1000 0751 u:object_r:sdk_sandbox_system_data_file:s0:c512,c768"
            );
        }
        assert_eq!(service.create_app_data(&args()).status, Ok(()));
        for storage in ["misc_ce", "misc_de"] {
            let parent = service.data.walk(&format!("{storage}/0/sdksandbox"));
            assert!(parent.unwrap().entries().unwrap().is_empty());
        }
    }

    #[test]
    fn data_moves_once_to_the_default_storage() {
        let sandbox = Sandbox::new();
        let service = app_data(&sandbox);
        let created = service.create_app_data(&args());
        let migrate = |flags| service.migrate_app_data(&None, CONTROLLER, 0, flags);
        let inode = |root: &str| {
            let parent = service.data.walk(root).unwrap();
            open_optional(&parent, CONTROLLER)
                .unwrap()
                .map(|directory| directory.inode().unwrap() as i64)
        };
        // Data starts in CE storage.
        assert_eq!(migrate(STORAGE_CE), Ok(()));
        assert_eq!(inode("data"), Some(created.ce_inode));
        assert_eq!(inode("user_de/0"), Some(created.de_inode));
        assert_eq!(migrate(STORAGE_DE), Ok(()));
        assert_eq!(inode("data"), None);
        assert_eq!(inode("user_de/0"), Some(created.ce_inode));
        // PackageManager then creates the missing half again.
        assert_eq!(service.create_app_data(&args()).de_inode, created.ce_inode);
        assert_eq!(migrate(STORAGE_DE), Ok(()));
        assert_eq!(inode("user_de/0"), Some(created.ce_inode));

        for (package, user) in [("../outside", 0), ("com.absent", 0), (CONTROLLER, 10)] {
            let result = service.migrate_app_data(&None, package, user, STORAGE_DE);
            assert!(result.is_err(), "{package} {user}");
        }
    }

    #[test]
    fn cleanup_removes_only_names_no_package_can_have() {
        let sandbox = Sandbox::new();
        let service = app_data(&sandbox);
        assert_eq!(service.create_app_data(&args()).status, Ok(()));
        let identity = service.data.walk("data").unwrap().identity().unwrap();
        let outside = sandbox.0.join("outside");
        for root in ["data", "user_de/0"] {
            let parent = service.data.walk(root).unwrap();
            for name in ["1bad", "old==deleted==", "a b"] {
                parent.create(name, &identity).unwrap();
            }
            std::os::unix::fs::symlink(&outside, sandbox.0.join("data").join(root).join("2bad"))
                .unwrap();
        }
        let names = |root: &str| {
            let mut names: Vec<String> = service
                .data
                .walk(root)
                .unwrap()
                .entries()
                .unwrap()
                .into_iter()
                .map(|(name, _)| name)
                .collect();
            names.sort();
            names
        };
        let cleanup = |flags| service.cleanup_invalid_package_dirs(&None, 0, flags);
        assert_eq!(cleanup(STORAGE_CE), Ok(()));
        assert_eq!(names("data"), ["2bad", CONTROLLER]);
        assert_eq!(names("user_de/0").len(), 5);
        assert_eq!(cleanup(STORAGE_DE), Ok(()));
        assert_eq!(names("user_de/0"), ["2bad", CONTROLLER]);
        // A user without storage has nothing to clean.
        assert_eq!(
            service.cleanup_invalid_package_dirs(&None, 10, STORAGE_CE),
            Ok(())
        );
        assert!(service.cleanup_invalid_package_dirs(&None, -1, 3).is_err());
    }

    #[test]
    fn fixup_moves_only_groups_of_the_app() {
        let sandbox = Sandbox::new();
        let service = app_data(&sandbox);
        assert_eq!(service.create_app_data(&args()).status, Ok(()));
        let set_gid = |path: &str, gid| {
            let directory = service.data.walk(path).unwrap();
            let mut identity = directory.identity().unwrap();
            (identity.gid, identity.mode) = (gid, 0o700);
            directory.set_identity(&identity).unwrap();
        };
        let cache = format!("data/{CONTROLLER}/cache");
        let code = format!("data/{CONTROLLER}/code_cache");
        set_gid(&cache, 10_189);
        set_gid(&code, 3003); // no group of the app
        assert_eq!(service.fixup_app_data(&None, 0), Ok(()));
        assert!(describe(&service, &cache).starts_with("10189:20189 2771"));
        assert!(describe(&service, &code).starts_with("10189:3003 0700"));
        assert!(service.fixup_app_data(&Some("x".into()), 0).is_err());

        // The noted inode finds a cache under any name.
        fs::rename(
            sandbox.0.join("data").join(&cache),
            sandbox
                .0
                .join("data")
                .join(format!("data/{CONTROLLER}/renamed")),
        )
        .unwrap();
        let renamed = format!("data/{CONTROLLER}/renamed");
        set_gid(&renamed, 10_189);
        assert_eq!(service.fixup_app_data(&None, 0), Ok(()));
        assert!(describe(&service, &renamed).starts_with("10189:20189 2771"));

        // Files an app would write have no identity yet: refused, not guessed.
        fs::write(
            sandbox
                .0
                .join("data")
                .join(format!("data/{CONTROLLER}/file")),
            b"x",
        )
        .unwrap();
        assert!(service.fixup_app_data(&None, 0).is_err());
    }
}
