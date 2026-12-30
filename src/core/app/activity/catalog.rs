//! Per-installation MAIN/LAUNCHER projection. This is a resolver for the
//! admitted SDK fixtures, never a substitute for Android runtime permission.

use crate::core::constants::android::apk::ARM64_ABI;
use crate::core::constants::units::MIB;
use crate::core::contracts::launch;

use super::*;

const NAME: &[u8] = b"launcher-v1";
const DENIED: io::ErrorKind = io::ErrorKind::PermissionDenied;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub owner: [u8; 16],
    pub app: AdmittedApp,
    pub component: &'static str,
    signer: &'static str,
}

/// The admission profile of AET-062 for one reviewed row. Each refusal names
/// the item. The digest is pinned by the caller and fixes the signer.
pub(in crate::core::app) fn admit(
    app: AdmittedApp,
    apk: &impl crate::android::package::Declares,
) -> Result<(), &'static str> {
    let manifest = apk.manifest();
    if apk.sha256() != app.digest() {
        return Err("digest fora do registro");
    }
    if manifest.package != app.package() {
        return Err("pacote diferente do registro");
    }
    if manifest.version_code != Some(app.version()) {
        return Err("versionCode diferente do registro");
    }
    // installd and zygote carry this value; the row pins it.
    if manifest.target_sdk != Some(app.target_sdk().to_string()) {
        return Err("targetSdkVersion diferente do registro");
    }
    check_visual(apk, manifest, Some(app.launcher())).map(|_| ())
}

/// The shared visual shape, independent of the compiled admission row.
pub(in crate::core::app) fn visual_profile(
    apk: &impl crate::android::package::Declares,
) -> Result<&str, &'static str> {
    check_visual(apk, apk.manifest(), None)
}

// A registered row adds a name constraint to the same visual profile.
// Check the first matching declaration even if a later duplicate is enabled.
fn check_visual<'a>(
    apk: &impl crate::android::package::Declares,
    manifest: &'a crate::android::package::Manifest,
    expected: Option<&str>,
) -> Result<&'a str, &'static str> {
    let launcher = manifest
        .activity_declarations
        .iter()
        .find(|a| Some(&a.name) == manifest.launcher_activity.as_ref())
        .filter(|a| a.enabled);
    let launcher = match expected {
        Some(name) => launcher
            .filter(|a| a.name == name)
            .ok_or("launcher diferente do registro")?,
        None => launcher.ok_or("launcher MAIN/LAUNCHER habilitado ausente")?,
    };
    if let Some(target) = launcher.target_activity.as_ref() {
        if !manifest
            .activity_declarations
            .iter()
            .any(|a| &a.name == target && !a.is_alias)
        {
            return Err("alias do launcher sem Activity alvo declarada");
        }
    } else if launcher.is_alias {
        return Err("alias do launcher sem Activity alvo declarada");
    }
    if manifest.shared_user_id.is_some() {
        return Err("sharedUserId");
    }
    // ADR 110: validate both private (`:sub`) and global (`a.b`) process names
    // against Android 15 rules without permitting reserved platform namespaces.
    // Because `sharedUserId` is refused above, global processes remain strictly
    // isolated to this app's UID and session.
    crate::android::package::app_info::declared_processes(manifest)?;
    if apk.has_native(None) && !apk.has_native(Some(ARM64_ABI)) {
        return Err("código nativo sem arm64-v8a");
    }
    Ok(&launcher.name)
}

/// Whether a stored launcher record is the expected one, the device number
/// (the third field) aside.
fn same_record(stored: &[u8], expected: &str) -> bool {
    // Leave the suffix intact so its separators and field count must also
    // match. Only the device number can differ after remounting the volume.
    fn fields(record: &str) -> Option<[&str; 4]> {
        let mut parts = record.strip_suffix('\n')?.splitn(4, ' ');
        Some([parts.next()?, parts.next()?, parts.next()?, parts.next()?])
    }
    let Ok(stored) = std::str::from_utf8(stored) else {
        return false;
    };
    let (Some([schema, owner, device, tail]), Some([version, id, _, rest])) =
        (fields(stored), fields(expected))
    else {
        return false;
    };
    schema == version && owner == id && device.parse::<u64>().is_ok() && tail == rest
}

/// Whether the launcher record of `dir` is for this code.
pub(super) fn names(dir: &Path, app: AdmittedApp) -> io::Result<bool> {
    let (record, _) = private_files::read_object(&package_cache::directory(dir)?, NAME, 512)?;
    let digest = record.split(|byte| *byte == b' ').nth(4);
    Ok(digest == Some(app.digest().as_bytes()))
}

impl Entry {
    /// The reviewed signer and launcher of an admitted row.
    pub(super) fn pins(app: AdmittedApp) -> io::Result<(&'static str, &'static str)> {
        Ok((app.signer(), app.launcher()))
    }
    /// The package and launcher frames HeadlessServer reads after its visual
    /// selector, as Java modified UTF-8 (ASCII only). Taken from the pinned
    /// record alone, never from the adapter or the application.
    pub(super) fn identity(app: AdmittedApp) -> io::Result<Vec<u8>> {
        let (_, component) = Self::pins(app)?;
        launch::identity(app.package(), component)
    }

    fn pinned(app: AdmittedApp, owner: [u8; 16]) -> io::Result<Self> {
        let (signer, component) = Self::pins(app)?;
        Ok(Self {
            owner,
            app,
            component,
            signer,
        })
    }

    fn inspect(self, bytes: &[u8]) -> io::Result<()> {
        let apk = crate::android::package::inspect(bytes)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.message))?;
        admit(self.app, &apk).map_err(|item| io::Error::new(DENIED, format!("admissão: {item}")))
    }

    #[cfg(test)]
    fn record(self, volume: &File) -> io::Result<String> {
        let meta = volume.metadata()?;
        Ok(self.record_for(meta.dev(), meta.ino()))
    }

    // The directory is the index. Reconstruct the closed schema from the
    // signed profile rather than trusting strings or paths supplied by disk.
    fn record_for(self, device: u64, inode: u64) -> String {
        format!(
            "AET1 {:032x} {} {} {} {} {} {} 1\n",
            u128::from_be_bytes(self.owner),
            device,
            inode,
            self.app.digest(),
            self.signer,
            self.app.package(),
            self.component
        )
    }

    /// The launcher record must be the expected one but for the device
    /// number: APFS assigns it at mount time, so a restart can change it
    /// (AET-171). The volume's inode, which APFS never reuses, still binds it.
    pub(super) fn resolve(
        dir: &File,
        volume: &File,
        app: AdmittedApp,
        bytes: &[u8],
    ) -> io::Result<Self> {
        let digest = sha256_hex(bytes);
        Self::resolve_with_digest(dir, volume, app, &digest, bytes)
    }

    /// Resolves `launcher-v1` reusing a SHA-256 hex digest computed over the
    /// exact runtime APK file. Falls back to `bytes` only if the record is
    /// missing (initial install or migration).
    pub(super) fn resolve_with_digest(
        dir: &File,
        volume: &File,
        app: AdmittedApp,
        digest: &str,
        bytes: &[u8],
    ) -> io::Result<Self> {
        Self::resolve_record(dir, volume, app, digest, Some(bytes))
    }

    /// Administrative operations may inspect an existing binding. Only an
    /// actual opening with authenticated bytes may migrate a missing record.
    #[cfg(feature = "telemetry")]
    pub(super) fn recorded(dir: &File, volume: &File, app: AdmittedApp) -> io::Result<Self> {
        Self::resolve_record(dir, volume, app, app.digest(), None)
    }

    fn resolve_record(
        dir: &File,
        volume: &File,
        app: AdmittedApp,
        digest: &str,
        migration: Option<&[u8]>,
    ) -> io::Result<Self> {
        let entry = Self::pinned(app, identity(dir)?)?;
        if identity(volume)? != entry.owner || digest != app.digest() {
            return Err(DENIED.into());
        }
        // The volume lives on the installation's own file system; the device
        // number recorded with it is not compared (AET-171).
        // Serialize the inode from the very observation that admitted
        // this volume. There is no wait or publication between the two.
        let meta = volume.metadata()?;
        let device = meta.dev();
        if device != dir.metadata()?.dev() {
            return Err(DENIED.into());
        }
        let expected = entry.record_for(device, meta.ino());
        match private_files::read_object(dir, NAME, 512) {
            Ok((data, _)) if same_record(&data, &expected) => {}
            Ok(_) => return Err(DENIED.into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                // First committed install or migration from a pre-catalog volume.
                entry.inspect(migration.ok_or(e)?)?;
                private_files::publish(dir, NAME, expected.as_bytes(), false)?;
            }
            Err(e) => return Err(e),
        }
        Ok(entry)
    }

    /// Setup follows a successful PackageInstaller commit. Rebind the exact
    /// installed code on each pass without granting a worker or touching CE.
    pub(super) fn preparation(
        volume: &File,
        digest: &str,
    ) -> io::Result<(UnixStream, package_cache::Setup)> {
        let app = AdmittedApp::from_digest(digest).ok_or(DENIED)?;
        let setup = package_cache::Setup::new(volume.try_clone()?, app)?;
        let entry = Self::pinned(app, setup.owner)?;
        let (mut sender, receiver) = UnixStream::pair()?;
        entry.send(&mut sender)?;
        Ok((receiver, setup))
    }

    /// Installation precedes any volume owner and any launcher catalog. Read
    /// the published copy once, require its pinned digest and manifest, and
    /// hand the same record as setup to the adapter. It grants no worker.
    pub(super) fn installation(client: &Path, digest: &str) -> io::Result<UnixStream> {
        use std::os::unix::fs::OpenOptionsExt;

        const LIMIT: u64 = 16 * MIB;
        let app = AdmittedApp::from_digest(digest).ok_or(DENIED)?;
        let file = File::options()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(client)?;
        let meta = file.metadata()?;
        if !meta.is_file() || meta.len() > LIMIT {
            return Err(DENIED.into());
        }
        let mut bytes = Vec::new();
        file.take(LIMIT + 1).read_to_end(&mut bytes)?;
        if sha256_hex(&bytes) != app.digest() {
            return Err(DENIED.into());
        }
        // The record carries no owner. The volume identity does not exist yet.
        let entry = Self::pinned(app, [0; 16])?;
        entry.inspect(&bytes)?;
        let (mut sender, receiver) = UnixStream::pair()?;
        entry.send(&mut sender)?;
        Ok(receiver)
    }

    pub(super) fn send(self, channel: &mut impl Write) -> io::Result<()> {
        let frame = launch::catalog(
            self.app.digest(),
            self.signer,
            self.app.package(),
            self.component,
        )?;
        channel.write_all(&frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::package::{ActivityDeclaration, Inventory, Manifest, NativeLibrary};
    use std::os::unix::fs::DirBuilderExt;

    fn declared(name: &str, alias: Option<&str>, enabled: bool) -> ActivityDeclaration {
        ActivityDeclaration {
            name: name.into(),
            is_alias: alias.is_some(),
            enabled,
            target_activity: alias.map(Into::into),
        }
    }

    // An inventory that matches the row: an enabled launcher alias over a
    // declared Activity, a disabled sibling alias and one arm64 library.
    fn matching(app: AdmittedApp) -> Inventory {
        let target = format!("{}.Target", app.package());
        let mut manifest = Manifest::default();
        manifest.package = app.package().into();
        manifest.version_code = Some(app.version());
        manifest.target_sdk = Some(app.target_sdk().to_string());
        manifest.launcher_activity = Some(app.launcher().into());
        manifest.activity_declarations = vec![
            declared(&target, None, true),
            declared(&format!("{target}.Off"), Some(&target), false),
            declared(app.launcher(), Some(&target), true),
        ];
        manifest.processes = vec![app.package().into()];
        Inventory {
            size: 1,
            sha256: app.digest().into(),
            entries: 1,
            manifest,
            dex: vec![],
            native: vec![NativeLibrary {
                abi: "arm64-v8a".into(),
                known_abi: true,
                path: "lib/arm64-v8a/libx.so".into(),
                size: 1,
                stored: true,
                data_offset: 16384,
                sha256: String::new(),
            }],
        }
    }

    #[test]
    fn the_admission_profile_names_each_refusal() {
        let app = VisualFixture::Counter.app();
        assert_eq!(admit(app, &matching(app)), Ok(()));
        let refused = |change: &dyn Fn(&mut Inventory)| {
            let mut inventory = matching(app);
            change(&mut inventory);
            admit(app, &inventory).unwrap_err()
        };
        assert_eq!(
            refused(&|i| i.sha256 = "0".repeat(64)),
            "digest fora do registro"
        );
        assert_eq!(
            refused(&|i| i.manifest.package = "dev.other.app".into()),
            "pacote diferente do registro"
        );
        assert_eq!(
            refused(&|i| i.manifest.version_code = Some(2)),
            "versionCode diferente do registro"
        );
        assert_eq!(
            refused(&|i| i.manifest.version_code = None),
            "versionCode diferente do registro"
        );
        for target in [None, Some("36"), Some("VanillaIceCream")] {
            assert_eq!(
                refused(&|i| i.manifest.target_sdk = target.map(String::from)),
                "targetSdkVersion diferente do registro"
            );
        }
        let off = format!("{}.Target.Off", app.package());
        assert_eq!(
            refused(&|i| i.manifest.launcher_activity = Some(off.clone())),
            "launcher diferente do registro"
        );
        assert_eq!(
            refused(&|i| i.manifest.activity_declarations[2].enabled = false),
            "launcher diferente do registro"
        );
        assert_eq!(
            refused(&|i| drop(i.manifest.activity_declarations.remove(0))),
            "alias do launcher sem Activity alvo declarada"
        );
        assert_eq!(
            refused(&|i| i.manifest.activity_declarations[2].target_activity = None),
            "alias do launcher sem Activity alvo declarada"
        );
        assert_eq!(
            refused(&|i| i.manifest.shared_user_id = Some("android.uid.system".into())),
            "sharedUserId"
        );
        assert_eq!(
            refused(&|i| i.manifest.processes.push("android.uid.system".into())),
            "processo global reservado"
        );
        assert_eq!(
            refused(&|i| i.manifest.processes.push("system".into())),
            "processo global reservado"
        );
        assert_eq!(
            refused(&|i| i.manifest.processes.push("bad_no_dot".into())),
            "processo inválido"
        );
        assert_eq!(
            refused(&|i| i.native[0].abi = "x86_64".into()),
            "código nativo sem arm64-v8a"
        );
        let mut plain = matching(app);
        plain.manifest.activity_declarations = vec![declared(app.launcher(), None, true)];
        plain.manifest.processes = vec![":remote".into(), "org.example.worker".into()];
        plain.native.clear();
        assert_eq!(admit(app, &plain), Ok(()));
    }

    #[test]
    fn catalog_writes_one_complete_frame_and_handles_short_writes() -> io::Result<()> {
        struct Sink {
            bytes: Vec<u8>,
            limit: usize,
            calls: usize,
        }
        impl Write for Sink {
            fn write(&mut self, data: &[u8]) -> io::Result<usize> {
                self.calls += 1;
                let len = data.len().min(self.limit);
                self.bytes.extend_from_slice(&data[..len]);
                Ok(len)
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        for app in AdmittedApp::all() {
            let entry = Entry::pinned(app, [0; 16])?;
            let expected = format!(
                "{} {} {} {}",
                app.digest(),
                app.signer(),
                app.package(),
                app.launcher()
            );
            for limit in [usize::MAX, 3] {
                let mut sink = Sink {
                    bytes: Vec::new(),
                    limit,
                    calls: 0,
                };
                entry.send(&mut sink)?;
                assert_eq!(&sink.bytes[..2], &(expected.len() as u16).to_be_bytes());
                assert_eq!(&sink.bytes[2..], expected.as_bytes());
                assert_eq!(sink.calls, sink.bytes.len().div_ceil(limit));
            }
        }
        Ok(())
    }

    #[test]
    fn identity_frames_carry_the_pinned_package_and_launcher() -> io::Result<()> {
        for app in AdmittedApp::all() {
            let frames = Entry::identity(app)?;
            let (_, component) = Entry::pins(app)?;
            let mut rest = &frames[..];
            for name in [app.package(), component] {
                let (len, tail) = rest.split_at(2);
                let len = u16::from_be_bytes([len[0], len[1]]) as usize;
                assert_eq!(&tail[..len], name.as_bytes());
                rest = &tail[len..];
            }
            assert!(rest.is_empty());
        }
        Ok(())
    }

    #[test]
    fn catalog_entries_are_bound_to_code_volume_environment_and_policy() -> io::Result<()> {
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let root = std::env::temp_dir().join(format!(
            "aether-catalog-{:032x}",
            u128::from_le_bytes(nonce)
        ));
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        let result: io::Result<()> = (|| {
            let dir = File::open(&root)?;
            let entry = Entry::pinned(VisualFixture::Counter.app(), nonce)?;
            for app in AdmittedApp::all() {
                let record = Entry::pinned(app, nonce)?;
                assert_eq!(
                    record.record(&dir)? == entry.record(&dir)?,
                    app == entry.app
                );
                assert!(record.inspect(b"not an APK").is_err());
            }
            private_files::publish(&dir, b"identity", &nonce, false)?;
            let mut wrong = nonce;
            wrong[0] ^= 1;
            assert_ne!(
                Entry::pinned(entry.app, wrong)?.record(&dir)?,
                entry.record(&dir)?
            );
            assert!(Entry::resolve(&dir, &dir, entry.app, b"changed").is_err());
            // A restart may renumber the device; nothing else may change.
            let expected = entry.record(&dir)?;
            let fields: Vec<&str> = expected.trim_end().split(' ').collect();
            let with = |at: usize, value: &str| {
                let mut changed = fields.clone();
                changed[at] = value;
                changed.join(" ") + "\n"
            };
            assert!(same_record(expected.as_bytes(), &expected));
            assert!(same_record(with(2, "16777229").as_bytes(), &expected));
            for (at, value) in [
                (1, "0"),
                (3, "1"),
                (4, "00"),
                (5, "00"),
                (6, "other"),
                (7, "Other"),
            ] {
                assert!(
                    !same_record(with(at, value).as_bytes(), &expected),
                    "field {at}"
                );
            }
            assert!(!same_record(with(2, "x").as_bytes(), &expected));
            assert!(!same_record(expected.trim_end().as_bytes(), &expected));
            assert!(!same_record((expected.clone() + "x").as_bytes(), &expected));
            assert!(!same_record(
                format!("{} 2\n", expected.trim_end()).as_bytes(),
                &expected
            ));
            assert!(!root.join("launcher-v1").exists());
            assert!(Entry::preparation(&dir, entry.app.digest()).is_err());
            assert!(Entry::preparation(&dir, "unknown").is_err());
            let copy = root.join("counter.apk");
            fs::write(&copy, b"not the pinned APK")?;
            assert!(Entry::installation(&copy, entry.app.digest()).is_err());
            assert!(Entry::installation(&copy, "unknown").is_err());
            std::os::unix::fs::symlink(&copy, root.join("alias.apk"))?;
            assert!(Entry::installation(&root.join("alias.apk"), entry.app.digest()).is_err());
            assert!(Entry::installation(&root, entry.app.digest()).is_err());
            Ok(())
        })();
        fs::remove_dir_all(root)?;
        result
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires the signed M06 APKs"]
fn catalog_signed_install_reopen_and_retirement() -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    // The signed SDK fixtures live in the workspace; a third-party APK does not.
    for app in AdmittedApp::all().filter(|app| app.fixture().is_some()) {
        let mut owner = [0; 16];
        process::entropy(&mut owner)?;
        let root = std::env::temp_dir().join(format!(
            "aether-catalog-{:032x}",
            u128::from_le_bytes(owner)
        ));
        let volume_path = root.join("volume");
        fs::DirBuilder::new()
            .mode(0o700)
            .recursive(true)
            .create(&volume_path)?;
        let result: io::Result<()> = (|| {
            let dir = File::open(&root)?;
            let volume = File::open(&volume_path)?;
            let bytes = fs::read(
                essentials()
                    .join("probes/visual/ref-m05-close4")
                    .join(format!("{}.apk", app.stem())),
            )?;
            private_files::publish(&dir, b"identity", &owner, false)?;
            private_files::publish(&volume, b"identity", &owner, false)?;
            let entry = Entry::resolve(&dir, &volume, app, &bytes)?;
            let cached = private_files::read_object(&dir, NAME, 512)?;
            assert_eq!(Entry::resolve(&dir, &volume, app, &bytes)?, entry);
            assert_eq!(private_files::read_object(&dir, NAME, 512)?, cached);
            assert!(Entry::resolve(&dir, &dir, app, &bytes).is_err());
            let mut wrong = bytes.clone();
            wrong[0] ^= 1;
            assert!(Entry::resolve(&dir, &volume, app, &wrong).is_err());
            private_files::publish(&dir, NAME, b"tampered", true)?;
            assert!(Entry::resolve(&dir, &volume, app, &bytes).is_err());
            private_files::remove(&dir, NAME)?;
            std::os::unix::fs::symlink("identity", root.join("launcher-v1"))?;
            assert!(Entry::resolve(&dir, &volume, app, &bytes).is_err());
            // Installation hands the same record as setup, then EOF.
            let copy = root.join(format!("{}.apk", app.stem()));
            fs::write(&copy, &bytes)?;
            let mut installed = Vec::new();
            Entry::installation(&copy, app.digest())?.read_to_end(&mut installed)?;
            let (mut sender, mut receiver) = UnixStream::pair()?;
            entry.send(&mut sender)?;
            drop(sender);
            let mut prepared = Vec::new();
            receiver.read_to_end(&mut prepared)?;
            assert_eq!(installed, prepared);
            let mut wrong = bytes.clone();
            *wrong.last_mut().unwrap() ^= 1;
            fs::write(&copy, &wrong)?;
            assert!(Entry::installation(&copy, app.digest()).is_err());
            Ok(())
        })();
        fs::remove_dir_all(&root)?;
        result?;
    }
    Ok(())
}
