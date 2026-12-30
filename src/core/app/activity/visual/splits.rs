//! The other APKs of an app that comes in several (ADR 119). Each one passes
//! the same checks as the base, on installation and on every opening, and must
//! say that it is part of that app.
use super::*;
use crate::android::admission::{Split, split_name};
use crate::android::package::{self, NativeLibrary};
use crate::core::app::admission_check;
use crate::core::constants::android::apk::ARM64_ABI;
use crate::subsystems::environment::MAX_SPLITS;
use std::io::ErrorKind;

fn refused(reason: impl Into<String>) -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, reason.into())
}

/// Another APK of the app, from the installer or from its container.
pub(super) struct SplitApk<T> {
    pub(super) split: Split,
    pub(super) bytes: T,
    /// Read from `bytes` when they were authenticated.
    pub(super) manifest: package::Manifest,
    pub(super) abis: Vec<String>,
}

/// Checks the APKs that go with `base`, whose signature is `signers`, and
/// returns them by name.
pub(super) fn authenticate<T: std::ops::Deref<Target = [u8]>>(
    base: &package::Manifest,
    signers: &[String],
    parts: Vec<(T, String)>,
) -> io::Result<Vec<SplitApk<T>>> {
    if parts.is_empty() {
        return Ok(Vec::new());
    }
    if parts.len() > MAX_SPLITS {
        return Err(refused("o app tem APKs demais"));
    }
    if base.isolates_splits() {
        return Err(refused(
            "o app pede splits isolados (isolatedSplits), ainda sem suporte",
        ));
    }
    let mut found: Vec<SplitApk<T>> = Vec::with_capacity(parts.len());
    for (bytes, digest) in parts {
        let (apk, signature) = admission_check::split_profile(&bytes, &digest)?;
        let split = member(base, signers, &apk.manifest, &signature.signers)?;
        if (found.iter()).any(|other| other.split.name.eq_ignore_ascii_case(&split.name)) {
            return Err(refused(format!("o split {} veio duas vezes", split.name)));
        }
        found.push(SplitApk {
            split: Split { digest, ..split },
            bytes,
            manifest: apk.manifest,
            abis: apk.abis,
        });
    }
    found.sort_by(|a, b| a.split.name.cmp(&b.split.name));
    let mut abis = found.iter().flat_map(|part| &part.abis).peekable();
    if abis.peek().is_some() && !abis.any(|abi| abi == ARM64_ABI) {
        return Err(refused("os APKs do app não trazem código arm64-v8a"));
    }
    Ok(found)
}

/// What makes an APK part of an app, as r1 compares them
/// (`PackageInstallerSession.assertApkConsistentLocked`).
fn member(
    base: &package::Manifest,
    signers: &[String],
    apk: &package::Manifest,
    signed_by: &[String],
) -> io::Result<Split> {
    let name = (apk.split.as_deref())
        .filter(|name| split_name(name))
        .ok_or_else(|| refused("há mais de um APK base, ou um split sem nome válido"))?;
    if apk.package != base.package {
        return Err(refused(format!("o split {name} é de {}", apk.package)));
    }
    if apk.version_code != base.version_code {
        return Err(refused(format!("o split {name} é de outra versão do app")));
    }
    if signers.is_empty() || signed_by != signers {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            format!("o split {name} tem outra assinatura"),
        ));
    }
    if apk.has_components() {
        return Err(refused(format!(
            "o split {name} declara componentes, ainda sem suporte"
        )));
    }
    Ok(Split {
        name: name.to_owned(),
        digest: String::new(),
        revision: apk.revision(),
    })
}

/// `INSTALL_FAILED_MISSING_SPLIT`: an app that a store divides may not work
/// with part of its APKs.
pub(super) fn complete<'a>(
    base: &package::Manifest,
    splits: impl IntoIterator<Item = &'a package::Manifest>,
) -> io::Result<()> {
    // Authentication has already checked every supplied APK. Only a base
    // that requires splits needs the type lists for completeness diagnostics.
    if !base.needs_splits() {
        return Ok(());
    }
    let [mut required, _] = base.split_types();
    let mut present = Vec::new();
    let mut any = false;
    for split in splits {
        any = true;
        let [asks, is] = split.split_types();
        required.extend(asks);
        present.extend(is);
    }
    required.retain(|kind| !present.contains(kind));
    if !any || !required.is_empty() {
        return Err(refused(format!(
            "este app vem em vários APKs e falta parte deles{}. Instale a pasta com todos",
            if required.is_empty() {
                String::new()
            } else {
                format!(" ({})", required.join(", "))
            }
        )));
    }
    Ok(())
}

/// The APKs of an app that is not divided, or the folder with all of one.
/// The base comes first.
pub(super) fn read(path: &Path) -> io::Result<(Vec<u8>, Vec<Vec<u8>>)> {
    let alone = |bytes: &[u8]| -> io::Result<bool> {
        Ok(package::outline(bytes, "")
            .map_err(io::Error::other)?
            .manifest
            .split
            .is_none())
    };
    if !path.symlink_metadata()?.is_dir() {
        let bytes = read_source(path)?;
        return Ok((bytes, Vec::new()));
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(path)? {
        // Keep one excess APK as the rejection sentinel. Continue observing
        // directory errors without building more paths for a refused set.
        let entry = entry?;
        if files.len() > MAX_SPLITS + 1 {
            continue;
        }
        let file = entry.path();
        if file
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("apk"))
        {
            files.push(file);
        }
    }
    if files.is_empty() || files.len() > MAX_SPLITS + 1 {
        return Err(refused("a pasta precisa ter os APKs de um app"));
    }
    files.sort();
    let mut base = None;
    let mut others = Vec::with_capacity(files.len() - 1);
    for file in files {
        let bytes = read_source(&file)?;
        if !alone(&bytes)? {
            others.push(bytes);
        } else if base.replace(bytes).is_some() {
            return Err(refused("a pasta tem mais de um app"));
        }
    }
    let base = base.ok_or_else(|| refused("falta o APK base do app"))?;
    Ok((base, others))
}

/// What the volume of an app gets of a split.
pub(super) struct SplitCode {
    pub(super) split: &'static Split,
    pub(super) bytes: ApkBytes,
    pub(super) native: Vec<NativeLibrary>,
}

/// The splits of an app from its container. One without splits reads nothing.
pub(super) fn of(app: AdmittedApp) -> io::Result<Vec<SplitCode>> {
    let splits = app.splits();
    if splits.is_empty() {
        return Ok(Vec::new());
    }
    let parts = container::admitted_splits(app)?;
    (splits.iter().zip(parts))
        .map(|(split, bytes)| {
            let native = package::inspect(&bytes).map_err(io::Error::other)?.native;
            Ok(SplitCode {
                split,
                bytes: ApkBytes::Mapped(bytes),
                native,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apk(split: Option<&str>) -> package::Manifest {
        let mut manifest = package::Manifest::default();
        manifest.package = "org.example".into();
        manifest.split = split.map(str::to_owned);
        manifest.version_code = Some(7);
        manifest
    }

    #[test]
    fn a_split_must_be_of_the_same_app_version_and_signer() {
        let (base, signer) = (apk(None), ["a".repeat(64)]);
        let ask = |change: &dyn Fn(&mut package::Manifest), signed: &[String]| {
            let mut split = apk(Some("config.arm64_v8a"));
            change(&mut split);
            member(&base, &signer, &split, signed)
                .map(|s| s.name)
                .map_err(|e| e.kind())
        };
        let invalid = Err(ErrorKind::InvalidInput);
        assert_eq!(ask(&|_| (), &signer), Ok("config.arm64_v8a".into()));
        assert_eq!(ask(&|m| m.package = "org.other".into(), &signer), invalid);
        assert_eq!(ask(&|m| m.version_code = Some(8), &signer), invalid);
        assert_eq!(ask(&|m| m.version_code = None, &signer), invalid);
        assert_eq!(ask(&|m| m.split = None, &signer), invalid);
        assert_eq!(ask(&|m| m.split = Some("../x".into()), &signer), invalid);
        assert_eq!(ask(&|m| m.services = 1, &signer), invalid);
        let other = ["b".repeat(64)];
        for signed in [&other[..], &[]] {
            assert_eq!(ask(&|_| (), signed), Err(ErrorKind::PermissionDenied));
        }
        // An app without a verified signer has nothing to compare with.
        assert!(member(&base, &[], &apk(Some("config.pt")), &[]).is_err());
    }
}
