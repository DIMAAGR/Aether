//! A separate process image for an admitted visual application. Paths come
//! exclusively from the compiled classpath or fixed Android profile.
use super::*;
use std::collections::BTreeSet;

const CLASSPATH: &str =
    include_str!("../../../../tests/differential/activity-system-server-classpath.lock");
const JNI: [&str; 2] = [
    "/apex/com.android.tethering/lib64/libframework-connectivity-jni.so",
    "/apex/com.android.tethering/lib64/libframework-connectivity-tiramisu-jni.so",
];

pub(super) fn relative(root: &File, guest: &str, create: bool) -> io::Result<(File, String)> {
    let mut parent = root.try_clone()?;
    let mut parts = guest
        .strip_prefix('/')
        .ok_or(io::ErrorKind::InvalidData)?
        .split('/')
        .peekable();
    while let Some(name) = parts.next() {
        if parts.peek().is_none() {
            return Ok((parent, name.into()));
        }
        if create {
            match private_files::make_directory(&parent, name.as_bytes()) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                other => other?,
            }
        }
        parent = private_files::open_directory(&parent, name.as_bytes())?;
    }
    Err(io::ErrorKind::InvalidData.into())
}

pub(super) fn source(root: &File, guest: &str) -> io::Result<File> {
    let (dir, name) = relative(root, guest, false)?;
    let file = private_files::open(&dir, name.as_bytes(), true, false, false)?;
    if !file.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(file)
}

fn project(root: &File, out: &File, guest: &str, digest: Option<&str>) -> io::Result<()> {
    let file = source(root, guest)?;
    let (parent, name) = relative(out, guest, true)?;
    private_files::clone_file(&file, &parent, name.as_bytes())?;
    if let Some(expected) = digest {
        let mut bytes = Vec::new();
        source(out, guest)?
            .take(64 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > 64 * 1024 * 1024 || sha256_hex(&bytes) != expected {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    Ok(())
}

fn jars<'a>(manifest: &'a str, paths: &BTreeSet<&str>) -> io::Result<Vec<&'a str>> {
    let mut seen = BTreeSet::new();
    let mut rows = Vec::new();
    for line in manifest.lines() {
        let mut fields = line.split_ascii_whitespace();
        let (Some(kind), Some(path)) = (fields.next(), fields.next()) else {
            continue;
        };
        if !paths.contains(path) {
            continue;
        }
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

pub(super) fn create(logs: &Path, installed: &File) -> io::Result<()> {
    snapshot::create(logs, snapshot::Role::App)?;
    let parent = File::open(logs)?;
    let session = private_files::open_directory(&parent, b"session")?;
    let out = private_files::open_directory(&parent, b"app-session")?;
    source(&out, "/apex/com.android.i18n/etc/icu/icudt75l.dat")?;
    let mut manifest = String::new();
    source(&session, "/manifest.txt")?.read_to_string(&mut manifest)?;
    let paths = CLASSPATH
        .lines()
        .filter_map(|row| row.split_ascii_whitespace().nth(1))
        .filter(|name| {
            ["permission", "extservices", "adservices", "tethering"]
                .iter()
                .any(|module| name.starts_with(&format!("/apex/com.android.{module}/javalib/")))
        })
        .collect::<BTreeSet<_>>();
    let mut file = private_files::open_for_append(&out, b"manifest.txt", false)?;
    writeln!(file, "dir /apex/com.android.i18n/etc/icu 0 2000")?;
    for row in jars(&manifest, &paths)? {
        let mut fields = row.split_ascii_whitespace();
        if fields.next() == Some("file") {
            project(&session, &out, fields.next().unwrap(), fields.next())?;
        }
        writeln!(file, "{row}")?;
    }
    private_files::clone_file(installed, &out, b"installed.apk")?;
    for guest in JNI {
        project(&session, &out, guest, None)?
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_jars_only() {
        let paths = BTreeSet::from(["/f"]);
        let row = format!("file /f {} 1000 1000 0644", "b".repeat(64));
        let good = format!("{row}\nfs /f 00");
        assert_eq!(jars(&good, &paths).unwrap().len(), 2);
        for bad in [
            row.clone(),
            format!("{good}\n{row}"),
            good.replace("0644", "0666"),
            good.replace("fs ", "dir "),
        ] {
            assert!(jars(&bad, &paths).is_err());
        }
    }
}
