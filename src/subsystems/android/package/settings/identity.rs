//! Bind the installation to one immutable ABX document. Both projections
//! must use the same checked rows and the exact requested package.
use crate::core::constants::android::apk::{ARM64_ABI, FRAMEWORK_RES_APK};
use super::*;

pub(crate) fn framework_time(bytes: &[u8]) -> io::Result<Option<u64>> {
    let records = named_records(bytes, b"package", Some(b"packages"))?;
    let fields = records
        .get(b"android".as_slice())
        .ok_or(io::ErrorKind::InvalidData)?;
    if fields.get(b"codePath".as_slice())
        != Some(&(2, FRAMEWORK_RES_APK.as_bytes()))
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    match fields.get(b"ft".as_slice()) {
        Some((9, value)) => Ok(Some(u64::from_be_bytes(
            (*value)
                .try_into()
                .map_err(|_| io::ErrorKind::InvalidData)?,
        ))),
        _ => Ok(None),
    }
}

/// ActivityRecord.getFilteredReferrer and AppsFilterBase. For this product,
/// only the pinned core shell identity can be exposed to an ordinary app.
/// This check never grants privileges or authorizes an incoming caller.
pub(super) fn core_shell(packages: &Records<'_>, shared: &Records<'_>) -> bool {
    let Some(shell) = packages.get(SHELL) else {
        return false;
    };
    let uid = 2000u32.to_be_bytes();
    let expected = Some(&(6, uid.as_slice()));
    shell.get(b"codePath".as_slice()) == Some(&(2, b"/system/priv-app/Shell".as_slice()))
        && shell.get(b"sharedUserId".as_slice()) == expected
        && ![b"userId".as_slice(), b"appId", b"sharedUserAppId"]
            .iter()
            .any(|key| shell.contains_key(*key))
        && shared
            .get(b"android.uid.shell".as_slice())
            .and_then(|row| row.get(b"userId".as_slice()))
            == expected
}

pub(crate) fn recorded(bytes: &[u8], package: &str) -> io::Result<Recorded> {
    let invalid = io::ErrorKind::InvalidData;
    let records = named_records(bytes, b"package", Some(b"packages"))?;
    let row = (records.get(package.as_bytes())).ok_or(io::ErrorKind::NotFound)?;
    let Some(&(8, version)) = row.get(b"version".as_slice()) else {
        return Err(invalid.into());
    };
    let Some(&(6, target)) = row.get(b"targetSdkVersion".as_slice()) else {
        return Err(invalid.into());
    };
    let version = i64::from_be_bytes(version.try_into().map_err(|_| invalid)?);
    let target = i32::from_be_bytes(target.try_into().map_err(|_| invalid)?);
    let target_sdk = u16::try_from(target).map_err(|_| invalid)?;
    let current = from_records(bytes, &records, package, version, target_sdk)?;
    Ok(Recorded {
        version,
        target_sdk,
        code_path: current.code_path.to_owned(),
    })
}

pub(super) fn validate_code_path(code_path: &str, package: &str) -> io::Result<()> {
    let invalid = io::ErrorKind::InvalidData;
    let (bucket, leaf) = code_path
        .strip_prefix("/data/app/~~")
        .and_then(|s| s.split_once('/'))
        .ok_or(invalid)?;
    let suffix = leaf
        .strip_prefix(package)
        .and_then(|s| s.strip_prefix('-'))
        .ok_or(invalid)?;
    // PackageManagerServiceUtils.getNextCodePath uses 16 random bytes for
    // each padded URL-safe segment. No nested paths or dot components.
    for segment in [bucket, suffix] {
        let value = segment.strip_suffix("==").ok_or(invalid)?;
        if value.len() != 22
            || !value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return Err(invalid.into());
        }
    }
    Ok(())
}

pub(super) fn from_records<'a>(
    bytes: &'a [u8],
    records: &Records<'a>,
    package: &str,
    version: i64,
    target_sdk: u16,
) -> io::Result<Installation<'a>> {
    let invalid = io::ErrorKind::InvalidData;
    let fields = records
        .get(package.as_bytes())
        .ok_or(io::ErrorKind::NotFound)?;
    let Some(&(6, id)) = fields.get(b"userId".as_slice()) else {
        return Err(invalid.into());
    };
    let uid = u32::from_be_bytes(id.try_into().map_err(|_| invalid)?);
    if !super::app_info::APPLICATION_UIDS.contains(&uid)
        || fields.contains_key(b"sharedUserId".as_slice())
        || fields.contains_key(b"appId".as_slice())
        || fields.contains_key(b"sharedUserAppId".as_slice())
        || fields.get(b"version".as_slice()) != Some(&(8, version.to_be_bytes().as_slice()))
        || fields.get(b"targetSdkVersion".as_slice())
            != Some(&(6, i32::from(target_sdk).to_be_bytes().as_slice()))
    {
        return Err(invalid.into());
    }
    let shared = named_records(bytes, b"shared-user", Some(b"packages"))?;
    if shared
        .values()
        .any(|row| row.get(b"userId".as_slice()) == Some(&(6, id)))
    {
        return Err(invalid.into());
    }
    for (name, row) in records {
        if *name != package.as_bytes()
            && [b"userId".as_slice(), b"sharedUserId"]
                .iter()
                .any(|key| row.get(*key) == Some(&(6, id)))
        {
            return Err(invalid.into());
        }
    }
    let Some(&(2, path)) = fields.get(b"codePath".as_slice()) else {
        return Err(invalid.into());
    };
    let code_path = std::str::from_utf8(path).map_err(|_| invalid)?;
    validate_code_path(code_path, package)?;
    if fields.contains_key(b"secondaryCpuAbi".as_slice())
        || fields.contains_key(b"cpuAbiOverride".as_slice())
    {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let abi = match fields.get(b"primaryCpuAbi".as_slice()) {
        None => None,
        Some(&(2, abi)) if abi == ARM64_ABI.as_bytes() => Some(ARM64_ABI),
        _ => return Err(io::ErrorKind::Unsupported.into()),
    };
    Ok(Installation {
        uid,
        core_shell: core_shell(records, &shared),
        has_installer: fields.contains_key(b"installer".as_slice()),
        code_path,
        updated: time(fields, b"ut")?,
        abi,
    })
}

impl<'a, 'p> PackageRecords<'a, 'p> {
    pub(super) fn read(bytes: &'a [u8], package: &'p str, version: i64, target_sdk: u16) -> io::Result<Self> {
        let records = named_records(bytes, b"package", Some(b"packages"))?;
        Self::from_rows(bytes, records, package, version, target_sdk)
    }

    pub(super) fn from_rows(
        bytes: &'a [u8],
        records: Records<'a>,
        package: &'p str,
        version: i64,
        target_sdk: u16,
    ) -> io::Result<Self> {
        let installed = from_records(bytes, &records, package, version, target_sdk)?;
        Ok(Self {
            records,
            installed,
            package,
            version,
            target_sdk,
        })
    }
}
