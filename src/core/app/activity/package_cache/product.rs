//! Bind the pinned product and revalidate its handles through publication.
use crate::core::constants::profile as profile_paths;
use crate::core::constants::session as session_files;
use super::*;

impl Setup {
    pub(in super::super) fn new(volume: File, app: AdmittedApp) -> io::Result<Self> {
        let owner = identity(&volume)?;
        let (installed, version) = visual_request::verified_code(&volume, app)?;
        Ok(Self {
            volume,
            owner,
            app,
            installed,
            version,
        })
    }

    pub(in super::super) fn decide(
        &self,
        store: &Path,
        logs: &Path,
        decisions: &visual_request::Decisions,
    ) -> io::Result<[u8; 2]> {
        verify_owner(store, &self.volume, &self.owner)?;
        let current = visual_request::revalidate_setup(
            &self.volume,
            self.app,
            &self.installed,
            &self.version,
        )?;
        let result = decisions.cache_decision(&self.volume, self.owner, logs, None)?;
        verify_owner(store, &self.volume, &self.owner)?;
        let after = self.installed.metadata()?;
        if same_version(&current, &after).is_err() {
            if !same_identity(&current, &after) {
                check_version("setup APK after cache", &current, &after)?;
            }
            visual_request::revalidate_setup(&self.volume, self.app, &self.installed, &current)?;
        }
        Ok(result)
    }
}

impl Pending {
    pub(in super::super) fn new(logs: &Path, deferred: Vec<u8>, original: File) -> io::Result<Self> {
        let system = crate::platforms::runtime::root()
            .join(profile_paths::AOSP_PROFILE)
            .join(profile_inputs::SYSTEM);
        Self::bind(logs, &system, profile_inputs::PINS, deferred, original)
    }

    pub(super) fn bind(
        logs: &Path,
        system: &Path,
        pins: &str,
        deferred: Vec<u8>,
        original: File,
    ) -> io::Result<Self> {
        let snapshot = snapshot::open_session(logs)?;
        let manifest = original.metadata()?;
        if !manifest.is_file() || manifest.nlink() != 1 || manifest.len() > LIMIT {
            return Err(INVALID.into());
        }
        let content = read_limited(&original)?;
        // Check both the open file after the read and its directory entry.
        same_version(&manifest, &original.metadata()?)?;
        unchanged(&snapshot, session_files::MANIFEST_NAME, &manifest)?;
        let root = private_files::open_directory_nofollow(system)?;
        let mut packages = Vec::new();
        for row in pins.lines() {
            let mut fields = row.split_ascii_whitespace();
            let [Some(path), Some(digest), Some(name), Some(expected), None] =
                std::array::from_fn(|_| fields.next())
            else {
                return Err(INVALID.into());
            };
            let guest = format!("/{path}");
            let (origin, source, version) = apk(&root, path)?;
            let (dest, _) = app_snapshot::relative(&snapshot, &guest, false)?;
            if !private_files::entries(&dest)?.is_empty() {
                return Err(INVALID.into());
            }
            packages.push(Package {
                guest,
                digest: digest.into(),
                cache_name: name.into(),
                cache_digest: expected.into(),
                version,
                source,
                origin: origin.metadata()?,
                single: private_files::entries(&origin)?.len() == 1,
                empty: dest.metadata()?,
                dest,
            });
        }
        Ok(Self {
            system: system.into(),
            snapshot,
            original,
            manifest,
            content,
            deferred,
            packages,
        })
    }

    pub(super) fn check(&self, logs: &Path) -> io::Result<()> {
        let current = snapshot::open_session(logs)?;
        same_version(&self.snapshot.metadata()?, &current.metadata()?)?;
        let named = app_snapshot::source(&current, session_files::MANIFEST_PATH)?;
        check_manifest("package manifest", &self.manifest, &self.content, &named)?;
        // The retained descriptor must still name the same inode.
        check_manifest(
            "bound manifest",
            &self.manifest,
            &self.content,
            &self.original,
        )?;
        let root = private_files::open_directory_nofollow(&self.system)?;
        for p in &self.packages {
            let (origin, name) = app_snapshot::relative(&root, &p.guest, false)?;
            same_version(&p.origin, &origin.metadata()?)?;
            unchanged(&origin, &name, &p.version)?;
            let (dest, _) = app_snapshot::relative(&current, &p.guest, false)?;
            same_version(&p.dest.metadata()?, &dest.metadata()?)?;
        }
        Ok(())
    }

    pub(in super::super) fn prepare(
        self,
        volume: &File,
        owner: [u8; 16],
        logs: &Path,
        cold: bool,
        recovery_code: Option<&visual_request::InstalledCode>,
    ) -> io::Result<[u8; 2]> {
        self.check(logs)?;
        let cache = if cold {
            None
        } else {
            optional(cache_dir(volume).map(Some))?
        };
        let decision = match &cache {
            Some(cache) => framework_status(volume, owner, cache, recovery_code)?,
            None => FrameworkCache::Regular(0),
        };
        self.publish_decision(logs, cache.as_ref(), decision)
    }

    pub(super) fn publish_decision(
        self,
        logs: &Path,
        cache: Option<&File>,
        decision: FrameworkCache,
    ) -> io::Result<[u8; 2]> {
        match decision {
            FrameworkCache::Regular(status) => self.publish(logs, cache, || Ok(status)),
            FrameworkCache::ColdRecovery => {
                eprintln!(
                    "package-cache: authenticated restrictions backup, original cold recovery"
                );
                self.publish(logs, None, || Ok(0))
            }
        }
    }

    pub(super) fn publish(
        self,
        logs: &Path,
        cache: Option<&File>,
        framework: impl FnOnce() -> io::Result<u8>,
    ) -> io::Result<[u8; 2]> {
        let mut count = 0;
        let mut copies = Vec::new();
        for p in &self.packages {
            same_version(&p.empty, &p.dest.metadata()?)?;
            let (_, name) = p.guest.rsplit_once('/').ok_or(INVALID)?;
            private_files::clone_file(&p.source, &p.dest, name.as_bytes())?;
            let copy = app_snapshot::source(&self.snapshot, &p.guest)?;
            let version = copy.metadata()?;
            if version.nlink() != 1 {
                return Err(INVALID.into());
            }
            system_profile::verify(&copy, &p.digest)?;
            if let Some(cache) = cache {
                let modified = p.origin.modified()?.max(p.version.modified()?);
                if p.single && optional(matches(cache, &p.cache_name, &p.cache_digest, modified))? {
                    p.dest.set_times(FileTimes::new().set_modified(modified))?;
                    count += 1;
                }
            }
            copies.push((p, name, version, p.dest.metadata()?));
        }
        let status = framework()?;
        // Validate both sides of the manifest rename. A successful check
        // before publication cannot speak for the names visible afterward.
        let verify_copies = || -> io::Result<()> {
            for (p, name, version, parent) in &copies {
                same_version(parent, &p.dest.metadata()?)?;
                unchanged(&p.dest, name, version)?;
                if private_files::entries(&p.dest)?.len() != 1 {
                    return Err(INVALID.into());
                }
            }
            Ok(())
        };
        self.check(logs)?;
        verify_copies()?;
        // Atomic rename keeps early readers on the complete initial manifest.
        // Publish the bytes bound before the decision, never a later read.
        let named = app_snapshot::source(&self.snapshot, session_files::MANIFEST_PATH)?;
        check_manifest("package manifest", &self.manifest, &self.content, &named)?;
        // This is the last use of the bound bytes. Keep the original FD
        // pinned through publication even as we reuse its saved buffer.
        let mut manifest = self.content;
        manifest.extend_from_slice(&self.deferred);
        let inode = private_files::publish(
            &self.snapshot,
            session_files::MANIFEST_NAME.as_bytes(),
            &manifest,
            true,
        )?;
        let current = snapshot::open_session(logs)?;
        same_version(&self.snapshot.metadata()?, &current.metadata()?)?;
        let published = app_snapshot::source(&current, session_files::MANIFEST_PATH)?;
        if published.metadata()?.ino() != inode {
            return Err(INVALID.into());
        }
        verify_copies()?;
        Ok([count, status])
    }
}
