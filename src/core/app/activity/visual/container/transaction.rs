//! Installation and removal share the same private namespace. A matching
//! name and an available lock identify a candidate, never a deletion right.
use super::{Held, INSTALLING, REMOVING, files};
use std::{
    fs::{File, Metadata},
    io::{self, ErrorKind},
    os::unix::fs::MetadataExt,
};

fn denied() -> io::Error {
    ErrorKind::PermissionDenied.into()
}

// Keep the note inside the locked directory. Renaming it carries the note
// atomically and a copied note does not authorize a different directory.
// create_note stores bytes as a link target. No operation follows the link.
struct Reservation<'a> {
    held: &'a Held,
    original: Metadata,
    note: String,
    identity: String,
}

impl<'a> Reservation<'a> {
    // The lock pins the original descriptor. Compare every fresh name to the
    // acquired device, inode and UID, including after a callback or rename.
    fn same(&self, parent: &File, name: &[u8]) -> io::Result<()> {
        let current = files::open_directory(parent, name)?;
        if !files::same_directory(&self.original, &current.metadata()?) {
            return Err(denied());
        }
        Ok(())
    }

    fn for_directory(parent: &File, name: &str, held: &'a Held) -> io::Result<Self> {
        let owner = parent.metadata()?;
        let dir = held.0.metadata()?;
        if owner.dev() != dir.dev() || owner.uid() != dir.uid() {
            return Err(denied());
        }
        // The note reader accepts 128 bytes. Hexadecimal fields occupy at
        // most 56 bytes and the two generated leaf formats at most 41 bytes.
        Ok(Self {
            note: format!(".aether{name}"),
            identity: format!(
                "v1:{:x}:{:x}:{:x}:{:x}:{name}",
                owner.dev(),
                owner.ino(),
                dir.ino(),
                dir.uid()
            ),
            original: dir,
            held,
        })
    }

    fn create(&self) -> io::Result<()> {
        files::create_note(&self.held.0, self.note.as_bytes(), &self.identity)
    }

    fn matches(&self) -> io::Result<bool> {
        match files::read_note(&self.held.0, self.note.as_bytes()) {
            Ok(text) => Ok(text == self.identity),
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::NotFound | ErrorKind::InvalidInput | ErrorKind::InvalidData
                ) =>
            {
                Ok(false)
            }
            Err(e) => Err(e),
        }
    }

    fn require(&self) -> io::Result<()> {
        if !self.matches()? {
            return Err(denied());
        }
        Ok(())
    }

    fn move_exclusive(
        &self,
        source: &File,
        leaf: &[u8],
        destination: &File,
        target: &[u8],
    ) -> io::Result<()> {
        self.require()?;
        self.same(source, leaf)?;
        files::rename(source, leaf, destination, target, false)
    }

    // Rename and unlink are separate effects. Never use a successful
    // pre-rename check as permission to remove the note later.
    fn release(&self) -> io::Result<()> {
        self.require()?;
        files::remove(&self.held.0, self.note.as_bytes())
    }
}

/// The callback returns after Step::Checked. Compare the live name after
/// that last intervention, before committing an exclusive rename.
pub(super) fn install(
    parent: &File,
    stage: &str,
    destination: &str,
    prepare: impl FnOnce(&File) -> io::Result<()>,
) -> io::Result<Held> {
    files::make_directory(parent, stage.as_bytes())?;
    let held = Held::exclusive(files::open_directory(parent, stage.as_bytes())?)?;
    if !files::entries(&held.0)?.is_empty() {
        return Err(denied());
    }
    let reservation = Reservation::for_directory(parent, stage, &held)?;
    reservation.create()?;
    let result = prepare(&held.0).and_then(|_| {
        reservation.move_exclusive(parent, stage.as_bytes(), parent, destination.as_bytes())
    });
    if let Err(error) = result {
        discard(parent, stage, &held)?;
        return Err(error);
    }
    // A successful rename is the commit point, even if later bookkeeping
    // fails. Never roll back the published application by its former name.
    reservation.same(parent, destination.as_bytes())?;
    reservation.release()?;
    Ok(held)
}

pub(super) fn hide(
    holder: &File,
    leaf: &[u8],
    parent: &File,
    gone: &str,
    held: &Held,
) -> io::Result<()> {
    let reservation = Reservation::for_directory(parent, gone, held)?;
    reservation.same(holder, leaf)?;
    reservation.create()?;
    let result = reservation.move_exclusive(holder, leaf, parent, gone.as_bytes());
    if let Err(error) = result {
        reservation.release()?;
        return Err(error);
    }
    reservation.same(parent, gone.as_bytes())
}

pub(super) fn discard(parent: &File, stage: &str, held: &Held) -> io::Result<()> {
    Reservation::for_directory(parent, stage, held)?.require()?;
    files::remove_tree(parent, stage.as_bytes(), &held.0)
}

/// Old staging folders have no proof. Leave those and any incomplete
/// acquisition for inspection, regardless of how plausible the name looks.
pub(super) fn recover(parent: &File) -> io::Result<()> {
    let mine =
        |name: &[u8]| files::staged(name, INSTALLING, "") || files::staged(name, REMOVING, "");
    files::visit_staged(parent, mine, |name, held| {
        let leaf = std::str::from_utf8(name).map_err(|_| denied())?;
        if Reservation::for_directory(parent, leaf, held)?.matches()? {
            files::remove_tree(parent, name, &held.0)?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod reconstrucao_staging {
    use super::super::{files, recover};
    use super::{hide, install};
    use std::{
        fs::{self, File},
        io::{self, ErrorKind},
        os::unix::fs::DirBuilderExt,
        path::Path,
    };

    const STAGE: &str = ".install-11111111111111111111111111111111";
    const GONE: &str = ".remove-22222222222222222222222222222222";
    const APP: &str = "org.fixture.aet";

    fn fixture(test: impl FnOnce(&Path, &File) -> io::Result<()>) -> io::Result<()> {
        let nonce = super::super::random()?;
        let path = std::env::temp_dir().join(format!("aet-reservation-{nonce:032x}"));
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        let parent = File::open(&path)?;
        let result = test(&path, &parent);
        fs::remove_dir_all(&path)?;
        result
    }

    #[test]
    fn concurrent_fixtures_have_distinct_roots() {
        use std::collections::HashSet;
        use std::sync::{Barrier, Mutex};

        let paths = Mutex::new(HashSet::new());
        let start = Barrier::new(4);
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    start.wait();
                    for _ in 0..8 {
                        fixture(|path, _| {
                            assert!(paths.lock().unwrap().insert(path.to_owned()));
                            Ok(())
                        })
                        .unwrap();
                    }
                });
            }
        });
        let paths = paths.into_inner().unwrap();
        assert_eq!(paths.len(), 32);
        assert!(paths.iter().all(|path| !path.exists()));
    }

    fn foreign(path: &Path) -> io::Result<()> {
        fs::create_dir(path)?;
        fs::write(path.join("sentinel"), b"other")
    }

    #[test]
    fn foreign_reservations_survive_before_acquisition() -> io::Result<()> {
        fixture(|root, parent| {
            foreign(&root.join(STAGE))?;
            foreign(&root.join(GONE))?;
            recover(parent);
            let result = install(parent, STAGE, APP, |_| Err(ErrorKind::StorageFull.into()));
            assert_eq!(result.unwrap_err().kind(), ErrorKind::AlreadyExists);
            for name in [STAGE, GONE] {
                assert_eq!(fs::read(root.join(name).join("sentinel"))?, b"other");
            }
            assert!(!root.join(APP).exists());
            Ok(())
        })
    }

    #[test]
    fn exchange_after_check_never_publishes_a_replacement() -> io::Result<()> {
        fixture(|root, parent| {
            let result = install(parent, STAGE, APP, |_| {
                fs::rename(root.join(STAGE), root.join("original"))?;
                foreign(&root.join(STAGE))
            });
            assert_eq!(result.unwrap_err().kind(), ErrorKind::PermissionDenied);
            assert!(!root.join(APP).exists());
            recover(parent);
            assert!(root.join("original").is_dir());
            assert_eq!(fs::read(root.join(STAGE).join("sentinel"))?, b"other");
            Ok(())
        })
    }

    #[test]
    fn removal_rechecks_source_and_recovers_only_its_reservation() -> io::Result<()> {
        fixture(|root, parent| {
            let dir = install(parent, STAGE, APP, |_| {
                fs::write(root.join(STAGE).join("base.apk"), b"base")?;
                fs::write(root.join(STAGE).join("split.apk"), b"split")
            })?;
            assert_eq!(files::entries(&dir.0)?.len(), 2);
            fs::rename(root.join(APP), root.join("original"))?;
            foreign(&root.join(APP))?;
            let moved = hide(parent, APP.as_bytes(), parent, GONE, &dir);
            assert_eq!(moved.unwrap_err().kind(), ErrorKind::PermissionDenied);
            assert_eq!(fs::read(root.join(APP).join("sentinel"))?, b"other");
            hide(parent, b"original", parent, GONE, &dir)?;
            recover(parent);
            assert_eq!(fs::read(root.join(GONE).join("split.apk"))?, b"split");
            drop(dir);
            recover(parent);
            assert!(!root.join(GONE).exists());
            assert_eq!(fs::read(root.join(APP).join("sentinel"))?, b"other");
            Ok(())
        })
    }

    #[test]
    fn lost_reservation_prevents_rollback() -> io::Result<()> {
        fixture(|root, parent| {
            let result = install(parent, STAGE, APP, |dir| {
                for (name, _) in files::entries(dir)? {
                    files::remove(dir, &name)?;
                }
                fs::write(root.join(STAGE).join("sentinel"), b"other")?;
                Err(ErrorKind::StorageFull.into())
            });
            assert_eq!(result.unwrap_err().kind(), ErrorKind::PermissionDenied);
            recover(parent);
            assert_eq!(fs::read(root.join(STAGE).join("sentinel"))?, b"other");
            Ok(())
        })
    }
}
