// Offline check on completed, trusted Counter sessions. The private tree
// still includes LAB fixtures, but the hosted exports must not.
use std::{collections::BTreeSet, env, fs, io, path::Path};

fn audit(root: &Path, dir: &str, role: &str) -> io::Result<()> {
    let snapshot = root.join(dir);
    let mut mutable = BTreeSet::from([
        "/dev/__properties__/properties_serial".to_owned(),
        "/dev/__properties__/u:object_r:servicemanager_prop:s0".to_owned(),
    ]);
    if snapshot.join("mutable-properties.txt").try_exists()? {
        mutable.extend(
            fs::read_to_string(snapshot.join("mutable-properties.txt"))?
                .lines()
                .map(str::to_owned),
        );
    }
    let mut files = 0;
    let mut bytes = 0;
    let mut skipped = 0;
    let mut labs = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for line in fs::read_to_string(snapshot.join("manifest.txt"))?.lines() {
        let mut fields = line.split_whitespace();
        if fields.next() != Some("file") {
            continue;
        }
        let path = fields.next().unwrap();
        assert!(seen.insert(path));
        if mutable.contains(path) {
            continue;
        }
        let rel = path.strip_prefix('/').unwrap();
        assert!(rel.split('/').all(|p| !matches!(p, "" | "." | "..")));
        let meta = snapshot.join(rel).symlink_metadata()?;
        assert!(meta.is_file());
        if let Some(name) = path
            .strip_prefix("/data/local/tmp/aether-diff/m03-")
            .and_then(|s| s.strip_suffix(".dex"))
        {
            labs.insert(name.to_owned());
            skipped += meta.len();
        } else {
            files += 1;
            bytes += meta.len();
        }
    }
    assert_eq!(
        labs.into_iter().collect::<Vec<_>>(),
        ["barriers", "memory", "probe", "references"]
    );
    assert_eq!(skipped, 11336);
    let stderr = fs::read_to_string(root.join(format!("{role}.stderr")))?;
    let rows: Vec<_> = stderr
        .lines()
        .filter(|line| line.starts_with("session-snapshot "))
        .collect();
    assert_eq!(
        rows,
        [format!(
            "session-snapshot files={files} bytes={bytes} omitted=4"
        )],
        "{root:?} {role}"
    );
    let id = root.file_name().unwrap().to_str().unwrap();
    println!(
        r#"{{"id":"{id}","role":"{role}","files":{files},"bytes":{bytes},"omitted":4,"skipped_bytes":{skipped}}}"#
    );
    Ok(())
}

fn main() -> io::Result<()> {
    for arg in env::args().skip(1) {
        let root = Path::new(&arg);
        audit(root, "session", "managed")?;
        if root.join("installer-session").try_exists()? {
            audit(root, "installer-session", "installer")?
        } else {
            assert!(
                fs::read_to_string(root.join("installer.stderr"))?.contains("shell reply handle=")
            );
        }
        if root.join("activity-probe.stderr").try_exists()? {
            audit(root, "app-session", "activity-probe")?
        }
        for item in fs::read_dir(root)? {
            let path = item?.path();
            if let Some(role) = path
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .strip_suffix(".stderr")
                && role.starts_with("artd-")
            {
                audit(root, "session", role)?
            }
        }
    }
    Ok(())
}
