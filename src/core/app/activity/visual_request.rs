//! One private channel per visual session. The Android adapter can report
//! readiness and observed identities, but cannot choose the requested window.
use super::*;
use std::sync::{Arc, OnceLock, Weak};

#[derive(Clone, Default)]
pub(super) struct Decisions {
    pub cache: Arc<OnceLock<bool>>,
    pub dispatch: DispatchGate,
}

// Shared only by the two supervisors in this session. The adapter never
// receives the gate. Only the live owner of the request can publish it.
#[derive(Clone, Default)]
pub(super) struct DispatchGate(Arc<OnceLock<Weak<Dispatch>>>);

struct Dispatch {
    root: std::path::PathBuf,
    volume: File,
    owner: [u8; 16],
    app: VisualFixture,
    installed: File,
}

impl DispatchGate {
    fn publish(
        &self,
        request: &VisualRequest,
        root: &Path,
        volume: &File,
        owner: [u8; 16],
    ) -> io::Result<Arc<Dispatch>> {
        let lease = Arc::new(Dispatch {
            root: root.into(),
            volume: volume.try_clone()?,
            owner,
            app: request.app,
            installed: request.installed.try_clone()?,
        });
        self.0.set(Arc::downgrade(&lease)).map_err(|_| DENIED)?;
        Ok(lease)
    }

    pub(super) fn forward(&self, input: &mut impl Write, byte: u8) -> io::Result<()> {
        let grant = self.0.get().and_then(Weak::upgrade).ok_or(DENIED)?;
        verify_owner(&grant.root, &grant.volume, &grant.owner)?;
        let current = installed_file(&grant.volume, grant.app.package())?.metadata()?;
        let pinned = grant.installed.metadata()?;
        if pinned.nlink() != 1 || (current.dev(), current.ino()) != (pinned.dev(), pinned.ino()) {
            return Err(DENIED.into());
        }
        input.write_all(&[byte])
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
    pub logs: &'a Path,
    pub decisions: &'a Decisions,
    pub counter_text: bool,
}

pub(super) struct VisualRequest {
    app: VisualFixture,
    interactive: bool,
    generation: [u8; 16],
    installed: File,
}

fn installed_file(volume: &File, package: &str) -> io::Result<File> {
    let data = private_files::open_directory(volume, b"data")?;
    let apps = private_files::open_directory(&data, b"app")?;
    let prefix = format!("{package}-");
    let mut found = None;
    for (name, directory) in private_files::entries(&apps)? {
        if !name.starts_with(b"~~") {
            continue;
        }
        if !directory {
            return Err(DENIED.into());
        }
        let bucket = private_files::open_directory(&apps, &name)?;
        for (name, directory) in private_files::entries(&bucket)? {
            if !name.starts_with(prefix.as_bytes()) {
                continue;
            }
            if !directory || found.is_some() {
                return Err(DENIED.into());
            }
            let package = private_files::open_directory(&bucket, &name)?;
            found = Some(private_files::open(
                &package,
                b"base.apk",
                true,
                false,
                false,
            )?);
        }
    }
    found.ok_or_else(|| DENIED.into())
}

fn verify_apk(file: &File, volume: &File, digest: &str) -> io::Result<()> {
    const MAX: u64 = 16 * 1024 * 1024;
    let meta = file.metadata()?;
    let owner = volume.metadata()?;
    if !meta.is_file()
        || meta.len() > MAX
        || meta.nlink() != 1
        || meta.dev() != owner.dev()
        || meta.uid() != owner.uid()
        || meta.mode() & 0o7777 != 0o600
        || private_files::attribute(file, INODE)?.as_deref()
            != Some(b"1000 1000 644 u:object_r:apk_data_file:s0")
    {
        return Err(DENIED.into());
    }
    if !sha256_matches(file, meta.len()..=meta.len(), digest)? {
        return Err(DENIED.into());
    }
    Ok(())
}

pub(super) fn verified_code(volume: &File, app: VisualFixture) -> io::Result<File> {
    let installed = installed_file(volume, app.package())?;
    verify_apk(&installed, volume, app.digest())?;
    Ok(installed)
}

impl VisualRequest {
    pub(super) fn acquire(
        volume: &File,
        digest: &str,
        interactive: bool,
        generation: [u8; 16],
    ) -> io::Result<Self> {
        let app = VisualFixture::from_digest(digest).ok_or(DENIED)?;
        // Installed code only. Never open CE application data during preparation.
        let installed = verified_code(volume, app)?;
        Ok(Self {
            app,
            interactive,
            generation,
            installed,
        })
    }

    fn selector(&self, request: &[u8; 81]) -> io::Result<u8> {
        if request[..16] != self.generation
            || &request[16..80] != self.app.digest().as_bytes()
            || request[80] != u8::from(self.interactive)
        {
            return Err(DENIED.into());
        }
        // HeadlessServer's private selectors 5..8, plus 4 for interactive input.
        Ok(self.app.tag() as u8 + 3 + 4 * u8::from(self.interactive))
    }

    // Separate dispatch to AMS from admission of the actual Zygote worker.
    // The latter must still present matching installed code and CE/DE scope.
    fn check_dispatch(&self, receipt: &[u8; 17], selector: u8) -> io::Result<()> {
        if receipt[..16] != self.generation
            || receipt[16] != selector
            || self.installed.metadata()?.nlink() != 1
        {
            return Err(DENIED.into());
        }
        Ok(())
    }

    fn check_storage(&self, volume: &File, proof: [u8; 56]) -> io::Result<()> {
        let mut fields = proof[16..]
            .chunks_exact(8)
            .map(|b| u64::from_le_bytes(b.try_into().unwrap()));
        let [seq, tag, apk, ce, de] = std::array::from_fn(|_| fields.next().unwrap());
        let pinned = self.installed.metadata()?;
        if proof[..16] != self.generation
            || !(1..1 << 63).contains(&seq)
            || tag != self.app.tag()
            || apk != pinned.ino()
            || pinned.nlink() != 1
            || ce == de
        {
            return Err(DENIED.into());
        }
        let data = private_files::open_directory(volume, b"data")?;
        let users = private_files::open_directory(&data, b"user_de")?;
        for (parent, inode) in [
            (private_files::open_directory(&data, b"data")?, ce),
            (private_files::open_directory(&users, b"0")?, de),
        ] {
            let dir = private_files::open_directory(&parent, self.app.package().as_bytes())?;
            let meta = dir.metadata()?;
            if meta.dev() != pinned.dev()
                || meta.ino() != inode
                || meta.uid() != pinned.uid()
                || private_files::attribute(&dir, INODE)?.as_deref() != Some(DATA_LABEL)
            {
                return Err(DENIED.into());
            }
        }
        Ok(())
    }

    // One owner for the admitted window. The adapter supplies observations,
    // never a different target. No per-input or per-frame traffic.
    fn supervise_finish(
        self,
        channel: &mut UnixStream,
        root: &Path,
        volume: &File,
        owner: &[u8; 16],
        expected_pid: Option<i32>,
    ) -> io::Result<VisualOutcome> {
        let read = |channel: &mut UnixStream, expected| -> io::Result<(u8, i32)> {
            let mut frame = [0; 21];
            channel.read_exact(&mut frame)?;
            let pid = i32::from_le_bytes(frame[17..].try_into().unwrap());
            if frame[..16] != self.generation
                || !(frame[16] == expected || (expected != b'A' && frame[16] == b'L'))
                || pid <= 0
                || expected_pid.is_some_and(|expected| pid != expected)
                || self.installed.metadata()?.nlink() != 1
            {
                return Err(DENIED.into());
            }
            verify_owner(root, volume, owner)?;
            Ok((frame[16], pid))
        };
        let (_, pid) = read(channel, b'A')?;
        channel.write_all(b"A")?;
        // An interactive window can stay open indefinitely. The supervisor
        // closes its only endpoint on cancellation, owner loss or failure.
        channel.set_read_timeout(None)?;
        for stage in *b"FD" {
            let (observed, current) = read(channel, stage)?;
            if current != pid {
                return Err(DENIED.into());
            }
            // Loss consumes this generation and can only report child failure.
            // EOF or a partial message remains a protocol error.
            if observed == b'L' {
                channel.write_all(b"L")?;
                return Ok(VisualOutcome::OwnerLost);
            }
            channel.set_read_timeout(Some(Duration::from_secs(15)))?;
            channel.write_all(&[stage])?;
        }
        Ok(VisualOutcome::Complete)
    }

    pub(super) fn authorize(
        self,
        channel: &mut UnixStream,
        root: &Path,
        volume: &File,
        owner: &[u8; 16],
        hosted: Option<Hosted<'_>>,
    ) -> io::Result<VisualOutcome> {
        // Planning is not admission. Only the final reply allows the app worker.
        channel.write_all(&self.generation)?;
        let mut request = [0; 81];
        channel.read_exact(&mut request)?;
        let selector = self.selector(&request)?;
        verify_owner(root, volume, owner)?;
        channel.write_all(&[selector])?;
        let mut receipt = [0; 17];
        channel.read_exact(&mut receipt)?;
        if let Some(Hosted {
            logs, decisions, ..
        }) = &hosted
        {
            // The adapter holds the volume lock here. Accept no paths, hashes
            // or time values from it. This receipt never authorizes a launch.
            self.check_dispatch(&receipt, b'C')?;
            verify_owner(root, volume, owner)?;
            let decision = package_cache::prepare(volume, *owner, logs)?;
            decisions
                .cache
                .set(decision[1] != 0)
                .map_err(|_| io::ErrorKind::PermissionDenied)?;
            channel.write_all(&decision)?;
            channel.read_exact(&mut receipt)?;
        }
        self.check_dispatch(&receipt, selector)?;
        verify_owner(root, volume, owner)?;
        // Keep the dispatch valid only until the storage response or EOF.
        let dispatch = hosted
            .as_ref()
            .map(|host| host.decisions.dispatch.publish(&self, root, volume, *owner))
            .transpose()?;
        channel.write_all(&[3])?;
        let mut proof = [0; 56];
        channel.read_exact(&mut proof)?;
        drop(dispatch);
        self.check_storage(volume, proof)?;
        admit(channel, root, volume, owner)?;
        if let Some(host) = hosted {
            let mut stage = [0; 17];
            channel.read_exact(&mut stage)?;
            self.check_dispatch(&stage, b'J')?;
            app_snapshot::create(host.logs, &self.installed)?;
            channel.write_all(b"+")?;
            let seq = u64::from_le_bytes(proof[16..24].try_into().unwrap());
            self.check_storage(volume, proof)?;
            verify_owner(root, volume, owner)?;
            let app = app_worker::Worker::start(
                channel,
                &host,
                root,
                &self.installed,
                self.app,
                seq,
                self.interactive,
            )?;
            let pid = app.id();
            return std::thread::scope(|scope| {
                let worker = scope.spawn(move || app.supervise());
                let result = if self.interactive {
                    self.supervise_finish(channel, root, volume, owner, Some(pid))
                } else {
                    Ok(VisualOutcome::Complete)
                };
                if result.is_err() {
                    let _ = channel.shutdown(std::net::Shutdown::Both);
                }
                let collected = worker
                    .join()
                    .map_err(|_| io::Error::other("visual worker monitor failed"))?;
                let outcome = result?;
                collected?;
                Ok(outcome)
            });
        }
        if self.interactive {
            return self.supervise_finish(channel, root, volume, owner, None);
        }
        Ok(VisualOutcome::Complete)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, symlink};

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
        let volume = File::open(&base)?;
        let app = VisualFixture::Counter;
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
                app,
                interactive: true,
                generation,
                installed,
            },
        );
        fs::remove_dir_all(base)?;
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
            for app in VisualFixture::ALL {
                plan.app = app;
                let mut wire = [0; 81];
                wire[..16].copy_from_slice(&plan.generation);
                wire[16..80].copy_from_slice(app.digest().as_bytes());
                wire[80] = 1;
                assert_eq!(plan.selector(&wire)?, app.tag() as u8 + 7);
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
    fn dispatch_gate_requires_same_live_owner_and_code_at_write() -> io::Result<()> {
        for fault in [
            "ok",
            "absent",
            "expired",
            "removed",
            "renamed",
            "owner",
            "duplicate",
        ] {
            fixture(|root, volume, request| {
                let owner = [7; 16];
                private_files::publish(volume, b"identity", &owner, false)?;
                let gate = DispatchGate::default();
                let consumer = gate.clone();
                let path = root.join(format!(
                    "data/app/~~slot/{}-slot/base.apk",
                    request.app.package()
                ));
                let mut lease = None;
                if fault != "absent" {
                    lease = Some(gate.publish(&request, root, volume, owner)?);
                }
                match fault {
                    "expired" => drop(lease.take()),
                    "removed" => fs::remove_file(&path)?,
                    "renamed" => {
                        fs::rename(&path, path.with_extension("old"))?;
                        fs::write(&path, b"private fixture")?;
                    }
                    "owner" => {
                        private_files::publish(volume, b"identity", &[9; 16], true)?;
                    }
                    "duplicate" => assert!(gate.publish(&request, root, volume, owner).is_err()),
                    _ => (),
                }
                let mut sent = Vec::new();
                let result = consumer.forward(&mut sent, 3);
                if matches!(fault, "ok" | "duplicate") {
                    result?;
                    assert_eq!(sent, [3]);
                } else {
                    assert!(result.is_err(), "{fault}");
                    assert!(sent.is_empty());
                }
                drop(lease);
                Ok(())
            })?;
        }
        Ok(())
    }

    #[test]
    fn dispatch_requires_the_live_plan_after_user_resolution() -> io::Result<()> {
        fixture(|root, _, plan| {
            let selector = plan.app.tag() as u8 + 7;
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
                plan.app.package()
            ));
            fs::remove_file(path)?;
            assert!(plan.check_dispatch(&receipt, selector).is_err());
            Ok(())
        })
    }

    #[test]
    fn visual_storage_requires_matching_ce_de_and_installed_code() -> io::Result<()> {
        fixture(|root, volume, plan| {
            let mut proof = [0; 56];
            proof[..16].copy_from_slice(&plan.generation);
            proof[16] = 1;
            proof[24] = plan.app.tag() as u8;
            proof[32..40].copy_from_slice(&plan.installed.metadata()?.ino().to_le_bytes());
            assert!(plan.check_storage(volume, proof).is_err());
            for (path, start) in [("data/data", 40), ("data/user_de/0", 48)] {
                let data = root.join(path).join(plan.app.package());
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
    fn invalid_installation_is_refused_before_android() -> io::Result<()> {
        fixture(|root, volume, plan| {
            let acquire =
                || VisualRequest::acquire(volume, plan.app.digest(), true, plan.generation);
            assert!(acquire().is_err());
            let package = root.join("data/app/~~slot/dev.aether.probes.counter-slot");
            let alias = package.with_file_name("dev.aether.probes.counter-other");
            symlink(&package, &alias)?;
            assert!(installed_file(volume, plan.app.package()).is_err());
            fs::remove_file(alias)?;
            fs::hard_link(package.join("base.apk"), package.join("alias"))?;
            assert!(
                verify_apk(
                    &installed_file(volume, plan.app.package())?,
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
