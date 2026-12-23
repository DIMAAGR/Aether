//! Checkout-only Android 15 signature verification through the pinned apksig.
//! Its results authenticate bytes for diagnostics and carry no runtime grant.

use super::MAX_APK_SIZE;
use crate::shared::algorithms::digest::sha256_hex;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

const APKSIG: &str = "71e18adf733f5e112d1f062dbe6b0c2eb439a4d7c773d083c42a703c66f56df1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignatureStatus {
    Verified,
    Rejected,
    Unavailable,
}

impl From<ExitStatus> for SignatureStatus {
    fn from(status: ExitStatus) -> Self {
        match status.code() {
            Some(0) => Self::Verified,
            Some(3) => Self::Rejected,
            _ => Self::Unavailable,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheme {
    V2,
    V3,
    V31,
}

impl fmt::Display for Scheme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::V2 => "v2",
            Self::V3 => "v3",
            Self::V31 => "v3.1",
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedSignature {
    pub scheme: Scheme,
    pub sha256: String,
    pub signers: Vec<String>,
    pub lineage: Vec<String>,
}

#[derive(Debug)]
pub enum SignatureError {
    Rejected(String),
    Host(io::Error),
}

impl fmt::Display for SignatureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rejected(message) => f.write_str(message),
            Self::Host(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for SignatureError {}

impl From<io::Error> for SignatureError {
    fn from(error: io::Error) -> Self {
        Self::Host(error)
    }
}

// Keep the exact authenticated tool bytes for the whole invocation. The APK
// supplies only stdin, and never a classpath entry or a Java option.
struct VerifierDirectory(PathBuf);

impl Drop for VerifierDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn verifier() -> io::Result<(VerifierDirectory, Command)> {
    const MAX_JAR: u64 = 32 << 20;
    #[cfg(feature = "bundled-runtime")]
    let jar = crate::platforms::runtime::root().join("host/apksigner.jar");
    #[cfg(not(feature = "bundled-runtime"))]
    let sdk = std::env::var_os("ANDROID_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Android/sdk")))
        .ok_or_else(|| io::Error::other("Android SDK ausente"))?;
    #[cfg(not(feature = "bundled-runtime"))]
    let jar = sdk.join("build-tools/36.1.0/lib/apksigner.jar");
    if !jar.is_absolute() {
        return Err(io::Error::other(
            "Android SDK deve usar um caminho absoluto",
        ));
    }
    let input = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(jar)
        .map_err(|error| {
            let origin = if cfg!(feature = "bundled-runtime") {
                "da instalação do Aether. Reinstale o Aether"
            } else {
                "do Android SDK Build-Tools 36.1.0. Confira ANDROID_HOME"
            };
            io::Error::new(
                error.kind(),
                format!("não foi possível abrir ({error}) o apksigner.jar {origin}"),
            )
        })?;
    if !input.metadata()?.is_file() || input.metadata()?.len() > MAX_JAR {
        return Err(io::Error::other("apksig fora do perfil de arquivo regular"));
    }
    let mut jar = Vec::new();
    input.take(MAX_JAR + 1).read_to_end(&mut jar)?;
    if jar.len() as u64 > MAX_JAR || sha256_hex(&jar) != APKSIG {
        return Err(io::Error::other("apksig diferente do SDK fixado"));
    }
    let mut nonce = [0; 16];
    crate::platforms::process::entropy(&mut nonce)?;
    let path = Path::new("/private/tmp")
        .join(format!("aether-apksig-{:032x}", u128::from_ne_bytes(nonce)));
    fs::DirBuilder::new().mode(0o700).create(&path)?;
    let scratch = VerifierDirectory(path);
    let dir = File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(&scratch.0)?;
    crate::platforms::private_files::publish(&dir, b"apksigner.jar", &jar, false)?;
    crate::platforms::private_files::publish(
        &dir,
        b"VerifyApk.java",
        include_bytes!("../../../interfaces/cli/inspect/VerifyApk.java"),
        false,
    )?;
    #[cfg(feature = "bundled-runtime")]
    let java = crate::platforms::runtime::root().join("host/java/bin/java");
    #[cfg(not(feature = "bundled-runtime"))]
    let java = "/usr/bin/java";
    let mut command = crate::platforms::process::sealed(java);
    command.env_clear().current_dir(&scratch.0).args([
        "-Xmx768m",
        "--class-path",
        "apksigner.jar",
        "VerifyApk.java",
    ]);
    Ok((scratch, command))
}

/// Preserve the original signature diagnostic's streamed output and status.
pub fn diagnose_file(path: &Path) -> io::Result<SignatureStatus> {
    // Keep the existing SDK validation before inspecting the input file.
    let (_scratch, mut command) = verifier()?;
    let input = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let meta = input.metadata()?;
    if !meta.is_file() || meta.len() > MAX_APK_SIZE {
        return Ok(SignatureStatus::Rejected);
    }
    command.arg(meta.len().to_string());
    Ok(command.stdin(input).status()?.into())
}

/// Verify the exact snapshot already read by the caller. The digest in the
/// response must bind it to the same bytes before any identity is returned.
pub fn verify_bytes(bytes: &[u8]) -> Result<VerifiedSignature, SignatureError> {
    verify_snapshot(bytes, false)?
        .ok_or_else(|| SignatureError::Rejected("somente v1, fora do perfil v2/v3".into()))
}

/// A verified legacy JAR can only be stored. It has no Android signing
/// identity in this product and cannot become a VerifiedSignature.
#[cfg(feature = "keystore")]
pub(crate) fn verify_for_storage(
    bytes: &[u8],
) -> Result<Option<VerifiedSignature>, SignatureError> {
    verify_snapshot(bytes, true)
}

fn verify_snapshot(
    bytes: &[u8],
    storage: bool,
) -> Result<Option<VerifiedSignature>, SignatureError> {
    if bytes.is_empty() || bytes.len() as u64 > MAX_APK_SIZE {
        return Err(SignatureError::Rejected(
            "APK fora do limite de assinatura".into(),
        ));
    }
    let (_scratch, mut command) = verifier()?;
    command.arg(bytes.len().to_string());
    if storage {
        command.arg("storage");
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().expect("piped stdin");
    let (written, output) = std::thread::scope(|scope| {
        let writer = scope.spawn(move || input.write_all(bytes));
        let output = child.wait_with_output();
        (writer.join().expect("write thread"), output)
    });
    let output = output?;
    match output.status.into() {
        SignatureStatus::Rejected => Err(SignatureError::Rejected(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        )),
        SignatureStatus::Unavailable => Err(io::Error::other(format!(
            "verificador de assinatura: {} {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ))
        .into()),
        SignatureStatus::Verified => {
            written?;
            let digest = sha256_hex(bytes);
            if storage && output.stdout == format!("STORAGE-V1 {digest}\n").as_bytes() {
                return Ok(None);
            }
            Ok(Some(parse_verified(&output.stdout, &digest)?))
        }
    }
}

fn hex_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn parse_verified(output: &[u8], expected: &str) -> io::Result<VerifiedSignature> {
    let invalid = || {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "resposta inválida do verificador de assinatura",
        )
    };
    let text = std::str::from_utf8(output).map_err(|_| invalid())?;
    let mut lines = text.strip_suffix('\n').ok_or_else(invalid)?.split('\n');
    let header = lines.next().ok_or_else(invalid)?;
    let fields: Vec<_> = header.split(' ').collect();
    let (scheme, sha256) = match fields.as_slice() {
        ["API=35", scheme, digest] => {
            (*scheme, digest.strip_prefix("SHA256=").ok_or_else(invalid)?)
        }
        _ => return Err(invalid()),
    };
    let scheme = match scheme {
        "scheme=v2" => Scheme::V2,
        "scheme=v3" => Scheme::V3,
        "scheme=v3.1" => Scheme::V31,
        _ => return Err(invalid()),
    };
    if !hex_digest(sha256) || sha256 != expected {
        return Err(invalid());
    }
    let mut signers = Vec::new();
    let mut lineage = Vec::new();
    for line in lines {
        let (field, digest) = line.split_once('=').ok_or_else(invalid)?;
        let certificates = match field {
            "signer" if lineage.is_empty() => &mut signers,
            "lineage" if !signers.is_empty() && scheme != Scheme::V2 => &mut lineage,
            _ => return Err(invalid()),
        };
        if !hex_digest(digest) || certificates.iter().any(|cert| cert == digest) {
            return Err(invalid());
        }
        certificates.push(digest.to_owned());
    }
    if signers.is_empty() {
        return Err(invalid());
    }
    Ok(VerifiedSignature {
        scheme,
        sha256: sha256.to_owned(),
        signers,
        lineage,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const APK: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const SIGNER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const OLD: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";

    #[test]
    fn signature_responses_bind_the_digest_scheme_and_certificates() {
        for (scheme, expected) in [
            ("v2", Scheme::V2),
            ("v3", Scheme::V3),
            ("v3.1", Scheme::V31),
        ] {
            let response = format!("API=35 scheme={scheme} SHA256={APK}\nsigner={SIGNER}\n");
            let parsed = parse_verified(response.as_bytes(), APK).unwrap();
            assert_eq!(parsed.scheme, expected);
            assert_eq!(parsed.sha256, APK);
            assert_eq!(parsed.signers, [SIGNER]);
            assert!(parsed.lineage.is_empty());
        }
        let response = format!(
            "API=35 scheme=v3 SHA256={APK}\nsigner={SIGNER}\nlineage={OLD}\nlineage={SIGNER}\n"
        );
        let parsed = parse_verified(response.as_bytes(), APK).unwrap();
        assert_eq!(parsed.lineage, [OLD, SIGNER]);
        let multi = format!("API=35 scheme=v2 SHA256={APK}\nsigner={SIGNER}\nsigner={OLD}\n");
        assert_eq!(
            parse_verified(multi.as_bytes(), APK).unwrap().signers,
            [SIGNER, OLD]
        );
    }

    #[test]
    fn malformed_or_unbound_signature_responses_fail_closed() {
        let header = format!("API=35 scheme=v3 SHA256={APK}\n");
        let valid = format!("{header}signer={SIGNER}\n");
        assert!(parse_verified(valid.as_bytes(), OLD).is_err());
        for invalid in [
            header.clone(),
            valid.trim_end().to_owned(),
            valid.replace("scheme=v3", "scheme=v1"),
            valid.replace("API=35", "API=36"),
            valid.replace("SHA256=", "sha256="),
            valid.replace(APK, "a"),
            valid.replace(SIGNER, &SIGNER.to_uppercase()),
            format!("{valid}signer={SIGNER}\n"),
            format!("{valid}lineage={OLD}\nlineage={OLD}\n"),
            format!("{valid}lineage={OLD}\nsigner={OLD}\n"),
            format!("{header}lineage={OLD}\nsigner={SIGNER}\n"),
            format!("{valid}{header}"),
            format!("{valid}unexpected=field\n"),
            format!("{valid}\n"),
        ] {
            assert!(
                parse_verified(invalid.as_bytes(), APK).is_err(),
                "{invalid}"
            );
        }
        assert!(parse_verified(b"\xff\n", APK).is_err());
    }
}
