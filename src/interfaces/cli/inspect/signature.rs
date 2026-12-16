//! Optional Android 15 SDK diagnostic. Does not issue a launch grant.
use super::exit;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const APKSIG: &str = "71e18adf733f5e112d1f062dbe6b0c2eb439a4d7c773d083c42a703c66f56df1";

fn verify(path: &Path) -> io::Result<i32> {
    let sdk = std::env::var_os("ANDROID_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Android/sdk")))
        .ok_or_else(|| io::Error::other("Android SDK ausente"))?;
    let jar = sdk.join("build-tools/36.1.0/lib/apksigner.jar");
    if !jar.is_absolute()
        || jar.as_os_str().as_encoded_bytes().contains(&b':')
        || jar.metadata()?.len() > 32 << 20
        || Sha256::digest(fs::read(&jar)?)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
            != APKSIG
    {
        return Err(io::Error::other("apksig diferente do SDK fixado"));
    }
    let input = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let meta = input.metadata()?;
    if !meta.is_file() || meta.len() > aether::android::package::MAX_APK_SIZE {
        return Ok(exit::REJECTED);
    }
    let status = Command::new("/usr/bin/java")
        .env_remove("JDK_JAVA_OPTIONS")
        .env_remove("JAVA_TOOL_OPTIONS")
        .env_remove("_JAVA_OPTIONS")
        .args(["-Xmx768m", "--class-path"])
        .arg(jar)
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/interfaces/cli/inspect/VerifyApk.java"
        ))
        .arg(meta.len().to_string())
        .stdin(input)
        .status()?;
    Ok(match status.code() {
        Some(0) => exit::OK,
        Some(3) => exit::REJECTED,
        _ => exit::HOST,
    })
}

pub(crate) fn run(path: &Path) -> i32 {
    verify(path).unwrap_or_else(|err| {
        eprintln!("verificador de assinatura: {err}");
        exit::HOST
    })
}
