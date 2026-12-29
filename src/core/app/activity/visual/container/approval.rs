//! Preview and store requests must agree with the identity rechecked at publication.
use super::*;

impl Received {
    pub(super) fn read(path: &Path) -> io::Result<Self> {
        let (bytes, others) = splits::read(path)?;
        let inventory = package::inspect(&bytes).map_err(io::Error::other)?;
        if let Some(name) = &inventory.manifest.split {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                format!("este arquivo é só uma parte do app ({name}). Instale a pasta com todos os APKs"),
            ));
        }
        let signature = package::signature::verify_for_storage(&bytes).map_err(io::Error::other)?;
        let signers = signature.as_ref().map_or(&[][..], |s| &s.signers);
        let others = (others.into_iter())
            .map(|bytes| {
                let digest = sha256_hex(&bytes);
                (bytes, digest)
            })
            .collect();
        let splits = splits::authenticate(&inventory.manifest, signers, others)?;
        Ok(Self { bytes, inventory, signature, splits })
    }

    pub(super) fn digest(&self) -> String {
        let splits = self.splits.iter().map(|part| (part.split.name.as_str(), part.split.digest.as_str()));
        set_digest(&self.inventory.sha256, splits)
    }

    /// Only an installation asks for this: an app installed before the rule
    /// still opens.
    pub(super) fn complete(&self) -> io::Result<()> {
        let manifests = (self.splits.iter())
            .map(|part| package::outline(&part.bytes, &part.split.digest).map(|apk| apk.manifest))
            .collect::<Result<Vec<_>, _>>()
            .map_err(io::Error::other)?;
        splits::complete(&self.inventory.manifest, &manifests)
    }
}

pub fn preview_install(path: &Path) -> io::Result<InstallPreview> {
    let received = Received::read(path)?;
    let digest = received.digest();
    let missing = received.complete().err();
    let Received { bytes, inventory, signature, splits } = received;
    let (label, icon) = package::launcher_metadata(&bytes)
        .map(|(label, icon)| (label, icon.ok()))
        .unwrap_or_default();
    let permissions = inventory.manifest.declared_permission_names();
    let (registered, mut incompatibilities) = match signature.clone() {
        None => (
            false,
            vec!["somente assinatura v1: fica guardado, sem abrir".to_owned()],
        ),
        Some(signature) => match admission_check::verified_profile(&bytes, signature) {
            Ok(report) => (report.registered, report.incompatibilities),
            Err((_, reason)) => (false, vec![reason]),
        },
    };
    incompatibilities.extend(missing.map(|e| e.to_string()));
    let existing = existing_for_preview(&inventory, signature.as_ref());
    Ok(InstallPreview {
        digest,
        splits: splits.into_iter().map(|part| part.split.name).collect(),
        inventory,
        label,
        icon,
        signature,
        permissions,
        registered,
        incompatibilities,
        existing,
    })
}

fn existing_for_preview(
    inventory: &package::Inventory,
    signature: Option<&package::signature::VerifiedSignature>,
) -> Option<ExistingInstall> {
    let name = inventory.manifest.package.as_str();
    let dir = located(name).ok()?;
    let saved = receipt(&dir, name).ok()?;
    let details = saved.details?;
    let same_signer =
        signature.is_some_and(|new| new.who().may_update(installed_signers(&details)));
    let new_code = inventory.manifest.version_code.unwrap_or_default();
    Some(ExistingInstall {
        version_name: details.version_name,
        version_code: details.version_code as u64,
        same_signer,
        downgrade: new_code < details.version_code,
        installer: details
            .install_source
            .and_then(|s| s.installing.or(s.update_owner)),
    })
}

/// Checks Android 15 `UPDATE_PACKAGES_WITHOUT_USER_ACTION` container invariants
/// (already installed, same installer or update owner, compatible signature, no
/// downgrade) and executes an in-place update when all hold. First installs
/// always return `NeedsUserAction`.
pub(in super::super) fn silent_update_from_store(
    apk_path: &Path,
    installer_package: &str,
    package_source: i32,
) -> io::Result<crate::android::activity::authority::SilentUpdateOutcome> {
    use crate::android::activity::authority::SilentUpdateOutcome;
    let received = Received::read(apk_path)?;
    let name = received.inventory.manifest.package.as_str();
    let Ok(dir) = located(name) else {
        // First installation is never silent.
        return Ok(SilentUpdateOutcome::NeedsUserAction);
    };
    let (saved, version) = versioned_receipt(&dir, name)?;
    let Some(old) = &saved.details else {
        return Ok(SilentUpdateOutcome::NeedsUserAction);
    };
    let same_owner = old.install_source.as_ref().is_some_and(|src| {
        src.update_owner.as_deref() == Some(installer_package)
            || src.installing.as_deref() == Some(installer_package)
    });
    if !same_owner {
        return Ok(SilentUpdateOutcome::NeedsUserAction);
    }
    let Some(sig) = &received.signature else {
        return Ok(SilentUpdateOutcome::Incompatible(
            "APK sem assinatura v2/v3 verificada".into(),
        ));
    };
    if !sig.who().may_update(installed_signers(old)) {
        return Ok(SilentUpdateOutcome::Incompatible(
            "Assinatura incompatível com a versão instalada".into(),
        ));
    }
    let new_code = received.inventory.manifest.version_code.unwrap_or_default();
    if new_code < old.version_code {
        return Ok(SilentUpdateOutcome::Incompatible(format!(
            "Downgrade recusado (instalado {}, recebido {new_code})",
            old.version_code
        )));
    }
    let package = name.to_owned();
    let source = ManifestInstallSource {
        initiating: Some(installer_package.to_owned()),
        originating: None,
        installing: Some(installer_package.to_owned()),
        update_owner: Some(installer_package.to_owned()),
        package_source: package_source.clamp(0, 5),
    };
    if !install_received(
        received,
        InstallOptions {
            confirmed: None,
            allow_update: true,
            install_source: Some(source),
        },
        Some(SilentTarget { dir, saved, version }),
    )? {
        return Ok(SilentUpdateOutcome::NeedsUserAction);
    }
    Ok(SilentUpdateOutcome::Updated { package })
}
