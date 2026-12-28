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
const CACHE_ENTRY_LIMIT: usize = 16 * 1024;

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

impl Scheme {
    /// The version that Android keeps of an installed app, which has none of
    /// its own for the block of v3.1.
    pub(crate) fn installed(self) -> Self {
        match self {
            Self::V31 => Self::V3,
            other => other,
        }
    }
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
    /// From the oldest certificate to the current one, with what each may
    /// still do. Empty without rotation.
    pub lineage: Lineage,
}

/// The digest of a certificate and its `SigningDetails.CertCapabilities`.
pub type Lineage = Vec<(String, u32)>;

pub(crate) const INSTALLED_DATA: u32 = 1;
pub(crate) const PERMISSION: u32 = 4;
pub(crate) const ROLLBACK: u32 = 8;
pub(crate) const AUTH: u32 = 16;

/// The questions of `SigningDetails` in Android 15 r1.
#[derive(Clone, Copy)]
pub(crate) struct Signers<'a> {
    pub(crate) current: &'a [String],
    pub(crate) lineage: &'a [(String, u32)],
}

impl<'a> Signers<'a> {
    fn same(self, other: Self) -> bool {
        let sorted = |signers: &[String]| {
            let mut signers = signers.to_vec();
            signers.sort_unstable();
            signers
        };
        !self.current.is_empty() && sorted(self.current) == sorted(other.current)
    }

    /// `hasCertificate`: the current one has every right.
    fn has(self, certificate: &str, flags: u32) -> bool {
        let past = self.lineage.split_last().map_or(&[][..], |(_, past)| past);
        let [current] = self.current else {
            return false;
        };
        current == certificate
            || (past.iter()).any(|(old, may)| old == certificate && may & flags == flags)
    }

    /// `checkCapability`: whether these still give it to who signs `other`.
    pub(crate) fn allow(self, other: Self, flags: u32) -> bool {
        match other.current {
            [signer] => self.has(signer, flags),
            _ => self.same(other),
        }
    }

    /// `verifySignatures`, for an update of what `installed` signed.
    pub(crate) fn may_update(self, installed: Self) -> bool {
        self.allow(installed, INSTALLED_DATA) || installed.allow(self, ROLLBACK)
    }

    /// `hasCommonSignerWithCapability`, as a signature permission asks it of
    /// the app that declares it.
    pub(crate) fn shares(self, other: Self, flags: u32) -> bool {
        let ([current], [_]) = (self.current, other.current) else {
            return self.same(other);
        };
        let theirs = |certificate: &str| other.has(certificate, 0);
        theirs(current) || (self.lineage.iter()).any(|(c, may)| may & flags == flags && theirs(c))
    }

    /// `hasSignatureCapability`, as an authenticator asks it of a caller.
    pub(crate) fn serves(self, client: Self, flags: u32) -> bool {
        self.allow(client, flags) || client.allow(self, 0)
    }
}

impl VerifiedSignature {
    #[cfg(feature = "keystore")]
    pub(crate) fn who(&self) -> Signers<'_> {
        Signers {
            current: &self.signers,
            lineage: &self.lineage,
        }
    }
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
    let metadata = input.metadata()?;
    if !metadata.is_file() || metadata.len() > MAX_JAR {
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
    let digest = sha256_hex(bytes);
    verify_bytes_with_digest(bytes, &digest)
}

/// Like [`verify_bytes`], reusing a SHA-256 hex digest that the caller just
/// computed over the exact same immutable `bytes` slice.
pub(crate) fn verify_bytes_with_digest(
    bytes: &[u8],
    digest: &str,
) -> Result<VerifiedSignature, SignatureError> {
    let cache = cache_dir(true);
    verify_snapshot_cached(bytes, digest, false, cache.as_ref())?
        .ok_or_else(|| SignatureError::Rejected("somente v1, fora do perfil v2/v3".into()))
}

/// Like [`verify_bytes_with_digest`], but avoids reading `file` into memory
/// when a valid private `apksig-v1` cache entry matches `digest`.
#[cfg(feature = "keystore")]
pub(crate) fn verify_file_with_digest(
    file: &File,
    digest: &str,
) -> Result<VerifiedSignature, SignatureError> {
    use std::io::{Seek, SeekFrom};
    if !hex_digest(digest) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "digest inválido").into());
    }
    let cache = cache_dir(true);
    if let Some(dir) = cache.as_ref()
        && let Some(Some(hit)) = read_cached(dir, digest, false)
    {
        return Ok(hit);
    }
    let mut reader = file.try_clone()?;
    let len = reader.metadata()?.len();
    if len == 0 || len > MAX_APK_SIZE {
        return Err(SignatureError::Rejected(
            "APK fora do limite de assinatura".into(),
        ));
    }
    reader.seek(SeekFrom::Start(0))?;
    let mut bytes = Vec::with_capacity(len as usize);
    reader.take(MAX_APK_SIZE + 1).read_to_end(&mut bytes)?;
    verify_snapshot_cached(&bytes, digest, false, cache.as_ref())?
        .ok_or_else(|| SignatureError::Rejected("somente v1, fora do perfil v2/v3".into()))
}

/// A verified legacy JAR can only be stored. It has no Android signing
/// identity in this product and cannot become a VerifiedSignature.
#[cfg(feature = "keystore")]
pub(crate) fn verify_for_storage(
    bytes: &[u8],
) -> Result<Option<VerifiedSignature>, SignatureError> {
    let digest = sha256_hex(bytes);
    verify_for_storage_with_digest(bytes, &digest)
}

#[cfg(feature = "keystore")]
pub(crate) fn verify_for_storage_with_digest(
    bytes: &[u8],
    digest: &str,
) -> Result<Option<VerifiedSignature>, SignatureError> {
    let cache = cache_dir(true);
    verify_snapshot_cached(bytes, digest, true, cache.as_ref())
}

#[cfg(not(test))]
pub(super) fn cache_dir(create: bool) -> Option<File> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    if !home.is_absolute() {
        return None;
    }
    open_cache_dir(&home, create).ok()
}

#[cfg(test)]
pub(super) fn cache_dir(_create: bool) -> Option<File> {
    None
}

fn open_cache_dir(home: &Path, create: bool) -> io::Result<File> {
    use crate::platforms::private_files;
    use std::os::unix::fs::MetadataExt;
    let mut parent = File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(home)?;
    // SAFETY: geteuid takes no arguments and transfers no ownership.
    let euid = unsafe { libc::geteuid() };
    for (name, private) in [
        (b"Library".as_slice(), false),
        (b"Application Support".as_slice(), false),
        (b"Aether".as_slice(), true),
        (b"Caches".as_slice(), true),
        (b"apksig-v1".as_slice(), true),
    ] {
        let opened = match private_files::open_directory(&parent, name) {
            Ok(dir) => dir,
            Err(e) if create && e.kind() == io::ErrorKind::NotFound => {
                match private_files::make_directory(&parent, name) {
                    Ok(()) => (),
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
                    Err(e) => return Err(e),
                }
                private_files::open_directory(&parent, name)?
            }
            Err(e) => return Err(e),
        };
        let meta = opened.metadata()?;
        if !meta.is_dir() || meta.uid() != euid || (private && meta.mode() & 0o022 != 0) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        parent = opened;
    }
    let meta = parent.metadata()?;
    if meta.mode() & 0o7777 != 0o700 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(parent)
}

fn format_cache_entry(digest: &str, verified: Option<&VerifiedSignature>) -> String {
    let mut text = format!("APKSIG={APKSIG}\nSHA256={digest}\n");
    match verified {
        None => text.push_str("KIND=storage-v1\n"),
        Some(sig) => {
            text.push_str("KIND=verified\n");
            text.push_str(&format!(
                "API=35 scheme={} SHA256={}\n",
                sig.scheme, sig.sha256
            ));
            for signer in &sig.signers {
                text.push_str(&format!("signer={signer}\n"));
            }
            for (ancestor, may) in &sig.lineage {
                text.push_str(&format!("lineage={ancestor} {may}\n"));
            }
        }
    }
    text
}

fn read_cached(dir: &File, digest: &str, storage: bool) -> Option<Option<VerifiedSignature>> {
    if !hex_digest(digest) {
        return None;
    }
    let (bytes, _) =
        crate::platforms::private_files::read_versioned_object(dir, digest.as_bytes(), CACHE_ENTRY_LIMIT)
            .ok()?;
    let text = std::str::from_utf8(&bytes).ok()?;
    let rest = text
        .strip_prefix(&format!("APKSIG={APKSIG}\nSHA256={digest}\n"))?;
    if let Some(body) = rest.strip_prefix("KIND=verified\n") {
        return parse_verified(body.as_bytes(), digest).ok().map(Some);
    }
    if storage && rest == "KIND=storage-v1\n" {
        return Some(None);
    }
    None
}

fn write_cached(dir: &File, digest: &str, verified: Option<&VerifiedSignature>) {
    if !hex_digest(digest) {
        return;
    }
    let payload = format_cache_entry(digest, verified);
    if payload.len() <= CACHE_ENTRY_LIMIT {
        let _ = crate::platforms::private_files::publish(
            dir,
            digest.as_bytes(),
            payload.as_bytes(),
            true,
        );
    }
}

fn verify_snapshot_cached(
    bytes: &[u8],
    digest: &str,
    storage: bool,
    cache: Option<&File>,
) -> Result<Option<VerifiedSignature>, SignatureError> {
    if bytes.is_empty() || bytes.len() as u64 > MAX_APK_SIZE {
        return Err(SignatureError::Rejected(
            "APK fora do limite de assinatura".into(),
        ));
    }
    if !hex_digest(digest) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "digest inválido").into());
    }
    if let Some(dir) = cache
        && let Some(hit) = read_cached(dir, digest, storage)
    {
        return Ok(hit);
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
            if storage && output.stdout == format!("STORAGE-V1 {digest}\n").as_bytes() {
                if let Some(dir) = cache {
                    write_cached(dir, digest, None);
                }
                return Ok(None);
            }
            let parsed = parse_verified(&output.stdout, digest)?;
            if let Some(dir) = cache {
                write_cached(dir, digest, Some(&parsed));
            }
            Ok(Some(parsed))
        }
    }
}

pub(super) fn hex_digest(value: &str) -> bool {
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
    let mut lineage = Lineage::new();
    for line in lines {
        let (field, value) = line.split_once('=').ok_or_else(invalid)?;
        match (field, value.split_once(' ')) {
            ("signer", None) if lineage.is_empty() => {
                if !hex_digest(value) || signers.iter().any(|cert| cert == value) {
                    return Err(invalid());
                }
                signers.push(value.to_owned());
            }
            ("lineage", Some((digest, may))) if !signers.is_empty() && scheme != Scheme::V2 => {
                let flags = may.parse().ok().filter(|flags| *flags < 32);
                let flags = flags.ok_or_else(invalid)?;
                if !hex_digest(digest) || lineage.iter().any(|(cert, _)| cert == digest) {
                    return Err(invalid());
                }
                lineage.push((digest.to_owned(), flags));
            }
            _ => return Err(invalid()),
        }
    }
    // The last of a lineage is who signs now.
    if let Some((last, _)) = lineage.last()
        && signers != [last.as_str()]
    {
        return Err(invalid());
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
            "API=35 scheme=v3 SHA256={APK}\nsigner={SIGNER}\nlineage={OLD} 23\nlineage={SIGNER} 31\n"
        );
        let parsed = parse_verified(response.as_bytes(), APK).unwrap();
        assert_eq!(parsed.lineage, [(OLD.into(), 23), (SIGNER.into(), 31)]);
        let multi = format!("API=35 scheme=v2 SHA256={APK}\nsigner={SIGNER}\nsigner={OLD}\n");
        assert_eq!(
            parse_verified(multi.as_bytes(), APK).unwrap().signers,
            [SIGNER, OLD]
        );
    }

    #[test]
    fn a_rotated_key_trusts_the_old_one_only_as_far_as_it_says() {
        let (old, new, other) = (["old".into()], ["new".into()], ["other".into()]);
        let (all, revoked) = (INSTALLED_DATA | PERMISSION | AUTH, 0);
        let past = |may| [("old".to_owned(), may), ("new".to_owned(), 31)];
        let plain = |current| Signers {
            current,
            lineage: &[],
        };
        for may in [all, revoked, ROLLBACK] {
            let lineage = past(may);
            let rotated = Signers {
                current: &new,
                lineage: &lineage,
            };
            // Forward with INSTALLED_DATA, and back only with ROLLBACK.
            assert_eq!(rotated.may_update(plain(&old)), may == all);
            assert_eq!(plain(&old).may_update(rotated), may == ROLLBACK);
            assert!(rotated.may_update(rotated) && rotated.may_update(plain(&new)));
            assert!(!rotated.may_update(plain(&other)) && !plain(&other).may_update(rotated));
            // Who has the old key asks the app with the new one.
            assert_eq!(rotated.shares(plain(&old), PERMISSION), may == all);
            assert_eq!(rotated.serves(plain(&old), AUTH), may == all);
            // The one with the new key proves that it had the old one.
            assert!(plain(&old).shares(rotated, PERMISSION));
            assert!(plain(&old).serves(rotated, AUTH));
            assert!(!plain(&other).shares(rotated, 0) && !plain(&other).serves(rotated, 0));
        }
        // Several signers never rotate: all of them, in any order.
        let (two, turned) = (["a".into(), "b".into()], ["b".into(), "a".into()]);
        assert!(plain(&two).may_update(plain(&turned)));
        assert!(!plain(&two).may_update(plain(&two[..1])) && !plain(&two[..1]).may_update(plain(&two)));
        assert!(!plain(&[]).may_update(plain(&[])));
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
            // What an earlier version kept, without the capabilities.
            format!("{valid}lineage={OLD}\nlineage={SIGNER}\n"),
            format!("{valid}lineage={OLD} 32\nlineage={SIGNER} 31\n"),
            format!("{valid}lineage={OLD} 1\nlineage={OLD} 1\nlineage={SIGNER} 31\n"),
            format!("{valid}lineage={SIGNER} 31\nlineage={OLD} 1\n"),
            format!("{valid}lineage={SIGNER} 31\nsigner={OLD}\n"),
            format!("{header}lineage={SIGNER} 31\nsigner={SIGNER}\n"),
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

    fn temp_cache_home(label: &str) -> PathBuf {
        let mut nonce = [0; 8];
        crate::platforms::process::entropy(&mut nonce).unwrap();
        let path = std::env::temp_dir().join(format!(
            "aether-apksig-cache-{label}-{:016x}",
            u64::from_ne_bytes(nonce)
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn signature_cache_roundtrips_and_skips_verifier() {
        let home = temp_cache_home("hit");
        let dir = open_cache_dir(&home, true).unwrap();
        let sig = VerifiedSignature {
            scheme: Scheme::V3,
            sha256: APK.into(),
            signers: vec![SIGNER.into()],
            lineage: vec![(OLD.into(), 23), (SIGNER.into(), 31)],
        };
        write_cached(&dir, APK, Some(&sig));
        assert_eq!(
            verify_snapshot_cached(b"apk-bytes", APK, false, Some(&dir)).unwrap(),
            Some(sig.clone())
        );
        assert_eq!(
            verify_snapshot_cached(b"apk-bytes", APK, true, Some(&dir)).unwrap(),
            Some(sig)
        );
        // File cache-hit path skips reading the file altogether.
        let empty = home.join("empty.apk");
        fs::write(&empty, b"").unwrap();
        let file = File::open(&empty).unwrap();
        assert!(read_cached(&dir, APK, false).is_some());
        #[cfg(feature = "keystore")]
        assert!(verify_file_with_digest(&file, "not-a-hex-digest").is_err());
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn signature_cache_never_promotes_storage_v1_to_verified() {
        let home = temp_cache_home("v1");
        let dir = open_cache_dir(&home, true).unwrap();
        write_cached(&dir, APK, None);
        assert_eq!(read_cached(&dir, APK, true), Some(None));
        assert_eq!(read_cached(&dir, APK, false), None);
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn signature_cache_fails_closed_on_tampering_and_loose_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let home = temp_cache_home("tamper");
        let dir = open_cache_dir(&home, true).unwrap();
        let valid = format_cache_entry(
            APK,
            Some(&VerifiedSignature {
                scheme: Scheme::V2,
                sha256: APK.into(),
                signers: vec![SIGNER.into()],
                lineage: Vec::new(),
            }),
        );
        for bad in [
            valid.replace(APKSIG, OLD),
            valid.replace(&format!("SHA256={APK}"), &format!("SHA256={OLD}")),
            format!("{valid}extra=1\n"),
            valid.replace("KIND=verified", "KIND=storage-v1"),
            "corrupt".to_owned(),
        ] {
            crate::platforms::private_files::publish(&dir, APK.as_bytes(), bad.as_bytes(), true)
                .unwrap();
            assert_eq!(read_cached(&dir, APK, false), None, "{bad}");
            assert_eq!(read_cached(&dir, APK, true), None, "{bad}");
        }
        // Loose file mode must fail closed.
        crate::platforms::private_files::publish(&dir, APK.as_bytes(), valid.as_bytes(), true)
            .unwrap();
        let entry = home.join("Library/Application Support/Aether/Caches/apksig-v1").join(APK);
        fs::set_permissions(&entry, fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(read_cached(&dir, APK, false), None);
        // Symlink entry must fail closed.
        fs::remove_file(&entry).unwrap();
        let target = home.join("target");
        fs::write(&target, valid.as_bytes()).unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o600)).unwrap();
        std::os::unix::fs::symlink(&target, &entry).unwrap();
        assert_eq!(read_cached(&dir, APK, false), None);
        // Group-writable cache dir must be refused.
        let cache_path = home.join("Library/Application Support/Aether/Caches/apksig-v1");
        fs::set_permissions(&cache_path, fs::Permissions::from_mode(0o775)).unwrap();
        assert!(open_cache_dir(&home, false).is_err());
        fs::remove_dir_all(&home).unwrap();
    }
}
