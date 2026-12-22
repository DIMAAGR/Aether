//! The persistent desktop installation is independent of the Android
//! execution volume. A directory, even one with a valid receipt, is never
//! sufficient authority to enter a worker.
use super::*;
use crate::android::{admission::package_name, package};
use crate::core::app::admission_check;
use crate::platforms::{app_launcher, private_files as files};
use std::io::ErrorKind;

fn home() -> io::Result<PathBuf> {
    std::env::home_dir()
        .filter(|p| p.is_absolute())
        .ok_or_else(|| ErrorKind::NotFound.into())
}

fn root(home: &Path, create: bool) -> io::Result<File> {
    let mut parent = package_cache::directory(home)?;
    let owner = parent.metadata()?.uid();
    for name in [
        b"Library".as_slice(),
        b"Application Support",
        b"Aether",
        b"Applications",
    ] {
        if create {
            match files::make_directory(&parent, name) {
                Ok(()) => (),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => (),
                Err(e) => return Err(e),
            }
        }
        parent = files::open_directory(&parent, name)?;
        let m = parent.metadata()?;
        if m.uid() != owner || m.mode() & 0o022 != 0 {
            return Err(ErrorKind::PermissionDenied.into());
        }
    }
    Ok(parent)
}

fn manifest(name: &str, digest: &str) -> String {
    // Both inputs are validated ASCII identifiers. No APK string is
    // interpolated as a path or JSON value outside that grammar.
    format!(
        "{{\"schema\":\"1.0\",\"package\":\"{name}\",\"sha256\":\"{digest}\",\"base\":\"package/base.apk\"}}\n"
    )
}

fn publish(parent: &File, name: &str, bytes: &[u8], digest: &str) -> io::Result<()> {
    if !package_name(name) || name.len() > 230 || digest != sha256_hex(bytes) {
        return Err(ErrorKind::InvalidInput.into());
    }
    let filename = format!("{name}.aet");
    let record = manifest(name, digest);
    match files::open_directory(parent, filename.as_bytes()) {
        Ok(existing) => {
            let (saved, _) = files::read_object(&existing, b"manifest.json", 1024)?;
            if saved != record.as_bytes() {
                return Err(ErrorKind::AlreadyExists.into());
            }
            let code = files::open_directory(&existing, b"package")?;
            let (apk, _) = files::read_object(&code, b"base.apk", bytes.len())?;
            if apk != bytes {
                return Err(ErrorKind::InvalidData.into());
            }
            return Ok(());
        }
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    let mut nonce = [0; 16];
    process::entropy(&mut nonce)?;
    let stage = format!(".install-{:032x}", u128::from_ne_bytes(nonce));
    files::make_directory(parent, stage.as_bytes())?;
    let pinned = files::open_directory(parent, stage.as_bytes())?;
    let result = (|| {
        files::make_directory(&pinned, b"package")?;
        let code = files::open_directory(&pinned, b"package")?;
        files::publish(&code, b"base.apk", bytes, false)?;
        code.sync_all()?;
        files::publish(&pinned, b"manifest.json", record.as_bytes(), false)?;
        pinned.sync_all()?;
        let current = files::open_directory(parent, stage.as_bytes())?;
        if !pending::same_directory(&pinned.metadata()?, &current.metadata()?) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        files::rename(parent, stage.as_bytes(), parent, filename.as_bytes(), false)
    })();
    if result.is_err() {
        pending::remove_staging(parent, stage.as_bytes(), &pinned)?;
    }
    result?;
    parent.sync_all()
}

pub(in crate::core::app::activity) fn launcher_name(app: AdmittedApp) -> Option<String> {
    let dir = checked_directory(app).ok()?;
    let (bytes, _) = files::read_object(&dir, b"launcher-name", 255).ok()?;
    let name = String::from_utf8(bytes).ok()?;
    (name.ends_with(".app") && !name.starts_with('.') && !name.contains('/')).then_some(name)
}

pub struct InstallPreview {
    pub inventory: package::Inventory,
    pub label: Option<String>,
    pub icon: Option<Vec<u8>>,
    pub signature: Option<package::signature::VerifiedSignature>,
    pub permissions: Vec<String>,
}

pub fn preview_install(path: &Path) -> io::Result<InstallPreview> {
    let bytes = read_bounded(path, package::MAX_APK_SIZE)?;
    let inventory = package::inspect(&bytes).map_err(io::Error::other)?;
    let signature = package::signature::verify_for_storage(&bytes).map_err(io::Error::other)?;
    let (label, icon) = package::launcher_metadata(&bytes)
        .map(|(label, icon)| (label, icon.ok()))
        .unwrap_or_default();
    let permissions = inventory.manifest.declared_permission_names();
    Ok(InstallPreview {
        inventory,
        label,
        icon,
        signature,
        permissions,
    })
}

pub fn install_confirmed(path: &Path, digest: &str) -> io::Result<bool> {
    install(path, Some(digest))
}

pub(super) fn install(path: &Path, confirmed: Option<&str>) -> io::Result<bool> {
    let bytes = read_bounded(path, package::MAX_APK_SIZE)?;
    let digest = sha256_hex(&bytes);
    if confirmed.is_some_and(|expected| expected != digest) {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "O APK mudou após a análise. Abra o arquivo novamente.",
        ));
    }
    let admitted = AdmittedApp::from_digest(&digest);
    let mut verified = None;
    let name = if let Some(app) = admitted {
        app.package().to_owned()
    } else {
        let inventory = package::inspect(&bytes).map_err(io::Error::other)?;
        let name = inventory.manifest.package;
        if inventory.sha256 != digest || admission_check::reserved_install_package(&name) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        verified = package::signature::verify_for_storage(&bytes).map_err(io::Error::other)?;
        if verified.is_none() {
            eprintln!("Assinatura v1 verificada somente para armazenamento");
        }
        name
    };
    let home = home()?;
    let parent = root(&home, true)?;
    publish(&parent, &name, &bytes, &digest)?;
    println!(
        "Pasta instalada · {}",
        home.join("Library/Application Support/Aether/Applications")
            .join(format!("{name}.aet"))
            .display()
    );
    let (label, icon) = package::launcher_metadata(&bytes).unwrap_or_else(|e| (None, Err(e)));
    let artwork = icon
        .map_err(|error| {
            eprintln!("Ícone do APK indisponível ({error}), usando o padrão do macOS");
        })
        .ok();
    let launcher = app_launcher::publish(
        &home.join("Applications"),
        &name,
        &std::env::current_exe()?,
        artwork.as_deref(),
        label.as_deref(),
    )?;
    // A cosmetic hint only. Never use it to find executable code or authorize a session.
    let dir = files::open_directory(&parent, format!("{name}.aet").as_bytes())?;
    let filename = launcher
        .file_name()
        .ok_or(ErrorKind::InvalidData)?
        .as_encoded_bytes();
    if let Err(e) = files::publish(&dir, b"launcher-name", filename, true) {
        eprintln!("Nome do launcher indisponível para o Dock da CLI ({e})");
    }
    println!("Launcher · {}", launcher.display());
    let app = match (admitted, verified) {
        (Some(app), _) => Some(app),
        (None, Some(signature)) => {
            let result = admission_check::verified_profile(&bytes, signature)
                .map_err(|(_, message)| io::Error::other(message))
                .and_then(|report| external::from_profile(&bytes, report));
            match result {
                Ok(app) => Some(app),
                Err(e) => {
                    eprintln!("{name} instalado · preparação pendente ({e})");
                    None
                }
            }
        }
        (None, None) => None,
    };
    if let Some(app) = app {
        drop(bytes);
        let result = (|| -> io::Result<&str> {
            match installation(&installed(&workspace()?, app)?)? {
                Installation::Installed => {
                    admitted_bytes(app)?;
                    resolve_installed(app)?;
                    Ok("volume de execução existente conferido")
                }
                Installation::Absent => {
                    if prepare_runtime(
                        app,
                        admitted_bytes(app)?,
                        LaunchLogs::Off,
                        Regime::QuickCore,
                    )? {
                        Ok("volume de execução preparado")
                    } else {
                        Err(io::Error::other("preparação incompleta"))
                    }
                }
                _ => Err(io::Error::other("volume existente incompleto, preservado")),
            }
        })();
        match result {
            Ok(status) => println!("{name} instalado · {status}"),
            Err(error) => eprintln!(
                "{name} instalado · preparação pendente ({error}) · nova tentativa na abertura"
            ),
        }
    } else {
        println!("{name} instalado em .aet · nova tentativa de preparação na abertura");
    }
    Ok(true)
}

// The registry decides which exact digest can enter the runtime. Never
// take a digest supplied by a container as a launch grant.
pub(super) fn path(app: AdmittedApp) -> io::Result<PathBuf> {
    Ok(home()?
        .join("Library/Application Support/Aether/Applications")
        .join(format!("{}.aet", app.package())))
}

// The path selects a managed installation. It never becomes a new root
// for the guest, even when a copied manifest and APK match the registry.
pub(super) fn from_path(request: &Path) -> io::Result<AdmittedApp> {
    let name = request
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| package_name(s))
        .ok_or(ErrorKind::InvalidInput)?;
    // Strip trailing separators so O_NOFOLLOW applies to the last component.
    let normalized: PathBuf = request.components().collect();
    let requested = package_cache::directory(&normalized)?;
    let parent = root(&home()?, false)?;
    let managed = files::open_directory(&parent, format!("{name}.aet").as_bytes())?;
    if !pending::same_directory(&requested.metadata()?, &managed.metadata()?) {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "pasta .aet fora da instalação registrada",
        ));
    }
    match AdmittedApp::all().find(|app| app.package() == name) {
        Some(app) => Ok(app),
        None => external_app(&managed, name),
    }
}

/// The APK of a managed installation, checked against its receipt. Neither
/// proves that the package may execute.
fn stored_bytes(dir: &File, name: &str) -> io::Result<Vec<u8>> {
    let (record, _) = files::read_object(dir, b"manifest.json", 1024)?;
    let code = files::open_directory(dir, b"package")?;
    let (bytes, _) = files::read_object(&code, b"base.apk", SOURCE_LIMIT as usize)?;
    if record != manifest(name, &sha256_hex(&bytes)).as_bytes() {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "manifesto .aet inválido ou APK alterado",
        ));
    }
    Ok(bytes)
}

pub(super) fn stored(name: &str) -> io::Result<(File, Vec<u8>)> {
    if !package_name(name) || name.len() > 230 {
        return Err(ErrorKind::InvalidInput.into());
    }
    let dir = files::open_directory(&root(&home()?, false)?, format!("{name}.aet").as_bytes())?;
    let bytes = stored_bytes(&dir, name)?;
    Ok((dir, bytes))
}

fn external_app(dir: &File, name: &str) -> io::Result<AdmittedApp> {
    let app = external::authenticate(&stored_bytes(dir, name)?)?;
    if app.package() != name {
        return Err(ErrorKind::PermissionDenied.into());
    }
    Ok(app)
}

pub(super) fn external_by_name(name: &str) -> io::Result<Option<AdmittedApp>> {
    if !package_name(name) || name.len() > 230 {
        return Ok(None);
    }
    let folder = root(&home()?, false)
        .and_then(|parent| files::open_directory(&parent, format!("{name}.aet").as_bytes()));
    match folder {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        other => external_app(&other?, name).map(Some),
    }
}

fn has_manifest(dir: &File, name: &str) -> io::Result<bool> {
    let (bytes, _) = files::read_object(dir, b"manifest.json", 1024)?;
    let Some(hash) = std::str::from_utf8(&bytes)
        .ok()
        .and_then(|s| s.split("\"sha256\":\"").nth(1))
        .and_then(|s| s.split('"').next())
    else {
        return Ok(false);
    };
    Ok(hash.len() == 64
        && hash.bytes().all(|b| b.is_ascii_hexdigit())
        && manifest(name, hash).as_bytes() == bytes)
}

pub(super) fn checked_directory(app: AdmittedApp) -> io::Result<File> {
    let parent = root(&home()?, false)?;
    let dir = files::open_directory(&parent, format!("{}.aet", app.package()).as_bytes())?;
    let (receipt, _) = files::read_object(&dir, b"manifest.json", 1024)?;
    if receipt != manifest(app.package(), app.digest()).as_bytes() {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "manifesto .aet não corresponde ao APK admitido",
        ));
    }
    Ok(dir)
}

pub(super) fn admitted_bytes(app: AdmittedApp) -> io::Result<Vec<u8>> {
    let dir = checked_directory(app)?;
    let code = files::open_directory(&dir, b"package")?;
    let (bytes, _) = files::read_object(&code, b"base.apk", SOURCE_LIMIT as usize)?;
    if sha256_hex(&bytes) != app.digest() {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "integridade do APK em .aet não confere",
        ));
    }
    Ok(bytes)
}

pub fn list_containers() -> io::Result<Vec<String>> {
    Ok(container_states()?
        .into_iter()
        .filter_map(|(name, state)| (state == Installation::Container).then_some(name))
        .collect())
}

/// Read receipts only. A missing or malformed receipt is local to that
/// directory. Permissions and other filesystem errors still reach the caller.
pub fn container_states() -> io::Result<Vec<(String, Installation)>> {
    let parent = match root(&home()?, false) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        other => other?,
    };
    let mut names = Vec::new();
    for (entry, is_dir) in files::entries(&parent)? {
        if !is_dir {
            continue;
        }
        let Some(name) = std::str::from_utf8(&entry)
            .ok()
            .and_then(|s| s.strip_suffix(".aet"))
            .filter(|s| package_name(s))
        else {
            continue;
        };
        let dir = files::open_directory(&parent, &entry)?;
        let state = match has_manifest(&dir, name) {
            Ok(true) => Installation::Container,
            Ok(false) => Installation::Incomplete,
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::InvalidData) => {
                Installation::Incomplete
            }
            Err(e) => return Err(e),
        };
        names.push((name.to_owned(), state));
    }
    names.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn atomic_directory_install_rejects_substitution_and_never_grants_launch() -> io::Result<()> {
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let temp = std::env::temp_dir().join(format!("aet-{:x}", u128::from_ne_bytes(nonce)));
        fs::DirBuilder::new().mode(0o700).create(&temp)?;
        let parent = root(&temp, true)?;
        let data = b"fixture";
        let digest = sha256_hex(data);
        assert!(publish(&parent, "../escape", data, &digest).is_err());
        for _ in 0..2 {
            publish(&parent, "org.example", data, &digest)?;
        }
        let path = temp.join("Library/Application Support/Aether/Applications/org.example.aet");
        assert!(path.is_dir() && !path.join("launcher-v1").exists());
        let base = path.join("package/base.apk");
        assert_eq!(fs::read(&base)?, data);
        assert!(publish(&parent, "org.example", b"new", &sha256_hex(b"new")).is_err());
        fs::write(&base, b"changed")?;
        assert!(publish(&parent, "org.example", data, &digest).is_err());
        std::os::unix::fs::symlink(&path, path.with_file_name("com.other.aet"))?;
        assert!(publish(&parent, "com.other", data, &digest).is_err());
        fs::remove_dir_all(temp)
    }
}
