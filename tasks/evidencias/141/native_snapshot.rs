// Offline audit over trusted, completed Aether session directories on macOS.
// Only the manager starts before deferred APK publication. Install never defers.
use std::{collections::BTreeSet, env, fs, io, path::Path};

const PINS: &str = include_str!("../../../src/core/app/activity/package_cache.lock");

fn main() -> io::Result<()> {
    let pins: BTreeSet<_> = PINS
        .lines()
        .map(|s| s.split_whitespace().next().unwrap())
        .collect();
    assert_eq!(pins.len(), 4);
    for arg in env::args().skip(1) {
        let root = Path::new(&arg);
        let session = root.join("session");
        let id = root.file_name().unwrap().to_str().unwrap();
        let events = fs::read_to_string(root.join("activation.jsonl"))?;
        let install = events.contains("install.media_metrics.disabled");
        let setup = events.contains("user.setup.control");
        let phase = if setup {
            "setup"
        } else if install {
            "install"
        } else {
            "launch"
        };
        let areas = fs::read_to_string(session.join("mutable-properties.txt"))?;
        let mut seen = BTreeSet::new();
        let mut omitted = 0;
        let mut previous = 0;
        let mut dso_bytes = 0;
        let mut dso = 0;
        let mut files = 0;
        let mut jars = 0;
        let mut jar_bytes = 0;
        let mut bytes = 0;
        let mut platform = 0;
        let mut platform_bytes = 0;
        let mut removed_dso_bytes = 0;
        let mut removed_dso = 0;
        let manager = events.find("worker.manager.started").unwrap();
        let provider = events.find("worker.provider.started").unwrap();
        assert!(manager < provider);
        if !install {
            let lock = events.find("platform.framework.cache.").unwrap();
            assert!(manager < lock && lock < provider);
        }
        let manifest = fs::read_to_string(session.join("manifest.txt"))?;
        for row in manifest.lines() {
            let mut fields = row.split_whitespace();
            if fields.next() != Some("file") {
                continue;
            }
            let guest = fields.next().unwrap();
            assert!(seen.insert(guest));
            if areas.lines().any(|p| p == guest)
                || matches!(
                    guest,
                    "/dev/__properties__/properties_serial"
                        | "/dev/__properties__/u:object_r:servicemanager_prop:s0"
                )
            {
                continue;
            }
            let rel = guest.strip_prefix('/').unwrap();
            assert!(rel.split('/').all(|part| !matches!(part, "" | ".." | ".")));
            if pins.contains(rel) {
                platform += 1;
                platform_bytes += session.join(rel).symlink_metadata()?.len();
            }
            let meta = session.join(rel).symlink_metadata()?;
            assert!(meta.is_file());
            let n = meta.len();
            previous += n;
            let (parent, name) = guest.rsplit_once('/').unwrap();
            if name.ends_with(".jar") {
                jars += 1;
                jar_bytes += n;
            }
            if name.ends_with(".jar")
                || name.ends_with(".dex")
                || name.ends_with(".apk")
                || (name.ends_with(".so")
                    && matches!(
                        parent,
                        "/apex/com.android.art/lib64"
                            | "/apex/com.android.adservices/lib64"
                            | "/apex/com.android.extservices/lib64"
                    )
                    && !matches!(name, "libc++.so" | "libbase.so"))
            {
                if name.ends_with(".so") {
                    removed_dso += 1;
                    removed_dso_bytes += n;
                }
                omitted += 1;
                continue;
            }
            if name.ends_with(".so") {
                dso += 1;
                dso_bytes += n;
            }
            bytes += n;
            files += 1;
        }
        assert_eq!(platform, 4);
        assert!(omitted > 0 && jars > 0 && previous > bytes);
        for role in ["manager", "provider"] {
            let deferred = role == "manager" && !install;
            let omitted = if deferred {
                omitted - platform
            } else {
                omitted
            };
            let previous = if deferred {
                previous - platform_bytes
            } else {
                previous
            };
            let log = fs::read_to_string(root.join(format!("{role}.stderr")))?;
            let prefix = format!(
                "native-snapshot files={files} bytes={bytes} jars=0 dso={dso} dso_bytes={dso_bytes} omitted={omitted} wall_ns="
            );
            let mut lines = log
                .lines()
                .filter(|line| line.starts_with("native-snapshot "));
            let line = lines.next().expect("missing diagnostic");
            let wall: u64 = line
                .strip_prefix(&prefix)
                .unwrap_or_else(|| panic!("{id} {role}: expected {prefix}, got {line}"))
                .parse()
                .unwrap();
            assert!(wall > 0 && lines.next().is_none());
            println!(
                r#"{{"session":"{id}","phase":"{phase}","role":"{role}","files":{files},"bytes":{bytes},"omitted":{omitted},"full_bytes_estimate":{previous},"removed_jars":{jars},"removed_jar_bytes":{jar_bytes},"removed_dso":{removed_dso},"removed_dso_bytes":{removed_dso_bytes},"dso":{dso},"dso_bytes":{dso_bytes},"wall_ns":{wall}}}"#
            );
        }
    }
    Ok(())
}
