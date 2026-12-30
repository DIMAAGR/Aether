//! Authenticated static preflight for the visual APK profile (AET-062).
//! A report conveys static verification only; no grant to start a worker.

use std::io;
use std::path::Path;

use crate::android::admission::{AdmittedApp, MAX_TARGET_SDK, class_name, package_name};
use crate::android::package::{self, DEVICE_SDK, Declares, Inventory, Manifest, Outline, signature};
use crate::core::app::{
    activity::{catalog, visual},
    doctor,
};
use crate::core::foundation::FailureClass;

#[derive(Debug)]
pub struct Preflight {
    pub inventory: Inventory,
    pub signature: signature::VerifiedSignature,
    pub incompatibilities: Vec<String>,
    /// Non-blocking native library diagnostics (e.g. 4 KiB `.so` files deferred
    /// to runtime `dlopen` per ADR 109 / AET-061).
    pub native_warnings: Vec<String>,
    /// The authenticated digest, signer and manifest match a reviewed row.
    pub registered: bool,
}

pub fn preflight(path: &Path) -> Result<Preflight, (FailureClass, String)> {
    let bytes = visual::read_source(path).map_err(|error| {
        let class = if error.kind() == io::ErrorKind::InvalidInput {
            FailureClass::Rejected
        } else {
            FailureClass::Host
        };
        (class, error.to_string())
    })?;
    preflight_bytes(&bytes)
}

pub(super) fn preflight_bytes(bytes: &[u8]) -> Result<Preflight, (FailureClass, String)> {
    preflight_input(bytes, None)
}

pub(super) fn preflight_bytes_with_digest(
    bytes: &[u8],
    digest: &str,
) -> Result<Preflight, (FailureClass, String)> {
    preflight_input(bytes, Some(digest))
}

fn inspection_size(size: u64) -> Result<(), &'static str> {
    if size > visual::SOURCE_LIMIT {
        return Err("APK acima do limite de inspeção");
    }
    Ok(())
}

fn preflight_input(
    bytes: &[u8],
    digest: Option<&str>,
) -> Result<Preflight, (FailureClass, String)> {
    let size = bytes.len() as u64;
    inspection_size(size).map_err(|reason| (FailureClass::Rejected, reason.into()))?;
    let signature = match digest {
        Some(digest) => crate::platforms::stages::timed_bytes("select.signature", size, || {
            signature::verify_bytes_with_digest(bytes, digest)
        }),
        None => signature::verify_bytes(bytes),
    }
    .map_err(|error| {
        let class = match &error {
            signature::SignatureError::Rejected(_) => FailureClass::Rejected,
            signature::SignatureError::Host(_) => FailureClass::Host,
        };
        (class, error.to_string())
    })?;
    verified_profile_with_digest(bytes, signature, digest)
}

pub(super) fn verified_profile(
    bytes: &[u8],
    signature: signature::VerifiedSignature,
) -> Result<Preflight, (FailureClass, String)> {
    verified_profile_with_digest(bytes, signature, None)
}

/// The installer still displays the original signer when inspection fails.
/// This projection never grants permission to run or update a package.
pub(super) fn preview_profile(
    bytes: &[u8],
    signature: signature::VerifiedSignature,
) -> (signature::VerifiedSignature, bool, Vec<String>) {
    match inspect_verified(bytes, &signature, None) {
        Ok((inventory, checks)) => {
            let report = report(inventory, checks, signature);
            (
                report.signature,
                report.registered,
                report.incompatibilities,
            )
        }
        Err((_, reason)) => (signature, false, vec![reason]),
    }
}

/// The checks of an opening. What the manifest and the signature say is judged
/// again by the rules of this Aether. Reading all the code takes over a second
/// in a large app, so it happens once for each APK and each set of rules.
pub(super) fn opening_profile(
    bytes: &[u8],
    digest: &str,
) -> io::Result<(Outline, signature::VerifiedSignature)> {
    use crate::platforms::stages::{timed, timed_bytes};
    let size = bytes.len() as u64;
    inspection_size(size).map_err(io::Error::other)?;
    let signature = timed_bytes("select.signature", size, || {
        signature::verify_bytes_with_digest(bytes, digest)
    })
    .map_err(io::Error::other)?;
    let outline = timed("select.outline", || package::outline(bytes, digest))
        .map_err(io::Error::other)?;
    // On a miss the report owns this signature until the full install
    // profile passes. The opening rules below still run on every request.
    let signature = if timed("select.contents", || package::contents::examined(digest)) {
        signature
    } else {
        let report = verified_profile_with_digest(bytes, signature, Some(digest))
            .map_err(|(_, message)| io::Error::other(message))?;
        install_profile(&report)?;
        report.signature
    };
    static_profile(&outline, &signature).map_err(|reason| {
        io::Error::new(io::ErrorKind::InvalidInput, reason)
    })?;
    install_rules(&outline.manifest, &signature)?;
    Ok((outline, signature))
}

/// A further APK of an app: its signature, its manifest and, once for each
/// file and set of rules, all the code in it.
pub(super) fn split_profile(
    bytes: &[u8],
    digest: &str,
) -> io::Result<(Outline, signature::VerifiedSignature)> {
    inspection_size(bytes.len() as u64).map_err(io::Error::other)?;
    let signature =
        signature::verify_bytes_with_digest(bytes, digest).map_err(io::Error::other)?;
    let outline = package::outline(bytes, digest).map_err(io::Error::other)?;
    if !package::contents::examined(digest) {
        let (inventory, checks) = doctor::check_bytes_with_digest(bytes, Some(digest))
            .map_err(|error| io::Error::other(error.to_string()))?;
        if let Some(check) = blocking(&checks).next() {
            let reason = format!("[{}] {}", check.phase, check.evidence);
            return Err(io::Error::new(io::ErrorKind::InvalidInput, reason));
        }
        package::contents::remember(&inventory.sha256);
    }
    Ok((outline, signature))
}

fn verified_profile_with_digest(
    bytes: &[u8],
    signature: signature::VerifiedSignature,
    precomputed_sha256: Option<&str>,
) -> Result<Preflight, (FailureClass, String)> {
    let (inventory, checks) = inspect_verified(bytes, &signature, precomputed_sha256)?;
    Ok(report(inventory, checks, signature))
}

fn inspect_verified(
    bytes: &[u8],
    signature: &signature::VerifiedSignature,
    precomputed_sha256: Option<&str>,
) -> Result<(Inventory, Vec<doctor::Finding>), (FailureClass, String)> {
    let (inventory, checks) = crate::platforms::stages::timed_bytes("select.inspect", bytes.len() as u64, || {
        doctor::check_bytes_with_digest(bytes, precomputed_sha256)
    })
        .map_err(|error| (FailureClass::Rejected, error.to_string()))?;
    // Explicitly bind the two independent interpretations of the snapshot.
    if signature.sha256 != inventory.sha256 {
        return Err((
            FailureClass::Host,
            "digests do inventário e da assinatura divergentes".into(),
        ));
    }
    #[cfg(feature = "keystore")]
    if blocking(&checks).next().is_none() {
        package::contents::remember(&inventory.sha256);
    }
    Ok((inventory, checks))
}

/// Additional constraints of the stopped, native installation product.
/// A static or cryptographic pass alone never conveys this contract.
pub(super) fn install_profile(report: &Preflight) -> io::Result<()> {
    let refused = |reason: &str| io::Error::new(io::ErrorKind::InvalidInput, reason.to_owned());
    if !report.incompatibilities.is_empty() {
        return Err(refused(&report.incompatibilities.join("; ")));
    }
    install_rules(&report.inventory.manifest, &report.signature)
}

/// Those that the manifest and the signature decide.
fn install_rules(manifest: &Manifest, signature: &signature::VerifiedSignature) -> io::Result<()> {
    let refused = |reason: &str| io::Error::new(io::ErrorKind::InvalidInput, reason.to_owned());
    let single_signer = (signature.signers.len() == 1).then(|| signature.signers[0].as_str());
    if reserved_install_package_for(&manifest.package, single_signer) {
        return Err(refused("namespace ou identidade reservada"));
    }
    // The code directory appends a hyphen and 24 Base64 characters
    // (including padding), so it must fit the host's 255-byte component.
    if manifest.package.len() > crate::environment::PACKAGE_LIMIT {
        return Err(refused("nome de pacote excede componente do volume"));
    }
    if signature.signers.len() != 1 {
        return Err(refused("assinatura com mais de um signatário"));
    }
    if manifest
        .target_sdk
        .as_deref()
        .and_then(sdk_level)
        .is_none_or(|sdk| sdk < 28)
    {
        return Err(refused("targetSdkVersion fora do perfil de rótulo privado"));
    }
    Ok(())
}

pub(super) fn reserved_install_package(package: &str) -> bool {
    reserved_install_package_for(package, None)
}

pub(super) fn reserved_install_package_for(package: &str, single_signer_sha256: Option<&str>) -> bool {
    if let Some(signer) = single_signer_sha256
        && (crate::android::package::microg::is_official_microg_companion(package, signer)
            || crate::android::package::microg::is_play_store(package, signer))
    {
        return false;
    }
    // Compare whole namespaces, including the boundary before a descendant.
    // A similar prefix such as "androidx" is not a platform namespace.
    let reserved = ["dev.aether", "android", "com.android"].iter().any(|prefix| {
        package.as_bytes().split_at_checked(prefix.len()).is_some_and(|(head, tail)| {
            head.eq_ignore_ascii_case(prefix.as_bytes()) && (tail.is_empty() || tail[0] == b'.')
        })
    });
    reserved || AdmittedApp::all().any(|app| {
        package.eq_ignore_ascii_case(app.package()) || package.eq_ignore_ascii_case(app.stem())
    })
}

fn blocking(checks: &[doctor::Finding]) -> impl Iterator<Item = &doctor::Check> {
    checks.iter().filter_map(|finding| match finding {
        doctor::Finding::Blocking(check) => Some(check),
        doctor::Finding::Verified(_) | doctor::Finding::NativeWarning(_) => None,
    })
}

fn report(
    inventory: Inventory,
    checks: Vec<doctor::Finding>,
    signature: signature::VerifiedSignature,
) -> Preflight {
    let registered = AdmittedApp::from_digest(&inventory.sha256).is_some_and(|app| {
        signature.signers.len() == 1
            && signature.signers[0] == app.signer()
            && catalog::admit(app, &inventory).is_ok()
    });
    let mut incompatibilities = Vec::new();
    let mut native_warnings = Vec::new();
    for finding in checks {
        let (target, check) = match finding {
            doctor::Finding::Verified(_) => continue,
            doctor::Finding::Blocking(check) => (&mut incompatibilities, check),
            doctor::Finding::NativeWarning(check) => (&mut native_warnings, check),
        };
        target.push(format!("[{}] {}", check.phase, check.evidence));
    }
    if let Err(reason) = static_profile(&inventory, &signature) {
        incompatibilities.push(reason.into());
    }
    Preflight {
        inventory,
        signature,
        incompatibilities,
        native_warnings,
        registered,
    }
}

fn sdk_level(value: &str) -> Option<u16> {
    // A positive canonical decimal has no sign or leading zero. The u16
    // parser checks all remaining digits and the upper bound.
    if !matches!(value.as_bytes().first(), Some(b'1'..=b'9')) {
        return None;
    }
    value.parse::<u16>().ok()
}

fn static_profile(
    apk: &impl Declares,
    signature: &signature::VerifiedSignature,
) -> Result<(), &'static str> {
    let manifest = apk.manifest();
    if signature.signers.len() != 1 {
        return Err("o perfil exige um único signatário");
    }
    if !package_name(&manifest.package) {
        return Err("nome de pacote fora do perfil visual");
    }
    // The reserved development namespace is available only to fixtures
    // already pinned in the compiled registry. A re-signed fixture is external.
    if manifest.package.starts_with("dev.aether.")
        && !AdmittedApp::from_digest(apk.sha256()).is_some_and(|app| app.fixture().is_some())
    {
        return Err("namespace reservado às fixtures Aether");
    }
    let official_companion = crate::android::package::microg::is_official_microg_companion(
        &manifest.package,
        &signature.signers[0],
    );
    if manifest.package.starts_with("android.")
        || (manifest.package.starts_with("com.android.")
            && !official_companion
            && !crate::android::package::microg::is_play_store(
                &manifest.package,
                &signature.signers[0],
            ))
    {
        return Err("namespace de plataforma fora do perfil visual externo");
    }
    if !manifest.version_code.is_some_and(|version| version > 0) {
        return Err("versionCode fora do perfil visual");
    }
    let min = sdk_level(manifest.min_sdk.as_deref().unwrap_or("1"))
        .filter(|level| i32::from(*level) <= DEVICE_SDK)
        .ok_or("minSdkVersion fora da API 35")?;
    // targetSdk may exceed API 35; the minimum required platform must not.
    manifest
        .target_sdk
        .as_deref()
        .and_then(sdk_level)
        .filter(|level| *level >= min && *level <= MAX_TARGET_SDK)
        .ok_or("targetSdkVersion fora do perfil visual")?;
    if !class_name(catalog::visual_profile(apk)?) {
        return Err("nome do launcher fora do perfil visual");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::package::{ActivityDeclaration, Manifest, NativeLibrary};

    #[test]
    fn inspection_budget_and_invalid_input_match_both_preflight_paths() {
        assert_eq!(inspection_size(visual::SOURCE_LIMIT), Ok(()));
        assert_eq!(
            inspection_size(visual::SOURCE_LIMIT + 1),
            Err("APK acima do limite de inspeção")
        );
        let bytes = b"not an APK";
        let digest = crate::shared::algorithms::digest::sha256_hex(bytes);
        let direct = preflight_bytes(bytes).unwrap_err();
        assert_eq!(direct.0, FailureClass::Rejected);
        assert_eq!(preflight_bytes_with_digest(bytes, &digest).unwrap_err(), direct);
    }

    #[test]
    fn diagnostic_text_does_not_classify_native_warnings() {
        for state in [doctor::State::Incompatible, doctor::State::Indeterminate] {
            let checks = vec![doctor::Finding::new(state, "elf", "diagnóstico (AET-061: exemplo)")];
            assert_eq!(blocking(&checks).count(), 1);
            let (inventory, signature) = candidate();
            let result = report(inventory, checks, signature);
            assert_eq!(result.incompatibilities.len(), 1);
            assert!(result.native_warnings.is_empty());
        }
        let warning = doctor::Finding::native_warning("optional library".into());
        let checks = [warning];
        assert_eq!(blocking(&checks).count(), 0);
        let [warning] = checks;
        let strict = warning.into_check();
        assert_eq!(strict.state, doctor::State::Incompatible);
        assert_eq!(strict.phase, "elf");
    }

    fn candidate() -> (Inventory, signature::VerifiedSignature) {
        let package = "org.example.external";
        let launcher = "org.example.external.Main";
        let mut manifest = Manifest::default();
        manifest.package = package.into();
        manifest.version_code = Some(1);
        manifest.min_sdk = Some("24".into());
        manifest.target_sdk = Some("36".into());
        manifest.launcher_activity = Some(launcher.into());
        manifest.activity_declarations = vec![ActivityDeclaration {
            name: launcher.into(),
            is_alias: false,
            enabled: true,
            target_activity: None,
        }];
        let inventory = Inventory {
            size: 1,
            sha256: "a".repeat(64),
            entries: 1,
            manifest,
            dex: vec![],
            native: vec![],
        };
        let signature = signature::VerifiedSignature {
            scheme: signature::Scheme::V3,
            sha256: inventory.sha256.clone(),
            signers: vec!["b".repeat(64)],
            lineage: vec![],
        };
        (inventory, signature)
    }

    #[test]
    fn profile_and_registry_are_independent() {
        let (mut inventory, mut signature) = candidate();
        let external = report(
            inventory.clone(),
            vec![],
            signature::VerifiedSignature {
                scheme: signature.scheme,
                sha256: signature.sha256.clone(),
                signers: signature.signers.clone(),
                lineage: vec![],
            },
        );
        assert!(external.incompatibilities.is_empty());
        assert!(!external.registered);
        let app = AdmittedApp::all()
            .find(|app| app.fixture().is_none())
            .unwrap();
        inventory.sha256 = app.digest().into();
        inventory.manifest.package = app.package().into();
        inventory.manifest.version_code = Some(app.version());
        inventory.manifest.target_sdk = Some(app.target_sdk().to_string());
        inventory.manifest.launcher_activity = Some(app.launcher().into());
        inventory.manifest.activity_declarations[0].name = app.launcher().into();
        signature.sha256 = inventory.sha256.clone();
        signature.signers = vec![app.signer().into()];
        let checks = vec![doctor::Finding::new(
            doctor::State::Incompatible,
            "elf",
            "fixture incompatível",
        )];
        let known = report(inventory, checks, signature);
        assert!(known.registered);
        assert_eq!(known.incompatibilities, ["[elf] fixture incompatível"]);
    }

    #[test]
    fn external_candidate_profile_refuses_unsupported_shapes() {
        let refused = |change: &dyn Fn(&mut Inventory, &mut signature::VerifiedSignature)| {
            let (mut inventory, mut signature) = candidate();
            change(&mut inventory, &mut signature);
            static_profile(&inventory, &signature).unwrap_err()
        };
        assert_eq!(
            refused(&|_, sig| sig.signers.push("c".repeat(64))),
            "o perfil exige um único signatário"
        );
        assert_eq!(
            refused(&|i, _| i.manifest.package = "dev.aether.other".into()),
            "namespace reservado às fixtures Aether"
        );
        assert_eq!(
            refused(&|i, _| i.manifest.package = "android.ext.shared".into()),
            "namespace de plataforma fora do perfil visual externo"
        );
        // Official microG Companion (`com.android.vending`) is admitted only with
        // its pinned signer; any other signer or `com.android.*` stays refused.
        assert_eq!(
            refused(&|i, _| i.manifest.package = "com.android.vending".into()),
            "namespace de plataforma fora do perfil visual externo"
        );
        assert_eq!(
            refused(&|i, sig| {
                i.manifest.package = "com.android.settings".into();
                sig.signers = vec![crate::android::package::microg::MICROG_SIGNER_SHA256.into()];
            }),
            "namespace de plataforma fora do perfil visual externo"
        );
        let (mut companion, mut companion_sig) = candidate();
        companion.manifest.package = "com.android.vending".into();
        companion.manifest.launcher_activity = Some("com.android.vending.Main".into());
        companion.manifest.activity_declarations[0].name = "com.android.vending.Main".into();
        companion_sig.signers = vec![crate::android::package::microg::MICROG_SIGNER_SHA256.into()];
        assert!(!reserved_install_package_for(
            "com.android.vending",
            Some(crate::android::package::microg::MICROG_SIGNER_SHA256)
        ));
        assert!(reserved_install_package("com.android.vending"));
        assert!(reserved_install_package_for(
            "com.android.vending",
            Some("0000000000000000000000000000000000000000000000000000000000000000")
        ));
        assert!(static_profile(&companion, &companion_sig).is_ok());
        // The Play Store of Google is admitted by its certificate, which opens
        // no other name of the platform.
        let google = crate::android::package::microg::GOOGLE_SIGNER_SHA256;
        companion_sig.signers = vec![google.into()];
        assert!(static_profile(&companion, &companion_sig).is_ok());
        assert!(!reserved_install_package_for("com.android.vending", Some(google)));
        assert!(reserved_install_package_for("com.android.settings", Some(google)));
        let current = "7ce83c1b71f3d572fed04c8d40c5cb10ff75e6d87d9df6fbd53f0468c2905053";
        assert!(!reserved_install_package_for("com.android.vending", Some(current)));
        assert!(reserved_install_package_for("com.android.settings", Some(current)));
        companion.manifest.package = "com.android.settings".into();
        assert!(static_profile(&companion, &companion_sig).is_err());
        assert_eq!(
            refused(&|i, _| i.manifest.version_code = Some(0)),
            "versionCode fora do perfil visual"
        );
        assert_eq!(
            refused(&|i, _| i.manifest.min_sdk = Some("36".into())),
            "minSdkVersion fora da API 35"
        );
        assert_eq!(
            refused(&|i, _| i.manifest.target_sdk = Some("Preview".into())),
            "targetSdkVersion fora do perfil visual"
        );
        assert_eq!(
            refused(&|i, _| i.manifest.launcher_activity = None),
            "launcher MAIN/LAUNCHER habilitado ausente"
        );
        assert_eq!(
            refused(&|i, _| i.manifest.activity_declarations[0].is_alias = true),
            "alias do launcher sem Activity alvo declarada"
        );
        assert_eq!(
            refused(&|i, _| i.manifest.processes.push("android.uid.system".into())),
            "processo global reservado"
        );
        assert_eq!(
            refused(&|i, _| i.manifest.processes.push("com.android.phone".into())),
            "processo global reservado"
        );
        assert_eq!(
            refused(&|i, _| i.manifest.processes.push("bad_no_dot".into())),
            "processo inválido"
        );
        assert_eq!(
            refused(&|i, _| i.manifest.shared_user_id = Some("android.uid.system".into())),
            "sharedUserId"
        );
        // Valid declared global process without sharedUserId is admitted (ADR 110).
        let (mut with_global, sig) = candidate();
        with_global.manifest.processes.push("org.example.worker".into());
        assert!(static_profile(&with_global, &sig).is_ok());
        // 4 KiB ELF alignment diagnostic is separated into `native_warnings`
        // rather than blocking APK admission (ADR 109 / AET-061).
        let checks = vec![doctor::Finding::native_warning(
            "lib/arm64-v8a/libopt.so: alinhamento: PT_LOAD em 0x0: p_align 0x1000 menor que 16 KiB (AET-061: 3 PT_LOAD, layout 4 KiB compatível W^X via PT_GNU_RELRO)".into(),
        )];
        let pref = report(with_global, checks, sig);
        assert!(pref.incompatibilities.is_empty());
        assert_eq!(pref.native_warnings.len(), 1);
        assert_eq!(
            refused(&|i, _| i.native.push(NativeLibrary {
                abi: "x86_64".into(),
                known_abi: true,
                path: "lib/x86_64/libx.so".into(),
                size: 1,
                stored: false,
                data_offset: 0,
                sha256: String::new()
            })),
            "código nativo sem arm64-v8a"
        );
    }

    #[test]
    fn stopped_installation_has_a_stricter_profile_than_preflight() {
        let (inventory, signature) = candidate();
        let mut accepted = report(inventory, vec![], signature);
        assert!(install_profile(&accepted).is_ok());
        for package in [
            "Dev.Aether.other",
            "Dev.Aether",
            "Com.Android",
            "Com.Android.other",
            "Android.other",
            "org.fossify.math",
        ] {
            let saved = std::mem::replace(&mut accepted.inventory.manifest.package, package.into());
            assert!(install_profile(&accepted).is_err());
            accepted.inventory.manifest.package = saved;
        }
        let original_package = std::mem::replace(
            &mut accepted.inventory.manifest.package,
            format!("org.{}", "a".repeat(227)),
        );
        assert!(install_profile(&accepted).is_err());
        accepted.inventory.manifest.package = original_package;
        accepted.inventory.manifest.target_sdk = Some("27".into());
        assert!(install_profile(&accepted).is_err());
        accepted.inventory.manifest.target_sdk = Some("35".into());
        // A key that replaced another one is as good as any (AET-235).
        accepted.signature.scheme = signature::Scheme::V31;
        let signer = accepted.signature.signers[0].clone();
        accepted.signature.lineage = vec![("c".repeat(64), 23), (signer, 31)];
        assert!(install_profile(&accepted).is_ok());
        accepted.signature.signers.push("c".repeat(64));
        assert!(install_profile(&accepted).is_err());
    }

    #[test]
    fn preflight_only_accepts_regular_bounded_apks() -> io::Result<()> {
        use std::fs;
        use std::os::unix::fs::symlink;
        let mut nonce = [0; 16];
        crate::platforms::process::entropy(&mut nonce)?;
        let dir = std::env::temp_dir().join(format!(
            "aether-preflight-{:032x}",
            u128::from_le_bytes(nonce)
        ));
        fs::create_dir(&dir)?;
        let result = (|| {
            let apk = dir.join("arbitrary-name.apk");
            fs::write(&apk, b"not an APK")?;
            let link = dir.join("link.apk");
            symlink(&apk, &link)?;
            for path in [&dir, &apk, &link] {
                assert_eq!(preflight(path).unwrap_err().0, FailureClass::Rejected);
            }
            let oversized = dir.join("large.apk");
            fs::File::create(&oversized)?.set_len(visual::SOURCE_LIMIT + 1)?;
            assert_eq!(preflight(&oversized).unwrap_err().0, FailureClass::Rejected);
            assert_eq!(
                preflight(&dir.join("missing.apk")).unwrap_err().0,
                FailureClass::Host
            );
            assert_eq!(fs::read(&apk)?, b"not an APK");
            Ok(())
        })();
        fs::remove_dir_all(dir)?;
        result
    }
}
