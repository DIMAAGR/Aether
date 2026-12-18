//! Per-installation MAIN/LAUNCHER projection. This is a resolver for the
//! admitted SDK fixtures, never a substitute for Android runtime permission.
use super::*;

const NAME: &[u8] = b"launcher-v1";
const CERTIFICATES: &str = include_str!("../../../../tests/fixtures/visual-probes/verified.lock");
const DENIED: io::ErrorKind = io::ErrorKind::PermissionDenied;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub owner: [u8; 16],
    pub app: VisualFixture,
    pub component: &'static str,
    signer: &'static str,
}

impl Entry {
    pub(super) fn pins(app: VisualFixture) -> io::Result<(&'static str, &'static str)> {
        let mut pins = CERTIFICATES.lines().filter_map(|row| {
            let mut parts = row.split_ascii_whitespace();
            let hash = parts.next()?;
            let name = parts.next()?;
            let signer = parts.next()?;
            let package = parts.next()?;
            let version = parts.next()?;
            let component = parts.next()?;
            (parts.next().is_none()
                && package == app.package()
                && version == "1"
                && component.starts_with("dev.aether.visualprobes.")
                && component.ends_with("Activity")
                && hash == app.digest()
                && name.strip_suffix(".apk") == Some(app.stem())
                && signer.len() == 64
                && signer.bytes().all(|b| b.is_ascii_hexdigit()))
            .then_some((signer, component))
        });
        let (signer, component) = pins.next().ok_or(DENIED)?;
        if pins.next().is_some() {
            return Err(DENIED.into());
        }
        Ok((signer, component))
    }
    /// The package and launcher frames HeadlessServer reads after its visual
    /// selector, as Java modified UTF-8 (ASCII only). Taken from the pinned
    /// record alone, never from the adapter or the application.
    pub(super) fn identity(app: VisualFixture) -> io::Result<Vec<u8>> {
        let (_, component) = Self::pins(app)?;
        let mut frames = Vec::new();
        for name in [app.package(), component] {
            if name.is_empty() || name.len() > 255 || !name.is_ascii() {
                return Err(DENIED.into());
            }
            frames.extend_from_slice(&(name.len() as u16).to_be_bytes());
            frames.extend_from_slice(name.as_bytes());
        }
        Ok(frames)
    }

    fn pinned(app: VisualFixture, owner: [u8; 16]) -> io::Result<Self> {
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
        let manifest = apk.manifest;
        if apk.sha256 != self.app.digest()
            || manifest.package != self.app.package()
            || manifest.launcher_activity.as_deref() != Some(self.component)
            || manifest.version_code != Some(1)
            || manifest.activities != 1
            || manifest.activity_declarations.iter().any(|a| a.is_alias)
        {
            return Err(DENIED.into());
        }
        Ok(())
    }

    // The directory is the index. Reconstruct the closed schema from the
    // signed profile rather than trusting strings or paths supplied by disk.
    fn record(self, volume: &File) -> io::Result<String> {
        let meta = volume.metadata()?;
        Ok(format!(
            "AET1 {:032x} {} {} {} {} {} {} 1\n",
            u128::from_be_bytes(self.owner),
            meta.dev(),
            meta.ino(),
            self.app.digest(),
            self.signer,
            self.app.package(),
            self.component
        ))
    }

    pub(super) fn resolve(
        dir: &File,
        volume: &File,
        app: VisualFixture,
        bytes: &[u8],
    ) -> io::Result<Self> {
        let entry = Self::pinned(app, identity(dir)?)?;
        if identity(volume)? != entry.owner || sha256_hex(bytes) != app.digest() {
            return Err(DENIED.into());
        }
        let expected = entry.record(volume)?;
        match private_files::read_object(dir, NAME, 512) {
            Ok((data, _)) if data == expected.as_bytes() => {}
            Ok(_) => return Err(DENIED.into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                // First committed install or migration from a pre-catalog volume.
                entry.inspect(bytes)?;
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
        let app = VisualFixture::from_digest(digest).ok_or(DENIED)?;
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
        const LIMIT: u64 = 16 * 1024 * 1024;
        let app = VisualFixture::from_digest(digest).ok_or(DENIED)?;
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

    pub(super) fn send(self, channel: &mut UnixStream) -> io::Result<()> {
        let record = format!(
            "{} {} {} {}",
            self.app.digest(),
            self.signer,
            self.app.package(),
            self.component
        );
        channel.write_all(&(record.len() as u16).to_be_bytes())?;
        channel.write_all(record.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::DirBuilderExt;

    #[test]
    fn identity_frames_carry_the_pinned_package_and_launcher() -> io::Result<()> {
        for app in VisualFixture::ALL {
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
            let entry = Entry::pinned(VisualFixture::Counter, nonce)?;
            for app in VisualFixture::ALL {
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
#[ignore = "requires the four signed M06 APKs"]
fn catalog_signed_install_reopen_and_retirement() -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    for app in VisualFixture::ALL {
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
                workspace()?
                    .join("visual-probes/ref-m05-close4")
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
