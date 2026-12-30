//! What an interface needs to administer installed apps, so that none of them
//! walks the folders, guesses their meaning or deletes around the locks.
use super::container::{REMOVING, busy, container_states, locate, random, receipt, recover, root};
use super::environment::hold_app;
use super::*;
use crate::platforms::private_files as files;
use files::Held;
use std::io::ErrorKind;

/// When an app was last opened, in seconds since 1970. An attribute of the
/// container is replaced in one step and leaves nothing when interrupted.
const OPENED: &std::ffi::CStr = c"dev.aether.opened";

/// What a directory holds, by the sizes the files declare.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub files: u64,
    pub bytes: u64,
}

pub struct InstalledApp {
    pub package: String,
    pub state: Installation,
    pub open: bool,
    /// It runs without a window, only for other apps that use it.
    pub serving: bool,
    /// None when the manifest cannot be read, and on its first version.
    pub details: Option<crate::environment::Details>,
    pub sha256: Option<String>,
    pub path: PathBuf,
    pub app: Usage,
    pub data: Usage,
    pub opened_at: Option<u64>,
    /// The size in points that the user left its window in.
    pub window: Option<[u32; 2]>,
    /// The launcher in the Applications folder of this user.
    pub launcher: Option<PathBuf>,
}

/// An open app may delete its files meanwhile. The result is an estimate.
fn measure(dir: &File, usage: &mut Usage) -> io::Result<()> {
    for (name, is_directory) in files::entries(dir)? {
        let step = if is_directory {
            files::open_directory(dir, &name).and_then(|dir| measure(&dir, usage))
        } else {
            files::entry(dir, &name).map(|entry| {
                usage.files += 1;
                usage.bytes += entry.metadata.len();
            })
        };
        match step {
            // An app may close a directory of its own to itself.
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::PermissionDenied) => (),
            other => other?,
        }
    }
    Ok(())
}

/// What the environments of this user hold, by name.
pub fn environment_usage() -> io::Result<Vec<(String, Usage)>> {
    let mut all = Vec::new();
    for name in environments()? {
        let mut usage = Usage::default();
        match environment::open(&name).and_then(|dir| measure(&dir, &mut usage)) {
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            other => other?,
        }
        all.push((name, usage));
    }
    Ok(all)
}

fn part(dir: &File, path: &[&str], usage: &mut Usage) -> io::Result<bool> {
    // Each data and cache query starts at the caller's pinned directory.
    // Only the children need ownership. entries opens its own directory stream.
    let mut place = None;
    for name in path {
        let parent = place.as_ref().unwrap_or(dir);
        place = match files::open_directory(parent, name.as_bytes()) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
            other => Some(other?),
        };
    }
    measure(place.as_ref().unwrap_or(dir), usage)?;
    Ok(true)
}

/// The volume, wherever this container keeps it, and what binds to it.
fn data(dir: &File) -> io::Result<Usage> {
    let mut usage = Usage::default();
    if !part(dir, &["data"], &mut usage)? {
        part(dir, &["runtime", "volume"], &mut usage)?;
    }
    Ok(usage)
}

/// What `installd` would measure of an installed app of this user.
pub(super) fn occupied(name: &str) -> io::Result<crate::android::activity::authority::Occupied> {
    let sum = |dir: &File, path: &[&str]| -> io::Result<u64> {
        let mut usage = Usage::default();
        part(dir, path, &mut usage)?;
        Ok(usage.bytes)
    };
    let dir = super::container::located(name)?;
    let mut result = crate::android::activity::authority::Occupied {
        code: sum(&dir, &["package"])?,
        ..Default::default()
    };
    let area = match files::open_directory(&dir, b"data") {
        Err(e) if e.kind() == ErrorKind::NotFound => "runtime",
        other => other.map(|_| "data")?,
    };
    // The last slot is only included when measuring a cache directory.
    let mut ce = [area, "volume", "data", "data", name, ""];
    let mut de = [area, "volume", "data", "user_de", "0", name, ""];
    for home in [&mut ce[..], &mut de[..]] {
        let last = home.len() - 1;
        result.data += sum(&dir, &home[..last])?;
        for cache in ["cache", "code_cache"] {
            home[last] = cache;
            result.cache += sum(&dir, home)?;
        }
    }
    let shared = ["0", "Android", "data", name, "cache"];
    match super::container::storage_root() {
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        root => {
            let root = root?;
            result.data += sum(&root, &shared[..4])?;
            result.external_cache = sum(&root, &shared)?;
            result.cache += result.external_cache;
        }
    }
    Ok(result)
}

fn listening_at(place: &Path) -> io::Result<bool> {
    match package_cache::directory(place) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        other => session_control::listening(&other?),
    }
}

fn describe(parent: &File, name: &str) -> io::Result<InstalledApp> {
    let dir = locate(parent, name)?;
    let mut all = Usage::default();
    measure(&dir, &mut all)?;
    let data = data(&dir)?;
    let (state, manifest) = match receipt(&dir, name) {
        Ok(manifest) if data.files == 0 => (Installation::Container, Some(manifest)),
        Ok(manifest) => (Installation::Installed, Some(manifest)),
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::InvalidData) => {
            (Installation::Incomplete, None)
        }
        Err(e) => return Err(e),
    };
    let (mut open, serving) = match files::open_directory(&dir, b"runtime") {
        Err(e) if e.kind() == ErrorKind::NotFound => (false, false),
        other => {
            let runtime = other?;
            let serving = session_control::serving(&runtime)?;
            (session_control::listening(&runtime)?, serving)
        }
    };
    // Without data of its own, the container opens the volume from before it,
    // as `installed` decides.
    if state == Installation::Container {
        open |= listening_at(&super::super::laboratory().join(format!("installed-{name}")))?;
    }
    let opened_at = files::attribute(&dir, OPENED)?
        .and_then(|value| String::from_utf8(value).ok()?.parse().ok());
    let (sha256, details) = match manifest {
        Some(m) => (Some(m.sha256), m.details),
        None => (None, None),
    };
    Ok(InstalledApp {
        package: name.to_owned(),
        state,
        open,
        serving,
        sha256,
        details,
        path: PathBuf::from(std::ffi::OsString::from_vec(files::path_of(&dir)?)),
        app: Usage {
            files: all.files.saturating_sub(data.files),
            bytes: all.bytes.saturating_sub(data.bytes),
        },
        data,
        opened_at,
        window: super::window_size::load(&dir).unwrap_or(None),
        launcher: None,
    })
}

pub fn installed_app(name: &str) -> io::Result<InstalledApp> {
    let home = container::home()?;
    let parent = root(&home, false).map_err(|e| missing(e, name))?;
    let mut app = describe(&parent, checked(name)?)?;
    app.launcher = crate::platforms::app_launcher::find(&home.join("Applications"), name)?;
    Ok(app)
}

/// Every container of this Mac, by package. One that disappears meanwhile
/// is left out.
pub fn installed_apps() -> io::Result<Vec<InstalledApp>> {
    let names = container_states()?;
    let mut apps = Vec::with_capacity(names.len());
    for (name, _) in names {
        match installed_app(&name) {
            Err(e) if e.kind() == ErrorKind::NotFound => (),
            other => apps.push(other?),
        }
    }
    Ok(apps)
}

pub(super) fn checked(name: &str) -> io::Result<&str> {
    if !crate::android::admission::package_name(name) || name.len() > 230 {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "informe o nome do pacote instalado",
        ));
    }
    Ok(name)
}

fn missing(error: io::Error, name: &str) -> io::Error {
    match error.kind() {
        ErrorKind::NotFound => {
            io::Error::new(ErrorKind::NotFound, format!("{name} não está instalado"))
        }
        _ => error,
    }
}

/// The app opens again as if just installed. Its container, launcher and
/// position stay.
pub fn reset_app(name: &str) -> io::Result<()> {
    let home = container::home()?;
    let parent = root(&home, false).map_err(|e| missing(e, name))?;
    super::end_background(&container::path_of(checked(name)?)?.join("runtime"))?;
    reset(&parent, name, |_| Ok(()))?;
    container::forget_storage(&home, name)
}

/// Receipts first, data second. Stopped in between, the receipts are rebuilt
/// around data that is still whole. The keys of the app are files of its
/// volume and go with it.
fn reset(
    parent: &File,
    name: &str,
    mut step: impl FnMut(&str) -> io::Result<()>,
) -> io::Result<()> {
    recover(parent);
    let dir = Held::exclusive(locate(parent, name)?).map_err(busy)?;
    collect(&dir.0)?;
    let volumes = hold_app(&dir.0).map_err(busy)?;
    step("held")?;
    let mut gone = Vec::new();
    for area in ["runtime", "data"] {
        let held = match files::open_directory(&dir.0, area.as_bytes()) {
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            other => other?,
        };
        let hidden = format!("{REMOVING}{:032x}", random()?);
        files::rename(&dir.0, area.as_bytes(), &dir.0, hidden.as_bytes(), false)?;
        gone.push((hidden, held));
        dir.0.sync_all()?;
        step(area)?;
    }
    for (hidden, held) in gone {
        files::remove_tree(&dir.0, hidden.as_bytes(), &held)?;
    }
    drop(volumes);
    dir.0.sync_all()
}

/// Deletes what an interrupted reset had already hidden inside a container.
pub(super) fn collect(dir: &File) -> io::Result<()> {
    files::reclaim(dir, |name| files::staged(name, REMOVING, "")).map(drop)
}

pub(super) fn opened(dir: &File) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    if let Err(e) = files::set_attribute(dir, OPENED, now.to_string().as_bytes()) {
        eprintln!("A data de abertura não foi registrada ({e})");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "org.example";

    fn temporary(old: bool) -> io::Result<(PathBuf, File, PathBuf)> {
        let home = std::env::temp_dir().join(format!("aet-admin-{:032x}", random()?));
        fs::DirBuilder::new().mode(0o700).create(&home)?;
        let parent = root(&home, true)?;
        let path = PathBuf::from(std::ffi::OsString::from_vec(files::path_of(&parent)?))
            .join("org.example.aet");
        let volume = if old { "runtime/volume" } else { "data/volume" };
        for dir in ["", "package", "runtime", "data", volume] {
            if old && dir == "data" {
                continue;
            }
            fs::DirBuilder::new().mode(0o700).create(path.join(dir))?;
        }
        fs::write(path.join("package/base.apk"), [0; 100])?;
        fs::write(path.join("runtime/launcher-v1"), b"record")?;
        fs::write(path.join(volume).join("kept"), [0; 7])?;
        Ok((home, parent, path))
    }

    #[test]
    fn a_reset_removes_the_data_and_keeps_the_app() -> io::Result<()> {
        for old in [false, true] {
            let (home, parent, path) = temporary(old)?;
            let before = describe(&parent, NAME)?;
            assert_eq!(
                (before.data, before.app.files),
                (Usage { files: 1, bytes: 7 }, 2)
            );
            assert!(!before.open && before.opened_at.is_none());
            opened(&File::open(&path)?);
            assert!(describe(&parent, NAME)?.opened_at > Some(1_700_000_000));
            volume::released(|| reset(&parent, NAME, |_| Ok(())))?;
            let after = describe(&parent, NAME)?;
            assert_eq!((after.data.files, after.app.files), (0, 1));
            assert_eq!(files::entries(&File::open(&path)?)?.len(), 1);
            fs::remove_dir_all(home)?;
        }
        Ok(())
    }

    /// Nothing undoes a failed step, so failing is the same as dying there.
    #[test]
    fn an_interrupted_reset_loses_all_the_data_or_none() -> io::Result<()> {
        for old in [false, true] {
            for point in ["held", "runtime", "data"] {
                let (home, parent, path) = temporary(old)?;
                let failed = volume::released(|| {
                    reset(&parent, NAME, |step| match step == point {
                        true => Err(ErrorKind::Interrupted.into()),
                        false => Ok(()),
                    })
                });
                // A container from before the split has no `data`.
                assert_eq!(failed.is_err(), !(old && point == "data"));
                let whole = ["data/volume/kept", "runtime/volume/kept"]
                    .iter()
                    .any(|kept| path.join(kept).exists());
                assert_eq!(
                    whole,
                    point == "held" || (point == "runtime" && !old),
                    "{old} {point}"
                );
                volume::released(|| reset(&parent, NAME, |_| Ok(())))?;
                assert_eq!(
                    files::entries(&File::open(&path)?)?.len(),
                    1,
                    "{old} {point}"
                );
                fs::remove_dir_all(home)?;
            }
        }
        Ok(())
    }

    #[test]
    fn a_reset_waits_for_every_lease() -> io::Result<()> {
        let (home, parent, path) = temporary(false)?;
        let busy = || reset(&parent, NAME, |_| Ok(())).unwrap_err().kind();
        let session = volume::released(|| Held::shared(File::open(&path)?))?;
        assert_eq!(busy(), ErrorKind::WouldBlock);
        drop(session);
        for place in ["runtime", "data", "data/volume"] {
            let held = volume::released(|| Held::exclusive(File::open(path.join(place))?))?;
            assert_eq!(busy(), ErrorKind::WouldBlock, "{place}");
            drop(held);
        }
        assert!(path.join("data/volume/kept").exists());
        fs::remove_dir_all(home)
    }
}
