//! ADR 104 opt-in compatibility policy for official microG GmsCore.
//!
//! Strictly OFF by default. Never alters APK installation verification, update
//! checks, signature permissions, device certification, or Play Integrity
//! verdicts. Only gates whether *other apps reading the signature* of verified
//! official microG (`com.google.android.gms`) may observe Google's public
//! signing certificate fingerprint after explicit user opt-in.
use std::{
    fs,
    io,
    path::{Path, PathBuf},
};

pub const GMS_PACKAGE: &str = "com.google.android.gms";
/// Official microG Project Team GmsCore certificate (`O=NOGAPPS Project, C=DE`).
pub const MICROG_SIGNER_SHA256: &str =
    "9bd06727e62796c0130eb6dab39b73157451582cbd138e86c468acc395d14165";
/// Official Google Play Services certificate (`O=Google Inc., C=US`).
pub const GOOGLE_SIGNER_SHA256: &str =
    "f0fd6c5b410f25cb25c3b53346c8972fae30f8ee7411df910480ad6b2d60db83";

const SETTINGS_REL_PATH: &str =
    "Library/Application Support/Aether/microg-signature-compatibility";

/// Mandatory warning required by ADR 104 before enabling this option.
pub const WARNING_PT_BR: &str = "\
AVISO IMPORTANTE (ADR 104 — Compatibilidade de assinatura para microG):
Ao ativar esta opção, aplicativos passarão a confiar no microG oficial
(com.google.android.gms, SHA-256 9bd06727...14165) como se fosse o Google Play
Services original.
- Os dados e contas entregues a ele não passam pelo Google Play Services original.
- Alguns serviços do Google podem recusar ou limitar a conta.
- Isto NÃO altera a certificação do aparelho nem vereditos do Play Integrity.
- Instalação, atualização e permissões por assinatura continuam usando sempre
  a assinatura verdadeira.
- Não recomendamos ativar esta opção sem necessidade; você pode desligá-la a
  qualquer momento.";

/// Returns `true` only for the official microG GmsCore package and signing digest.
pub fn is_official_microg(package: &str, signer_sha256_hex: &str) -> bool {
    package == GMS_PACKAGE && signer_sha256_hex.eq_ignore_ascii_case(MICROG_SIGNER_SHA256)
}

/// Returns `true` only when the user explicitly opted in AND the package is
/// verified official microG. Always `false` by default and for every other app.
pub fn may_report_google_signature(
    enabled: bool,
    package: &str,
    real_signer_sha256_hex: &str,
) -> bool {
    enabled && is_official_microg(package, real_signer_sha256_hex)
}

pub fn settings_path(home: &Path) -> PathBuf {
    home.join(SETTINGS_REL_PATH)
}

/// Fail-closed loader: missing, malformed or unexpected content always reads `false`.
pub fn load_enabled(home: &Path) -> bool {
    let Ok(text) = fs::read_to_string(settings_path(home)) else {
        return false;
    };
    text.trim() == "adr=104\nenabled=true"
}

/// Saves the explicit user choice using atomic write-then-rename.
pub fn save_enabled(home: &Path, enabled: bool) -> io::Result<()> {
    let path = settings_path(home);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    let body = format!("adr=104\nenabled={enabled}\n");
    fs::write(&tmp, body.as_bytes())?;
    fs::rename(&tmp, &path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_off_and_only_matches_official_microg() {
        assert!(!may_report_google_signature(
            false,
            GMS_PACKAGE,
            MICROG_SIGNER_SHA256
        ));
        assert!(may_report_google_signature(
            true,
            GMS_PACKAGE,
            MICROG_SIGNER_SHA256
        ));
        assert!(may_report_google_signature(
            true,
            GMS_PACKAGE,
            &MICROG_SIGNER_SHA256.to_ascii_uppercase()
        ));
        // Negative controls: wrong package, wrong digest, empty digest.
        assert!(!may_report_google_signature(
            true,
            "com.evil.spoof",
            MICROG_SIGNER_SHA256
        ));
        assert!(!may_report_google_signature(
            true,
            GMS_PACKAGE,
            "0000000000000000000000000000000000000000000000000000000000000000"
        ));
        assert!(!may_report_google_signature(true, GMS_PACKAGE, ""));
    }

    #[test]
    fn persistence_fails_closed_and_round_trips() {
        let mut entropy = [0u8; 8];
        crate::platforms::process::entropy(&mut entropy).unwrap();
        let hex: String = entropy.iter().map(|b| format!("{b:02x}")).collect();
        let home = std::env::temp_dir().join(format!("aether-microg-{hex}"));
        fs::create_dir_all(&home).unwrap();

        assert!(!load_enabled(&home));
        save_enabled(&home, true).unwrap();
        assert!(load_enabled(&home));
        save_enabled(&home, false).unwrap();
        assert!(!load_enabled(&home));

        // Corrupt JSON must fail closed to false.
        fs::write(settings_path(&home), b"{not-json").unwrap();
        assert!(!load_enabled(&home));

        fs::remove_dir_all(&home).unwrap();
    }
}
