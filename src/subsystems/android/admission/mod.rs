//! Visual apps admitted to a session. The signed SDK fixtures come first,
//! then the reviewed third-party rows of admitted-apps.lock. A row pins the
//! APK digest, signer, package, versionCode, launcher and, for a third
//! party, targetSdkVersion. Admitting an app is
//! either a reviewed row or a verified, process-local QuickCore identity.
//! The host confinement of the
//! worker, not this table, is the security boundary.
mod digest;
mod registry;

pub use digest::short_component;
use digest::file_name;
pub(crate) use digest::{
    class_name, hex, hex_text, package_name, set_digest, split_file, split_name,
};
#[cfg(test)]
use registry::parse;
use registry::registry;

use super::visual_fixture::VisualFixture;
use std::sync::OnceLock;

const SIGNED: &str = include_str!("../../../../tests/fixtures/visual-probes/signed.lock");
const VERIFIED: &str = include_str!("../../../../tests/fixtures/visual-probes/verified.lock");
const THIRD_PARTY: &str = include_str!("../admitted-apps.lock");
/// The zygote tag and the launch proof carry the position in one byte.
const LIMIT: usize = 64;
/// The SDK fixtures are built for the platform's own API level.
const FIXTURE_TARGET_SDK: u16 = 35;
/// The newest API level a reviewed row may declare.
pub(crate) const MAX_TARGET_SDK: u16 = 10_000;

/// One of the APKs that an app has beside `base.apk` (ADR 119).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Split {
    pub name: String,
    pub digest: String,
    pub revision: i32,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Row {
    digest: String,
    file: String,
    signer: String,
    package: String,
    version: i64,
    launcher: String,
    target_sdk: u16,
    fixture: Option<VisualFixture>,
    /// Exact process names declared in the signed manifest (ADR 110).
    declared_processes: Vec<String>,
    /// Sorted by name. Only an app of a session has them.
    splits: Vec<Split>,
}

/// One admitted APK, by its position in the registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AdmittedApp(u8);

// A CLI invocation and its isolated worker each serve one application.
// Keep the immutable external identity outside the enumerable catalog.
// Its handle can never alias a fixture or be rebound within this process.
#[cfg(feature = "keystore")]
static SESSION: OnceLock<Row> = OnceLock::new();

impl AdmittedApp {
    #[cfg(feature = "keystore")]
    pub(crate) fn bind_session(
        digest: String,
        signer: String,
        package: String,
        version: i64,
        launcher: String,
        target_sdk: u16,
        declared_processes: Vec<String>,
        splits: Vec<Split>,
    ) -> std::io::Result<Self> {
        let denied = std::io::ErrorKind::PermissionDenied;
        if !hex(&digest)
            || !hex(&signer)
            || !package_name(&package)
            || !class_name(&launcher)
            || version <= 0
            || !splits.is_sorted_by(|a, b| a.name < b.name)
            || !splits.iter().all(|s| split_name(&s.name) && hex(&s.digest))
            || !(28..=MAX_TARGET_SDK).contains(&target_sdk)
            || Self::from_digest(&digest).is_some()
        {
            return Err(denied.into());
        }
        let candidate = Row {
            digest,
            file: format!("{package}.apk"),
            signer,
            package,
            version,
            launcher,
            target_sdk,
            fixture: None,
            declared_processes,
            splits,
        };
        if let Err(other) = SESSION.set(candidate)
            && SESSION.get() != Some(&other)
        {
            return Err(denied.into());
        }
        Ok(Self(LIMIT as u8))
    }

    pub(crate) fn declares_process(self, process: &str) -> bool {
        self.row()
            .declared_processes
            .iter()
            .any(|declared| declared == process)
    }

    pub(crate) fn has_declared_processes(self) -> bool {
        !self.row().declared_processes.is_empty()
    }

    #[cfg(feature = "keystore")]
    pub(crate) fn external(self) -> bool {
        usize::from(self.0) == LIMIT
    }

    /// Matching a session is distinct from looking up a reviewed APK.
    pub fn for_process_digest(hash: &str) -> Option<Self> {
        #[cfg(feature = "keystore")]
        if SESSION.get().is_some_and(|row| row.digest == hash) {
            return Some(Self(LIMIT as u8));
        }
        Self::from_digest(hash)
    }

    pub(crate) fn visual_package(package: &str) -> bool {
        #[cfg(feature = "keystore")]
        if SESSION.get().is_some_and(|row| row.package == package) {
            return true;
        }
        registry().iter().any(|row| row.package == package)
    }

    pub fn all() -> impl Iterator<Item = Self> {
        (0..registry().len()).map(|i| Self(i as u8))
    }

    pub fn from_digest(hash: &str) -> Option<Self> {
        Self::registered(|row| row.digest == hash)
    }

    /// Zygote has no APK digest. Resolve only a compiled launch tuple here.
    /// The supervisor checks the pinned APK before consuming the returned tag.
    /// A session bound by digest must never join this lookup by package name.
    pub(super) fn registered_launch(package: &str, target_sdk: u16) -> Option<Self> {
        Self::registered(|row| row.package == package && row.target_sdk == target_sdk)
    }

    // Only compiled rows have registry positions. Resolve the slice once,
    // then construct the handle for the matching row, never for the session.
    fn registered(matches: impl FnMut(&Row) -> bool) -> Option<Self> {
        registry().iter().position(matches).map(|i| Self(i as u8))
    }

    fn row(self) -> &'static Row {
        #[cfg(feature = "keystore")]
        if self.external() {
            return SESSION.get().expect("bound session handle");
        }
        &registry()[usize::from(self.0)]
    }

    pub fn package(self) -> &'static str {
        &self.row().package
    }

    pub fn digest(self) -> &'static str {
        &self.row().digest
    }

    /// The other APKs of the app, by name.
    pub fn splits(self) -> &'static [Split] {
        &self.row().splits
    }

    pub fn signer(self) -> &'static str {
        &self.row().signer
    }

    pub fn version(self) -> i64 {
        self.row().version
    }

    /// The manifest's targetSdkVersion, the one installd and zygote carry.
    pub fn target_sdk(self) -> u16 {
        self.row().target_sdk
    }

    /// Fully qualified MAIN/LAUNCHER component, possibly an activity-alias.
    pub fn launcher(self) -> &'static str {
        &self.row().launcher
    }

    /// The installed copy's file name, e.g. `counter.apk`.
    pub fn file(self) -> &'static str {
        &self.row().file
    }

    /// The short name the CLI accepts, e.g. `counter`.
    pub fn stem(self) -> &'static str {
        self.file().strip_suffix(".apk").unwrap()
    }

    /// The SDK fixture this row is, for instrument-only behaviour.
    pub fn fixture(self) -> Option<VisualFixture> {
        self.row().fixture
    }

    pub fn is(self, fixture: VisualFixture) -> bool {
        self.fixture() == Some(fixture)
    }

    /// Zygote's storage tag: 2 plus the position in the registry. The
    /// adapter derives the same value from the same files, never from names.
    pub(crate) fn tag(self) -> u64 {
        2 + u64::from(self.0)
    }
}

impl VisualFixture {
    pub fn app(self) -> AdmittedApp {
        AdmittedApp::registered(|row| row.fixture == Some(self))
            .expect("every SDK fixture is admitted")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "7c5443c22d6d62c67dfe80df33ea9161ff0fa440f92590bcb45d7008b57613ed \
        org.fossify.math.apk affdb124d3f4720c2f98dbca9eacba0514fba4306e20a2786c861c3c0d6ff292 \
        org.fossify.math 10 org.fossify.math.activities.SplashActivity.Green 36";

    #[test]
    fn one_apk_keeps_its_digest_and_a_set_depends_on_all() {
        let base = "a".repeat(64);
        assert_eq!(set_digest(&base, []), base);
        let one = set_digest(&base, [("config.pt", "b")]);
        assert_ne!(one, base);
        assert_ne!(one, set_digest(&base, [("config.pt", "c")]));
        assert_ne!(one, set_digest(&base, [("config.en", "b")]));
        assert_ne!(one, set_digest(&"c".repeat(64), [("config.pt", "b")]));
    }

    #[test]
    fn short_components_match_android() {
        assert_eq!(
            short_component("org.fossify.math", "org.fossify.math.activities.Splash"),
            "org.fossify.math/.activities.Splash"
        );
        assert_eq!(
            short_component(
                "dev.aether.probes.counter",
                "dev.aether.visualprobes.CounterActivity"
            ),
            "dev.aether.probes.counter/dev.aether.visualprobes.CounterActivity"
        );
        assert_eq!(short_component("a.b", "a.bc.Main"), "a.b/a.bc.Main");
        assert_eq!(short_component("a.b", "a.b."), "a.b/a.b.");
    }

    #[test]
    fn fixtures_keep_their_tags_and_lead_the_registry() {
        let fixtures: Vec<_> = AdmittedApp::all().take(VisualFixture::ALL.len()).collect();
        let tags: Vec<_> = fixtures.iter().map(|a| a.tag()).collect();
        assert_eq!(tags, [2, 3, 4, 5, 6, 7]);
        for fixture in VisualFixture::ALL {
            let app = fixture.app();
            assert_eq!(AdmittedApp::from_digest(app.digest()), Some(app));
            assert_eq!(app.package(), fixture.package());
            assert_eq!(app.stem(), fixture.stem());
            assert_eq!(app.version(), 1);
            assert_eq!(app.target_sdk(), FIXTURE_TARGET_SDK);
            assert!(app.launcher().starts_with("dev.aether.visualprobes."));
        }
        assert!(AdmittedApp::from_digest("").is_none());
    }

    #[test]
    fn a_reviewed_row_admits_a_third_party_app_after_the_fixtures() {
        let rows = parse(SIGNED, VERIFIED, &format!("# reviewed\n\n{APP}\n")).unwrap();
        let app = &rows[VisualFixture::ALL.len()];
        assert_eq!(rows.len(), VisualFixture::ALL.len() + 1);
        assert_eq!(app.package, "org.fossify.math");
        assert_eq!(app.version, 10);
        assert_eq!(app.target_sdk, 36);
        assert_eq!(
            app.launcher,
            "org.fossify.math.activities.SplashActivity.Green"
        );
        assert_eq!(app.fixture, None);
    }

    #[test]
    fn malformed_duplicate_or_reserved_rows_are_refused() {
        let refused = |third: String| parse(SIGNED, VERIFIED, &third).unwrap_err();
        let fixture = VERIFIED.lines().next().unwrap();
        for bad in [
            APP.replace(" 10 ", " 0 "),
            APP.replace(" 10 ", " +10 "),
            APP.replace(" 10 ", " 1x "),
            APP.replace("7c5443c2", "7C5443C2"),
            APP.replace("affdb124", "affdb12"),
            APP.replace("org.fossify.math.apk", "../math.apk"),
            APP.replace("org.fossify.math.apk", "Math.apk"),
            APP.replace(" org.fossify.math ", " math "),
            APP.replace("SplashActivity.Green", "Splash Activity"),
            APP.replace(".Green 36", ".Green 36 extra"),
            APP.replace(".Green 36", ".Green"),
            APP.replace(" 10 ", " 010 "),
            APP.replace(" 36", " 0"),
            APP.replace(" 36", " 036"),
            APP.replace(" 36", " 10001"),
            APP.replace(" 36", " 70000"),
            APP.replace("org.fossify.math ", "dev.aether.probes.math "),
            format!("{APP}\n{}", APP.replace("7c5443c2", "8c5443c2")),
            fixture.to_owned(),
        ] {
            refused(bad);
        }
        assert!(parse(SIGNED, "", "").is_err());
        assert!(parse(SIGNED, &format!("{VERIFIED}{fixture}\n"), "").is_err());
        let many: Vec<_> = (0..60)
            .map(|i| {
                APP.replace("7c5443c22d", &format!("{i:010x}"))
                    .replace("org.fossify.math", &format!("org.app{i}.math"))
            })
            .collect();
        assert!(
            parse(SIGNED, VERIFIED, &many.join("\n"))
                .unwrap_err()
                .contains("more than")
        );
    }
}
