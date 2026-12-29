//! Retire an installation under its exclusive lease without erasing unrelated shared storage.
use super::*;

/// ADR 097: the directories r1 makes for a new user, and the ones it makes
/// for the package when its process starts.
pub(super) fn storage_of(home: &Path, package: &str) -> io::Result<PathBuf> {
    let root = managed(home, b"Storage", true)?;
    let make = |parent: &File, name: &str| -> io::Result<File> {
        match files::make_directory(parent, name.as_bytes()) {
            Err(e) if e.kind() != ErrorKind::AlreadyExists => Err(e),
            _ => files::open_directory(parent, name.as_bytes()),
        }
    };
    let new = files::open_directory(&root, b"0").is_err();
    let user = make(&root, "0")?;
    if new {
        for name in STANDARD_DIRECTORIES {
            make(&user, name)?;
        }
    }
    let android = make(&user, "Android")?;
    make(&android, "media")?;
    for name in ["data", "obb"] {
        make(&make(&android, name)?, package)?;
    }
    Ok(home.join("Library/Application Support/Aether/Storage"))
}

pub(in super::super) fn storage_root() -> io::Result<File> {
    managed(&home()?, b"Storage", false)
}

pub(crate) fn shared_storage(package: &str) -> io::Result<PathBuf> {
    storage_of(&home()?, package)
}

/// What r1 deletes with the package: its own directories, never the files
/// that it left in the rest of the storage.
pub(in super::super) fn forget_storage(home: &Path, package: &str) -> io::Result<()> {
    let absent = |e: &io::Error| e.kind() == ErrorKind::NotFound;
    let android = managed(home, b"Storage", false)
        .and_then(|root| files::open_directory(&root, b"0"))
        .and_then(|user| files::open_directory(&user, b"Android"));
    let android = match android {
        Err(e) if absent(&e) => return Ok(()),
        other => other?,
    };
    for name in ["data", "obb", "media"] {
        let gone = files::open_directory(&android, name.as_bytes()).and_then(|parent| {
            let own = files::open_directory(&parent, package.as_bytes())?;
            files::remove_tree(&parent, package.as_bytes(), &own)
        });
        match gone {
            Err(e) if absent(&e) => (),
            other => other?,
        }
    }
    Ok(())
}

/// `Environment.STANDARD_DIRECTORIES`, which MediaProvider makes once. One
/// that the user deletes stays deleted.
const STANDARD_DIRECTORIES: [&str; 12] = [
    "Alarms",
    "Audiobooks",
    "DCIM",
    "Documents",
    "Download",
    "Movies",
    "Music",
    "Notifications",
    "Pictures",
    "Podcasts",
    "Recordings",
    "Ringtones",
];

/// Takes the container out of sight in one step and then deletes it. The
/// launcher goes first: an interruption leaves an app that still opens by
/// the CLI, or nothing, and never a launcher without an app.
pub(super) fn remove(
    parent: &File,
    applications: &Path,
    name: &str,
    mut step: impl FnMut(&str) -> io::Result<()>,
) -> io::Result<()> {
    if !package_name(name) || name.len() > 230 {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "informe o nome do pacote instalado",
        ));
    }
    recover(parent);
    let dir = Held::exclusive(locate(parent, name)?).map_err(busy)?;
    let place = PathBuf::from(std::ffi::OsString::from_vec(files::path_of(&dir.0)?));
    let (Some(holder), Some(leaf)) = (place.parent(), place.file_name()) else {
        return Err(ErrorKind::InvalidData.into());
    };
    let holder = File::open(holder)?;
    let _volume = environment::hold_app(&dir.0).map_err(busy)?;
    step("held")?;
    app_launcher::remove(applications, name)?;
    step("launcher")?;
    let gone = format!("{REMOVING}{:032x}", random()?);
    transaction::hide(&holder, leaf.as_encoded_bytes(), parent, &gone, &dir)?;
    parent.sync_all()?;
    step("hidden")?;
    match files::remove(parent, index(name).as_bytes()) {
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        other => other?,
    }
    transaction::discard(parent, &gone, &dir)?;
    parent.sync_all()
}

/// Removes an installed app with everything it stored.
pub fn uninstall(name: &str) -> io::Result<bool> {
    let home = home()?;
    let parent = root(&home, false).map_err(|e| {
        if e.kind() == ErrorKind::NotFound {
            return io::Error::new(e.kind(), "nenhum aplicativo instalado");
        }
        e
    })?;
    super::super::end_background(&path_of(super::super::administration::checked(name)?)?.join("runtime"))?;
    remove(&parent, &home.join("Applications"), name, |_| Ok(()))?;
    if let Err(e) = forget_storage(&home, name) {
        eprintln!("As pastas de {name} no armazenamento compartilhado ficaram: {e}");
    }
    if let Err(e) = crate::android::facades::accounts::remove_by_owner(&home, name) {
        eprintln!("As contas de {name} não foram removidas: {e}");
    }
    println!("{name} removido");
    // ADR 093: a volume from before the container is never deleted here.
    let legacy = laboratory().join(format!("installed-{name}"));
    if legacy.symlink_metadata().is_ok() {
        println!(
            "Dados anteriores à pasta .aet preservados em {}",
            legacy.display()
        );
    }
    Ok(true)
}
