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
}

impl Setup {
    pub(super) fn new(volume: File, app: VisualFixture) -> io::Result<Self> {
        let owner = identity(&volume)?;
        let installed = visual_request::verified_code(&volume, app)?;
        Ok(Self {
            volume,
            owner,
            app,
            installed,
        })
    }

    pub(super) fn decide(
        &self,
        store: &Path,
        logs: &Path,
        decisions: &visual_request::Decisions,
    ) -> io::Result<[u8; 2]> {
        verify_owner(store, &self.volume, &self.owner)?;
        let current = visual_request::verified_code(&self.volume, self.app)?.metadata()?;
        let original = self.installed.metadata()?;
        if (current.dev(), current.ino()) != (original.dev(), original.ino()) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let result = decisions.cache_decision(&self.volume, self.owner, logs)?;
        verify_owner(store, &self.volume, &self.owner)?;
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
    if key(before) != key(&after) {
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

fn preserve(cache: &File, source: &File, snapshot: &File, row: &str) -> io::Result<bool> {
    let mut fields = row.split_ascii_whitespace();
    let [path, digest, name, expected] = std::array::from_fn(|_| fields.next().unwrap());
    let (origin, original) = apk(source, path)?;
    let (dest, copy) = apk(snapshot, path)?;
    if private_files::entries(&origin)?.len() != 1 || private_files::entries(&dest)?.len() != 1 {
        return Ok(false);
    }
    let modified = origin
        .metadata()?
        .modified()?
        .max(original.metadata()?.modified()?);
    system_profile::verify(&copy, digest)?;
    if !matches(cache, name, expected, modified)? {
        return Ok(false);
    }
    dest.set_times(FileTimes::new().set_modified(modified))?;
    Ok(true)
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

pub(super) fn prepare(volume: &File, owner: [u8; 16], logs: &Path) -> io::Result<[u8; 2]> {
    let Some(cache) = optional(cache_dir(volume).map(Some))? else {
        return Ok([0, 0]);
    };
    let profiles = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/m05-aosp-profile");
    let source = directory(&profiles.join(SYSTEM))?;
    let logs = directory(logs)?;
    let snapshot = private_files::open_directory(&logs, b"session")?;
    let mut count = 0;
    for row in PINS.lines() {
        count += u8::from(optional(preserve(&cache, &source, &snapshot, row))?);
    }
    let product = directory(&profiles.join(PRODUCT))?;
    let (_, file) = apk(&product, "system/framework/framework-res.apk")?;
    let modified = file.metadata()?.modified()?;
    let cached = optional(matches(
        &cache,
        "framework-res.apk-16-1571809725",
        "b57495e1b1b14fa2ed1d2635119bf0a8e04aaca42bc732356e5971c17ea3f47a",
        modified,
    ))?;
    let status = if cached {
        1 + u8::from(framework(volume, owner, modified)?)
    } else {
        0
    };
    Ok([count, status])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, symlink};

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
        for _ in 0..2 {
            let decisions = visual_request::Decisions::default();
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
