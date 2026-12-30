//! The choices the user made about the runtime permissions of one installed
//! app (AET-182). They live in the app's own `.aet` directory, so removing the
//! app removes them and another installation never inherits them.
//!
//! This module stores answers and grants nothing. A permission without an entry
//! was never decided, which is neither a grant nor a denial. An unreadable or
//! altered record is an error, never an empty one.

use crate::core::constants::units::KIB;

use crate::{
    android::admission::package_name,
    platforms::private_files::{self, Held},
};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, ErrorKind},
    time::Duration,
};

const RECORD: &[u8] = b"permissions-v1";
const LOCK: &[u8] = b"permissions-lock";
const HEADER: &str = "aether-permissions 1";

const MAX_RECORD: usize = 64 * KIB as usize;
/// Fits `MAX_RECORD` with room to spare and exceeds any manifest seen so far.
const MAX_ENTRIES: usize = 256;
const MAX_NAME: usize = 200;
/// Writers hold the lock for one small file. Longer than this is a fault.
const LOCK_ATTEMPTS: u32 = 40;
const LOCK_PAUSE: Duration = Duration::from_millis(25);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    /// Final: the app no longer gets to ask.
    Deny,
    /// Refused in a prompt for the first time. The app may ask once more.
    DenyOnce,
}

impl Decision {
    pub fn name(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
            Self::DenyOnce => "deny-once",
        }
    }

    /// What the user answered, without how many times.
    #[cfg(feature = "keystore")]
    pub fn answer(self) -> &'static str {
        match self {
            Self::DenyOnce => Self::Deny.name(),
            other => other.name(),
        }
    }

    fn parse(name: &str) -> Option<Self> {
        [Self::Allow, Self::Deny, Self::DenyOnce]
            .into_iter()
            .find(|decision| decision.name() == name)
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Decisions(BTreeMap<String, Decision>);

fn permission_name(name: &str) -> bool {
    name.len() <= MAX_NAME && package_name(name)
}

/// One writer at a time, across processes. An open session shares the lock of
/// the container, which only a removal takes alone, so writers exclude each
/// other on an object of their own. The caller's descriptor must be its own
/// open of the directory, since `flock` belongs to the open description.
struct Lock {
    _container: Held,
    _writer: Held,
}

impl Lock {
    fn take(container: &File) -> io::Result<Self> {
        let writer = private_files::open_lock(container, LOCK)?;
        Ok(Self {
            _container: waited(|| Held::shared(container.try_clone()?))?,
            _writer: waited(|| Held::exclusive(writer.try_clone()?))?,
        })
    }
}

fn waited(take: impl Fn() -> io::Result<Held>) -> io::Result<Held> {
    for _ in 0..LOCK_ATTEMPTS {
        match take() {
            Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(LOCK_PAUSE),
            other => return other,
        }
    }
    Err(io::Error::new(
        ErrorKind::WouldBlock,
        "escolhas de permissão em uso por outro processo",
    ))
}

impl Decisions {
    /// The recorded choices, empty if the user never made one. `container` is
    /// the open `.aet` directory of `package`.
    pub(crate) fn load(container: &File, package: &str) -> io::Result<Self> {
        match private_files::read_object(container, RECORD, MAX_RECORD) {
            Ok((bytes, _)) => Self::parse(&bytes, package).ok_or_else(|| {
                io::Error::new(
                    ErrorKind::InvalidData,
                    "registro de permissões inválido ou de outro pacote",
                )
            }),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    #[cfg(test)]
    pub(crate) fn of(choices: &[(&str, Decision)]) -> Self {
        Self(
            choices
                .iter()
                .map(|(name, decision)| ((*name).to_owned(), *decision))
                .collect(),
        )
    }

    pub(crate) fn get(&self, permission: &str) -> Option<Decision> {
        self.0.get(permission).copied()
    }

    /// Record one answer for every listed permission, or forget it with `None`.
    /// All of them change in a single atomic replacement, or none does. The
    /// caller has checked that the package requests these permissions.
    pub(crate) fn update(
        container: &File,
        package: &str,
        permissions: &[&str],
        decision: Option<Decision>,
    ) -> io::Result<Self> {
        if !package_name(package) || !permissions.iter().all(|name| permission_name(name)) {
            return Err(ErrorKind::InvalidInput.into());
        }
        let _lock = Lock::take(container)?;
        // Read inside the lock. A damaged record is preserved for diagnosis.
        let mut next = Self::load(container, package)?;
        for name in permissions {
            match decision {
                Some(decision) => next.0.insert((*name).to_owned(), decision),
                None => next.0.remove(*name),
            };
        }
        if next.0.len() > MAX_ENTRIES {
            return Err(ErrorKind::InvalidInput.into());
        }
        private_files::publish(container, RECORD, next.encode(package).as_bytes(), true)?;
        Ok(next)
    }

    /// A single canonical spelling for both directions. A reader compares
    /// each fragment in order, without creating a second copy of the record.
    /// BTreeMap iteration also makes a duplicate or unordered input diverge.
    fn fields<'a>(&'a self, package: &'a str) -> impl Iterator<Item = &'a str> {
        [HEADER, "\npackage ", package, "\n"].into_iter().chain(
            self.0
                .iter()
                .flat_map(|(name, decision)| [name.as_str(), " ", decision.name(), "\n"]),
        )
    }

    fn encode(&self, package: &str) -> String {
        self.fields(package).collect()
    }

    /// Only the exact form `encode` writes is accepted, so order, duplicates
    /// and trailing data need no rules of their own.
    fn parse(bytes: &[u8], package: &str) -> Option<Self> {
        let text = std::str::from_utf8(bytes).ok()?;
        let mut entries = BTreeMap::new();
        for line in text.lines().skip(2) {
            let (name, decision) = line.split_once(' ')?;
            if !permission_name(name) || entries.len() == MAX_ENTRIES {
                return None;
            }
            entries.insert(name.to_owned(), Decision::parse(decision)?);
        }
        let parsed = Self(entries);
        let mut remaining = text;
        for field in parsed.fields(package) {
            remaining = remaining.strip_prefix(field)?;
        }
        remaining.is_empty().then_some(parsed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt, symlink},
        path::PathBuf,
    };

    const APP: &str = "org.example.gallery";
    const IMAGES: &str = "android.permission.READ_MEDIA_IMAGES";
    const VIDEO: &str = "android.permission.READ_MEDIA_VIDEO";
    const CAMERA: &str = "android.permission.CAMERA";

    struct Container(PathBuf);

    impl Container {
        fn new() -> Self {
            let mut nonce = [0; 16];
            crate::platforms::process::entropy(&mut nonce).unwrap();
            let path = std::env::temp_dir().join(format!(
                "aether-decisions-{:032x}",
                u128::from_ne_bytes(nonce)
            ));
            fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
            Self(path)
        }

        fn open(&self) -> File {
            File::open(&self.0).unwrap()
        }

        fn record(&self) -> PathBuf {
            self.0.join("permissions-v1")
        }

        fn write(&self, text: &str) {
            fs::write(self.record(), text).unwrap();
            fs::set_permissions(self.record(), fs::Permissions::from_mode(0o600)).unwrap();
        }
    }

    impl Drop for Container {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_choice_survives_reopening_and_nothing_is_assumed_before_it() {
        let app = Container::new();
        assert_eq!(
            Decisions::load(&app.open(), APP).unwrap(),
            Decisions::default()
        );
        assert!(!app.record().exists(), "reading must not create a record");

        Decisions::update(&app.open(), APP, &[VIDEO, IMAGES], Some(Decision::Allow)).unwrap();
        Decisions::update(&app.open(), APP, &[CAMERA], Some(Decision::Deny)).unwrap();
        let read = Decisions::load(&app.open(), APP).unwrap();
        assert_eq!(read.get(IMAGES), Some(Decision::Allow));
        assert_eq!(read.get(VIDEO), Some(Decision::Allow));
        assert_eq!(read.get(CAMERA), Some(Decision::Deny));
        assert_eq!(read.get("android.permission.RECORD_AUDIO"), None);
        assert_eq!(app.record().metadata().unwrap().mode() & 0o7777, 0o600);
        assert_eq!(
            fs::read_to_string(app.record()).unwrap(),
            format!(
                "aether-permissions 1\npackage {APP}\n{CAMERA} deny\n{IMAGES} allow\n{VIDEO} allow\n"
            )
        );

        // Forgetting returns to "never decided", not to a denial.
        let reset = Decisions::update(&app.open(), APP, &[IMAGES, VIDEO], None).unwrap();
        assert_eq!(reset.get(IMAGES), None);
        assert_eq!(reset.get(CAMERA), Some(Decision::Deny));
        assert_eq!(Decisions::load(&app.open(), APP).unwrap(), reset);
        // No staging file is left behind, only the record and its lock.
        assert_eq!(fs::read_dir(&app.0).unwrap().count(), 2);
    }

    #[test]
    fn altered_records_are_refused_and_preserved() {
        let app = Container::new();
        let head = format!("aether-permissions 1\npackage {APP}\n");
        for text in [
            String::new(),
            "aether-permissions 1\n".into(),
            format!("aether-permissions 2\npackage {APP}\n"),
            "aether-permissions 1\npackage org.example.other\n".into(),
            format!("{head}{CAMERA} allow"),
            format!("{head}{CAMERA} allow\n\n"),
            format!("{head}{CAMERA} granted\n"),
            format!("{head}{CAMERA} Allow\n"),
            format!("{head}{CAMERA} deny-twice\n"),
            format!("{head}{CAMERA}  allow\n"),
            format!("{head}{CAMERA} allow\r\n"),
            format!("{head}{CAMERA} deny\n{CAMERA} allow\n"),
            format!("{head}{IMAGES} allow\n{CAMERA} allow\n"),
            format!("{head}../escape allow\n"),
            format!("{head}CAMERA allow\n"),
        ] {
            app.write(&text);
            for result in [
                Decisions::load(&app.open(), APP),
                Decisions::update(&app.open(), APP, &[VIDEO], Some(Decision::Allow)),
            ] {
                assert_eq!(
                    result.unwrap_err().kind(),
                    ErrorKind::InvalidData,
                    "{text:?}"
                );
            }
            assert_eq!(fs::read_to_string(app.record()).unwrap(), text);
        }
        app.write(&format!("{head}{CAMERA} allow\n"));
        assert!(Decisions::load(&app.open(), APP).is_ok());
    }

    #[test]
    fn a_record_the_user_does_not_own_alone_is_refused() {
        let app = Container::new();
        Decisions::update(&app.open(), APP, &[CAMERA], Some(Decision::Allow)).unwrap();
        for mode in [0o644, 0o660, 0o666] {
            fs::set_permissions(app.record(), fs::Permissions::from_mode(mode)).unwrap();
            assert!(Decisions::load(&app.open(), APP).is_err(), "{mode:o}");
        }
        fs::set_permissions(app.record(), fs::Permissions::from_mode(0o600)).unwrap();
        // A second name could change the choice from outside the directory.
        let link = app.0.join("other-name");
        fs::hard_link(app.record(), &link).unwrap();
        assert!(Decisions::load(&app.open(), APP).is_err());
        fs::remove_file(app.record()).unwrap();
        symlink(&link, app.record()).unwrap();
        assert!(Decisions::load(&app.open(), APP).is_err());
        fs::remove_file(app.record()).unwrap();
        app.write(&"x".repeat(MAX_RECORD + 1));
        assert!(Decisions::load(&app.open(), APP).is_err());
    }

    #[test]
    fn invalid_requests_write_nothing() {
        let app = Container::new();
        let long = format!("a.{}", "b".repeat(MAX_NAME));
        for name in ["", "CAMERA", "a b.c", "a.b\nc.d allow", "a/b.c", &long] {
            assert!(
                Decisions::update(&app.open(), APP, &[CAMERA, name], Some(Decision::Allow))
                    .is_err(),
                "{name:?}"
            );
        }
        for package in ["", "one", "../org.example", "org.example\n"] {
            assert!(
                Decisions::update(&app.open(), package, &[CAMERA], Some(Decision::Allow)).is_err()
            );
        }
        let many: Vec<_> = (0..=MAX_ENTRIES).map(|i| format!("p.n{i}")).collect();
        let many: Vec<_> = many.iter().map(String::as_str).collect();
        assert!(Decisions::update(&app.open(), APP, &many, Some(Decision::Allow)).is_err());
        assert!(!app.record().exists());
        Decisions::update(
            &app.open(),
            APP,
            &many[..MAX_ENTRIES],
            Some(Decision::Allow),
        )
        .unwrap();
    }

    #[test]
    fn concurrent_writers_lose_no_choice() {
        let app = Container::new();
        std::thread::scope(|scope| {
            for writer in 0..4 {
                let app = &app;
                scope.spawn(move || {
                    for step in 0..5 {
                        let name = format!("org.example.P{writer}_{step}");
                        Decisions::update(&app.open(), APP, &[&name], Some(Decision::Allow))
                            .unwrap();
                    }
                });
            }
        });
        assert_eq!(Decisions::load(&app.open(), APP).unwrap().0.len(), 20);

        // An open app shares its container and keeps the answers it is given.
        let session = Held::shared(app.open()).unwrap();
        Decisions::update(&app.open(), APP, &[VIDEO], Some(Decision::Allow)).unwrap();
        drop(session);

        // A holder that never lets go yields an error, not a wait forever: the
        // removal of the app, or another writer.
        let writer = private_files::open(&app.open(), LOCK, true, true, false).unwrap();
        for holder in [app.open(), writer] {
            let _held = Held::exclusive(holder).unwrap();
            let refused = Decisions::update(&app.open(), APP, &[CAMERA], Some(Decision::Allow));
            assert_eq!(refused.unwrap_err().kind(), ErrorKind::WouldBlock);
        }
        assert_eq!(
            Decisions::load(&app.open(), APP).unwrap().get(CAMERA),
            None,
            "readers never wait for a writer"
        );
    }
}
