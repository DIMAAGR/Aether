//! The catalog is immutable and ordered. The process-local session is
//! bound separately and must never acquire a catalog position.
use super::*;

pub(super) fn registry() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| parse(SIGNED, VERIFIED, THIRD_PARTY).expect("admitted visual apps"))
}

/// A positive decimal without sign or leading zero.
fn decimal<T: std::str::FromStr + Default + PartialOrd>(value: &str) -> Option<T> {
    let plain = !value.starts_with('0') && value.bytes().all(|b| b.is_ascii_digit());
    value
        .parse::<T>()
        .ok()
        .filter(|v| plain && *v > T::default())
}

/// A fixture row has six columns and targets the platform; a third-party
/// row adds its reviewed targetSdkVersion as the seventh.
fn row(line: &str, third_party: bool) -> Result<Row, String> {
    let parts: Vec<_> = line.split(' ').collect();
    let (digest, file, signer, package, version, launcher, target) = match (third_party, &parts[..])
    {
        (false, &[d, f, s, p, v, l]) => (d, f, s, p, v, l, None),
        (true, &[d, f, s, p, v, l, t]) => (d, f, s, p, v, l, Some(t)),
        _ => return Err(format!("row with {} columns: {line}", parts.len())),
    };
    let version = decimal::<i64>(version).ok_or_else(|| format!("versionCode {version}"))?;
    let target_sdk = match target {
        None => FIXTURE_TARGET_SDK,
        Some(t) => decimal::<u16>(t)
            .filter(|v| *v <= MAX_TARGET_SDK)
            .ok_or_else(|| format!("targetSdkVersion {t}"))?,
    };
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
        target_sdk,
        fixture: None,
        declared_processes: Vec::new(),
        splits: Vec::new(),
    })
}

pub(super) fn parse(signed: &str, verified: &str, third_party: &str) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    // The fixtures keep the order of signed.lock, their tags since build 37.
    for line in signed.lines() {
        let (digest, file) = line.split_once("  ").ok_or("signed.lock row")?;
        let prefix = format!("{digest} {file} ");
        let mut pins = verified.lines().filter(|line| line.starts_with(&prefix));
        let mut row = row(
            pins.next()
                .ok_or_else(|| format!("{file} without a signer pin"))?,
            false,
        )?;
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
        let row = row(line, true)?;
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
