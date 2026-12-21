//! One application and user per leased volume. The private preference
//! lives outside Android's data tree, with no path supplied by the app.
use super::{AdmittedApp, package_cache, private_files, verify_owner, visual_request, volume};
use crate::android::{
    activity::{authority::AppLanguages, configuration::Configuration},
    package::locale_config,
};
use std::{fs::File, io, os::unix::fs::FileExt, path::Path};

const PREFERENCE: &[u8] = b"quickcore-locale";

pub(super) fn prepare(
    lease: &volume::Lease,
    store: &Path,
    owner: [u8; 16],
    app: AdmittedApp,
    resource: i32,
) -> io::Result<Option<AppLanguages>> {
    if resource == 0 {
        return Ok(None);
    }
    let binding = lease.binding;
    let path = store.to_owned();
    let checked = move || {
        let root = binding.checked(&path)?;
        verify_owner(&path, &root, &owner)?;
        Ok::<_, io::Error>(root)
    };
    let selected = read(&checked()?, app)?;
    let directory = checked.clone();
    Ok(Some(AppLanguages {
        selected,
        choices: Box::new(move || {
            // No retained APK buffer or extra descriptor between requests.
            // verified_code binds the admitted digest and bounds the size.
            let (file, version) = visual_request::verified_code(&directory()?, app)?;
            let mut bytes = vec![0; version.len() as usize];
            file.read_exact_at(&mut bytes, 0)?;
            package_cache::same_version(&version, &file.metadata()?)?;
            let mut choices = locale_config::languages(&bytes, resource)?;
            choices.retain(|tag| supported(tag));
            Ok(choices)
        }),
        save: Box::new(move |tag| save(&checked()?, app, tag)),
    }))
}

// The picker must not offer a tag the next launch cannot bind.
fn supported(tag: &str) -> bool {
    !tag.is_empty()
        && !tag.contains(',')
        && Configuration::default()
            .apply_locales(Some(tag), false)
            .is_ok()
}

fn read(root: &File, app: AdmittedApp) -> io::Result<Option<String>> {
    // SHA-256 hex followed by a canonical language[-region], or just
    // the digest for an explicit reset to the inherited configuration.
    let record = match private_files::read_object(root, PREFERENCE, app.digest().len() + 5) {
        Ok((bytes, _)) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let tag = record
        .strip_prefix(app.digest().as_bytes())
        .ok_or(io::ErrorKind::PermissionDenied)?;
    if tag.is_empty() {
        return Ok(None);
    }
    let tag = std::str::from_utf8(tag).map_err(|_| io::ErrorKind::InvalidData)?;
    if !supported(tag) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(Some(tag.to_owned()))
}

fn save(root: &File, app: AdmittedApp, tag: &str) -> io::Result<()> {
    if !tag.is_empty() && !supported(tag) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let record = format!("{}{tag}", app.digest());
    private_files::publish(root, PREFERENCE, record.as_bytes(), true).map(drop)
}

// LocaleOverlayHelper places the override before the system languages.
pub(super) fn overlay(selected: &str, base: &str) -> String {
    let mut result = selected.to_owned();
    let base = base.trim_end_matches(',');
    if base.is_empty() {
        return result;
    }
    for tag in base.split(',') {
        // Preserve malformed inner entries so Configuration rejects them.
        if tag != selected {
            result.push(',');
            result.push_str(tag);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platforms::process;
    use std::{fs, os::unix::fs::DirBuilderExt};

    #[test]
    fn overlay_preserves_inherited_order_and_avoids_duplicates() {
        assert_eq!(overlay("pt-BR", "en-US,pt-BR,fr,"), "pt-BR,en-US,fr");
        assert_eq!(overlay("en-US", "en-US"), "en-US");
        assert_eq!(overlay("ar", ""), "ar");
        assert_eq!(overlay("ar", "en,,fr"), "ar,en,,fr");
    }

    #[test]
    fn selection_is_private_revocable_and_applies_on_next_bind() -> io::Result<()> {
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let path = std::env::temp_dir().join(format!("languages-{:032x}", u128::from_ne_bytes(id)));
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        let result = (|| {
            let lease = volume::Lease::acquire(&File::open(&path)?, true)?;
            let root = path.join("volume");
            private_files::publish(&lease.root, b"identity", &id, false)?;
            let mut apps = AdmittedApp::all();
            let app = apps.next().unwrap();
            let open = || prepare(&lease, &root, id, app, 1).map(Option::unwrap);
            assert!(prepare(&lease, &root, id, app, 0)?.is_none());
            let picker = open()?;
            assert_eq!(picker.selected, None);
            assert!((picker.choices)().is_err()); // APK required only at click.
            (picker.save)("pt-BR")?;
            assert!((picker.save)("pt-BR,en").is_err());
            assert!((picker.save)("ar-EG-bad").is_err());
            assert_eq!(open()?.selected.as_deref(), Some("pt-BR"));
            assert!(read(&lease.root, apps.next().unwrap()).is_err());
            (picker.save)("")?;
            assert_eq!(open()?.selected, None);
            let mut replacement = id;
            replacement[0] ^= 1;
            private_files::publish(&lease.root, b"identity", &replacement, true)?;
            assert!((picker.save)("fr").is_err());
            assert!(open().is_err());
            assert_eq!(read(&lease.root, app)?, None);
            Ok(())
        })();
        fs::remove_dir_all(path)?;
        result
    }
}
