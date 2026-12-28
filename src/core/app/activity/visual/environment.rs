//! The environments of an app outside its installation. A named one keeps the
//! data of every app opened in it until it is reset. A disposable one lives
//! in the workspace for a single session.
use super::*;
use crate::platforms::private_files as files;
use files::Held;
use std::io::ErrorKind;

const PLACE: &[u8] = b"Environments";
const REMOVING: &str = ".remove-";
/// A directory exists for an instant before its owner locks it.
const SETTLING: std::time::Duration = std::time::Duration::from_secs(5);

/// Where a session keeps the data of the app, stated by whoever starts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Environment<'a> {
    /// The data of the installed app.
    Installed,
    /// Reused by every session that states the same name.
    Named(&'a str),
    /// Gone when the session ends.
    Disposable,
}

impl<'a> Environment<'a> {
    /// What `aether run <target>` means without a flag: an APK file leaves
    /// nothing behind, and an installed app keeps its data.
    pub fn implied(target: &str) -> io::Result<Self> {
        Ok(if has_selection(target)? {
            Self::Installed
        } else {
            Self::Disposable
        })
    }

    /// The mode of whoever asks for this environment.
    pub(super) fn mode(self, automation: bool) -> Mode {
        match self {
            _ if automation => Mode::Automation,
            Self::Installed => Mode::Consumer,
            _ => Mode::Developer,
        }
    }
}

fn valid(name: &str) -> io::Result<&str> {
    let bytes = name.as_bytes();
    if (1..=64).contains(&bytes.len())
        && bytes[0].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_'))
    {
        return Ok(name);
    }
    Err(io::Error::new(
        ErrorKind::InvalidInput,
        "nome de ambiente inválido. Use de 1 a 64 letras minúsculas, números, - ou _",
    ))
}

fn root(create: bool) -> io::Result<(File, PathBuf)> {
    let home = container::home()?;
    let applications = container::root(&home, create)?;
    drop(applications);
    let path = home.join("Library/Application Support/Aether");
    let parent = package_cache::directory(&path)?;
    let path = path.join("Environments");
    Ok((child(&parent, PLACE, create)?, path))
}

/// What this user declared for automation and tools. The file belongs to the
/// person who uses the Mac: no session and no app can reach it.
pub(super) fn declaration() -> io::Result<policy::Declaration> {
    match package_cache::directory(&container::home()?.join("Library/Application Support/Aether")) {
        Ok(directory) => policy::Declaration::read(&directory),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(policy::Declaration::default()),
        Err(e) => Err(e),
    }
}

fn child(parent: &File, name: &[u8], create: bool) -> io::Result<File> {
    if create {
        match files::make_directory(parent, name) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => (),
            other => other?,
        }
    }
    let dir = files::open_directory(parent, name)?;
    let (m, owner) = (dir.metadata()?, parent.metadata()?.uid());
    if m.uid() != owner || m.mode() & 0o022 != 0 {
        return Err(ErrorKind::PermissionDenied.into());
    }
    Ok(dir)
}

fn in_use(error: io::Error) -> io::Error {
    if error.kind() == ErrorKind::WouldBlock {
        return io::Error::new(
            error.kind(),
            "ambiente em uso por uma sessão ou em remoção. Feche o app e tente de novo",
        );
    }
    error
}

/// One app inside one environment, protected from a reset.
pub(super) struct Area {
    _shared: Held,
    pub(super) parent: File,
    pub(super) path: PathBuf,
}

impl Area {
    pub(super) fn open(name: &str, app: AdmittedApp, create: bool) -> io::Result<Self> {
        let name = valid(name)?;
        let missing = |e: io::Error| match e.kind() {
            ErrorKind::NotFound => io::Error::new(
                e.kind(),
                format!("{} ainda não foi aberto no ambiente {name}", app.package()),
            ),
            _ => e,
        };
        let (parent, path) = root(create).map_err(missing)?;
        let shared = Held::shared(child(&parent, name.as_bytes(), create).map_err(missing)?)
            .map_err(in_use)?;
        // It may have been reset between the open and the lock.
        let current = files::open_directory(&parent, name.as_bytes())
            .map_err(|_| in_use(ErrorKind::WouldBlock.into()))?;
        if !files::same_directory(&shared.0.metadata()?, &current.metadata()?) {
            return Err(in_use(ErrorKind::WouldBlock.into()));
        }
        let package = app.package();
        Ok(Self {
            parent: child(&shared.0, package.as_bytes(), create).map_err(missing)?,
            path: path.join(name).join(package),
            _shared: shared,
        })
    }

    /// Reject a mismatched APK before reserving a named environment. Hash
    /// the stream here without keeping another APK in memory. The later
    /// catalog lookup must still check the bytes under the room lease.
    pub(super) fn check(&self, app: AdmittedApp) -> io::Result<()> {
        let runtime = files::open_directory(&self.parent, b"runtime")?;
        let name = format!("{}.apk", app.stem());
        let same = match files::open_private_object(&runtime, name.as_bytes(), SOURCE_LIMIT) {
            Ok((file, before)) => {
                let len = before.len();
                let matches = crate::shared::algorithms::digest::sha256_matches(
                    &file, len..=len, app.digest(),
                )?;
                files::same_version(&before, &file.metadata()?)?;
                matches
            }
            Err(e) if e.kind() == ErrorKind::NotFound => false,
            Err(e) => return Err(e),
        };
        if !same {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "o ambiente guarda os dados de outro APK deste pacote. Redefina o ambiente ou use outro nome",
            ));
        }
        Ok(())
    }
}

/// The locks of one app. Its supervisor keeps the one of the volume while it
/// cleans up, even after the CLI that opened the app has died.
pub(super) fn hold_app(dir: &File) -> io::Result<Vec<Held>> {
    let mut held: Vec<Held> = Vec::new();
    for path in [&["volume"][..], &["runtime", "volume"], &["data", "volume"]] {
        // Each path starts at the caller's directory. Its next component
        // borrows the directory we just locked. Moving that file into Held
        // keeps it open until update, removal or recovery releases the set.
        let start = held.len();
        for part in path {
            let parent = held[start..].last().map_or(dir, |lock| &lock.0);
            let place = match files::open_directory(parent, part.as_bytes()) {
                Err(e) if e.kind() == ErrorKind::NotFound => break,
                other => other?,
            };
            held.push(Held::exclusive(place)?);
        }
    }
    Ok(held)
}

/// The names of the environments that exist.
pub fn environments() -> io::Result<Vec<String>> {
    let (parent, _) = match root(false) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        other => other?,
    };
    let mut names: Vec<_> = files::entries(&parent)?
        .into_iter()
        .filter(|(_, directory)| *directory)
        .filter_map(|(name, _)| String::from_utf8(name).ok())
        .filter(|name| valid(name).is_ok())
        .collect();
    names.sort_unstable();
    Ok(names)
}

/// The folder of an environment that exists, only to read it.
pub(super) fn open(name: &str) -> io::Result<File> {
    let (parent, _) = root(false)?;
    files::open_directory(&parent, valid(name)?.as_bytes())
}

/// Deletes an environment and the data of every app in it.
pub fn reset_environment(name: &str) -> io::Result<()> {
    let name = valid(name)?;
    let missing = |e: io::Error| match e.kind() {
        ErrorKind::NotFound => io::Error::new(e.kind(), format!("ambiente {name} não existe")),
        _ => e,
    };
    let (parent, _) = root(false).map_err(missing)?;
    files::reclaim(&parent, |name| files::staged(name, REMOVING, ""))?;
    let dir = files::open_directory(&parent, name.as_bytes()).map_err(missing)?;
    let dir = Held::exclusive(dir).map_err(in_use)?;
    let mut held = Vec::new();
    for (package, directory) in files::entries(&dir.0)? {
        if directory {
            let app = files::open_directory(&dir.0, &package)?;
            held.extend(hold_app(&app).map_err(in_use)?);
        }
    }
    let mut nonce = [0; 16];
    process::entropy(&mut nonce)?;
    let gone = format!("{REMOVING}{:032x}", u128::from_ne_bytes(nonce));
    files::rename(&parent, name.as_bytes(), &parent, gone.as_bytes(), false)?;
    parent.sync_all()?;
    files::remove_tree(&parent, gone.as_bytes(), &dir.0)?;
    parent.sync_all()
}

/// Deletes what sessions that were killed left in the workspace. Its result
/// never decides the session that asked for it.
pub(super) fn recover(workspace: &Path) {
    if let Err(e) = package_cache::directory(workspace).and_then(|root| leftovers(&root, SETTLING))
    {
        eprintln!("Restos de uma sessão interrompida não foram apagados ({e})");
    }
}

fn leftovers(root: &File, settling: std::time::Duration) -> io::Result<usize> {
    let mut removed = 0;
    for (name, directory) in files::entries(root)? {
        let temporary = files::staged(&name, "temporary-", "");
        if !directory || !(temporary || files::staged(&name, "activity-", ".scratch")) {
            continue;
        }
        let attempt = (|| {
            let held = Held::exclusive(files::open_directory(root, &name)?)?;
            let age = held.0.metadata()?.modified()?.elapsed().unwrap_or_default();
            if age < settling {
                return Err(ErrorKind::WouldBlock.into());
            }
            let _volume = hold_app(&held.0)?;
            files::remove_tree(root, &name, &held.0)
        })();
        match attempt {
            Ok(()) => removed += 1,
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::NotFound) => (),
            Err(e) => return Err(e),
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn environment_names_are_one_plain_component() {
        for good in ["a", "0", "dev-1", "a_b", &"x".repeat(64)] {
            assert!(valid(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            ".",
            "..",
            "-a",
            "_a",
            "Dev",
            "a/b",
            "a b",
            "a.b",
            "á",
            &"x".repeat(65),
        ] {
            assert!(valid(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_ownerless_work_of_this_program_is_deleted() -> io::Result<()> {
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let nonce = format!("{:032x}", u128::from_ne_bytes(nonce));
        let path = std::env::temp_dir().join(format!("aet-leftovers-{nonce}"));
        fs::create_dir(&path)?;
        let root = File::open(&path)?;
        let make = |name: String| {
            fs::create_dir_all(path.join(&name).join("volume/data"))?;
            Ok::<_, io::Error>(name)
        };
        let other = |c: char| nonce.replace(char::is_alphanumeric, &c.to_string());
        let dead = make(format!("temporary-{nonce}"))?;
        let scratch = make(format!("activity-{nonce}.scratch"))?;
        // Read only, as an APEX projection inside a session.
        fs::set_permissions(
            path.join(&scratch).join("volume"),
            PermissionsExt::from_mode(0o500),
        )?;
        let open = make(format!("temporary-{}", other('a')))?;
        let cleaning = make(format!("temporary-{}", other('b')))?;
        let kept = [
            make(format!("activity-{nonce}"))?,
            make(format!("installed-{nonce}"))?,
            make("temporary-1".into())?,
        ];
        let owner = Held::exclusive(File::open(path.join(&open))?)?;
        let supervisor = Held::exclusive(File::open(path.join(&cleaning).join("volume"))?)?;
        assert_eq!(leftovers(&root, SETTLING)?, 0);
        assert_eq!(leftovers(&root, std::time::Duration::ZERO)?, 2);
        assert!(!path.join(dead).exists() && !path.join(scratch).exists());
        assert!(path.join(&open).exists() && path.join(&cleaning).exists());
        drop((owner, supervisor));
        volume::released(|| {
            leftovers(&root, std::time::Duration::ZERO)?;
            match path.join(&open).exists() || path.join(&cleaning).exists() {
                true => Err(ErrorKind::WouldBlock.into()),
                false => Ok(()),
            }
        })?;
        assert!(kept.iter().all(|name| path.join(name).exists()));
        fs::remove_dir_all(path)
    }
}

#[cfg(test)]
mod reconstrucao_hold {
    use super::*;
    use std::os::unix::fs::DirBuilderExt;

    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn scratch() -> io::Result<Scratch> {
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let name = format!("aether-hold-{:032x}", u128::from_ne_bytes(nonce));
        let dir = std::env::temp_dir().join(name);
        fs::DirBuilder::new().mode(0o700).create(&dir)?;
        Ok(Scratch(dir))
    }

    #[test]
    fn room_binds_both_layouts_and_rejects_data_replacement() -> io::Result<()> {
        use super::super::Room;
        for split in [false, true] {
            let work = scratch()?;
            let runtime = work.0.join("runtime");
            let parent = if split { work.0.join("data") } else { runtime.clone() };
            let store = parent.join("volume");
            let mut make = fs::DirBuilder::new();
            make.recursive(true).mode(0o700);
            make.create(&runtime)?;
            make.create(store.join("data"))?;
            let room = Room::open(&runtime)?;
            assert_eq!(room.store, store);
            assert_eq!(room.separate_parent.is_some(), split);
            let keep = room.separate_parent.as_ref().unwrap_or(&room.reservation.0);
            assert!(files::same_directory(&keep.metadata()?, &fs::metadata(parent)?));
            assert!(matches!(Room::open(&runtime), Err(e) if e.kind() == ErrorKind::WouldBlock));
            fs::rename(store.join("data"), store.join("previous"))?;
            make.create(store.join("data"))?;
            assert_eq!(
                room.lease.binding.checked(&store).unwrap_err().kind(),
                ErrorKind::PermissionDenied
            );
        }
        Ok(())
    }

    #[test]
    fn failed_last_lock_releases_the_whole_prefix() -> io::Result<()> {
        let work = scratch()?;
        let dir = &work.0;
        let root = File::open(dir)?;
        for path in ["volume", "runtime/volume", "data/volume"] {
            fs::create_dir_all(dir.join(path))?;
        }
        let acquire = |path: &str| Held::exclusive(File::open(dir.join(path))?);
        let last = acquire("data/volume")?;
        assert_eq!(hold_app(&root).unwrap_err().kind(), ErrorKind::WouldBlock);
        for path in ["volume", "runtime", "runtime/volume", "data"] {
            drop(acquire(path)?);
        }
        drop(last);
        let locked = hold_app(&root)?;
        assert_eq!(locked.len(), 5);
        for path in ["volume", "runtime", "runtime/volume", "data", "data/volume"] {
            assert_eq!(acquire(path).unwrap_err().kind(), ErrorKind::WouldBlock);
        }
        drop(locked);
        fs::remove_dir_all(dir.join("runtime"))?;
        assert_eq!(hold_app(&root)?.len(), 3);
        Ok(())
    }
}
