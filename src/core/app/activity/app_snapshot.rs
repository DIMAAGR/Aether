//! A separate process image for an admitted visual application. Paths come
//! exclusively from the compiled classpath or fixed Android profile.
use super::*;
use crate::android::package::dynamic_colors;
use crate::core::app::installed_app::{INSTALLED_LIBRARIES, INSTALLED_SPLITS, PUBLIC_LIBRARIES};
use crate::core::constants::profile as profile_paths;
use crate::core::constants::session as session_files;
use std::{collections::BTreeSet, os::unix::fs::PermissionsExt};

const CLASSPATH: &str =
    include_str!("../../../../tests/differential/activity-system-server-classpath.lock");
const NATIVE: &str =
    include_str!("../../../../tests/differential/activity-connectivity-native.lock");
const DATA_STATFS: &str =
    include_str!("../../../../tests/fixtures/system-server/data-system-statfs.android15");
const JNI: [&str; 2] = [
    "/apex/com.android.tethering/lib64/libframework-connectivity-jni.so",
    "/apex/com.android.tethering/lib64/libframework-connectivity-tiramisu-jni.so",
];

/// None means the leaf is directly under the borrowed root. Resolve the
/// path anew on each call so a check after cloning sees the named copy.
fn descend<'a>(root: &File, guest: &'a str, create: bool) -> io::Result<(Option<File>, &'a str)> {
    let mut directory = None;
    let mut parts = guest
        .strip_prefix('/')
        .ok_or(io::ErrorKind::InvalidData)?
        .split('/')
        .peekable();
    while let Some(name) = parts.next() {
        if parts.peek().is_none() {
            return Ok((directory, name));
        }
        let parent = directory.as_ref().unwrap_or(root);
        let component = name.as_bytes();
        if create {
            private_files::make_directory_if_missing(parent, component)?;
        }
        directory = Some(private_files::open_directory(parent, component)?);
    }
    Err(io::ErrorKind::InvalidData.into())
}

/// Package preparation retains this parent for later identity checks.
pub(super) fn relative(root: &File, guest: &str, create: bool) -> io::Result<(File, String)> {
    let (dir, name) = descend(root, guest, create)?;
    let parent = match dir {
        Some(dir) => dir,
        None => root.try_clone()?,
    };
    Ok((parent, name.into()))
}

pub(super) fn source(root: &File, guest: &str) -> io::Result<File> {
    let (dir, name) = descend(root, guest, false)?;
    let parent = dir.as_ref().unwrap_or(root);
    let file = private_files::open(parent, name.as_bytes(), true, false, false)?;
    if !file.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(file)
}

fn project(root: &File, out: &File, guest: &str, digest: &str) -> io::Result<()> {
    let file = source(root, guest)?;
    let (parent, name) = relative(out, guest, true)?;
    private_files::clone_file(&file, &parent, name.as_bytes())?;
    system_profile::verify(&source(out, guest)?, digest)
}

fn jars<'a>(manifest: &'a str, paths: &BTreeSet<&str>) -> io::Result<Vec<&'a str>> {
    let mut seen = BTreeSet::new();
    let mut rows = Vec::new();
    for line in manifest.lines() {
        let mut fields = line.split_ascii_whitespace();
        let Some((kind, path)) = selected_jar(&mut fields, paths) else {
            continue;
        };
        let Some(value) = fields.next() else {
            return Err(io::ErrorKind::InvalidData.into());
        };
        if !seen.insert((kind, path))
            || match kind {
                "file" => {
                    value.len() != 64
                        || !value.bytes().all(|b| b.is_ascii_hexdigit())
                        || !fields.eq(["1000", "1000", "0644"])
                }
                "fs" => fields.next().is_some(),
                _ => true,
            }
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        rows.push(line);
    }
    if paths.is_empty() || seen.len() != 2 * paths.len() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(rows)
}

fn selected_jar<'a>(
    fields: &mut std::str::SplitAsciiWhitespace<'a>,
    paths: &BTreeSet<&str>,
) -> Option<(&'a str, &'a str)> {
    let kind = fields.next()?;
    let path = fields.next()?;
    paths.contains(path).then_some((kind, path))
}

// The classpath picks names only. Projected APEX versions can differ from
// the base image. Freeze the verified rows before publishing the snapshot.
pub(super) struct Projection {
    paths: BTreeSet<&'static str>,
    rows: Vec<String>,
}

impl Projection {
    pub(super) fn freeze(manifest: &str) -> io::Result<Self> {
        let paths = CLASSPATH
            .lines()
            .filter_map(|row| row.split_ascii_whitespace().nth(1))
            .filter(|name| {
                [
                    "/apex/com.android.permission/javalib/",
                    "/apex/com.android.extservices/javalib/",
                    "/apex/com.android.adservices/javalib/",
                    "/apex/com.android.tethering/javalib/",
                ]
                .iter()
                .any(|prefix| name.starts_with(prefix))
            })
            .collect();
        let rows = jars(manifest, &paths)?
            .into_iter()
            .map(str::to_owned)
            .collect();
        Ok(Self { paths, rows })
    }

    fn check(&self, manifest: &str) -> io::Result<()> {
        // Freeze already validated each complete row. Match the same selection
        // byte for byte, including order and multiplicity, without a second set.
        let rows = manifest.lines().filter(|line| {
            selected_jar(&mut line.split_ascii_whitespace(), &self.paths).is_some()
        });
        if !rows.eq(self.rows.iter().map(String::as_str)) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(())
    }
}

fn native_pin(guest: &str) -> io::Result<&'static str> {
    let mut pins = NATIVE
        .lines()
        .filter_map(|row| row.split_once(' '))
        .filter_map(|(digest, name)| (name == guest).then_some(digest));
    let pin = pins.next().ok_or(io::ErrorKind::InvalidData)?;
    if pins.next().is_some() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(pin)
}

pub(super) fn create<'a>(
    logs: &Path,
    installed: &File,
    splits: impl Iterator<Item = (String, &'a File)>,
    libraries: &[(Vec<u8>, File)],
    projection: &Projection,
) -> io::Result<()> {
    snapshot::create(logs, snapshot::Role::App)?;
    let parent = File::open(logs)?;
    let session = private_files::open_directory(&parent, b"session")?;
    let out = private_files::open_directory(&parent, b"app-session")?;
    source(&out, profile_paths::ICU_DATA)?;
    let mut manifest = String::new();
    source(&session, session_files::MANIFEST_PATH)?.read_to_string(&mut manifest)?;
    projection.check(&manifest)?;
    let mut app_manifest = String::new();
    source(&out, session_files::MANIFEST_PATH)?.read_to_string(&mut app_manifest)?;
    let system_stat = system_profile::geometry(&app_manifest, profile_paths::BASE_LIBRARY)?;
    let store = package_cache::store()?;
    let mut file =
        private_files::open_for_append(&out, session_files::MANIFEST_NAME.as_bytes(), false)?;
    writeln!(file, "dir /apex/com.android.i18n/etc/icu 0 2000")?;
    for (guest, digest) in system_profile::shared_java_libraries() {
        let blob = source(&store, &package_cache::blob(digest))?;
        let (dir, name) = relative(&out, guest, true)?;
        private_files::clone_file(&blob, &dir, name.as_bytes())?;
        let copy = source(&out, guest)?;
        system_profile::verify(&copy, digest)?;
        copy.set_permissions(fs::Permissions::from_mode(0o644))?;
        writeln!(file, "file {guest} {digest} 0 0 0644")?;
        writeln!(file, "fs {guest} {system_stat}")?;
    }
    for row in &projection.rows {
        let mut fields = row.split_ascii_whitespace();
        if fields.next() == Some("file") {
            project(
                &session,
                &out,
                fields.next().unwrap(),
                fields.next().unwrap(),
            )?;
        }
        writeln!(file, "{row}")?;
    }
    for (path, bytes) in dynamic_colors::files() {
        let (dir, name) = relative(&out, path, true)?;
        private_files::open(&dir, name.as_bytes(), false, true, true)?.write_all(&bytes)?;
        writeln!(file, "file {path} {} 1000 1000 0644", sha256_hex(&bytes))?;
        writeln!(file, "fs {path} {}", DATA_STATFS.trim())?;
    }
    private_files::clone_file(installed, &out, b"installed.apk")?;
    let mut splits = splits.peekable();
    if splits.peek().is_some() {
        private_files::make_directory(&out, INSTALLED_SPLITS.as_bytes())?;
        let copies = private_files::open_directory(&out, INSTALLED_SPLITS.as_bytes())?;
        for (name, file) in splits {
            private_files::clone_file(file, &copies, name.as_bytes())?;
        }
    }
    private_files::make_directory(&out, INSTALLED_LIBRARIES.as_bytes())?;
    let copies = private_files::open_directory(&out, INSTALLED_LIBRARIES.as_bytes())?;
    for (name, file) in libraries {
        if crate::android::package::built_for_4k(file)? {
            let mut library = Vec::new();
            file.try_clone()?.read_to_end(&mut library)?;
            // The worker derives the same bytes from the admitted APK.
            let (library, _) = crate::android::package::loadable_library(library);
            private_files::publish(&copies, name, &library, false)?;
            continue;
        }
        private_files::clone_file(file, &copies, name)?;
    }
    let (etc, name) = relative(&out, "/system/etc/public.libraries.txt", true)?;
    private_files::open(&etc, name.as_bytes(), false, true, true)?
        .write_all(PUBLIC_LIBRARIES.as_bytes())?;
    for guest in JNI {
        project(&session, &out, guest, native_pin(guest)?)?
    }
    Ok(())
}

/// The roots of the Mac, for an app that may use the network. Without them the
/// app still opens, and refuses every TLS server.
pub(super) fn add_trusted_roots(logs: &Path) -> io::Result<()> {
    use crate::android::netd::certificates::{DIRECTORY, SYSTEM_DIRECTORY, roots};
    let roots = roots()?;
    let out = private_files::open_directory(&File::open(logs)?, b"app-session")?;
    let mut rows = format!("dir {DIRECTORY} 0 0 755\nalias {SYSTEM_DIRECTORY} {DIRECTORY}\n");
    let (parent, name) = relative(&out, DIRECTORY, true)?;
    private_files::make_directory(&parent, name.as_bytes())?;
    let dir = private_files::open_directory(&parent, name.as_bytes())?;
    for (name, text) in roots {
        private_files::open(&dir, name.as_bytes(), false, true, true)?
            .write_all(text.as_bytes())?;
        use std::fmt::Write as _;
        writeln!(
            rows,
            "file {DIRECTORY}/{name} {} 0 0 644\nalias {SYSTEM_DIRECTORY}/{name} {DIRECTORY}/{name}",
            sha256_hex(text.as_bytes())
        )
        .expect("writing to a String cannot fail");
    }
    private_files::open_for_append(&out, session_files::MANIFEST_NAME.as_bytes(), false)?
        .write_all(rows.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_projection_rejects_changed_source() -> io::Result<()> {
        for name in JNI {
            assert_eq!(native_pin(name)?.len(), 64);
        }
        assert!(native_pin("/unlisted").is_err());
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let root =
            std::env::temp_dir().join(format!("projection-{:x}", u128::from_ne_bytes(nonce)));
        fs::create_dir(&root)?;
        fs::create_dir(root.join("out"))?;
        fs::write(root.join("jar"), b"mutated")?;
        let result = project(
            &File::open(&root)?,
            &File::open(root.join("out"))?,
            "/jar",
            &sha256_hex(b"original"),
        );
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidData);
        fs::remove_dir_all(root)
    }

    #[test]
    fn complete_jars_only() {
        let paths = BTreeSet::from(["/f"]);
        let row = format!("file /f {} 1000 1000 0644", "b".repeat(64));
        let good = format!("{row}\nfs /f 00");
        assert_eq!(jars(&good, &paths).unwrap().len(), 2);
        let projection = Projection {
            paths: paths.clone(),
            rows: good.lines().map(str::to_owned).collect(),
        };
        projection.check(&good).unwrap();
        for bad in [
            row.clone(),
            format!("{good}\n{row}"),
            good.replace("0644", "0666"),
            good.replace(&"b".repeat(64), &"a".repeat(64)),
            good.replace("fs /f 00", "fs /f 01"),
            good.replace("fs ", "dir "),
        ] {
            assert!(projection.check(&bad).is_err());
        }
    }
}
