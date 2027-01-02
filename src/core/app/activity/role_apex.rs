//! Fixed role APEX profile. The laboratory checks the protobuf exports and
//! signing identities before freezing the input hashes in role_apex.lock.
//! Any change, including revocation, requires repeating that verification.
use super::*;
use crate::core::constants::profile as profile_paths;
use crate::core::constants::session as session_files;
use crate::core::constants::units::MIB;
use app_snapshot::source;
use private_files as files;
use std::collections::BTreeMap;
use std::fmt::Write as _;

pub(super) const LOCK: &str = include_str!("role_apex.lock");
const BAD: io::ErrorKind = io::ErrorKind::InvalidData;
const MODULES: [&str; 4] = [
    "com.android.permission",
    "com.android.extservices",
    "com.android.adservices",
    "com.android.tethering",
];

fn pinned(root: &File, path: &str, expected: &str) -> io::Result<()> {
    system_profile::verify(&source(root, path)?, expected)
}
fn verified_inventory(dir: &File, hash: &str) -> io::Result<Vec<u8>> {
    let mut list = Vec::new();
    source(dir, "/entries.tsv")?
        .take(MIB + 1)
        .read_to_end(&mut list)?;
    if sha256_hex(&list) != hash {
        return Err(BAD.into());
    }
    Ok(list)
}

/// Read the active role payloads' compatibility declarations without staging
/// trees or opening unrelated files. The pinned inventory authenticates the
/// list of names as well as the digest for each document.
pub(super) fn documents(base: &Path, directory: &str) -> io::Result<Vec<String>> {
    let [docs] = document_groups(base, [directory])?;
    Ok(docs)
}

/// The library resolver consumes all permission declarations before any
/// sysconfig declarations. Preserve that priority even when an APEX lists
/// its sysconfig document first. Only the inventory walk is shared.
pub(super) fn library_documents(base: &Path) -> io::Result<impl Iterator<Item = String>> {
    Ok(
        document_groups(base, [profile_paths::PERMISSIONS_DIR, "/etc/sysconfig/"])?
            .into_iter()
            .flatten(),
    )
}

fn document_groups<const N: usize>(
    base: &Path,
    directories: [&str; N],
) -> io::Result<[Vec<String>; N]> {
    let mut docs = std::array::from_fn(|_| Vec::new());
    visit_files(base, |_, module, path, digest| {
        if !path.ends_with(".xml") {
            return Ok(());
        }
        if let Some(i) = directories
            .iter()
            .position(|prefix| path.starts_with(prefix))
        {
            docs[i].push(system_profile::verified_xml(module.tree()?, path, digest)?);
        }
        Ok(())
    })?;
    Ok(docs)
}

/// One authenticated module per visit. Open its tree lazily on the first
/// selected file. The directory never outlives this module or request.
struct Payload<'a> {
    dir: &'a File,
    tree: Option<File>,
}

impl Payload<'_> {
    fn tree(&mut self) -> io::Result<&File> {
        Ok(match &mut self.tree {
            Some(tree) => tree,
            slot @ None => slot.insert(files::open_directory(self.dir, b"tree")?),
        })
    }
}

// Exact arity without a temporary Vec. The lock uses ASCII whitespace
// while entries.tsv preserves empty columns, including a trailing one.
fn row_fields<'a, const N: usize>(
    mut fields: impl Iterator<Item = &'a str>,
) -> io::Result<[&'a str; N]> {
    let mut row = [""; N];
    for field in &mut row {
        *field = fields.next().ok_or(BAD)?;
    }
    if fields.next().is_some() {
        return Err(BAD.into());
    }
    Ok(row)
}

fn module_record<'a>(line: &'a str, module: &str) -> io::Result<[&'a str; 5]> {
    let [name, id, record, hash, container, stat] = row_fields(line.split_ascii_whitespace())?;
    if name != module {
        return Err(BAD.into());
    }
    Ok([id, record, hash, container, stat])
}

fn visit_files(
    base: &Path,
    mut visit: impl FnMut(&str, &mut Payload<'_>, &str, &str) -> io::Result<()>,
) -> io::Result<()> {
    let store = private_files::open_directory_nofollow(&base.join("apex"))?;
    let mut rows = LOCK.lines().skip(2);
    for module in MODULES {
        let [id, _, hash, _, _] = module_record(rows.next().ok_or(BAD)?, module)?;
        let dir = files::open_directory(&store, id.as_bytes())?;
        let list = verified_inventory(&dir, hash)?;
        let mut payload = Payload {
            dir: &dir,
            tree: None,
        };
        for line in std::str::from_utf8(&list).map_err(|_| BAD)?.lines() {
            let mut fields = line.split('\t');
            if fields.next() != Some("file") {
                continue;
            }
            let path = fields.next().ok_or(BAD)?;
            visit(module, &mut payload, path, fields.nth(4).ok_or(BAD)?)?;
        }
    }
    if rows.next().is_some() {
        return Err(BAD.into());
    }
    Ok(())
}

pub(super) fn visit_apks(
    base: &Path,
    mut review: impl FnMut(File, &str, &str) -> io::Result<()>,
) -> io::Result<()> {
    visit_files(base, |module, payload, path, digest| {
        if path.ends_with(".apk") {
            review(
                source(payload.tree()?, path)?,
                digest,
                &format!("/apex/{module}{path}"),
            )?;
        }
        Ok(())
    })
}

#[cfg(test)]
fn entries(tree: &File, module: &str, stat: &str, text: &str) -> io::Result<String> {
    let mut rows = String::new();
    append_entries(tree, module, stat, text, &mut rows)?;
    Ok(rows)
}

/// Append only to the unpublished manifest. A failed check discards the
/// whole staging operation, including any rows already written here.
fn append_entries(
    tree: &File,
    module: &str,
    stat: &str,
    text: &str,
    rows: &mut String,
) -> io::Result<()> {
    // Open only named directories from the pinned inventory. Compare complete
    // child lists as well, so additional unlisted files and links are rejected.
    let mut children: BTreeMap<&str, Vec<(&[u8], bool)>> = BTreeMap::new();
    for line in text.lines() {
        let [kind, path, mode, uid, gid, label, digest] = row_fields(line.split('\t'))?;
        if !path.starts_with('/') || !matches!(kind, "file" | "dir") {
            return Err(BAD.into());
        }
        if path != "/" {
            let (parent, leaf) = path.rsplit_once('/').ok_or(BAD)?;
            children
                .entry(parent)
                .or_default()
                .push((leaf.as_bytes(), kind == "dir"));
        }
        if kind == "dir" {
            children
                .entry(if path == "/" { "" } else { path })
                .or_default();
        } else {
            pinned(tree, path, digest)?;
        }
        if module == MODULES[3] && kind == "file" && path.starts_with("/lib64/") {
            if (mode, uid, gid, label) != ("0644", "1000", "1000", "u:object_r:system_lib_file:s0")
            {
                return Err(BAD.into());
            }
            continue;
        }
        if label != "u:object_r:system_file:s0" {
            return Err(BAD.into());
        }
        let suffix = if path == "/" { "" } else { path };
        if kind == "dir" {
            writeln!(rows, "dir /apex/{module}{suffix} {uid} {gid} {mode}").unwrap()
        } else {
            writeln!(
                rows,
                "file /apex/{module}{suffix} {digest} {uid} {gid} {mode}"
            )
            .unwrap()
        }
        writeln!(rows, "fs /apex/{module}{suffix} {stat}").unwrap();
    }
    if !children.contains_key("") {
        return Err(BAD.into());
    }
    for (dir, mut expected) in children {
        // The tree stays pinned. entries opens its own directory stream.
        let mut current = None;
        for part in dir.split('/').skip(1) {
            let parent = current.as_ref().unwrap_or(tree);
            current = Some(files::open_directory(parent, part.as_bytes())?);
        }
        let mut actual = files::entries(current.as_ref().unwrap_or(tree))?;
        actual.sort();
        expected.sort();
        let observed = actual.iter().map(|(name, dir)| (name.as_slice(), *dir));
        if !expected.into_iter().eq(observed) {
            return Err(BAD.into());
        }
    }
    Ok(())
}

fn write_new(root: &File, name: &[u8], data: &str) -> io::Result<()> {
    files::open(root, name, false, true, true)?.write_all(data.as_bytes())
}
fn replace(root: &File, name: &[u8], data: &str) -> io::Result<()> {
    let mut file = files::open(root, name, false, true, false)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.nlink() != 1 {
        return Err(BAD.into());
    }
    file.set_len(0)?;
    file.write_all(data.as_bytes())
}

pub(super) fn active_names() -> impl Iterator<Item = &'static str> + Clone {
    std::iter::once("com.android.art").chain(MODULES)
}

fn inventory() -> (String, String) {
    let mut tsv = String::new();
    let mut xml = String::from("<?xml version='1.0' encoding='utf-8'?>\n<apex-info-list>");
    for module in active_names() {
        let path = format_args!("/system/apex/{module}.apex");
        writeln!(tsv, "{module}\t352090000\t{path}").unwrap();
        write!(xml,r#"<apex-info moduleName="{module}" modulePath="{path}" preinstalledModulePath="{path}" versionCode="352090000" versionName="" isFactory="true" isActive="true" provideSharedApexLibs="false" />"#).unwrap();
    }
    xml.push_str("</apex-info-list>");
    (tsv, xml)
}
pub(super) fn stage(logs: &Path) -> io::Result<app_snapshot::Projection> {
    let checkout = crate::platforms::runtime::root();
    let root = File::open(checkout)?;
    let mut lines = LOCK.lines();
    let identities = lines.next().ok_or(BAD)?;
    let classpaths = lines.next().ok_or(BAD)?;
    let check = || -> io::Result<()> {
        pinned(
            &root,
            if cfg!(feature = "bundled-runtime") {
                "/config/identities.tsv"
            } else {
                "/tests/fixtures/aosp-profile/apex-tools/identities.tsv"
            },
            identities,
        )?;
        pinned(
            &root,
            "/essentials/assets/assets-clock/classpaths.txt",
            classpaths,
        )
    };
    check()?;
    let mut base = checkout.join(profile_paths::STORE);
    base.push("apex");
    let store = private_files::open_directory_nofollow(&base)?;
    let parent = private_files::open_directory_nofollow(logs)?;
    let session = snapshot::open_session_at(&parent)?;
    let apex = files::open_directory(&session, b"apex")?;
    let (tsv, xml) = inventory();
    let mut text = String::new();
    source(&session, session_files::MANIFEST_PATH)?.read_to_string(&mut text)?;
    let mut kept = String::with_capacity(text.len());
    let mut old = String::new();
    let mut listed = false;
    for line in text.lines() {
        let path = line.split_ascii_whitespace().nth(1).ok_or(BAD)?;
        if path == "/apex/apex-info-list.xml" {
            if listed || !line.starts_with("file ") {
                return Err(BAD.into());
            }
            listed = true;
            writeln!(kept, "file {path} {}", sha256_hex(xml.as_bytes())).unwrap();
        } else if path
            .strip_prefix(profile_paths::APEX_PREFIX)
            .and_then(|p| p.split('/').next())
            .is_some_and(|name| MODULES.contains(&name))
        {
            writeln!(old, "{line}").unwrap();
        } else {
            writeln!(kept, "{line}").unwrap();
        }
    }
    drop(text);
    if !listed {
        return Err(BAD.into());
    }
    let mut roles = String::new();
    let mut records = Vec::new();
    for module in MODULES {
        let [id, record, hash, container, stat] = module_record(lines.next().ok_or(BAD)?, module)?;
        let dir = files::open_directory(&store, id.as_bytes())?;
        pinned(&dir, "/record.json", record)?;
        pinned(&dir, "/container.apex", container)?;
        let list = verified_inventory(&dir, hash)?;
        // The base contains empty lib64 stubs only. Refuse unexpected contents.
        if module != MODULES[0] {
            let stub = files::open_directory(&apex, module.as_bytes())?;
            files::remove_directory(&stub, b"lib64")?;
            files::remove_directory(&apex, module.as_bytes())?;
        }
        files::clone_directory(&dir, b"tree", &apex, module.as_bytes())?;
        let tree = files::open_directory(&apex, module.as_bytes())?;
        append_entries(
            &tree,
            module,
            stat,
            std::str::from_utf8(&list).map_err(|_| BAD)?,
            &mut kept,
        )?;
        writeln!(
            roles,
            "{module}\t{}",
            base.join(id).join("container.apex").display()
        )
        .unwrap();
        records.push((id, record));
    }
    if lines.next().is_some() {
        return Err(BAD.into());
    }
    for (id, record) in records {
        pinned(
            &files::open_directory(&store, id.as_bytes())?,
            "/record.json",
            record,
        )?;
    }
    check()?;
    replace(&apex, b"apex-info-list.xml", &xml)?;
    replace(&session, session_files::MANIFEST_NAME.as_bytes(), &kept)?;
    write_new(&parent, b"replaced-base-apex.txt", &old)?;
    write_new(&parent, session_files::ROLE_APEX.as_bytes(), &roles)?;
    write_new(&parent, session_files::PROJECTED_APEX.as_bytes(), &tsv)?;
    app_snapshot::Projection::freeze(&kept)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_extra_or_changed_files() -> io::Result<()> {
        use std::os::unix::fs::symlink;
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let path = std::env::temp_dir().join(format!("apex-{:x}", u128::from_le_bytes(nonce)));
        fs::create_dir(&path)?;
        let dir = File::open(&path)?;
        let entry = path.join("file");
        fs::write(&entry, b"ok")?;
        let text = format!(
            "dir\t/\t0755\t1000\t1000\tu:object_r:system_file:s0\t-\nfile\t/file\t0644\t1000\t1000\tu:object_r:system_file:s0\t{}",
            sha256_hex(b"ok")
        );
        let validate = |s: &str| entries(&dir, MODULES[0], "fs", s);
        assert!(validate(&text).is_ok());
        assert!(validate(&text.replace("system_file", "system_lib_file")).is_err());
        fs::write(&entry, b"no")?;
        assert!(validate(&text).is_err());
        fs::rename(&entry, path.join("extra"))?;
        fs::write(&entry, b"ok")?;
        assert!(validate(&text).is_err());
        fs::remove_file(&entry)?;
        fs::rename(path.join("extra"), path.join("other"))?;
        symlink("other", &entry)?;
        fs::remove_file(path.join("other"))?;
        assert!(validate(&text).is_err());
        fs::remove_dir_all(path)
    }
}
