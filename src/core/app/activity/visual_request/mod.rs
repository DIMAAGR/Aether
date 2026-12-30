//! One private channel per visual session. The Android adapter can report
//! readiness and observed identities, but cannot choose the requested window.
//! The facade retains both kinds of proof. Only a live InstalledCode belongs
//! to a launch request, and only dispatch speaks to the adapter.
mod code;
mod dispatch;

use super::*;
use std::sync::{Arc, OnceLock};

#[cfg(test)]
use code::revalidate_code;
pub(super) use code::{
    installed_file, installed_libraries, read_apk_snapshot, revalidate_setup, verified_code,
    verified_package, verify_apk,
};

#[derive(Clone, Default)]
pub(super) struct Decisions {
    pub receipt: install_receipt::Grant,
    pub trace: bool,
    pub pending: Arc<std::sync::Mutex<Option<package_cache::Pending>>>,
    pub setup: Option<Arc<package_cache::Setup>>,
    pub cache: Arc<OnceLock<bool>>,
    pub dispatch: binder_domain::DispatchGate,
}

impl Decisions {
    pub(super) fn bind_packages(&self, pending: package_cache::Pending) -> io::Result<()> {
        let mut slot = self.pending.lock().map_err(|_| DENIED)?;
        if slot.is_some() || self.cache.get().is_some() {
            return Err(DENIED.into());
        }
        *slot = Some(pending);
        Ok(())
    }

    pub(super) fn cache_decision(
        &self,
        volume: &File,
        owner: [u8; 16],
        logs: &Path,
        recovery_code: Option<&InstalledCode>,
    ) -> io::Result<[u8; 2]> {
        if self.cache.get().is_some() || identity(volume)? != owner {
            return Err(DENIED.into());
        }
        let result = reuse::measure(self.trace, logs, "cache", || {
            let pending = self
                .pending
                .lock()
                .map_err(|_| DENIED)?
                .take()
                .ok_or(DENIED)?;
            let cold = self.trace
                && std::env::var_os("AETHER_COUNTER_COLD_SCAN").as_deref() == Some("1".as_ref());
            pending.prepare(volume, owner, logs, cold, recovery_code)
        })?;
        self.cache.set(result[1] != 0).map_err(|_| DENIED)?;
        Ok(result)
    }
}

const DENIED: io::ErrorKind = io::ErrorKind::PermissionDenied;
const INODE: &std::ffi::CStr = c"aether.android.inode";
const DATA_LABEL: &[u8] = b"10009 10009 700 u:object_r:app_data_file:s0:c9,c256,c512,c768";

#[derive(Debug, PartialEq)]
pub(super) enum VisualOutcome {
    Complete,
    OwnerLost,
}

pub(super) struct Hosted<'a> {
    pub record: Option<&'a Record>,
    pub projection: &'a app_snapshot::Projection,
    pub logs: &'a Path,
    pub decisions: &'a Decisions,
    pub counter_text: bool,
}

pub(super) struct VisualRequest {
    code: InstalledCode,
    interactive: bool,
    generation: [u8; 16],
}

/// The verified file and its original identity stay together until admission.
pub(super) struct InstalledCode {
    app: AdmittedApp,
    version: fs::Metadata,
    installed: File,
    /// In the order of `AdmittedApp::splits`.
    splits: Vec<(File, fs::Metadata)>,
}

/// A stopped package's physical code proof, held under its volume lease.
/// It carries no launch principal or permission to dispatch a worker.
pub(super) struct VerifiedPackage {
    installed: File,
    version: fs::Metadata,
}

impl VisualRequest {
    pub(super) fn acquire(
        volume: &File,
        digest: &str,
        interactive: bool,
        generation: [u8; 16],
    ) -> io::Result<Self> {
        let app = AdmittedApp::from_digest(digest).ok_or(DENIED)?;
        // Installed code only. Never open CE application data during preparation.
        Ok(Self {
            code: InstalledCode::acquire(volume, app)?,
            interactive,
            generation,
        })
    }
}

#[cfg(test)]
pub(super) use tests::with_installed_code;

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, symlink};

    pub(in super::super) fn with_installed_code(
        check: impl FnOnce(&Path, &volume::Lease, InstalledCode) -> io::Result<()>,
    ) -> io::Result<()> {
        fixture(|root, _, request| {
            let parent = File::open(root.parent().unwrap())?;
            let lease = volume::Lease::acquire(&parent, false)?;
            check(root, &lease, request.code)
        })
    }

    fn fixture(
        check: impl FnOnce(&Path, &File, VisualRequest) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut generation = [0; 16];
        process::entropy(&mut generation)?;
        let base = std::env::temp_dir().join(format!(
            "quickcore-{:032x}",
            u128::from_ne_bytes(generation)
        ));
        fs::DirBuilder::new().mode(0o700).create(&base)?;
        let parent = base;
        let base = parent.join("volume");
        fs::DirBuilder::new().mode(0o700).create(&base)?;
        fs::DirBuilder::new()
            .mode(0o700)
            .create(base.join("data"))?;
        let volume = File::open(&base)?;
        let app = VisualFixture::Counter.app();
        let package = base
            .join("data/app/~~slot")
            .join(format!("{}-slot", app.package()));
        fs::create_dir_all(&package)?;
        private_files::publish(
            &File::open(&package)?,
            b"base.apk",
            b"private fixture",
            false,
        )?;
        let installed = installed_file(&volume, app.package())?;
        private_files::set_attribute(
            &installed,
            INODE,
            b"1000 1000 644 u:object_r:apk_data_file:s0",
        )?;
        verify_apk(&installed, &volume, &sha256_hex(b"private fixture"))?;
        let result = check(
            &base,
            &volume,
            VisualRequest {
                code: InstalledCode {
                    splits: Vec::new(),
                    app,
                    version: installed.metadata()?,
                    installed,
                },
                interactive: true,
                generation,
            },
        );
        fs::remove_dir_all(parent)?;
        result
    }

    #[test]
    fn finish_is_bound_to_one_admitted_activity_and_order() -> io::Result<()> {
        for fault in [
            "",
            "replay",
            "pid",
            "generation",
            "eof",
            "negative",
            "retired",
            "early",
            "lost",
            "lost-after-finish",
            "lost-before-attach",
            "lost-other-pid",
            "lost-generation",
            "wrong-child",
        ] {
            fixture(|root, volume, plan| {
                let owner = [7; 16];
                private_files::publish(volume, b"identity", &owner, false)?;
                let (mut core, mut peer) = UnixStream::pair()?;
                for stage in *b"AFD" {
                    if fault == "eof" && stage == b'D' {
                        break;
                    }
                    let mut frame = plan.generation.to_vec();
                    if matches!(fault, "generation" | "lost-generation") && stage == b'F' {
                        frame[0] ^= 1;
                    }
                    frame.push(match (fault, stage) {
                        ("replay", b'D') => b'F',
                        ("early", b'A') => b'F',
                        ("lost-before-attach", b'A')
                        | ("lost" | "lost-other-pid" | "lost-generation", b'F')
                        | ("lost-after-finish", b'D') => b'L',
                        _ => stage,
                    });
                    let pid: i32 = match (fault, stage) {
                        ("pid" | "lost-other-pid", b'F') => 32,
                        ("negative", _) => -1,
                        _ => 31,
                    };
                    frame.extend(pid.to_le_bytes());
                    peer.write_all(&frame)?;
                    if frame[16] == b'L' {
                        break;
                    }
                }
                peer.shutdown(std::net::Shutdown::Write)?;
                if fault == "retired" {
                    private_files::remove(volume, b"identity")?;
                }
                let result = plan.supervise_finish(
                    &mut core,
                    root,
                    volume,
                    &owner,
                    Some(if fault == "wrong-child" { 32 } else { 31 }),
                    None,
                );
                match fault {
                    "" => assert_eq!(result?, VisualOutcome::Complete),
                    "lost" | "lost-after-finish" => assert_eq!(result?, VisualOutcome::OwnerLost),
                    _ => assert!(result.is_err(), "{fault}: {result:?}"),
                }
                core.shutdown(std::net::Shutdown::Write)?;
                let mut replies = Vec::new();
                peer.read_to_end(&mut replies)?;
                assert_eq!(replies == b"AFD", fault.is_empty());
                assert_eq!(replies == b"AL", fault == "lost");
                assert_eq!(replies == b"AFL", fault == "lost-after-finish");
                Ok(())
            })?;
        }
        Ok(())
    }

    #[test]
    fn visual_plan_is_generation_package_and_mode_scoped() -> io::Result<()> {
        fixture(|_, _, mut plan| {
            for app in AdmittedApp::all() {
                plan.code.app = app;
                let mut wire = [0; 81];
                wire[..16].copy_from_slice(&plan.generation);
                wire[16..80].copy_from_slice(app.digest().as_bytes());
                wire[80] = 1;
                assert_eq!(plan.selector(&wire)?, 9);
                for i in [0, 15, 16, 79, 80] {
                    let mut other = wire;
                    other[i] ^= 1;
                    assert!(plan.selector(&other).is_err());
                }
            }
            Ok(())
        })
    }

    #[test]
    fn setup_rechecks_bytes_label_and_binding_before_refreshing_status() -> io::Result<()> {
        for fault in ["metadata", "content", "label", "renamed", "mtime"] {
            fixture(|root, volume, plan| {
                let path = root.join(format!(
                    "data/app/~~slot/{}-slot/base.apk",
                    plan.code.app.package()
                ));
                let file = &plan.code.installed;
                match fault {
                    "metadata" => private_files::set_attribute(file, c"aether.test.note", b"test")?,
                    "label" => private_files::set_attribute(file, INODE, b"changed")?,
                    "renamed" => {
                        fs::rename(&path, path.with_extension("old"))?;
                        fs::write(&path, b"private fixture")?;
                    }
                    "mtime" => file.set_modified(std::time::UNIX_EPOCH)?,
                    _ => {
                        fs::write(&path, b"changed fixture")?;
                        file.set_modified(plan.code.version.modified()?)?;
                    }
                }
                let result = revalidate_code(
                    volume,
                    plan.code.app,
                    file,
                    &plan.code.version,
                    &sha256_hex(b"private fixture"),
                );
                if fault == "metadata" {
                    let refreshed = result?;
                    private_files::set_attribute(file, INODE, b"changed")?;
                    assert!(package_cache::same_version(&refreshed, &file.metadata()?).is_err());
                } else {
                    assert!(result.is_err(), "{fault}");
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    #[test]
    fn dispatch_gate_requires_same_live_owner_and_code_at_write() -> io::Result<()> {
        for fault in ["ok", "removed", "renamed", "owner", "updated"] {
            fixture(|root, volume, request| {
                let owner = [7; 16];
                private_files::publish(volume, b"identity", &owner, false)?;
                let path = root.join(format!(
                    "data/app/~~slot/{}-slot/base.apk",
                    request.code.app.package()
                ));
                match fault {
                    "updated" => {
                        let old = path.metadata()?.modified()?;
                        fs::write(&path, b"changed fixture")?;
                        File::open(&path)?.set_modified(old)?;
                    }
                    "removed" => fs::remove_file(&path)?,
                    "renamed" => {
                        fs::rename(&path, path.with_extension("old"))?;
                        fs::write(&path, b"private fixture")?;
                    }
                    "owner" => {
                        private_files::publish(volume, b"identity", &[9; 16], true)?;
                    }
                    _ => (),
                }
                assert_eq!(
                    request
                        .code
                        .verify_dispatch_target(root, volume, &owner)
                        .is_ok(),
                    fault == "ok"
                );
                Ok(())
            })?;
        }
        Ok(())
    }

    #[test]
    fn dispatch_requires_the_live_plan_after_user_resolution() -> io::Result<()> {
        fixture(|root, _, plan| {
            let selector = 9;
            let mut receipt = [selector; 17];
            receipt[..16].copy_from_slice(&plan.generation);
            plan.check_dispatch(&receipt, selector)?;
            for i in [0, 15, 16] {
                let mut stale = receipt;
                stale[i] ^= 1;
                assert!(plan.check_dispatch(&stale, selector).is_err());
            }
            let path = root.join(format!(
                "data/app/~~slot/{}-slot/base.apk",
                plan.code.app.package()
            ));
            fs::remove_file(path)?;
            assert!(plan.check_dispatch(&receipt, selector).is_err());
            Ok(())
        })
    }

    #[test]
    fn installd_witness_matches_only_this_volume_and_one_app() -> io::Result<()> {
        fixture(|root, volume, plan| {
            let data = root.join("data").metadata()?;
            let mut frame = b"ICE1".to_vec();
            frame.extend(data.dev().to_le_bytes());
            frame.extend(data.ino().to_le_bytes());
            frame.extend(b"APP1");
            frame.extend([0x19, 0x27, 0, 0, 35, 0, 0, 0]);
            frame.extend(13u64.to_le_bytes());
            frame.extend(17u64.to_le_bytes());
            frame.extend(b"dev.aether.probes.counter");
            let check = |record: &[u8], replace: bool| -> io::Result<()> {
                let grant = install_receipt::Grant::default();
                let mut sender = grant.issue()?;
                assert!(grant.issue().is_err());
                sender.write_all(record)?;
                drop(sender);
                let witness = grant.register(volume);
                assert!(grant.register(volume).is_err());
                if replace {
                    fs::rename(root.join("data"), root.join("old"))?;
                    fs::create_dir(root.join("data"))?;
                }
                witness?.consume(volume, plan.code.app, 13, 17)
            };
            check(&frame, false)?;
            let mut other = frame.clone();
            other[20..24].copy_from_slice(b"OPN1");
            assert!(check(&other, false).is_err());
            for i in 0..frame.len() {
                assert!(check(&frame[..i], false).is_err());
                let mut bad = frame.clone();
                bad[i] ^= 1;
                assert!(check(&bad, false).is_err());
            }
            assert!(check(&[&frame[..], &frame[20..]].concat(), false).is_err());
            assert!(check(&frame, true).is_err());
            Ok(())
        })
    }

    #[test]
    fn direct_storage_requires_live_installd_and_matching_app_data() -> io::Result<()> {
        for fault in [
            "ok",
            "label",
            "owner",
            "inodes",
            "cancel",
            "apk",
            "late_apk",
            "late_ce",
            "reversed_record",
            "endpoint",
            "creation",
            "missing_ce",
            "missing_de",
        ] {
            fixture(|root, volume, request| {
                let owner = [5; 16];
                private_files::publish(volume, b"identity", &owner, false)?;
                let code = request.code;
                let dir = |path: &str| -> io::Result<u64> {
                    let path = root.join(path).join(code.app.package());
                    fs::create_dir_all(&path)?;
                    let data = File::open(&path)?;
                    private_files::set_attribute(
                        &data,
                        INODE,
                        if fault == "label" {
                            b"wrong"
                        } else {
                            DATA_LABEL
                        },
                    )?;
                    Ok(data.metadata()?.ino())
                };
                let ce = dir("data/data")?;
                let de = dir("data/user_de/0")?;
                let grant = install_receipt::Grant::default();
                let mut writer = grant.issue()?;
                let data = root.join("data").metadata()?;
                writer.write_all(b"ICE1")?;
                writer.write_all(&data.dev().to_le_bytes())?;
                writer.write_all(&data.ino().to_le_bytes())?;
                let witness = grant.register(volume)?;
                if fault != "cancel" {
                    writer.write_all(if fault == "creation" {
                        b"APP1"
                    } else {
                        b"OPN1"
                    })?;
                    writer.write_all(&10009_i32.to_le_bytes())?;
                    writer.write_all(&35_i32.to_le_bytes())?;
                    writer.write_all(&ce.to_le_bytes())?;
                    writer.write_all(&if fault == "inodes" { ce } else { de }.to_le_bytes())?;
                    writer.write_all(code.app.package().as_bytes())?;
                }
                writer.shutdown(std::net::Shutdown::Write)?;
                if matches!(fault, "missing_ce" | "missing_de") {
                    let path = if fault == "missing_ce" {
                        "data/data"
                    } else {
                        "data/user_de/0"
                    };
                    fs::rename(
                        root.join(path).join(code.app.package()),
                        root.join("detached"),
                    )?;
                }
                if fault == "owner" {
                    private_files::publish(volume, b"identity", &[4; 16], true)?;
                }
                if fault == "apk" {
                    private_files::set_attribute(&code.installed, INODE, b"wrong")?;
                }
                let mut peer = None;
                let app = code.app();
                let sealed = if fault == "reversed_record" {
                    [de, ce]
                } else {
                    [ce, de]
                };
                let result = code.admit_direct(root, volume, &owner, sealed, witness, |pin| {
                    let (client, server) = UnixStream::pair()?;
                    // A concurrent fork may retain the writer until exec.
                    // Require actual EOF within the bound, never WouldBlock.
                    server.set_read_timeout(Some(Duration::from_secs(2)))?;
                    peer = Some(server);
                    match fault {
                        "late_apk" => private_files::set_attribute(&pin.installed, INODE, b"changed")?,
                        "late_ce" => {
                            let path = root.join("data/data").join(app.package());
                            fs::rename(&path, root.join("old_ce"))?;
                            fs::create_dir(&path)?;
                            private_files::set_attribute(&File::open(path)?, INODE, DATA_LABEL)?;
                        }
                        "endpoint" => return Err(io::ErrorKind::BrokenPipe.into()),
                        _ => (),
                    }
                    Ok(client)
                });
                assert_eq!(result.is_ok(), fault == "ok", "{fault}");
                let mut request = Vec::new();
                writer.read_to_end(&mut request)?;
                if matches!(fault, "missing_ce" | "missing_de") {
                    assert!(matches!(&result,Err(e) if e.kind()==io::ErrorKind::NotFound));
                }
                if matches!(
                    fault,
                    "owner" | "label" | "apk" | "missing_ce" | "missing_de" | "reversed_record"
                ) {
                    assert!(request.is_empty());
                } else {
                    assert_eq!(request, b"O");
                }
                assert_eq!(
                    peer.is_some(),
                    matches!(fault, "ok" | "late_apk" | "late_ce" | "endpoint")
                );
                drop(result);
                if let Some(mut peer) = peer {
                    assert_eq!(peer.read(&mut [0])?, 0);
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    #[test]
    fn visual_storage_requires_matching_ce_de_and_installed_code() -> io::Result<()> {
        fixture(|root, volume, plan| {
            let mut proof = [0; 56];
            proof[..16].copy_from_slice(&plan.generation);
            proof[16] = 1;
            proof[24] = plan.code.app.tag() as u8;
            proof[32..40].copy_from_slice(&plan.code.installed.metadata()?.ino().to_le_bytes());
            assert!(plan.check_storage(volume, proof).is_err());
            for (path, start) in [("data/data", 40), ("data/user_de/0", 48)] {
                let data = root.join(path).join(plan.code.app.package());
                fs::create_dir_all(&data)?;
                let dir = File::open(data)?;
                private_files::set_attribute(&dir, INODE, DATA_LABEL)?;
                proof[start..start + 8].copy_from_slice(&dir.metadata()?.ino().to_le_bytes());
            }
            plan.check_storage(volume, proof)?;
            for i in [0, 16, 24, 32, 40, 48] {
                let mut other = proof;
                other[i] ^= 1;
                assert!(plan.check_storage(volume, other).is_err());
            }
            let path = root.join("data/app/~~slot/dev.aether.probes.counter-slot/base.apk");
            fs::remove_file(&path)?;
            fs::write(&path, b"private fixture")?;
            assert!(plan.check_storage(volume, proof).is_err());
            Ok(())
        })
    }

    #[test]
    fn verified_stopped_code_rejects_another_physical_identity() -> io::Result<()> {
        fixture(|root, volume, plan| {
            let package = plan.code.app.package();
            let digest = sha256_hex(b"private fixture");
            let first = VerifiedPackage::acquire(volume, package, &digest)?;
            let current = VerifiedPackage::acquire(volume, package, &digest)?;
            first.check_current(&current)?;
            fixture(|_, other, _| {
                let independent = VerifiedPackage::acquire(other, package, &digest)?;
                assert!(first.check_current(&independent).is_err());
                Ok(())
            })?;
            let directory = root.join("data/app/~~slot").join(format!("{package}-slot"));
            let apk = directory.join("base.apk");
            fs::rename(&apk, directory.join("retained.apk"))?;
            private_files::publish(
                &File::open(&directory)?,
                b"base.apk",
                b"private fixture",
                false,
            )?;
            let replacement = installed_file(volume, package)?;
            private_files::set_attribute(
                &replacement,
                INODE,
                b"1000 1000 644 u:object_r:apk_data_file:s0",
            )?;
            let current = VerifiedPackage::acquire(volume, package, &digest)?;
            assert_ne!(first.version.ino(), current.version.ino());
            assert!(first.check_current(&current).is_err());
            private_files::set_attribute(&replacement, INODE, b"wrong label")?;
            assert!(VerifiedPackage::acquire(volume, package, &digest).is_err());
            Ok(())
        })
    }

    #[test]
    fn invalid_installation_is_refused_before_android() -> io::Result<()> {
        fixture(|root, volume, plan| {
            let acquire =
                || VisualRequest::acquire(volume, plan.code.app.digest(), true, plan.generation);
            assert!(acquire().is_err());
            let package = root.join("data/app/~~slot/dev.aether.probes.counter-slot");
            let alias = package.with_file_name("dev.aether.probes.counter-other");
            symlink(&package, &alias)?;
            assert!(installed_file(volume, plan.code.app.package()).is_err());
            fs::remove_file(alias)?;
            fs::hard_link(package.join("base.apk"), package.join("alias"))?;
            assert!(
                verify_apk(
                    &installed_file(volume, plan.code.app.package())?,
                    volume,
                    &sha256_hex(b"private fixture")
                )
                .is_err()
            );
            Ok(())
        })
    }

    #[test]
    fn cancelled_visual_plan_grants_nothing() -> io::Result<()> {
        fixture(|root, volume, plan| {
            let (mut core, mut adapter) = UnixStream::pair()?;
            adapter.shutdown(std::net::Shutdown::Write)?;
            assert!(
                plan.authorize(&mut core, root, volume, &[0; 16], None)
                    .is_err()
            );
            drop(core);
            let mut output = Vec::new();
            adapter.read_to_end(&mut output)?;
            assert_eq!(output.len(), 16);
            Ok(())
        })
    }
}
