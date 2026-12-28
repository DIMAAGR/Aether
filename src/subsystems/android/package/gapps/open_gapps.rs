//! The layout of Open GApps: `g.prop` says what the package is, and each
//! component is `<group>/<name>.tar.lz`, whose files are all below `<name>/`.

use super::{Component, ErrorKind, GappsError};
use crate::shared::codecs::zip::ZipFile;
use std::io;

const GROUPS: [&str; 3] = ["Core", "GApps", "Optional"];
const COMPONENT: &str = ".tar.lz";
const MAX_COMPONENTS: usize = 1024;
const MAX_PROPERTIES: u64 = 4096;

/// What the package says of itself. Nothing here is proven by it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Properties {
    pub arch: String,
    pub sdk: u32,
    /// The Android version, for example `11.0`.
    pub platform: String,
    /// Which selection of apps: `pico`, `stock`, `super`.
    pub variant: String,
    /// The day of the build, as `20220215`.
    pub version: String,
}

pub(super) fn recognize(zip: &ZipFile) -> io::Result<Option<Properties>> {
    if zip.find("installer.sh").is_none() {
        return Ok(None);
    }
    match zip.find("g.prop") {
        Some(entry) if entry.size <= MAX_PROPERTIES => Ok(parse(&zip.read(entry, MAX_PROPERTIES)?)),
        _ => Ok(None),
    }
}

fn parse(bytes: &[u8]) -> Option<Properties> {
    let text = std::str::from_utf8(bytes).ok()?;
    let value = |key: &str| {
        let mut found =
            (text.lines()).filter_map(|line| line.trim_end().strip_prefix(key)?.strip_prefix('='));
        let value = found.next()?;
        let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-');
        let usable = !value.is_empty() && value.len() <= 32 && value.bytes().all(plain);
        (usable && found.next().is_none()).then(|| value.to_owned())
    };
    if value("ro.addon.type")? != "gapps" {
        return None;
    }
    Some(Properties {
        arch: value("ro.addon.arch")?,
        sdk: value("ro.addon.sdk")?.parse().ok()?,
        platform: value("ro.addon.platform")?,
        variant: value("ro.addon.open_type")?,
        version: value("ro.addon.open_version")?,
    })
}

/// The components, and the names of everything else.
pub(super) fn components(zip: &ZipFile) -> Result<(Vec<Component>, Vec<String>), GappsError> {
    let (mut components, mut outside) = (Vec::new(), Vec::new());
    for entry in zip.entries().iter().filter(|e| !e.name.ends_with('/')) {
        let grouped = (entry.name.split_once('/')).filter(|(group, _)| GROUPS.contains(group));
        let Some((group, file)) = grouped else {
            outside.push(entry.name.clone());
            continue;
        };
        let name = file.strip_suffix(COMPONENT).unwrap_or_default();
        if name.is_empty() || name.contains('/') {
            // The other compressions of its build script: xz and none.
            return Err(GappsError::new(
                ErrorKind::Unsupported,
                format!("`{}` não é um componente `.tar.lz`", entry.name),
            ));
        }
        components.push(Component {
            name: name.to_owned(),
            group: group.to_owned(),
            compressed: entry.compressed_size,
            entry: entry.name.clone(),
        });
    }
    if components.is_empty() {
        return Err(GappsError::new(
            ErrorKind::Corrupt,
            "o pacote Open GApps não tem componentes",
        ));
    }
    if components.len() > MAX_COMPONENTS {
        return Err(GappsError::new(
            ErrorKind::Limit,
            format!("{} componentes; máximo {MAX_COMPONENTS}", components.len()),
        ));
    }
    Ok((components, outside))
}
