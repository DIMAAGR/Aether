//! Checkout-only Android 15 signature verification through the pinned apksig.
//! Its results authenticate bytes for diagnostics and carry no runtime grant.

use crate::core::constants::units::KIB;

mod cache;
mod signers;
mod verifier;

pub(super) use cache::cache_dir;
#[cfg(test)]
use cache::{format_cache_entry, open_cache_dir};
use cache::{read_cached, write_cached};
use verifier::parse_verified;
pub(crate) use verifier::verify_bytes_with_digest;
#[cfg(test)]
use verifier::verify_snapshot_cached;
pub use verifier::{diagnose_file, verify_bytes};
#[cfg(feature = "keystore")]
pub(crate) use verifier::{
    verify_file_with_digest, verify_for_storage, verify_for_storage_with_digest,
};

use super::MAX_APK_SIZE;
use crate::shared::algorithms::digest::sha256_hex;
pub(super) use crate::subsystems::android::admission::hex as hex_digest;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

const APKSIG: &str = "71e18adf733f5e112d1f062dbe6b0c2eb439a4d7c773d083c42a703c66f56df1";

const CACHE_ENTRY_LIMIT: usize = 16 * KIB as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignatureStatus {
    Verified,
    Rejected,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheme {
    V2,
    V3,
    V31,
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

#[derive(Debug)]
pub enum SignatureError {
    Rejected(String),
    Host(io::Error),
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
