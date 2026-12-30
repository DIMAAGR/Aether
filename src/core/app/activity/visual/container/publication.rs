//! Prepare APK generations and receipts. Only transaction owns the atomic rename and its recovery.
use super::*;

/// What an installation stores.
#[derive(Clone, Copy)]
pub(super) struct Apks<'a> {
    pub(super) inventory: &'a package::Inventory,
    pub(super) bytes: &'a [u8],
    pub(super) splits: &'a [SplitApk<Vec<u8>>],
}

/// Both installation and launch compare the exact sequence. Only publication
/// needs an owned copy of the names and digests in the receipt.
pub(super) fn matches_set<'a>(
    saved: &'a Manifest,
    digest: &str,
    parts: impl ExactSizeIterator<Item = (&'a String, &'a String)>,
) -> bool {
    let expected = saved.splits();
    saved.sha256 == digest
        && expected.len() == parts.len()
        && expected.iter().map(|(name, hash)| (name, hash)).eq(parts)
}

impl Apks<'_> {
    /// Whether these are the APKs that the record lists.
    fn are(&self, saved: &Manifest) -> bool {
        let parts = self.splits.iter().map(|p| (&p.split.name, &p.split.digest));
        matches_set(saved, &self.inventory.sha256, parts)
    }

    fn listed(&self) -> Vec<(String, String)> {
        (self.splits.iter())
            .map(|part| (part.split.name.clone(), part.split.digest.clone()))
            .collect()
    }

    fn abis(&self) -> Vec<String> {
        // Inventory already returns sorted, distinct names. A configuration
        // ABI can recur in many splits, so borrow it until the union is known.
        let mut abis = self.inventory.abis();
        if !self.splits.is_empty() {
            for part in self.splits {
                abis.extend(part.abis.iter().map(String::as_str));
            }
            abis.sort_unstable();
            abis.dedup();
        }
        abis.into_iter().map(str::to_owned).collect()
    }

    fn publish(&self, folder: &File, replace: bool) -> io::Result<()> {
        files::publish(folder, b"base.apk", self.bytes, replace)?;
        for part in self.splits {
            files::publish(folder, part.split.file().as_bytes(), &part.bytes, replace)?;
        }
        Ok(())
    }

    /// The caller owns the installation history. Package fields and split
    /// order always come from the same inventory that supplied the bytes.
    fn record(
        &self,
        base: &str,
        instance: String,
        generation: u32,
        installed_at: u64,
        (signers, lineage): (Vec<String>, Lineage),
        install_source: Option<ManifestInstallSource>,
    ) -> io::Result<String> {
        let manifest = &self.inventory.manifest;
        let details = Details {
            instance,
            generation,
            version_code: manifest.version_code.unwrap_or_default(),
            version_name: manifest.version_name.clone(),
            signers,
            lineage,
            abis: self.abis(),
            installed_at,
            install_source,
            splits: self.listed(),
        };
        Manifest::installed(&manifest.package, base, &self.inventory.sha256, details)
            .map(|(_, record)| record)
            .map_err(|e| io::Error::new(ErrorKind::InvalidInput, e))
    }
}

/// Makes the next preparation build `runtime` again, around the data. Where
/// the data is inside it, from before AET-076, there is nothing to build from.
fn forget_runtime(container: &File) -> io::Result<()> {
    use crate::core::contracts::profile_storage::{REPORT, REQUEST_NAME};
    let absent = |e: &io::Error| e.kind() == ErrorKind::NotFound;
    let runtime = match files::open_directory(container, b"runtime") {
        Err(e) if absent(&e) => return Ok(()),
        other => other?,
    };
    // The exclusive installation lock excludes consumers before manifest
    // publication. Even legacy layouts can hold an old diagnostic. Keep the
    // stable lock inode and leave their only launcher record intact.
    let split = match files::open_directory(container, b"data")
        .and_then(|data| files::open_directory(&data, b"volume"))
    {
        Err(e) if absent(&e) => false,
        Ok(_) => true,
        Err(error) => return Err(error),
    };
    let mut changed = false;
    let launcher = split.then_some(b"launcher-v1".as_slice());
    for name in [REQUEST_NAME.to_bytes(), REPORT].into_iter().chain(launcher) {
        match files::remove(&runtime, name) {
            Err(e) if absent(&e) => continue,
            other => other?,
        }
        changed = true;
    }
    if changed {
        runtime.sync_all()?;
    }
    Ok(())
}

/// Only the store path carries this precondition. Explicit installs may
/// name an installer too, but may also create a new installation.
pub(super) struct SilentTarget {
    pub(super) dir: File,
    pub(super) saved: Manifest,
    pub(super) version: Metadata,
}

fn validate_publication(parent: &File, apks: Apks<'_>) -> io::Result<()> {
    let name = apks.inventory.manifest.package.as_str();
    if !package_name(name) || name.len() > 230 || apks.inventory.sha256 != sha256_hex(apks.bytes) {
        return Err(ErrorKind::InvalidInput.into());
    }
    recover(parent);
    Ok(())
}

/// A missing or changed installation needs user action (false). Neither
/// case may enter the ordinary first-install branch, even for identical APKs.
pub(super) fn publish_silent(
    parent: &File,
    target: SilentTarget,
    apks: Apks<'_>,
    identity: (Vec<String>, Lineage),
    new_source: Option<ManifestInstallSource>,
) -> io::Result<bool> {
    validate_publication(parent, apks)?;
    let name = apks.inventory.manifest.package.as_str();
    // Choose the lock once. A shared holder can only acknowledge an unchanged
    // set, and only after the live installation still matches the decision.
    let same = apks.are(&target.saved);
    let dir = if same {
        Held::shared(target.dir)
    } else {
        Held::exclusive(target.dir)
    }
    .map_err(busy)?;
    let current = match locate(parent, name) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        other => other?,
    };
    if !files::same_directory(&dir.0.metadata()?, &current.metadata()?) {
        return Ok(false);
    }
    let _volume = (!same)
        .then(|| environment::hold_app(&dir.0).map_err(busy))
        .transpose()?;
    // The version catches replacement even with identical fields. Comparing
    // the receipt binds owner, instance, generation and the complete APK set.
    let (saved, version) = versioned_receipt(&dir.0, name)?;
    if files::same_version(&target.version, &version).is_err() || saved != target.saved {
        return Ok(false);
    }
    if same {
        check_stored(&dir.0, &saved)?;
        remember(parent, name, &dir.0)?;
    } else {
        write_update(parent, &dir, apks, saved, identity, new_source)?;
    }
    Ok(true)
}

fn update_in_place(
    parent: &File,
    existing: File,
    apks: Apks<'_>,
    (signers, lineage): (Vec<String>, Lineage),
    new_source: Option<ManifestInstallSource>,
) -> io::Result<()> {
    let name = apks.inventory.manifest.package.as_str();
    let dir = Held::exclusive(existing).map_err(busy)?;
    let _volume = environment::hold_app(&dir.0).map_err(busy)?;
    let saved = receipt(&dir.0, name)?;
    if apks.are(&saved) {
        check_stored(&dir.0, &saved)?;
        return remember(parent, name, &dir.0);
    }
    write_update(parent, &dir, apks, saved, (signers, lineage), new_source)
}

/// Both updating callers retain exclusive container and volume guards
/// through publication and sync. Recheck compatibility on the locked receipt.
fn write_update(
    parent: &File,
    dir: &Held,
    apks: Apks<'_>,
    saved: Manifest,
    (signers, lineage): (Vec<String>, Lineage),
    new_source: Option<ManifestInstallSource>,
) -> io::Result<()> {
    let inventory = apks.inventory;
    let name = inventory.manifest.package.as_str();
    let old = saved.details.ok_or_else(|| {
        io::Error::new(
            ErrorKind::InvalidData,
            format!("{name}: container schema 1.0 sem signatários registrados não pode ser atualizado in-place"),
        )
    })?;
    let new = Signers {
        current: &signers,
        lineage: &lineage,
    };
    if !new.may_update(installed_signers(&old)) {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            format!("{name}: assinatura incompatível com a versão instalada; atualização recusada"),
        ));
    }
    let new_version = inventory.manifest.version_code.unwrap_or_default();
    if new_version < old.version_code {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            format!(
                "{name}: downgrade recusado (instalado {}, recebido {new_version})",
                old.version_code
            ),
        ));
    }
    let next_gen = old
        .generation
        .checked_add(1)
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "limite de gerações atingido"))?;
    let gen_dir_name = next_gen.to_string();
    let new_base = format!("package/{gen_dir_name}/base.apk");
    let pkg_dir = files::open_directory(&dir.0, b"package")?;
    match files::make_directory(&pkg_dir, gen_dir_name.as_bytes()) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(e),
        _ => {}
    }
    let gen_dir = files::open_directory(&pkg_dir, gen_dir_name.as_bytes())?;
    apks.publish(&gen_dir, true)?;
    let merged_source = match (new_source, old.install_source) {
        (Some(mut incoming), Some(previous)) => {
            if incoming.update_owner.is_none()
                && incoming.installing.is_some()
                && incoming.installing == previous.update_owner
            {
                incoming.update_owner = previous.update_owner;
            }
            Some(incoming)
        }
        (Some(incoming), None) => Some(incoming),
        (None, previous) => previous,
    };
    let record = apks.record(
        &new_base,
        old.instance,
        next_gen,
        old.installed_at,
        (signers, lineage),
        merged_source,
    )?;
    forget_runtime(&dir.0)?;
    files::publish(&dir.0, MANIFEST_NAME.as_bytes(), record.as_bytes(), true)?;
    check_stored(&dir.0, &receipt(&dir.0, name)?)?;
    dir.0.sync_all()?;
    remember(parent, name, &dir.0)?;
    parent.sync_all()
}

pub(super) fn publish_with_options(
    parent: &File,
    apks: Apks<'_>,
    (signers, lineage): (Vec<String>, Lineage),
    allow_update: bool,
    install_source: Option<ManifestInstallSource>,
    mut step: impl FnMut(Step) -> io::Result<()>,
) -> io::Result<()> {
    let name = apks.inventory.manifest.package.as_str();
    validate_publication(parent, apks)?;
    match locate(parent, name) {
        Ok(existing) => {
            let saved = receipt(&existing, name)?;
            if !apks.are(&saved) {
                if allow_update {
                    return update_in_place(
                        parent,
                        existing,
                        apks,
                        (signers, lineage),
                        install_source,
                    );
                }
                return Err(io::Error::new(
                    ErrorKind::AlreadyExists,
                    format!(
                        "{name} já está instalado com outro APK. Use `aether install --update` para atualização preservando os dados, ou `aether uninstall {name}` para remover"
                    ),
                ));
            }
            check_stored(&existing, &saved)?;
            return remember(parent, name, &existing);
        }
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    let installed_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_secs();
    let record = apks.record(
        FIRST_BASE,
        format!("{:032x}", random()?),
        1,
        installed_at,
        (signers, lineage),
        install_source,
    )?;
    let stage = format!("{INSTALLING}{:032x}", random()?);
    let pinned = transaction::install(parent, &stage, &folder(name), |dir| {
        step(Step::Reserved)?;
        files::make_directory(dir, b"package")?;
        let code = files::open_directory(dir, b"package")?;
        apks.publish(&code, false)?;
        step(Step::Apk)?;
        files::publish(
            dir,
            MANIFEST_NAME.as_bytes(),
            record.as_bytes(),
            false,
        )?;
        step(Step::Manifest)?;
        // What becomes visible is what a session will read.
        check_stored(dir, &receipt(dir, name)?)?;
        dir.sync_all()?;
        step(Step::Checked)
    })?;
    remember(parent, name, &pinned.0)?;
    parent.sync_all()?;
    step(Step::Published)
}
