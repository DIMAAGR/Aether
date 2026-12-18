//! Visual apps admitted to a session. The signed SDK fixtures come first,
//! then the reviewed third-party rows of admitted-apps.lock. A row pins the
//! APK digest, signer, package, versionCode and launcher. Admitting an app is
//! a reviewed row, never code (AET-062, ADR 079). The host confinement of the
//! worker, not this table, is the security boundary.
use super::visual_fixture::VisualFixture;
use std::sync::OnceLock;

const SIGNED: &str = include_str!("../../../tests/fixtures/visual-probes/signed.lock");
const VERIFIED: &str = include_str!("../../../tests/fixtures/visual-probes/verified.lock");
const THIRD_PARTY: &str = include_str!("admitted-apps.lock");
/// The zygote tag and the launch proof carry the position in one byte.
const LIMIT: usize = 64;

#[derive(Debug, PartialEq, Eq)]
pub struct Row {
    digest: String,
    file: String,
    signer: String,
    package: String,
    version: i64,
    launcher: String,
    fixture: Option<VisualFixture>,
}

/// One admitted APK, by its position in the registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AdmittedApp(u8);

fn registry() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| parse(SIGNED, VERIFIED, THIRD_PARTY).expect("admitted visual apps"))
}

impl AdmittedApp {
    pub fn all() -> impl Iterator<Item = Self> {
        (0..registry().len()).map(|i| Self(i as u8))
    }

    pub fn from_digest(hash: &str) -> Option<Self> {
        Self::all().find(|app| app.digest() == hash)
    }

    fn row(self) -> &'static Row {
        &registry()[usize::from(self.0)]
    }

    pub fn package(self) -> &'static str {
        &self.row().package
    }

    pub fn digest(self) -> &'static str {
        &self.row().digest
    }

    pub fn signer(self) -> &'static str {
        &self.row().signer
    }

    pub fn version(self) -> i64 {
        self.row().version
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
        AdmittedApp::all()
            .find(|app| app.is(self))
            .expect("every SDK fixture is admitted")
    }
}

fn hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn java_name(value: &str, segment: fn(u8) -> bool) -> bool {
    let parts: Vec<_> = value.split('.').collect();
    value.len() <= 255
        && parts.len() >= 2
        && parts.iter().all(|p| {
            p.bytes()
                .next()
                .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
                && p.bytes().all(segment)
        })
}

fn package_name(value: &str) -> bool {
    java_name(value, |b| b.is_ascii_alphanumeric() || b == b'_')
}

fn class_name(value: &str) -> bool {
    java_name(value, |b| {
        b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
    })
}

fn file_name(value: &str) -> bool {
    value.len() <= 128
        && value.strip_suffix(".apk").is_some_and(|stem| {
            stem.bytes()
                .next()
                .is_some_and(|b| b.is_ascii_alphanumeric())
                && stem.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
                })
        })
}

fn row(line: &str) -> Result<Row, String> {
    let parts: Vec<_> = line.split(' ').collect();
    let [digest, file, signer, package, version, launcher] = parts[..] else {
        return Err(format!("row with {} columns: {line}", parts.len()));
    };
    let version = version
        .parse::<i64>()
        .ok()
        .filter(|v| *v >= 1 && version.bytes().all(|b| b.is_ascii_digit()))
        .ok_or_else(|| format!("versionCode {version}"))?;
    if !hex(digest) || !hex(signer) || !file_name(file) || !package_name(package) {
        return Err(format!("malformed row: {line}"));
    }
    if !class_name(launcher) {
        return Err(format!("launcher {launcher}"));
    }
    Ok(Row {
        digest: digest.into(),
        file: file.into(),
        signer: signer.into(),
        package: package.into(),
        version,
        launcher: launcher.into(),
        fixture: None,
    })
}

fn parse(signed: &str, verified: &str, third_party: &str) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    // The fixtures keep the order of signed.lock, their tags since build 37.
    for line in signed.lines() {
        let (digest, file) = line.split_once("  ").ok_or("signed.lock row")?;
        let mut pins = verified
            .lines()
            .filter(|l| l.starts_with(&format!("{digest} {file} ")));
        let mut row = row(pins
            .next()
            .ok_or_else(|| format!("{file} without a signer pin"))?)?;
        if pins.next().is_some() {
            return Err(format!("{file} pinned twice"));
        }
        let fixture = VisualFixture::ALL
            .into_iter()
            .find(|f| f.package() == row.package && Some(f.stem()) == row.file.strip_suffix(".apk"))
            .ok_or_else(|| format!("{file} is not an SDK fixture"))?;
        row.fixture = Some(fixture);
        rows.push(row);
    }
    if verified.lines().count() != rows.len() {
        return Err("verified.lock pins an unsigned fixture".into());
    }
    for line in third_party.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let row = row(line)?;
        // The SDK fixtures' namespace is never admitted as a third party.
        if row.package.starts_with("dev.aether.") {
            return Err(format!("{} is reserved", row.package));
        }
        rows.push(row);
    }
    for (i, row) in rows.iter().enumerate() {
        if rows[..i]
            .iter()
            .any(|r| r.digest == row.digest || r.package == row.package || r.file == row.file)
        {
            return Err(format!("{} admitted twice", row.package));
        }
    }
    if VisualFixture::ALL
        .into_iter()
        .any(|f| rows.iter().filter(|r| r.fixture == Some(f)).count() != 1)
    {
        return Err("an SDK fixture is missing".into());
    }
    if rows.len() > LIMIT {
        return Err(format!("more than {LIMIT} admitted apps"));
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "7c5443c22d6d62c67dfe80df33ea9161ff0fa440f92590bcb45d7008b57613ed \
        org.fossify.math.apk affdb124d3f4720c2f98dbca9eacba0514fba4306e20a2786c861c3c0d6ff292 \
        org.fossify.math 10 org.fossify.math.activities.SplashActivity.Green";

    #[test]
    fn fixtures_keep_their_tags_and_lead_the_registry() {
        let fixtures: Vec<_> = AdmittedApp::all().take(5).collect();
        let tags: Vec<_> = fixtures.iter().map(|a| a.tag()).collect();
        assert_eq!(tags, [2, 3, 4, 5, 6]);
        for fixture in VisualFixture::ALL {
            let app = fixture.app();
            assert_eq!(AdmittedApp::from_digest(app.digest()), Some(app));
            assert_eq!(app.package(), fixture.package());
            assert_eq!(app.stem(), fixture.stem());
            assert_eq!(app.version(), 1);
            assert!(app.launcher().starts_with("dev.aether.visualprobes."));
        }
        assert!(AdmittedApp::from_digest("").is_none());
    }

    #[test]
    fn a_reviewed_row_admits_a_third_party_app_after_the_fixtures() {
        let rows = parse(SIGNED, VERIFIED, &format!("# reviewed\n\n{APP}\n")).unwrap();
        let app = &rows[5];
        assert_eq!(rows.len(), 6);
        assert_eq!(app.package, "org.fossify.math");
        assert_eq!(app.version, 10);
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
            APP.replace(".Green", ".Green extra"),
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
