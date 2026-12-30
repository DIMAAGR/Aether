//! Optional local AppKit launcher. The bundle contains only host code and
//! an invocation of the same CLI used from the terminal, never APK bytes.
mod icon;
use super::{core_foundation, private_files, process};
use crate::shared::algorithms::digest::sha256_hex;
use std::{
    fs::{self, File},
    io::{self, ErrorKind},
    os::unix::{
        ffi::OsStringExt,
        fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    },
    path::{Path, PathBuf},
};

const STUB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/aether-launcher"));

fn codesign(path: &Path, args: &[&str]) -> io::Result<()> {
    let output = crate::platforms::process::sealed("/usr/bin/codesign")
        .env_clear()
        .args(args)
        .arg(path)
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(crate::shared::codecs::utf8::decode_lossy(
            output.stderr,
        )));
    }
    Ok(())
}

fn safe_label(label: &str) -> Option<&str> {
    let text = label.trim();
    (!text.is_empty() && text.len() <= 180 && !text.starts_with('.') &&
        !text.to_ascii_lowercase().ends_with(".app") &&
        !text.chars().any(|c| c.is_control() || matches!(c, '/' | ':' | '\\' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{fffe}' | '\u{ffff}')))
        .then_some(text)
}

/// Text between two tags of a property list.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn info(package: &str, label: &str, cli: &Path, identifier: &str) -> io::Result<String> {
    let label = escaped(label);
    let executable = cli
        .to_str()
        .filter(|s| !s.chars().any(char::is_control))
        .map(escaped)
        .ok_or(ErrorKind::InvalidInput)?;
    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleExecutable</key><string>AetherLauncher</string>
<key>CFBundleIdentifier</key><string>{identifier}</string>
<key>CFBundleName</key><string>{label}</string>
<key>CFBundleDisplayName</key><string>{label}</string>
<key>CFBundleVersion</key><string>1</string>
<key>AetherPackage</key><string>{package}</string>
<key>AetherCLI</key><string>{executable}</string>
<key>AetherInstaller</key><string>dev.aether.installer</string>
</dict></plist>
"#
    ))
}

fn build(path: &Path, mut plist: String, artwork: Option<&[u8]>) -> io::Result<()> {
    let contents = path.join("Contents");
    let macos = contents.join("MacOS");
    fs::create_dir(&contents)?;
    fs::create_dir(&macos)?;
    if let Some(image) = artwork {
        let resources = contents.join("Resources");
        fs::create_dir(&resources)?;
        match icon::write(image, &resources.join("AppIcon.icns")) {
            Ok(()) => {
                plist = plist.replace(
                    "</dict>",
                    "<key>CFBundleIconFile</key><string>AppIcon.icns</string></dict>",
                )
            }
            Err(error) => {
                fs::remove_dir_all(resources)?;
                eprintln!("Ícone indisponível ({error}), usando o padrão do macOS");
            }
        }
    }
    fs::write(contents.join("Info.plist"), plist)?;
    let stub = macos.join("AetherLauncher");
    fs::write(&stub, STUB)?;
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755))?;
    codesign(path, &["--force", "--sign", "-", "--timestamp=none"])?;
    codesign(path, &["--verify", "--strict"])
}

// A valid ad hoc signature alone cannot identify our launcher. Compare
// against a freshly signed build, including the CLI path and package.
fn same_launcher(installed: &File, expected: &File) -> io::Result<bool> {
    let compare = |left: &File, right: &File, name: &[u8]| -> io::Result<bool> {
        let a = private_files::open(left, name, true, false, false)?;
        let b = private_files::open(right, name, true, false, false)?;
        let metadata = a.metadata()?;
        if !metadata.is_file() || metadata.nlink() != 1 || metadata.len() != b.metadata()?.len() {
            return Ok(false);
        }
        let mut a = io::BufReader::new(a);
        let mut b = io::BufReader::new(b);
        let mut remaining = metadata.len();
        let mut first = [0; 4096];
        let mut second = [0; 4096];
        while remaining != 0 {
            use io::Read;
            let n = remaining.min(first.len() as u64) as usize;
            a.read_exact(&mut first[..n])?;
            b.read_exact(&mut second[..n])?;
            if first[..n] != second[..n] {
                return Ok(false);
            }
            remaining -= n as u64;
        }
        Ok(true)
    };
    let a = private_files::open_directory(installed, b"Contents")?;
    let b = private_files::open_directory(expected, b"Contents")?;
    if !compare(&a, &b, b"Info.plist")? {
        return Ok(false);
    }
    match private_files::open_directory(&b, b"Resources") {
        Ok(expected) => {
            let actual = private_files::open_directory(&a, b"Resources")?;
            if !compare(&actual, &expected, b"AppIcon.icns")? {
                return Ok(false);
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound => (),
        Err(error) => return Err(error),
    }
    compare(
        &private_files::open_directory(&a, b"MacOS")?,
        &private_files::open_directory(&b, b"MacOS")?,
        b"AetherLauncher",
    )
}

fn bundle_name(package: &str, digest: &str) -> String {
    format!(
        "Aether {}-{}.app",
        &package[..package.len().min(224)],
        &digest[..12]
    )
}

pub(crate) fn installed_icon(package: &str, hint: Option<String>) -> Option<PathBuf> {
    let name = hint.unwrap_or_else(|| bundle_name(package, &sha256_hex(package.as_bytes())));
    let file = std::env::home_dir()?
        .join("Applications")
        .join(name)
        .join("Contents/Resources/AppIcon.icns");
    let metadata = file.symlink_metadata().ok()?;
    (metadata.is_file() && metadata.len() <= (8 << 20) + 16).then_some(file)
}

fn identifier(digest: &str) -> String {
    format!("dev.aether.launcher.{digest}")
}

/// Whether macOS refuses the notifications of an app, as its launcher last saw.
pub(crate) fn notices_blocked(package: &str) -> bool {
    let id = identifier(&sha256_hex(package.as_bytes()));
    core_foundation::preference(c"AetherNoticesBlocked", &id).unwrap_or(false)
}

fn staging(name: &[u8]) -> bool {
    private_files::staged(name, ".aether-", ".app")
}

fn markers(package: &str, id: &str) -> [String; 2] {
    [
        format!("<key>CFBundleIdentifier</key><string>{id}</string>"),
        format!("<key>AetherPackage</key><string>{package}</string>"),
    ]
}

/// Only the identifier and the package that `publish` wrote make a bundle ours.
fn ours(bundle: &File, markers: &[String; 2]) -> io::Result<bool> {
    use io::Read;
    let contents = private_files::open_directory(bundle, b"Contents")?;
    let file = private_files::open(&contents, b"Info.plist", true, false, false)?;
    if !file.metadata()?.is_file() {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut text = String::new();
    file.take(64 * 1024).read_to_string(&mut text)?;
    Ok(markers.iter().all(|marker| text.contains(marker)))
}

fn folder(applications: &Path) -> io::Result<Option<File>> {
    match File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(applications)
    {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        other => other.map(Some),
    }
}

/// The launchers of one package, under any name the user gave them. A bundle
/// that is not a private directory of this user is left out.
fn bundles(parent: &File, package: &str) -> io::Result<impl Iterator<Item = (Vec<u8>, File)>> {
    let mut expected = None;
    Ok(private_files::entries(parent)?
        .into_iter()
        .filter_map(move |(name, is_directory)| {
            if !is_directory || !name.ends_with(b".app") || staging(&name) {
                return None;
            }
            // Another application's bundle may be unreadable, and is not ours.
            let bundle = private_files::open_directory(parent, &name).ok()?;
            let keys = expected.get_or_insert_with(|| {
                let digest = sha256_hex(package.as_bytes());
                markers(package, &identifier(&digest))
            });
            ours(&bundle, keys)
                .unwrap_or(false)
                .then_some((name, bundle))
        }))
}

/// Where the launcher of a package is, for an interface that opens the app.
pub(crate) fn find(applications: &Path, package: &str) -> io::Result<Option<PathBuf>> {
    let Some(parent) = folder(applications)? else {
        return Ok(None);
    };
    Ok(bundles(&parent, package)?
        .map(|(name, _)| name)
        .min()
        .map(|name| applications.join(std::ffi::OsString::from_vec(name))))
}

/// Removes every launcher of one package.
pub(crate) fn remove(applications: &Path, package: &str) -> io::Result<usize> {
    let Some(parent) = folder(applications)? else {
        return Ok(0);
    };
    private_files::reclaim(&parent, staging)?;
    // Pin every match before changing the directory. remove_tree checks each
    // name against that same open directory, even after a concurrent rename.
    let found: Vec<_> = bundles(&parent, package)?.collect();
    for (name, bundle) in &found {
        private_files::remove_tree(&parent, name, bundle)?;
    }
    Ok(found.len())
}

pub(crate) fn publish(
    applications: &Path,
    package: &str,
    cli: &Path,
    artwork: Option<&[u8]>,
    label: Option<&str>,
) -> io::Result<PathBuf> {
    if !applications.is_absolute()
        || !cli.is_absolute()
        || package.len() > 255
        || !package.contains('.')
        || !package
            .split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'))
    {
        return Err(ErrorKind::InvalidInput.into());
    }
    let cli = cli.canonicalize()?;
    let meta = cli.metadata()?;
    if !meta.is_file() || meta.mode() & 0o111 == 0 || meta.mode() & 0o022 != 0 {
        return Err(ErrorKind::PermissionDenied.into());
    }
    // Preserve identity even on case-insensitive volumes and for long names.
    let digest = sha256_hex(package.as_bytes());
    let label = label.and_then(safe_label);
    let fallback = label.map_or_else(
        || bundle_name(package, &digest),
        |s| format!("{s} ({}).app", &digest[..12]),
    );
    let identifier = identifier(&digest);
    let plist = info(package, label.unwrap_or(package), &cli, &identifier)?;
    match fs::DirBuilder::new().mode(0o700).create(applications) {
        Err(e) if e.kind() == ErrorKind::AlreadyExists => (),
        result => result?,
    }
    let parent = File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(applications)?;
    let meta = parent.metadata()?;
    // SAFETY: geteuid takes no arguments and transfers no ownership.
    if meta.uid() != unsafe { libc::geteuid() } || meta.mode() & 0o022 != 0 {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let mut nonce = [0; 16];
    process::entropy(&mut nonce)?;
    let stage = format!(".aether-{:032x}.app", u128::from_be_bytes(nonce));
    let temp = applications.join(&stage);
    let preferred = label.map(|s| format!("{s}.app"));
    // Preserve the disambiguated path on reinstall even after the other app is removed.
    let mut name = if applications.join(&fallback).try_exists()? {
        fallback.clone()
    } else {
        preferred.unwrap_or_else(|| fallback.clone())
    };
    if let Err(error) = private_files::reclaim(&parent, staging) {
        eprintln!("Launcher incompleto de outra instalação não foi apagado ({error})");
    }
    private_files::make_directory(&parent, stage.as_bytes())?;
    let held =
        private_files::Held::exclusive(private_files::open_directory(&parent, stage.as_bytes())?)?;
    let staging = &held.0;
    let pinned = staging.metadata()?;
    let check_stage = || {
        let current = temp.symlink_metadata()?;
        if (pinned.dev(), pinned.ino()) != (current.dev(), current.ino()) {
            return Err(io::Error::from(ErrorKind::PermissionDenied));
        }
        Ok(())
    };
    let result = (|| {
        check_stage()?;
        build(&temp, plist, artwork)?;
        check_stage()?;
        loop {
            match private_files::rename(&parent, stage.as_bytes(), &parent, name.as_bytes(), false)
            {
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                    let existing = private_files::open_directory(&parent, name.as_bytes());
                    if let Ok(dir) = existing {
                        if same_launcher(&dir, staging).unwrap_or(false) {
                            codesign(&applications.join(&name), &["--verify", "--strict"])?;
                            return Ok(false);
                        }
                        // An earlier version, or a CLI that has moved.
                        if ours(&dir, &markers(package, &identifier)).unwrap_or(false) {
                            private_files::remove_tree(&parent, name.as_bytes(), &dir)?;
                            continue;
                        }
                    }
                    if name == fallback {
                        return Err(e);
                    }
                    name.clone_from(&fallback);
                }
                result => return result.map(|_| true),
            }
        }
    })();
    if !matches!(result, Ok(true)) {
        check_stage()?;
        fs::remove_dir_all(&temp)?;
    }
    result.map(|_| applications.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn native_bundle_is_signed_unique_and_exclusive() -> io::Result<()> {
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let temp =
            std::env::temp_dir().join(format!("aet-launch-{:032x}", u128::from_be_bytes(nonce)));
        fs::DirBuilder::new().mode(0o700).create(&temp)?;
        let result = (|| {
            let folder = temp.join("Applications");
            let cli = temp.join("aether & test");
            fs::copy(std::env::current_exe()?, &cli)?;
            fs::set_permissions(&cli, fs::Permissions::from_mode(0o700))?;
            let package = "org.example.aet_062";
            let first = publish(&folder, package, &cli, None, None)?;
            assert_eq!(publish(&folder, package, &cli, None, None)?, first);
            // The CLI moved: the launcher is replaced, never duplicated.
            let moved = temp.join("moved");
            fs::copy(&cli, &moved)?;
            assert_eq!(publish(&folder, package, &moved, None, None)?, first);
            assert_eq!(fs::read_dir(&folder)?.count(), 1);
            assert_eq!(publish(&folder, package, &cli, None, None)?, first);
            assert_ne!(
                first,
                publish(&folder, "org.example.AET_062", &cli, None, None)?
            );
            assert_eq!(fs::read_dir(&folder)?.count(), 2);
            let label = Some("Café & <Tea>");
            let named = publish(&folder, "org.example.tea", &cli, None, label)?;
            assert_eq!(named.file_name().unwrap(), "Café & <Tea>.app");
            let other = publish(&folder, "org.example.other", &cli, None, label)?;
            assert_ne!(named, other);
            assert_eq!(
                other,
                publish(&folder, "org.example.other", &cli, None, label)?
            );
            for bad in [
                "../escape",
                ".hidden",
                "x:y",
                "a/b",
                "a\nfoo",
                "  ",
                "bad\u{202e}txt",
            ] {
                assert_eq!(safe_label(bad), None);
            }
            let renamed = folder.join("Renamed by the user.app");
            fs::rename(&named, &renamed)?;
            // Work a dead installation left, and a name this program never uses.
            let dead = folder.join(format!(".aether-{:032x}.app", 7));
            fs::create_dir_all(dead.join("Contents"))?;
            fs::create_dir(folder.join(".aether-7.app"))?;
            assert!(find(&folder, "org.example.tea")?.is_some_and(|path| path.is_dir()));
            assert_eq!(remove(&folder, "org.example.tea")?, 1);
            assert_eq!(find(&folder, "org.example.tea")?, None);
            assert_eq!(find(&temp.join("absent"), "org.example.tea")?, None);
            assert!(!renamed.exists() && !dead.exists() && other.exists());
            assert!(folder.join(".aether-7.app").exists());
            assert_eq!(remove(&folder, "org.example.tea")?, 0);
            assert_eq!(remove(&temp.join("absent"), "org.example.tea")?, 0);
            let info = first.join("Contents/Info.plist");
            let value = |name: &str| -> io::Result<String> {
                let out = crate::platforms::process::sealed("/usr/bin/plutil")
                    .args(["-extract", name, "raw", "-o", "-"])
                    .arg(&info)
                    .output()?;
                assert!(out.status.success());
                Ok(String::from_utf8(out.stdout).unwrap().trim_end().to_owned())
            };
            assert_eq!(value("AetherCLI")?, cli.canonicalize()?.to_str().unwrap());
            assert_eq!(value("AetherPackage")?, package);
            assert_eq!(value("CFBundleExecutable")?, "AetherLauncher");
            assert!(value("CFBundleIdentifier")?.starts_with("dev.aether.launcher."));
            fs::write(&info, b"another application")?;
            assert!(publish(&folder, package, &cli, None, None).is_err());
            assert_eq!(fs::read(&info)?, b"another application");
            assert_eq!(remove(&folder, package)?, 0);
            let alias = temp.join("alias");
            symlink(&folder, &alias)?;
            assert!(publish(&alias, package, &cli, None, None).is_err());
            assert!(publish(&folder, "../escape", &cli, None, None).is_err());
            assert!(publish(&folder, package, Path::new("aether"), None, None).is_err());
            Ok(())
        })();
        fs::remove_dir_all(temp)?;
        result
    }
}
