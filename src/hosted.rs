//! Private hosted worker entry points. The differential harness reuses the
//! adapters with its own dispatch and Android reference transport.
use sha2::{Digest, Sha256};
#[cfg(test)]
use std::fmt::Write;
use std::{path::Path, process::ExitCode};

const DEVICE_DIR: &str = "/data/local/tmp/aether-diff";
fn root() -> &'static Path {
    aether::activity::runtime_root()
}
fn sha256(bytes: &[u8]) -> String {
    digest_hex(&Sha256::digest(bytes))
}
fn digest_hex(bytes: &[u8]) -> String {
    let mut output = Vec::with_capacity(bytes.len() * 2);
    aether::append_hex(&mut output, bytes);
    String::from_utf8(output).expect("hexadecimal digits are ASCII")
}

// These four LAB entry points share the base property image. Hosted ART
// receives its actual entry DEX separately from the verified worker profile.
fn session_file(path: &str) -> bool {
    !matches!(
        path.strip_prefix("/data/local/tmp/aether-diff/"),
        Some("m03-probe.dex" | "m03-references.dex" | "m03-barriers.dex" | "m03-memory.dex")
    )
}

fn publish_session_snapshot(
    directory: &Path,
    mutable: &[&str],
) -> Result<(), Box<dyn std::error::Error>> {
    let counts = bionic_resources::publish_selected(directory, mutable, session_file)?;
    if [aether::launch_keys::TEST_ACTIVATION_TRACE, aether::launch_keys::TEST_ARTIFACT_IO]
        .iter()
        .any(|key| std::env::var_os(key).as_deref() == Some("1".as_ref()))
    {
        eprintln!(
            "session-snapshot files={} bytes={} omitted={}",
            counts.files, counts.bytes, counts.omitted
        );
    }
    Ok(())
}

// The two native services have no Java classpath. Preserve the common
// linker dependencies, even when a basename has multiple namespace owners.
fn native_file(path: &str) -> bool {
    if [".jar", ".apk", ".dex"]
        .iter()
        .any(|suffix| path.ends_with(suffix))
    {
        return false;
    }
    let Some((parent, name)) = path.rsplit_once('/') else {
        return true;
    };
    !name.ends_with(".so")
        || matches!(name, "libbase.so" | "libc++.so")
        || !matches!(
            parent,
            "/apex/com.android.art/lib64"
                | "/apex/com.android.adservices/lib64"
                | "/apex/com.android.extservices/lib64"
        )
}

fn publish_native_snapshot(
    directory: &Path,
    mutable: &[&str],
) -> Result<(), Box<dyn std::error::Error>> {
    let sample = std::env::var_os(aether::launch_keys::TEST_ACTIVATION_TRACE).as_deref() == Some("1".as_ref());
    let start = sample.then(std::time::Instant::now);
    let counts = bionic_resources::publish_selected(directory, mutable, native_file)?;
    if let Some(start) = start {
        eprintln!(
            "native-snapshot files={} bytes={} jars={} dso={} dso_bytes={} omitted={} wall_ns={}",
            counts.files,
            counts.bytes,
            counts.jars,
            counts.dso,
            counts.dso_bytes,
            counts.omitted,
            start.elapsed().as_nanos()
        );
    }
    Ok(())
}

// The shared worker currently also defines laboratory-only observers.
// They have no dispatch entries in this binary.
#[allow(dead_code)]
#[path = "../tests/differential/bionic_resources.rs"]
mod bionic_resources;
#[allow(dead_code)]
#[path = "../tests/differential/m03.rs"]
mod m03;

// Only the hosted supervisor supplies this pair. Never reinterpret the
// Binder socket or a standard stream as the private trace descriptor.
fn traced_health(channel: &str, trace: &str) -> Result<(), Box<dyn std::error::Error>> {
    use std::os::fd::{AsRawFd, FromRawFd};
    let channel = m03::inherited_policy_stream(channel)?;
    let fd: i32 = trace.parse()?;
    if fd < 3 || fd == channel.as_raw_fd() {
        return Err("invalid health trace descriptor".into());
    }
    // SAFETY: F_GETFL only queries a descriptor number. Nothing is adopted
    // unless the output has the exact write-only append access we granted.
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 || flags & (libc::O_ACCMODE | libc::O_APPEND) != libc::O_WRONLY | libc::O_APPEND {
        return Err("invalid health trace access".into());
    }
    // SAFETY: inherit_private_fd transferred this distinct file exactly
    // once at spawn. File closes it on every return, including failed setup.
    let file = unsafe { std::fs::File::from_raw_fd(fd) };
    if !file.metadata()?.is_file() {
        return Err("invalid health trace output".into());
    }
    Ok(aether::activity::traced_health(channel, file)?)
}

pub(crate) fn run() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(2).collect();
    let Some((role, rest)) = args.split_first() else {
        return ExitCode::from(2);
    };
    match role.as_str() {
        #[cfg(feature = "keystore")]
        "launch-client" => {
            let [channel, digest] = rest else {
                return ExitCode::from(2);
            };
            match m03::inherited_policy_stream(channel)
                .and_then(|stream| Ok(aether::activity::launch_client(stream, digest)?))
            {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("launch-client: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        // An app that another one uses. It outlives who asked for it.
        #[cfg(feature = "keystore")]
        "background-session" => {
            let (package, trace) = match rest {
                [package] => (package, false),
                [package, option] if option == "--trace" => (package, true),
                _ => return ExitCode::from(2),
            };
            match aether::activity::open_in_background(package, trace) {
                Ok(_) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("background-session {package}: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        // Every service and the app leave with the domain.
        #[cfg(feature = "keystore")]
        "session-broker" => {
            // SAFETY: the sealed Core command transfers its private descriptors
            // to this single-use process before any worker or guest starts.
            match unsafe { aether::activity::session_broker(rest) } {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    let _ = std::io::Write::write_fmt(
                        &mut std::io::stderr(), format_args!("session-broker: {error}\n"),
                    );
                    ExitCode::FAILURE
                }
            }
        }
        "binder-domain" => match aether::execution::process::follow_parent() {
            Ok(()) => m03::broker(rest),
            Err(error) => {
                eprintln!("binder-domain: {error}");
                ExitCode::FAILURE
            }
        },
        "keystore" => m03::keystore(rest),
        "gatekeeperd" => m03::gatekeeper(rest),
        "audioserver" => m03::audioserver(rest),
        "netd" => m03::netd(rest),
        "storaged" => m03::storaged(rest),
        "vold" => m03::vold(rest),
        "installd" => {
            aether::stages::inherit();
            aether::stages::mark("process.main");
            m03::installd(rest)
        }
        "lmkd" => m03::lmkd(rest),
        "graphics-allocator" => m03::graphics_allocator(rest),
        "health" => {
            let [channel, trace] = rest else {
                return m03::health(rest);
            };
            match traced_health(channel, trace) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("health: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        "linux-launch"
            if matches!(
                rest.first().map(String::as_str),
                Some("binder-service-manager" | "dex-high-heap" | "apex-service" | "artd")
            ) =>
        {
            aether::stages::inherit();
            aether::stages::mark("process.main");
            if rest[0] == "dex-high-heap"
                && let Err(error) = aether::activity::prepare_art_descriptors()
            {
                eprintln!("ART descriptor limit: {error}");
                return ExitCode::FAILURE;
            }
            m03::child(rest)
        }
        _ => {
            eprintln!("papel hospedado inválido: {role}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosted_snapshot_excludes_only_lab_entries() -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("session-filter-{}", std::process::id()));
        std::fs::create_dir(&dir)?;
        let manifest = dir.join("manifest.txt");
        let mut rows = String::new();
        for suffix in ["probe", "references", "barriers", "memory"] {
            let path = format!("{DEVICE_DIR}/m03-{suffix}.dex");
            assert!(!session_file(&path));
            assert!(session_file(&format!("{path}.bak")));
            assert!(session_file(&format!("/else/m03-{suffix}.dex")));
            writeln!(rows, "file {path} {}\nfs {path} unused", sha256(b"lab")).unwrap();
        }
        assert!(session_file(
            "/data/local/tmp/aether-diff/m05-framework.dex"
        ));
        std::fs::write(&manifest, rows)?;
        let counts = bionic_resources::publish_selected(&dir, &[], session_file).unwrap();
        assert_eq!((counts.omitted, counts.files, counts.bytes), (4, 0, 0));
        assert!(bionic_resources::publish_snapshot(&dir).is_err());
        for row in [
            "alias /x /data/local/tmp/aether-diff/m03-memory.dex",
            "alias /data/local/tmp/aether-diff/m03-probe.dex /x",
        ] {
            std::fs::write(&manifest, row)?;
            assert!(
                publish_session_snapshot(&dir, &[])
                    .unwrap_err()
                    .to_string()
                    .contains("alias")
            );
        }
        std::fs::write(
            &manifest,
            format!("file /retained.dex {}\n", sha256(b"good")),
        )?;
        std::fs::write(dir.join("retained.dex"), b"changed")?;
        assert!(
            publish_session_snapshot(&dir, &[])
                .unwrap_err()
                .to_string()
                .contains("divergente")
        );
        std::fs::remove_dir_all(dir)
    }

    #[test]
    fn native_workers_keep_linker_and_service_dependencies() {
        for path in [
            "/system/lib64/libbinder.so",
            "/system/lib64/libartpalette-system.so",
            "/apex/com.android.runtime/lib64/bionic/libc.so",
            "/apex/com.android.art/lib64/libbase.so",
            "/apex/com.android.art/lib64/libc++.so",
            "/apex/com.android.i18n/lib64/libicu.so",
            "/apex/apex-info-list.xml",
            "/system/apex/com.android.art.apex",
            "/proc/mounts",
        ] {
            assert!(native_file(path), "{path}");
        }
        for path in [
            "/system/framework/location.jar",
            "/system/app/example.apk",
            "/data/local/tmp/example.dex",
            "/apex/com.android.art/lib64/libart.so",
            "/apex/com.android.adservices/lib64/libhpke_jni.so",
            "/apex/com.android.extservices/lib64/libtflite_support_classifiers_native.so",
        ] {
            assert!(!native_file(path), "{path}");
        }
    }

    #[test]
    fn native_statfs_requires_a_previously_exported_directory() -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("native-statfs-{}", std::process::id()));
        std::fs::create_dir(&dir)?;
        let guest = "/data/system";
        std::fs::create_dir_all(dir.join("data/system"))?;
        let manifest = dir.join("manifest.txt");
        let stat =
            include_str!("../tests/fixtures/system-server/data-system-statfs.android15").trim();
        let geometry = format!("fs {guest} {stat}\n");
        std::fs::write(&manifest, &geometry)?;
        let error = publish_native_snapshot(&dir, &[]).unwrap_err().to_string();
        assert!(
            error.contains("/data/system: filesystem sem recurso publicado"),
            "{error}"
        );
        std::fs::write(&manifest, format!("dir {guest} 1000 1000\n{geometry}"))?;
        publish_native_snapshot(&dir, &[]).unwrap();
        std::fs::remove_dir_all(dir)
    }

    #[test]
    fn native_projection_never_opens_omitted_files_or_trusts_bad_dependencies()
    -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("native-projection-{}", std::process::id()));
        std::fs::create_dir(&dir)?;
        let manifest = dir.join("manifest.txt");
        std::fs::write(&manifest, format!("file /missing.jar {}\n", sha256(b"jar")))?;
        let counts = bionic_resources::publish_selected(&dir, &[], native_file).unwrap();
        assert_eq!((counts.omitted, counts.files, counts.bytes), (1, 0, 0));
        assert!(bionic_resources::publish_snapshot(&dir).is_err());
        std::fs::write(&manifest, "alias /visible /missing.jar\n")?;
        assert!(publish_native_snapshot(&dir, &[]).is_err());
        std::fs::write(
            &manifest,
            format!("file /retained.so {}\n", sha256(b"good")),
        )?;
        std::fs::write(dir.join("retained.so"), b"changed")?;
        assert!(
            publish_native_snapshot(&dir, &[])
                .unwrap_err()
                .to_string()
                .contains("divergente")
        );
        std::fs::remove_dir_all(dir)
    }
}
