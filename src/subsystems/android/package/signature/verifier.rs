//! Own the verifier invocation, its scratch directory and protocol. Cache
//! reads are optional and never grant a capability to the caller.
use super::*;

impl VerifiedSignature {
    #[cfg(feature = "keystore")]
    pub(crate) fn who(&self) -> Signers<'_> {
        Signers {
            current: &self.signers,
            lineage: &self.lineage,
        }
    }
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
        include_bytes!("../../../../interfaces/cli/inspect/VerifyApk.java"),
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

pub(super) fn verify_snapshot_cached(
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

pub(in super::super) fn hex_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub(super) fn parse_verified(output: &[u8], expected: &str) -> io::Result<VerifiedSignature> {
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
