//! Reuse the parser cache only for the pinned system packages on this product.
//! Run after the adapter locks the volume, before installd or SystemServer opens it.
use super::*;
use crate::android::package::settings;
use crate::linux::verity::IntegrityEnvironment;
use std::{
    fs::FileTimes,
    os::unix::fs::OpenOptionsExt,
    time::{SystemTime, UNIX_EPOCH},
};

pub(super) const SYSTEM: &str = "1ce6380c7efeecfc6ae7c22be1634b994e7c54c814e341646bae3dcfe21dd662";
pub(super) const PRODUCT: &str = "5f2e4511fb96a7293c3745e8af633388fa78a381e6a4b6eeb6f049e9bed6be17";
const VERSION: &[u8] = b"63ba151acd04f3de1b4002feb8c2ef0bbbcbf66f";
pub(super) const PINS: &str = include_str!("package_cache.lock");
const INVALID: io::ErrorKind = io::ErrorKind::InvalidData;
const LIMIT: u64 = 1024 * 1024;

pub(super) fn directory(path: &Path) -> io::Result<File> {
    File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(path)
}

// Retain the same directory and code through the handoff to installd.
// The adapter holds its exclusive volume lock before requesting this grant.
pub(super) struct Setup {
    volume: File,
    pub(super) owner: [u8; 16],
    app: VisualFixture,
    installed: File,
    version: fs::Metadata,
}

impl Setup {
    pub(super) fn new(volume: File, app: VisualFixture) -> io::Result<Self> {
        let owner = identity(&volume)?;
        let (installed, version) = visual_request::verified_code(&volume, app)?;
        Ok(Self {
            volume,
            owner,
            app,
            installed,
            version,
        })
    }

    pub(super) fn decide(
        &self,
        store: &Path,
        logs: &Path,
        decisions: &visual_request::Decisions,
    ) -> io::Result<[u8; 2]> {
        verify_owner(store, &self.volume, &self.owner)?;
        let (_, current) = visual_request::verified_code(&self.volume, self.app)?;
        same_version(&self.version, &current)?;
        let original = self.installed.metadata()?;
        if (current.dev(), current.ino()) != (original.dev(), original.ino()) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let result = decisions.cache_decision(&self.volume, self.owner, logs)?;
        verify_owner(store, &self.volume, &self.owner)?;
        same_version(&self.version, &self.installed.metadata()?)?;
        Ok(result)
    }
}

fn cache_dir(volume: &File) -> io::Result<File> {
    let mut dir = volume.try_clone()?;
    for part in [b"data".as_slice(), b"system", b"package_cache", VERSION] {
        dir = private_files::open_directory(&dir, part)?;
        let m = dir.metadata()?;
        // SAFETY: geteuid takes no arguments and transfers no ownership.
        if m.mode() & 0o7777 != 0o700 || m.uid() != unsafe { libc::geteuid() } {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    Ok(dir)
}

fn matches(cache: &File, name: &str, expected: &str, modified: SystemTime) -> io::Result<bool> {
    let file = private_files::open(cache, name.as_bytes(), true, false, false)?;
    let m = file.metadata()?;
    let seconds = modified
        .duration_since(UNIX_EPOCH)
        .map_err(|_| INVALID)?
        .as_secs();
    if !m.is_file()
        || m.nlink() != 1
        || m.uid() != cache.metadata()?.uid()
        || m.mode() & 0o7777 != 0o600
        || !(1..=LIMIT).contains(&m.len())
        || m.mtime() <= seconds as i64
    {
        return Ok(false);
    }
    if !sha256_matches(&file, m.len()..=m.len(), expected)? {
        return Ok(false);
    }
    unchanged(cache, name, &m)?;
    Ok(true)
}

fn unchanged(cache: &File, name: &str, before: &fs::Metadata) -> io::Result<()> {
    let after = private_files::open(cache, name.as_bytes(), true, false, false)?.metadata()?;
    same_version(before, &after)
}

pub(super) fn same_version(before: &fs::Metadata, after: &fs::Metadata) -> io::Result<()> {
    let key = |m: &fs::Metadata| {
        (
            m.dev(),
            m.ino(),
            m.len(),
            m.nlink(),
            m.mode(),
            m.uid(),
            m.ctime(),
            m.ctime_nsec(),
            m.mtime(),
            m.mtime_nsec(),
        )
    };
    if key(before) != key(after) {
        return Err(INVALID.into());
    }
    Ok(())
}

fn apk(root: &File, relative: &str) -> io::Result<(File, File)> {
    let (parents, name) = relative.rsplit_once('/').ok_or(INVALID)?;
    let mut dir = root.try_clone()?;
    for part in parents.split('/') {
        dir = private_files::open_directory(&dir, part.as_bytes())?;
    }
    let file = private_files::open(&dir, name.as_bytes(), true, false, false)?;
    if !file.metadata()?.is_file() {
        return Err(INVALID.into());
    }
    Ok((dir, file))
}

// No APK bytes are visible before the locked decision. Keep open handles
// across the adapter handoff so an unlinked inode cannot be recycled.
struct Package {
    guest: String,
    digest: String,
    cache_name: String,
    cache_digest: String,
    source: File,
    version: fs::Metadata,
    origin: fs::Metadata,
    single: bool,
    dest: File,
    empty: fs::Metadata,
}

pub(super) struct Pending {
    system: std::path::PathBuf,
    snapshot: File,
    manifest: fs::Metadata,
    deferred: Vec<u8>,
    packages: Vec<Package>,
}

fn session(logs: &Path) -> io::Result<File> {
    private_files::open_directory(&directory(logs)?, b"session")
}

impl Pending {
    pub(super) fn new(logs: &Path, deferred: Vec<u8>) -> io::Result<Self> {
        let system = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/m05-aosp-profile")
            .join(SYSTEM);
        Self::bind(logs, &system, PINS, deferred)
    }

    fn bind(logs: &Path, system: &Path, pins: &str, deferred: Vec<u8>) -> io::Result<Self> {
        let snapshot = session(logs)?;
        let manifest = app_snapshot::source(&snapshot, "/manifest.txt")?.metadata()?;
        let root = directory(system)?;
        let mut packages = Vec::new();
        for row in pins.lines() {
            let fields: Vec<_> = row.split_ascii_whitespace().collect();
            let [path, digest, name, expected] = fields[..] else {
                return Err(INVALID.into());
            };
            let guest = format!("/{path}");
            let (origin, source) = apk(&root, path)?;
            let (dest, _) = app_snapshot::relative(&snapshot, &guest, false)?;
            if !private_files::entries(&dest)?.is_empty() {
                return Err(INVALID.into());
            }
            packages.push(Package {
                guest,
                digest: digest.into(),
                cache_name: name.into(),
                cache_digest: expected.into(),
                version: source.metadata()?,
                source,
                origin: origin.metadata()?,
                single: private_files::entries(&origin)?.len() == 1,
                empty: dest.metadata()?,
                dest,
            });
        }
        Ok(Self {
            system: system.into(),
            snapshot,
            manifest,
            deferred,
            packages,
        })
    }

    fn check(&self, logs: &Path) -> io::Result<()> {
        let current = session(logs)?;
        same_version(&self.snapshot.metadata()?, &current.metadata()?)?;
        unchanged(&current, "manifest.txt", &self.manifest)?;
        let root = directory(&self.system)?;
        for p in &self.packages {
            let (origin, name) = app_snapshot::relative(&root, &p.guest, false)?;
            same_version(&p.origin, &origin.metadata()?)?;
            unchanged(&origin, &name, &p.version)?;
            let (dest, _) = app_snapshot::relative(&current, &p.guest, false)?;
            same_version(&p.dest.metadata()?, &dest.metadata()?)?;
        }
        Ok(())
    }

    pub(super) fn prepare(
        self,
        volume: &File,
        owner: [u8; 16],
        logs: &Path,
        cold: bool,
    ) -> io::Result<[u8; 2]> {
        self.check(logs)?;
        let cache = if cold {
            None
        } else {
            optional(cache_dir(volume).map(Some))?
        };
        self.publish(logs, cache.as_ref(), || match &cache {
            Some(cache) => framework_status(volume, owner, cache),
            None => Ok(0),
        })
    }

    fn publish(
        self,
        logs: &Path,
        cache: Option<&File>,
        framework: impl FnOnce() -> io::Result<u8>,
    ) -> io::Result<[u8; 2]> {
        let mut count = 0;
        let mut copies = Vec::new();
        for p in &self.packages {
            same_version(&p.empty, &p.dest.metadata()?)?;
            let (_, name) = p.guest.rsplit_once('/').ok_or(INVALID)?;
            private_files::clone_file(&p.source, &p.dest, name.as_bytes())?;
            let copy = app_snapshot::source(&self.snapshot, &p.guest)?;
            let version = copy.metadata()?;
            if version.nlink() != 1 {
                return Err(INVALID.into());
            }
            system_profile::verify(&copy, &p.digest)?;
            if let Some(cache) = cache {
                let modified = p.origin.modified()?.max(p.version.modified()?);
                if p.single && optional(matches(cache, &p.cache_name, &p.cache_digest, modified))? {
                    p.dest.set_times(FileTimes::new().set_modified(modified))?;
                    count += 1;
                }
            }
            copies.push((p, name, version, p.dest.metadata()?));
        }
        let status = framework()?;
        let verify_copies = || -> io::Result<()> {
            for (p, name, version, parent) in &copies {
                same_version(parent, &p.dest.metadata()?)?;
                unchanged(&p.dest, name, version)?;
                if private_files::entries(&p.dest)?.len() != 1 {
                    return Err(INVALID.into());
                }
            }
            Ok(())
        };
        self.check(logs)?;
        verify_copies()?;
        // Atomic rename keeps early readers on the complete initial manifest.
        let mut manifest = Vec::new();
        app_snapshot::source(&self.snapshot, "/manifest.txt")?
            .take(LIMIT + 1)
            .read_to_end(&mut manifest)?;
        if manifest.len() as u64 > LIMIT || !manifest.ends_with(b"\n") {
            return Err(INVALID.into());
        }
        unchanged(&self.snapshot, "manifest.txt", &self.manifest)?;
        manifest.extend_from_slice(&self.deferred);
        let inode = private_files::publish(&self.snapshot, b"manifest.txt", &manifest, true)?;
        let current = session(logs)?;
        same_version(&self.snapshot.metadata()?, &current.metadata()?)?;
        let published = app_snapshot::source(&current, "/manifest.txt")?;
        if published.metadata()?.ino() != inode {
            return Err(INVALID.into());
        }
        verify_copies()?;
        Ok([count, status])
    }
}
fn optional<T: Default>(result: io::Result<T>) -> io::Result<T> {
    match result {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        other => other,
    }
}

fn framework(volume: &File, owner: [u8; 16], modified: SystemTime) -> io::Result<bool> {
    let store = IntegrityEnvironment::open(
        private_files::open_directory(volume, b"anchor")?,
        private_files::open_directory(volume, b"objects")?,
        owner,
    )?;
    for base in [
        "/data/system/packages",
        "/data/system/users/0/package-restrictions",
    ] {
        store.check_replicas(
            format!("{base}.xml").as_bytes(),
            format!("{base}.xml.reservecopy").as_bytes(),
            format!("{base}-backup.xml").as_bytes(),
            0o660,
        )?;
    }
    let time = settings::framework_time(&store.read(b"/data/system/packages.xml")?)?;
    let millis = modified
        .duration_since(UNIX_EPOCH)
        .map_err(|_| INVALID)?
        .as_millis();
    Ok(time.map(u128::from) == Some(millis))
}

fn framework_status(volume: &File, owner: [u8; 16], cache: &File) -> io::Result<u8> {
    let profiles = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/m05-aosp-profile");
    let product = directory(&profiles.join(PRODUCT))?;
    let (_, file) = apk(&product, "system/framework/framework-res.apk")?;
    let modified = file.metadata()?.modified()?;
    let cached = optional(matches(
        cache,
        "framework-res.apk-16-1571809725",
        "b57495e1b1b14fa2ed1d2635119bf0a8e04aaca42bc732356e5971c17ea3f47a",
        modified,
    ))?;
    let status = if cached {
        1 + u8::from(framework(volume, owner, modified)?)
    } else {
        0
    };
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, symlink};

    #[test]
    fn locked_publication_requires_original_generation_even_without_cache() -> io::Result<()> {
        for fault in [
            "absent",
            "cold",
            "digest",
            "remove",
            "update",
            "swap",
            "parent",
            "occupied",
            "link",
            "manifest",
            "during-swap",
            "during-write",
            "during-remove",
        ] {
            let mut id = [0; 16];
            process::entropy(&mut id)?;
            let root =
                std::env::temp_dir().join(format!("projection-{:x}", u128::from_ne_bytes(id)));
            fs::DirBuilder::new().mode(0o700).create(&root)?;
            let volume = directory(&root)?;
            private_files::publish(&volume, b"identity", &id, false)?;
            let manifest = root.join("session/manifest.txt");
            let source = root.join("system/app/base.apk");
            let dest = root.join("session/system/app/base.apk");
            fs::create_dir_all(source.parent().unwrap())?;
            fs::create_dir_all(dest.parent().unwrap())?;
            fs::write(&manifest, b"original\n")?;
            fs::write(&source, b"original")?;
            let hash = sha256_hex(if fault == "digest" {
                b"modified"
            } else {
                b"original"
            });
            let pins = format!("system/app/base.apk {hash} entry unused");
            let pending =
                Pending::bind(&root, &root, &pins, b"file /system/app/base.apk\n".to_vec())?;
            assert_eq!(fs::read(&manifest)?, b"original\n");
            assert!(!dest.try_exists()?);
            match fault {
                "remove" => fs::remove_file(&source)?,
                "update" => {
                    let time = source.metadata()?.modified()?;
                    fs::write(&source, b"modified")?;
                    File::open(&source)?.set_modified(time)?;
                }
                "swap" => {
                    fs::rename(&source, root.join("previous"))?;
                    fs::write(&source, b"original")?;
                }
                "parent" => {
                    let dir = dest.parent().unwrap();
                    fs::rename(dir, root.join("previous"))?;
                    fs::create_dir(dir)?;
                }
                "occupied" => fs::write(&dest, b"private")?,
                "link" => symlink(&source, &dest)?,
                "manifest" => fs::write(&manifest, b"modified")?,
                "during-swap" | "during-write" | "during-remove" => {
                    pending.check(&root)?;
                    let mut reached = false;
                    let result = pending.publish(&root, None, || {
                        assert_eq!(fs::read(&dest)?, b"original");
                        match fault {
                            "during-swap" => {
                                fs::rename(&dest, root.join("retired"))?;
                                fs::write(&dest, b"original")?;
                            }
                            "during-write" => fs::write(&dest, b"modified")?,
                            _ => fs::remove_file(&dest)?,
                        }
                        reached = true;
                        Ok(0)
                    });
                    assert!(reached && result.is_err());
                    assert_eq!(fs::read(&manifest)?, b"original\n");
                    fs::remove_dir_all(root)?;
                    continue;
                }
                "cold" => {
                    assert_eq!(pending.prepare(&volume, id, &root, true)?, [0, 0]);
                    assert_eq!(fs::read(&dest)?, b"original");
                    fs::remove_dir_all(root)?;
                    continue;
                }
                _ => (),
            }
            let decisions = visual_request::Decisions::default();
            decisions.bind_packages(pending)?;
            let decision = decisions.cache_decision(&volume, id, &root);
            if fault == "absent" {
                assert_eq!(decision?, [0, 0]);
                assert_eq!(
                    fs::read(&manifest)?,
                    b"original\nfile /system/app/base.apk\n"
                );
                assert_eq!(fs::read(&dest)?, b"original");
            } else {
                assert!(decision.is_err(), "{fault}");
                assert!(decisions.cache.get().is_none());
            }
            assert!(decisions.cache_decision(&volume, id, &root).is_err());
            fs::remove_dir_all(root)?;
        }
        Ok(())
    }

    #[test]
    fn refuse_cache_replacement_or_in_place_change() -> io::Result<()> {
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let root = std::env::temp_dir().join(format!("cache-swap-{:x}", u128::from_ne_bytes(id)));
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        let dir = directory(&root)?;
        let path = root.join("entry");
        fs::write(&path, b"one")?;
        let old = path.metadata()?;
        fs::write(&path, b"changed")?;
        assert!(unchanged(&dir, "entry", &old).is_err());
        let old = path.metadata()?;
        fs::rename(&path, root.join("retired"))?;
        fs::write(&path, b"changed")?;
        assert!(unchanged(&dir, "entry", &old).is_err());
        fs::remove_dir_all(root)
    }

    #[test]
    fn missing_cache_is_one_decision_per_generation() -> io::Result<()> {
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let root = std::env::temp_dir().join(format!("cache-gen-{:x}", u128::from_ne_bytes(id)));
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        let volume = directory(&root)?;
        private_files::publish(&volume, b"identity", &id, false)?;
        fs::create_dir(root.join("session"))?;
        fs::write(root.join("session/manifest.txt"), b"fixture\n")?;
        for _ in 0..2 {
            let decisions = visual_request::Decisions::default();
            decisions.bind_packages(Pending::bind(&root, &root, "", Vec::new())?)?;
            let mut wrong = id;
            wrong[0] ^= 1;
            assert!(decisions.cache_decision(&volume, wrong, &root).is_err());
            assert!(decisions.cache.get().is_none());
            assert_eq!(decisions.cache_decision(&volume, id, &root)?, [0, 0]);
            assert_eq!(decisions.cache.get(), Some(&false));
            assert!(decisions.cache_decision(&volume, id, &root).is_err());
        }
        fs::remove_dir_all(root)
    }

    #[test]
    fn private_entry_requires_fresh_single_link_and_digest() -> io::Result<()> {
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let root = std::env::temp_dir().join(format!("cache-{:x}", u128::from_ne_bytes(id)));
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        let dir = directory(&root)?;
        let path = root.join("entry");
        let mut file = File::options()
            .write(true)
            .mode(0o600)
            .create_new(true)
            .open(&path)?;
        file.write_all(b"cached")?;
        let hash = sha256_hex(b"cached");
        assert!(matches(&dir, "entry", &hash, UNIX_EPOCH)?);
        assert!(!matches(&dir, "entry", "invalid", UNIX_EPOCH)?);
        assert!(!matches(
            &dir,
            "entry",
            &hash,
            file.metadata()?.modified()?
        )?);
        fs::hard_link(&path, root.join("second"))?;
        assert!(!matches(&dir, "entry", &hash, UNIX_EPOCH)?);
        symlink(&path, root.join("alias"))?;
        assert!(matches(&dir, "alias", &hash, UNIX_EPOCH).is_err());
        fs::remove_dir_all(root)
    }
}
