//! Inventory, verification and admission reads. A directory listing cannot authorize a launch.
use super::*;

/// Installation checks the base first. Drop its descriptor before checking
/// splits so the number of live files stays bounded even for large sets.
pub(super) fn check_stored(dir: &File, manifest: &Manifest) -> io::Result<()> {
    let (place, file) = apk_parent(dir, manifest)?;
    drop(stream_base(&place, file, manifest)?);
    verify_splits(&place, manifest)
}

/// Opening retains the verified maps in receipt order. Verification alone
/// consumes them individually and stops on the first error.
pub(super) fn others<'a>(
    place: &'a File,
    manifest: &'a Manifest,
) -> impl Iterator<Item = io::Result<(ReadOnlyMap, String)>> + 'a {
    manifest.splits().iter().map(move |(name, sha256)| {
        let file = crate::android::admission::split_file(name);
        map_apk(place, &file, sha256, Some(name))
    })
}

fn verify_splits(place: &File, manifest: &Manifest) -> io::Result<()> {
    others(place, manifest).try_for_each(|result| result.map(drop))
}

/// The splits of an admitted app, in the order of `AdmittedApp::splits`.
pub(in super::super) fn admitted_splits(app: AdmittedApp) -> io::Result<Vec<ReadOnlyMap>> {
    read_admitted(app, |dir, saved| {
        if saved.splits().is_empty() {
            return Ok(Vec::new());
        }
        let (place, _) = apk_parent(dir, saved)?;
        others(&place, saved)
            .map(|result| result.map(|(map, _)| map))
            .collect()
    })
}

/// Verifies the stored APK digest of an admitted app via streaming 64 KiB
/// SHA-256 without allocating a `Vec<u8>`.
pub(in super::super) fn verify_admitted(app: AdmittedApp) -> io::Result<()> {
    read_admitted(app, |dir, manifest| {
        // Preserve the launch diagnostic order when both a split and the
        // base are invalid. Installation checks in the opposite order.
        let (place, file) = apk_parent(dir, manifest)?;
        verify_splits(&place, manifest)?;
        stream_base(&place, file, manifest).map(drop)
    })
}

/// Validate names, order and digests against the exact receipt used by
/// this reader. The directory by itself never authorizes a later read.
fn read_admitted<T>(
    app: AdmittedApp,
    read: impl FnOnce(&File, &Manifest) -> io::Result<T>,
) -> io::Result<T> {
    with_receipt(app.package(), |dir, manifest| {
        validate_admitted(manifest, app)?;
        read(dir, manifest)
    })
    .map(|(_, value)| value)
}

pub(in super::super) fn admitted_bytes(app: AdmittedApp) -> io::Result<Vec<u8>> {
    read_admitted(app, base)
}

pub fn list_containers() -> io::Result<Vec<String>> {
    Ok(container_states()?
        .into_iter()
        .filter_map(|(name, state)| (state == Installation::Container).then_some(name))
        .collect())
}

fn candidate_name(entry: Vec<u8>, directory: bool) -> Option<String> {
    let mut file = String::from_utf8(entry).ok()?;
    let name = file.strip_suffix(if directory { ".aet" } else { ".place" })?;
    if !package_name(name) {
        return None;
    }
    file.truncate(name.len());
    Some(file)
}

fn candidates(entries: Vec<(Vec<u8>, bool)>) -> Vec<(String, bool)> {
    let mut candidates: Vec<_> = entries
        .into_iter()
        .filter_map(|(file, dir)| candidate_name(file, dir).map(|name| (name, dir)))
        .collect();
    // Equal package names sort with the directory first. Keep that entry
    // even when the relocation index was enumerated before the directory.
    candidates.sort_unstable_by(|(a, dir_a), (b, dir_b)| a.cmp(b).then_with(|| dir_b.cmp(dir_a)));
    candidates.dedup_by(|a, b| a.0 == b.0);
    candidates
}

/// Only stale or malformed metadata is local to a candidate. Permissions
/// and other filesystem errors must reach both listing and observation.
fn candidate_metadata<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::InvalidData) => Ok(None),
        other => other.map(Some),
    }
}

fn candidate_directory(
    parent: &File,
    mut name: String,
    canonical: bool,
) -> io::Result<Option<(String, File)>> {
    if canonical {
        // Restore the original suffix in the same buffer for openat.
        let len = name.len();
        name.push_str(".aet");
        let dir = files::open_directory(parent, name.as_bytes())?;
        name.truncate(len);
        return Ok(Some((name, dir)));
    }
    // locate checks the canonical path before following the relocation index.
    Ok(candidate_metadata(locate(parent, &name))?.map(|dir| (name, dir)))
}

/// Install the watch *before* taking each snapshot. A package published
/// after enumeration, or a receipt replaced after reading, must leave a
/// signal for the next comparison. Keep the exact descriptors registered.
pub(in super::super) fn installed_now(
    mut follow: impl FnMut(&File) -> io::Result<()>,
) -> io::Result<(std::collections::BTreeMap<String, String>, Vec<File>)> {
    use std::collections::BTreeMap;
    let parent = root(&home()?, false)?;
    follow(&parent)?;
    let candidates = candidates(files::entries(&parent)?);
    let mut apps = BTreeMap::new();
    let mut folders = Vec::with_capacity(candidates.len() + 1);
    for (name, canonical) in candidates {
        let Some((name, dir)) = candidate_directory(&parent, name, canonical)? else {
            continue;
        };
        follow(&dir)?;
        if let Some(saved) = candidate_metadata(receipt(&dir, &name))? {
            let splits = saved.splits().iter().map(|(n, d)| (n.as_str(), d.as_str()));
            apps.insert(name, set_digest(&saved.sha256, splits));
        }
        // Installing a receipt inside an existing folder need not
        // touch the parent. Keep watching even an incomplete folder.
        folders.push(dir);
    }
    folders.push(parent);
    Ok((apps, folders))
}

/// Read receipts only. A missing or malformed receipt is local to that
/// directory. Permissions and other filesystem errors still reach the caller.
pub fn container_states() -> io::Result<Vec<(String, Installation)>> {
    let parent = match root(&home()?, false) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        other => other?,
    };
    let candidates = candidates(files::entries(&parent)?);
    let mut names = Vec::with_capacity(candidates.len());
    for (name, canonical) in candidates {
        let Some((name, dir)) = candidate_directory(&parent, name, canonical)? else {
            continue;
        };
        let state = if candidate_metadata(receipt(&dir, &name))?.is_some() {
            Installation::Container
        } else {
            Installation::Incomplete
        };
        names.push((name, state));
    }
    Ok(names)
}
