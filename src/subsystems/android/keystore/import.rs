//! Android 15 r1 AndroidKeyStoreSpi.setSecretKeyEntry, limited to the
//! uncredentialed SyntheticPasswordCrypto protector. Never log key material.
use super::super::binder::wire::{Reader, Writer};
use std::io::{self, ErrorKind};

pub(super) const LEVEL: &str = "android.system.keystore2.IKeystoreSecurityLevel";
const SELINUX: i32 = 2;
const LOCKSETTINGS: i64 = 103;
const CRITICAL: i32 = 1;

// (Tag, KeyParameterValue discriminant, value) from the r1 KeyMint AIDL.
// Only the following values fit the decrypt-only, no-authentication contract.
type Parameter = (i32, i32, i32);
const POLICY: [Parameter; 6] = [
    (0x1000_0002, 1, 32),       // ALGORITHM AES
    (0x2000_0001, 7, 1),        // PURPOSE DECRYPT
    (0x3000_0008, 11, 96),      // MIN_MAC_LENGTH
    (0x2000_0004, 2, 32),       // BLOCK_MODE GCM
    (0x2000_0006, 3, 1),        // PADDING NONE
    (0x7000_0000 | 503, 10, 1), // NO_AUTH_REQUIRED
];
const ROLLBACK: Parameter = (0x7000_0000 | 303, 10, 1);

pub(super) struct Import<'a> {
    pub alias: String,
    pub material: &'a [u8; 32],
    pub rollback: bool,
}

fn require(ok: bool) -> io::Result<()> {
    ok.then_some(())
        .ok_or_else(|| ErrorKind::InvalidData.into())
}

pub(super) fn validate_alias(alias: &str) -> io::Result<()> {
    let id = alias
        .strip_prefix("synthetic_password_")
        .ok_or(ErrorKind::PermissionDenied)?;
    require(
        (1..=16).contains(&id.len())
            && !id.starts_with('0')
            && id
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
    )?;
    Ok(())
}

pub(super) fn descriptor(input: &mut Reader<'_>) -> io::Result<String> {
    input.parcelable(|key| {
        if key.i32()? != SELINUX || key.i64()? != LOCKSETTINGS {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let alias = key.string()?;
        validate_alias(&alias)?;
        require(key.i32()? == -1 && key.is_empty())?;
        Ok(alias)
    })
}

pub(super) fn decode(bytes: &[u8]) -> io::Result<Import<'_>> {
    let mut input = Reader::new(bytes);
    input.interface(LEVEL)?;
    let alias = descriptor(&mut input)?;
    require(input.i32()? == 0)?; // no attestation key
    let count = input.i32()?;
    require(matches!(count, 6 | 7))?;
    let mut seen = [false; POLICY.len()];
    let mut rollback = false;
    for _ in 0..count {
        let parameter = input.parcelable(|p| {
            let tag = p.i32()?;
            require(p.i32()? == 1)?; // non-null KeyParameterValue
            let value = (tag, p.i32()?, p.i32()?);
            require(p.is_empty())?;
            Ok(value)
        })?;
        if parameter == ROLLBACK {
            require(!rollback)?;
            rollback = true;
        } else {
            let index = POLICY
                .iter()
                .position(|entry| *entry == parameter)
                .ok_or(ErrorKind::InvalidData)?;
            require(!seen[index])?;
            seen[index] = true;
        }
    }
    require(seen.iter().all(|v| *v) && input.i32()? == CRITICAL && input.i32()? == 32)?;
    let material = input
        .take(32)?
        .try_into()
        .map_err(|_| ErrorKind::InvalidData)?;
    require(input.is_empty())?;
    Ok(Import {
        alias,
        material,
        rollback,
    })
}

fn parameter(out: &mut Writer, (tag, kind, value): Parameter) {
    out.parcelable(|p| {
        p.i32(tag).i32(1).i32(kind).i32(value);
    });
}

pub(super) fn metadata(out: &mut Writer, id: i64, modified_ms: i64) {
    const SOFTWARE: i32 = 0;
    const KEY_ID: i32 = 4;
    const SIZE: Parameter = (0x3000_0003, 11, 256);
    const IMPORTED: Parameter = (0x1000_0000 | 702, 6, 2);
    out.parcelable(|m| {
        m.parcelable(|k| {
            k.i32(KEY_ID).i64(id).i32(-1).i32(-1);
        });
        m.i32(SOFTWARE).i32(POLICY.len() as i32 + 2);
        for entry in POLICY.into_iter().chain([SIZE, IMPORTED]) {
            m.parcelable(|auth| {
                parameter(auth.i32(SOFTWARE), entry);
            });
        }
        m.i32(-1).i32(-1).i64(modified_ms);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(alias: &str, namespace: i64, params: &[Parameter]) -> Vec<u8> {
        let mut out = Writer::default();
        out.interface(LEVEL).parcelable(|k| {
            k.i32(SELINUX).i64(namespace).string(alias).i32(-1);
        });
        out.i32(0).i32(params.len() as i32);
        for p in params {
            parameter(&mut out, *p);
        }
        out.i32(CRITICAL).i32(32);
        out.bytes.extend([42; 32]);
        out.bytes
    }

    #[test]
    fn interrupted_import_preserves_previous_generation() -> io::Result<()> {
        use super::super::{BACKEND, Call, Store};
        use crate::platforms::{private_files, process};
        use std::{env, fs, os::unix::fs::DirBuilderExt};
        const CHILD: &str = "AETHER_TEST_IMPORT_INTERRUPTION";
        let alias = "synthetic_password_abc";
        let bytes = request(alias, LOCKSETTINGS, &POLICY);
        let import = |store: &mut Store| {
            store
                .dispatch(&Call {
                    node: BACKEND,
                    pid: 42,
                    uid: 1000,
                    security_context: b"u:r:system_server:s0\0",
                    code: 3,
                    parcel: &bytes,
                    objects: &[],
                })
                .unwrap();
        };
        let owner = [7; 16];
        if let Some(path) = env::var_os(CHILD) {
            let mut store = Store::open(fs::File::open(path)?, owner, false)?;
            private_files::INTERRUPT_BEFORE_RENAME.set(true);
            import(&mut store);
            panic!("unexpected publication");
        }
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let path =
            env::temp_dir().join(format!("aether-import-{:032x}", u128::from_ne_bytes(nonce)));
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        let open = |create| Store::open(fs::File::open(&path)?, owner, create);
        let mut store = open(true)?;
        import(&mut store);
        let previous = store.read(alias)?;
        drop(store);
        let status = crate::platforms::process::sealed(env::current_exe()?)
            .arg("interrupted_import_preserves_previous_generation")
            .env(CHILD, &path)
            .status()?;
        assert_eq!(status.code(), Some(42));
        let stages = || {
            fs::read_dir(&path)
                .unwrap()
                .flatten()
                .filter(|entry| entry.file_name().as_encoded_bytes().starts_with(b"stage-"))
                .count()
        };
        assert_eq!(stages(), 1);
        let mut store = open(false)?;
        assert_eq!(stages(), 0);
        assert_eq!(store.read(alias)?, previous);
        import(&mut store);
        assert_ne!(store.read(alias)?.0, previous.0);
        drop(store);
        fs::remove_dir_all(path)
    }

    #[test]
    fn only_the_uncredentialed_protector_can_be_imported() {
        let alias = "synthetic_password_ffffffffffffffff";
        let bytes = request(alias, LOCKSETTINGS, &POLICY);
        let key = decode(&bytes).unwrap();
        assert_eq!(key.alias, alias);
        assert_eq!(key.material, &[42; 32]);
        assert!(!key.rollback);
        for end in 0..bytes.len() {
            assert!(decode(&bytes[..end]).is_err());
        }
        let mut extra = bytes;
        extra.extend([0; 4]);
        assert!(decode(&extra).is_err());
        for other in [
            "other",
            "synthetic_password_0",
            "synthetic_password_0a",
            "synthetic_password_A",
            "synthetic_password_..",
            "synthetic_password_ffffffffffffffff1",
        ] {
            assert!(decode(&request(other, LOCKSETTINGS, &POLICY)).is_err());
        }
        assert!(decode(&request(alias, 102, &POLICY)).is_err());
        for i in 0..POLICY.len() {
            let mut wrong = POLICY;
            wrong[i].2 ^= 1;
            assert!(decode(&request(alias, LOCKSETTINGS, &wrong)).is_err());
            wrong[i] = POLICY[(i + 1) % POLICY.len()];
            assert!(decode(&request(alias, LOCKSETTINGS, &wrong)).is_err());
        }
        let mut first = POLICY.to_vec();
        first.push(ROLLBACK);
        first.reverse();
        assert!(
            decode(&request(alias, LOCKSETTINGS, &first))
                .unwrap()
                .rollback
        );
    }
}
