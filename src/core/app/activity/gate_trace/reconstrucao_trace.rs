use super::*;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt, symlink};

#[test]
fn owner_trace() {
    let mut bytes = Vec::new();
    let mut at = 7u64;
    health::exercise_notifications(|event| {
        emit(&mut bytes, event, at, 42).unwrap();
        at += 1;
    });
    let journal = String::from_utf8(bytes).unwrap();
    let rows: Vec<_> = journal.lines().collect();
    assert_eq!(rows.len(), 7);
    for (row, (generation, consumers)) in
        rows.iter()
            .zip([(0, 0), (1, 1), (1, 2), (1, 1), (1, 0), (2, 1), (2, 0)])
    {
        assert!(row.contains(&format!("\"generation\":{generation},")));
        assert!(row.contains(&format!("\"consumers\":{consumers},")));
    }
    assert_eq!(journal.matches("\"event\":\"qgk.snapshot\"").count(), 7);
    assert_eq!(journal.matches("\"state\":\"dormant\"").count(), 1);
    assert_eq!(journal.matches("\"state\":\"released\"").count(), 2);
    assert_eq!(journal.matches("\"state\":\"active\"").count(), 4);
    // Admin exercises every prefix of this same receipt. Pin the bytes on
    // both sides to catch drift in keys, numeric widths and line framing.
    assert_eq!(
        journal,
        include_str!("../../../../../tests/reconstrucao/fixtures/health.jsonl")
    );
}

#[test]
fn private_destination() -> io::Result<()> {
    struct Scratch(std::path::PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let path = std::env::temp_dir().join(format!("aether-qgk-{}-{}", process::pid(), uptime_ns()?));
    fs::DirBuilder::new().mode(0o700).create(&path)?;
    let dir = Scratch(path);
    let path = dir.0.join("activation.jsonl");
    assert!(destination(&dir.0).is_err());
    assert!(!path.exists());
    File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?
        .write_all(b"prior\n")?;
    let other = dir.0.join("other");
    fs::hard_link(&path, &other)?;
    assert!(destination(&dir.0).is_err());
    fs::remove_file(&path)?;
    symlink(&other, &path)?;
    assert!(destination(&dir.0).is_err());
    fs::remove_file(&path)?;
    fs::rename(&other, &path)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o666))?;
    assert!(destination(&dir.0).is_err());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    let mut out = destination(&dir.0)?;
    fs::rename(&path, &other)?;
    out.write_all(b"second\n")?;
    assert_eq!(fs::read(&other)?, b"prior\nsecond\n");
    Ok(())
}

#[test]
fn one_write_or_loss() {
    struct Cut(usize);
    impl Write for Cut {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.0 += 1;
            Ok(b.len() - 1)
        }
        fn flush(&mut self) -> io::Result<()> {
            unreachable!()
        }
    }
    let mut out = Cut(0);
    let initial = Observation {
        generation: 0,
        resources: 0,
        consumers: 0,
    };
    assert!(emit(&mut out, initial, 1, 42).is_err());
    assert_eq!(out.0, 1);
    for invalid in [
        Observation {
            consumers: 1,
            ..initial
        },
        Observation {
            resources: 1,
            ..initial
        },
        Observation {
            consumers: 1,
            resources: 1,
            ..initial
        },
    ] {
        assert!(emit(&mut out, invalid, 2, 42).is_err());
    }
    assert_eq!(out.0, 1);
}
