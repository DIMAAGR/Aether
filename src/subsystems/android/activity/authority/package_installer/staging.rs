use super::*;

/// Validates a split APK name inside a session staging directory.
/// Rejects path traversal, slashes, hidden names, control characters and long names.
pub(in super::super) fn validate_split_name(name: &str) -> Result<(), Refusal> {
    // Without a slash, dots inside a name lead nowhere.
    let ok = !name.is_empty()
        && name.len() <= 255
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    if ok {
        Ok(())
    } else {
        Err(Refusal::Exception(
            EX_ILLEGAL_ARGUMENT,
            format!("Invalid APK split name: {name:?}"),
        ))
    }
}

pub(super) fn is_zip_archive(file: &File) -> io::Result<bool> {
    let mut magic = [0u8; 4];
    Ok(file.read_at(&mut magic, 0)? == 4 && &magic == b"PK\x03\x04")
}

/// Validates a multi-split APK set staged in a session:
/// - Every entry must parse as a valid APK with a verified v2/v3 signature;
/// - Exactly one entry must be the base APK (no `split` attribute) and every
///   other entry must declare a distinct non-empty `split` name;
/// - All APKs must share the exact same `package`, `versionCode`, and signer set.
///
/// Returns the digest of the set, which an installation then shows.
pub(super) fn validate_split_set(
    staging: &Path,
    names: &[(String, u64)],
) -> Result<String, String> {
    let mut base = String::new();
    let mut splits = std::collections::BTreeMap::new();
    let mut base_count = 0usize;
    let mut expected_pkg: Option<String> = None;
    let mut expected_code: Option<i64> = None;
    let mut expected_signers: Option<Vec<String>> = None;

    for (name, _) in names {
        let bytes = std::fs::read(staging.join(name))
            .map_err(|e| format!("Failed to read staged APK {name}: {e}"))?;
        let inventory = crate::android::package::inspect(&bytes)
            .map_err(|e| format!("Invalid APK {name}: {e}"))?;
        let sig_signers = split_signers(&bytes, &inventory.sha256, name)?;
        let m = &inventory.manifest;
        match &m.split {
            None => {
                base_count += 1;
                base = inventory.sha256;
            }
            Some(split) if !split.is_empty() => {
                if splits.insert(split.clone(), inventory.sha256).is_some() {
                    return Err(format!("Duplicate split name {split:?} in session"));
                }
            }
            Some(_) => return Err(format!("Empty split name in {name}")),
        }
        match &expected_pkg {
            None => expected_pkg = Some(m.package.clone()),
            Some(pkg) if pkg != &m.package => {
                return Err(format!(
                    "Split package mismatch: expected {pkg}, got {} in {name}",
                    m.package
                ));
            }
            _ => {}
        }
        match expected_code {
            None => expected_code = m.version_code,
            Some(code) if m.version_code != Some(code) => {
                return Err(format!(
                    "Split versionCode mismatch in {name}: expected {code}, got {:?}",
                    m.version_code
                ));
            }
            _ => {}
        }
        match &expected_signers {
            None => expected_signers = Some(sig_signers),
            Some(signers) if signers != &sig_signers => {
                return Err(format!("Split signature mismatch in {name}"));
            }
            _ => {}
        }
    }
    if base_count != 1 {
        return Err(format!(
            "Split APK session requires exactly one base APK, found {base_count}"
        ));
    }
    let splits = splits
        .iter()
        .map(|(name, digest)| (name.as_str(), digest.as_str()));
    Ok(crate::android::admission::set_digest(&base, splits))
}

/// `digest` is of these same bytes, from the inspection that just read them.
#[cfg(feature = "keystore")]
fn split_signers(bytes: &[u8], digest: &str, name: &str) -> Result<Vec<String>, String> {
    let sig = crate::android::package::signature::verify_for_storage_with_digest(bytes, digest)
        .map_err(|e| format!("Invalid signature in {name}: {e}"))?
        .ok_or_else(|| format!("Split APK {name} requires a v2/v3 signature"))?;
    Ok(sig.signers)
}

#[cfg(not(feature = "keystore"))]
fn split_signers(_bytes: &[u8], _digest: &str, name: &str) -> Result<Vec<String>, String> {
    Err(format!(
        "Split APK {name} signature verification requires the keystore feature"
    ))
}

pub(in super::super) fn write_source_metadata(
    staging: &Path,
    installer: &str,
    package_source: i32,
) -> io::Result<()> {
    let source = package_source.clamp(0, 5);
    let escaped = installer.replace('\\', "\\\\").replace('"', "\\\"");
    let body = format!(r#"{{"installer":"{escaped}","package_source":{source}}}"#);
    let path = staging.join(SOURCE_METADATA_FILE);
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o400)
        .open(path)?;
    std::io::Write::write_all(&mut file, body.as_bytes())
}
