//! Identity carried by a stopped installation receipt. No representation in
//! this module supplies an execution grant or a Binder principal.
use super::*;
use crate::android::{
    admission::{class_name, package_name},
    package::signature::{Scheme, VerifiedSignature},
};
use crate::core::app::admission_check;
use crate::core::foundation::identity::hex as hex_digest;

const INVALID: io::ErrorKind = io::ErrorKind::InvalidData;
const DENIED: io::ErrorKind = io::ErrorKind::PermissionDenied;

/// A committed external package, still awaiting admission to a session.
/// Values from this list projection cannot construct an AdmittedApp.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingApp {
    pub package: String,
    pub version: i64,
    pub target_sdk: u16,
    pub digest: String,
    pub launcher: String,
}

impl PendingApp {
    pub(super) fn identity(&self) -> package_cache::PackageIdentity<'_> {
        package_cache::PackageIdentity {
            package: &self.package,
            digest: &self.digest,
            version: self.version,
            target: self.target_sdk,
            uid: 10009,
            debuggable: false,
        }
    }

    pub(super) fn from_inventory(
        inventory: &crate::android::package::Inventory,
    ) -> io::Result<Self> {
        Self::from_inventory_for(inventory, None)
    }

    pub(super) fn from_inventory_for(
        apk: &impl crate::android::package::Declares,
        single_signer_sha256: Option<&str>,
    ) -> io::Result<Self> {
        let manifest = apk.manifest();
        let app = Self {
            package: manifest.package.clone(),
            version: manifest.version_code.ok_or(INVALID)?,
            target_sdk: manifest
                .target_sdk
                .as_ref()
                .ok_or(INVALID)?
                .parse()
                .map_err(|_| INVALID)?,
            digest: apk.sha256().to_owned(),
            launcher: catalog::visual_profile(apk)
                .map_err(io::Error::other)?
                .to_owned(),
        };
        app.check_for(single_signer_sha256)?;
        Ok(app)
    }

    fn check(&self) -> io::Result<()> {
        self.check_for(None)
    }

    fn check_for(&self, single_signer_sha256: Option<&str>) -> io::Result<()> {
        if !package_name(&self.package)
            || self.package.len() > 230
            || !class_name(&self.launcher)
            || self.version <= 0
            || !(28..=crate::android::admission::MAX_TARGET_SDK).contains(&self.target_sdk)
            || admission_check::reserved_install_package_for(&self.package, single_signer_sha256)
            || !hex_digest(&self.digest)
        {
            return Err(DENIED.into());
        }
        Ok(())
    }

    pub(super) fn filename(&self) -> String {
        format!("{}.apk", self.package)
    }
}

/// The AETP1 receipt is retained for listing only. AETP2 establishes an
/// explicit versioned origin for the immutable partial Settings profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SettingsOrigin {
    Legacy,
    NativeFreshR1(Scheme),
}

/// Only an authenticated receipt of the new native Settings origin can
/// choose the initial immutable projection. The proof binds the exact
/// volume, never an absent or corrupt settings file.
pub(in crate::core::app::activity) struct NativeFreshSettingsProof {
    owner: [u8; 16],
    volume_inode: u64,
}

impl NativeFreshSettingsProof {
    // Only the authenticated launcher can bind a permanent native volume.
    // This record is distinct from the stopped-install receipt. Neither
    // the absence of Android tables nor a container selects the origin.
    const ORIGIN: &'static [u8] = b"native-settings-v1";

    fn launcher_record(entry: catalog::Entry, volume: &File) -> io::Result<(Self, String)> {
        let proof = Self {
            owner: entry.owner,
            volume_inode: volume.metadata()?.ino(),
        };
        proof.check_volume(volume)?;
        let record = format!(
            "AETN1 {:032x} {} {}\n",
            u128::from_be_bytes(entry.owner),
            proof.volume_inode,
            entry.app.digest()
        );
        Ok((proof, record))
    }

    pub(super) fn publish(dir: &File, volume: &File, entry: catalog::Entry) -> io::Result<()> {
        let (_, record) = Self::launcher_record(entry, volume)?;
        private_files::publish(dir, Self::ORIGIN, record.as_bytes(), false)?;
        Ok(())
    }

    /// Moves the record of a new volume to the directory that will keep it.
    pub(super) fn keep(from: &File, to: &File) -> io::Result<()> {
        match private_files::rename(from, Self::ORIGIN, to, Self::ORIGIN, true) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }

    /// The volume moved to another version of the app. What the record says
    /// of the volume stays, so a record of another volume is refused.
    pub(super) fn rebind(dir: &File, volume: &File, entry: catalog::Entry) -> io::Result<()> {
        let Some(old) = Self::read_origin(dir)? else {
            return Ok(());
        };
        let (_, record) = Self::launcher_record(entry, volume)?;
        if old == record.as_bytes() {
            return Ok(());
        }
        // Updating the APK can change only the final digest field.
        fn volume_prefix(record: &[u8]) -> Option<&[u8]> {
            record.rsplitn(2, |b| *b == b' ').nth(1)
        }
        if volume_prefix(&old) != volume_prefix(record.as_bytes()) {
            return Err(DENIED.into());
        }
        private_files::publish(dir, Self::ORIGIN, record.as_bytes(), true)?;
        Ok(())
    }

    fn read_origin(dir: &File) -> io::Result<Option<Vec<u8>>> {
        match private_files::read_object(dir, Self::ORIGIN, 160) {
            Ok((record, _)) => Ok(Some(record)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub(super) fn reopen(
        dir: &File,
        volume: &File,
        entry: catalog::Entry,
    ) -> io::Result<Option<Self>> {
        let Some(record) = Self::read_origin(dir)? else {
            return Ok(None);
        };
        let (proof, expected) = Self::launcher_record(entry, volume)?;
        if record != expected.as_bytes() {
            return Err(DENIED.into());
        }
        Ok(Some(proof))
    }

    pub(in crate::core::app::activity) fn check_volume(&self, volume: &File) -> io::Result<()> {
        if identity(volume)? != self.owner || volume.metadata()?.ino() != self.volume_inode {
            return Err(DENIED.into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct InstallationIdentity {
    pub(super) app: PendingApp,
    signer: String,
    owner: [u8; 16],
    volume_inode: u64,
    settings: SettingsOrigin,
}

impl InstallationIdentity {
    /// Construct from a successfully authenticated snapshot and committed
    /// volume. The caller still checks the state and receipt under its lease.
    pub(super) fn new(
        app: PendingApp,
        volume: &File,
        owner: [u8; 16],
        signature: &VerifiedSignature,
    ) -> io::Result<Self> {
        let [signer] = signature.signers.as_slice() else {
            return Err(DENIED.into());
        };
        let identity = Self {
            app,
            signer: signer.clone(),
            owner,
            volume_inode: volume.metadata()?.ino(),
            settings: SettingsOrigin::NativeFreshR1(signature.scheme.installed()),
        };
        identity.app.check()?;
        if !hex_digest(&identity.signer) || identity.volume_inode == 0 {
            return Err(INVALID.into());
        }
        identity.check_signature(signature)?;
        Ok(identity)
    }

    pub(super) fn check_signature(
        &self,
        signature: &VerifiedSignature,
    ) -> io::Result<NativeFreshSettingsProof> {
        if self.settings == SettingsOrigin::Legacy {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "recibo legado requer migração explícita da origem de Settings",
            ));
        }
        let [signer] = signature.signers.as_slice() else {
            return Err(DENIED.into());
        };
        if self.app.digest != signature.sha256
            || signer != &self.signer
            || self.settings != SettingsOrigin::NativeFreshR1(signature.scheme.installed())
        {
            return Err(DENIED.into());
        }
        Ok(NativeFreshSettingsProof {
            owner: self.owner,
            volume_inode: self.volume_inode,
        })
    }

    /// Verify metadata reconstructed from the APK under the volume lease.
    /// This does not replace the cryptographic check of the APK signature.
    pub(super) fn check_installed(
        &self,
        app: &PendingApp,
        volume: &File,
        owner: [u8; 16],
        scheme: Scheme,
        signer: &str,
    ) -> io::Result<()> {
        if &self.app != app
            || self.owner != owner
            || self.volume_inode != volume.metadata()?.ino()
            || self.signer != signer
            || matches!(self.settings, SettingsOrigin::NativeFreshR1(expected) if expected != scheme)
        {
            return Err(DENIED.into());
        }
        Ok(())
    }

    pub(super) fn record(&self) -> String {
        let version = match self.settings {
            SettingsOrigin::Legacy => "AETP1",
            SettingsOrigin::NativeFreshR1(_) => "AETP2",
        };
        let mut record = format!(
            "{version} {:032x} {} {} {} {} {} {} {} {} {}",
            u128::from_be_bytes(self.owner),
            self.volume_inode,
            self.app.digest,
            self.signer,
            self.app.package,
            self.app.version,
            self.app.target_sdk,
            self.app.launcher,
            package_cache::SYSTEM,
            package_cache::PRODUCT,
        );
        if let SettingsOrigin::NativeFreshR1(scheme) = self.settings {
            use std::fmt::Write;
            write!(record, " 10009 {scheme} native-fresh-r1").expect("writing to String");
        }
        record.push('\n');
        record
    }

    /// Read the old or the new schema canonically. Reading a record alone
    /// conveys no installation proof; the caller verifies the named volume,
    /// actual APK and committed Android state as a separate step.
    pub(super) fn parse(record: &[u8]) -> io::Result<Self> {
        let text = std::str::from_utf8(record).map_err(|_| INVALID)?;
        // AETP1 has eleven fields and AETP2 adds three. Keep empty fields
        // visible and reject excess input without allocating a field vector.
        let mut slots = [""; 14];
        let mut count = 0;
        for field in text.strip_suffix('\n').ok_or(INVALID)?.split(' ') {
            *slots.get_mut(count).ok_or(INVALID)? = field;
            count += 1;
        }
        let fields = &slots[..count];
        let (fields, settings) = match fields {
            ["AETP1", ..] if fields.len() == 11 => (&fields[..], SettingsOrigin::Legacy),
            ["AETP2", .., "10009", scheme, "native-fresh-r1"] if fields.len() == 14 => {
                let scheme = match *scheme {
                    "v2" => Scheme::V2,
                    "v3" => Scheme::V3,
                    _ => return Err(INVALID.into()),
                };
                (&fields[..11], SettingsOrigin::NativeFreshR1(scheme))
            }
            _ => return Err(INVALID.into()),
        };
        let [
            _,
            owner,
            inode,
            digest,
            signer,
            package,
            version,
            target,
            launcher,
            system,
            product,
        ] = fields
        else {
            return Err(INVALID.into());
        };
        if *system != package_cache::SYSTEM
            || *product != package_cache::PRODUCT
            || !hex_digest(signer)
        {
            return Err(DENIED.into());
        }
        let identity = Self {
            app: PendingApp {
                package: (*package).to_owned(),
                version: version.parse().map_err(|_| INVALID)?,
                target_sdk: target.parse().map_err(|_| INVALID)?,
                digest: (*digest).to_owned(),
                launcher: (*launcher).to_owned(),
            },
            signer: (*signer).to_owned(),
            owner: u128::from_str_radix(owner, 16)
                .map_err(|_| INVALID)?
                .to_be_bytes(),
            volume_inode: inode.parse().map_err(|_| INVALID)?,
            settings,
        };
        identity.app.check()?;
        if identity.volume_inode == 0 || identity.record().as_bytes() != record {
            return Err(INVALID.into());
        }
        Ok(identity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate() -> InstallationIdentity {
        InstallationIdentity {
            app: PendingApp {
                package: "org.example.pending".into(),
                version: 1,
                target_sdk: 35,
                digest: "a".repeat(64),
                launcher: "org.example.pending.Main".into(),
            },
            signer: "b".repeat(64),
            owner: [3; 16],
            volume_inode: 42,
            settings: SettingsOrigin::NativeFreshR1(Scheme::V3),
        }
    }

    fn signature() -> VerifiedSignature {
        VerifiedSignature {
            scheme: Scheme::V3,
            sha256: "a".repeat(64),
            signers: vec!["b".repeat(64)],
            lineage: vec![],
        }
    }

    #[test]
    fn receipt_binds_origin_and_profile_without_migrating_legacy_receipts() {
        let identity = candidate();
        let record = identity.record();
        assert_eq!(
            InstallationIdentity::parse(record.as_bytes()).unwrap(),
            identity
        );
        for invalid in [
            record.replace("native-fresh-r1", "native-fresh-r2"),
            record.replace(" v3 ", " v3.1 "),
            record.replace(" 10009 ", " 10010 "),
            record.replace(" 42 ", " 042 "),
            record.replace(" 42 ", " 0 "),
            record.replace(package_cache::SYSTEM, &"f".repeat(64)),
            record.trim_end().to_owned(),
        ] {
            assert!(InstallationIdentity::parse(invalid.as_bytes()).is_err());
        }
        let mut historical = candidate();
        historical.settings = SettingsOrigin::Legacy;
        let reopened = InstallationIdentity::parse(historical.record().as_bytes()).unwrap();
        assert_eq!(reopened, historical);
        assert!(reopened.check_signature(&signature()).is_err());
        assert!(identity.check_signature(&signature()).is_ok());
    }

    #[test]
    fn installed_identity_rejects_different_owner_code_profile_or_certificate_metadata()
    -> io::Result<()> {
        let volume = File::open(std::env::temp_dir())?;
        let mut identity = candidate();
        identity.volume_inode = volume.metadata()?.ino();
        let app = &identity.app;
        let signer = &identity.signer;
        identity.check_installed(app, &volume, identity.owner, Scheme::V3, signer)?;
        assert!(
            identity
                .check_installed(app, &volume, [2; 16], Scheme::V3, signer)
                .is_err()
        );
        assert!(
            identity
                .check_installed(app, &volume, identity.owner, Scheme::V2, signer)
                .is_err()
        );
        assert!(
            identity
                .check_installed(app, &volume, identity.owner, Scheme::V3, &"c".repeat(64))
                .is_err()
        );
        let mut other_app = app.clone();
        other_app.target_sdk += 1;
        assert!(
            identity
                .check_installed(&other_app, &volume, identity.owner, Scheme::V3, signer)
                .is_err()
        );
        let mut wrong_volume = identity.clone();
        wrong_volume.volume_inode ^= 1;
        assert!(
            wrong_volume
                .check_installed(app, &volume, identity.owner, Scheme::V3, signer)
                .is_err()
        );
        Ok(())
    }

    /// Fixed-size correlation for the session prototype, distinct from both
    /// the public package metadata and its certificate.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct SessionKey {
        owner: [u8; 16],
        generation: [u8; 16],
    }

    /// Model only: no runtime API can construct or consume this binding.
    /// The owned installation data and generation are jointly compared;
    /// UID and package coincidence cannot select another session.
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct SessionIdentity {
        installation: InstallationIdentity,
        key: SessionKey,
    }

    impl SessionIdentity {
        fn candidate(
            installation: InstallationIdentity,
            signature: &VerifiedSignature,
            generation: [u8; 16],
        ) -> io::Result<Self> {
            installation.check_signature(signature)?;
            if generation == [0; 16] {
                return Err(DENIED.into());
            }
            Ok(Self {
                key: SessionKey {
                    owner: installation.owner,
                    generation,
                },
                installation,
            })
        }
    }

    #[test]
    fn identity_model_requires_same_authenticated_installed_app_and_generation() {
        let original = SessionIdentity::candidate(candidate(), &signature(), [4; 16]).unwrap();
        let changes: [fn(&mut SessionIdentity); 10] = [
            |identity: &mut SessionIdentity| {
                identity.installation.owner = [5; 16];
                identity.key.owner = [5; 16];
            },
            |identity: &mut SessionIdentity| {
                identity.key.generation = [6; 16];
            },
            |identity: &mut SessionIdentity| {
                identity.installation.volume_inode = 43;
            },
            |identity: &mut SessionIdentity| {
                identity.installation.app.digest = "c".repeat(64);
            },
            |identity: &mut SessionIdentity| {
                identity.installation.signer = "d".repeat(64);
            },
            |identity: &mut SessionIdentity| {
                identity.installation.app.package = "org.other.pending".into();
            },
            |identity: &mut SessionIdentity| {
                identity.installation.app.target_sdk = 36;
            },
            |identity: &mut SessionIdentity| {
                identity.installation.app.version = 2;
            },
            |identity: &mut SessionIdentity| {
                identity.installation.app.launcher = "org.example.pending.Other".into();
            },
            |identity: &mut SessionIdentity| {
                identity.installation.settings = SettingsOrigin::Legacy;
            },
        ];
        for change in changes {
            let mut other = original.clone();
            change(&mut other);
            assert_ne!(original, other);
        }
        let mut altered = signature();
        altered.signers = vec!["d".repeat(64)];
        assert!(SessionIdentity::candidate(candidate(), &altered, [4; 16]).is_err());
        let mut altered = signature();
        altered.sha256 = "c".repeat(64);
        assert!(SessionIdentity::candidate(candidate(), &altered, [4; 16]).is_err());
        assert!(SessionIdentity::candidate(candidate(), &signature(), [0; 16]).is_err());
    }
}
