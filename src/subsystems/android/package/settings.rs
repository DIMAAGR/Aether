//! Read package identities from verified PackageManager ABX, without converting
//! modified UTF-8 or treating an unrelated nested package as the platform.
mod domains;
mod entry;
pub(crate) mod initial;
pub(crate) use initial::ImageApk;
mod signing;
pub(crate) use signing::{
    platform_signing_info, signing_info_with_digest, verified_signing_info_from_file,
    verified_signing_info_with_digest,
};
mod version;
#[cfg(test)]
pub(crate) use initial::compare_installation;
#[cfg(test)]
pub(crate) use version::compare_version;

use super::super::binary_xml::{Attributes, Records, named_records, records_with_flat_entry};
use super::app_info::{PackageState, default_se_info};
use std::io;

pub(crate) fn framework_time(bytes: &[u8]) -> io::Result<Option<u64>> {
    let records = named_records(bytes, b"package", Some(b"packages"))?;
    let fields = records
        .get(b"android".as_slice())
        .ok_or(io::ErrorKind::InvalidData)?;
    if fields.get(b"codePath".as_slice())
        != Some(&(2, b"/system/framework/framework-res.apk".as_slice()))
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

const SHELL: &[u8] = b"com.android.shell";

/// ActivityRecord.getFilteredReferrer and AppsFilterBase. For this product,
/// only the pinned core shell identity can be exposed to an ordinary app.
/// This check never grants privileges or authorizes an incoming caller.
fn core_shell(packages: &Records<'_>, shared: &Records<'_>) -> bool {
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

/// The identity fields written by Settings.writePackageLPr for a regular
/// user-0 app. They do not grant execution, permissions, or data access.
#[derive(Debug, PartialEq)]
struct Installation<'a> {
    uid: u32,
    core_shell: bool,
    has_installer: bool,
    code_path: &'a str,
    updated: i64,
    abi: Option<&'a str>,
}

#[cfg(test)]
fn installation<'a>(
    bytes: &'a [u8],
    package: &str,
    version: i64,
    target_sdk: u16,
) -> io::Result<Installation<'a>> {
    let records = named_records(bytes, b"package", Some(b"packages"))?;
    from_records(bytes, &records, package, version, target_sdk)
}

/// What the records say of the app that is installed, whichever its version.
pub(crate) struct Recorded {
    pub(crate) version: i64,
    pub(crate) target_sdk: u16,
    pub(crate) code_path: String,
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

fn validate_code_path(code_path: &str, package: &str) -> io::Result<()> {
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

fn from_records<'a>(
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
        Some(&(2, b"arm64-v8a")) => Some("arm64-v8a"),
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

// Both projections of a fresh document borrow the same immutable ABX.
// No parsed data survives publication or crosses a volume operation.
struct PackageRecords<'a, 'p> {
    records: Records<'a>,
    installed: Installation<'a>,
    package: &'p str,
    version: i64,
    target_sdk: u16,
}

impl<'a, 'p> PackageRecords<'a, 'p> {
    fn read(bytes: &'a [u8], package: &'p str, version: i64, target_sdk: u16) -> io::Result<Self> {
        let records = named_records(bytes, b"package", Some(b"packages"))?;
        Self::from_rows(bytes, records, package, version, target_sdk)
    }

    fn from_rows(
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

    // Settings.writePackageListLPrInternal for the pinned, single-app product.
    // Only identity fields are pinned. Install times, signatures and other
    // unrelated ABX state do not participate in this projection.
    fn list(
        self,
        app: &super::parcel_info::ApplicationInfo,
        image: super::authority::SystemPackages,
        rules: &super::system_config::Collector,
    ) -> io::Result<String> {
        use crate::{android::binder::bundle::java_hash, shared::algorithms::digest::sha256_hex};
        let invalid = io::ErrorKind::InvalidData;
        let Self {
            records,
            installed,
            package,
            version,
            target_sdk,
        } = self;
        let projected = app.item.package_name.as_deref().ok_or(invalid)?;
        let target = u16::try_from(app.target_sdk_version).map_err(|_| invalid)?;
        if projected != package {
            return Err(io::ErrorKind::NotFound.into());
        }
        if version != app.long_version_code || target_sdk != target {
            return Err(invalid.into());
        }
        if installed.has_installer
            || installed.uid as i32 != app.uid
            || app.scan_source_dir.as_deref() != Some(installed.code_path)
            || !rules.package_list_gids()?.is_empty()
        {
            return Err(io::ErrorKind::Unsupported.into());
        }
        let mut rows = std::collections::BTreeMap::new();
        rows.insert(java_hash(package), app.package_list_row(&[], None)?);
        let mut roster = String::new();
        for (name, fields) in records {
            let name = std::str::from_utf8(name).map_err(|_| invalid)?;
            let Some(row) = system_row(name, &fields, package, image.sdk_sandbox, &mut roster)? else {
                continue;
            };
            // ArrayMap's equal-hash order needs insertion history, absent here.
            if rows.insert(java_hash(name), row).is_some() {
                return Err(io::ErrorKind::Unsupported.into());
            }
        }
        if sha256_hex(roster.as_bytes())
            != "db6190e907b04196b7dde7016675b61fe00db55c462442577a22c383731eac05"
        {
            return Err(io::ErrorKind::Unsupported.into());
        }
        Ok(rows.into_values().collect())
    }
}

#[cfg(test)]
pub(crate) fn package_list(
    bytes: &[u8],
    app: &super::parcel_info::ApplicationInfo,
    image: super::authority::SystemPackages,
    rules: &super::system_config::Collector,
) -> io::Result<String> {
    let invalid = io::ErrorKind::InvalidData;
    let package = app.item.package_name.as_deref().ok_or(invalid)?;
    let records = named_records(bytes, b"package", Some(b"packages"))?;
    let target = app.target_sdk_version.try_into().map_err(|_| invalid)?;
    PackageRecords::from_rows(bytes, records, package, app.long_version_code, target)?
        .list(app, image, rules)
}

fn system_se_info(name: &str, sdk_sandbox: &str, private: u32, target: u32) -> String {
    use super::app_info::{
        PRIVATE_FLAG_PRIVILEGED, PRIVATE_FLAG_PRODUCT, PRIVATE_FLAG_SIGNED_WITH_PLATFORM_KEY,
    };
    let domain = if private & PRIVATE_FLAG_SIGNED_WITH_PLATFORM_KEY as u32 != 0 {
        "platform"
    } else if name == sdk_sandbox {
        "sdk_sandbox"
    } else {
        "default"
    };
    let privilege = if private & PRIVATE_FLAG_PRIVILEGED as u32 != 0 {
        ":privapp"
    } else {
        ""
    };
    let partition = if private & PRIVATE_FLAG_PRODUCT as u32 != 0 {
        "product"
    } else {
        "system"
    };
    format!("{domain}{privilege}:targetSdkVersion={target}:partition={partition}")
}

fn system_row(
    name: &str,
    fields: &Attributes<'_>,
    package: &str,
    sdk_sandbox: &str,
    roster: &mut String,
) -> io::Result<Option<String>> {
    use super::app_info::{
        FLAG_DEBUGGABLE, FLAG_SYSTEM, PRIVATE_FLAG_DEFAULT_TO_DE_STORAGE,
        PRIVATE_FLAG_PROFILEABLE_BY_SHELL,
    };

    let invalid = io::ErrorKind::InvalidData;
    let int = |key: &[u8]| -> io::Result<u32> {
        let Some(&(6, b)) = fields.get(key) else {
            return Err(invalid.into());
        };
        Ok(u32::from_be_bytes(b.try_into().map_err(|_| invalid)?))
    };
    let flags = int(b"publicFlags")?;
    if name == package {
        if flags & FLAG_SYSTEM as u32 != 0 {
            return Err(invalid.into());
        }
        return Ok(None);
    }
    let private = int(b"privateFlags")?;
    let Some(&(8, version)) = fields.get(b"version".as_slice()) else {
        return Err(invalid.into());
    };
    let version = i64::from_be_bytes(version.try_into().map_err(|_| invalid)?);
    let target = int(b"targetSdkVersion")?;
    let Some(&(2, path)) = fields.get(b"codePath".as_slice()) else {
        return Err(invalid.into());
    };
    let path = std::str::from_utf8(path).map_err(|_| invalid)?;
    if flags & FLAG_SYSTEM as u32 == 0
        || name.contains(char::is_whitespace)
        || path.contains(char::is_whitespace)
        || fields.contains_key(b"appId".as_slice())
        || fields.contains_key(b"sharedUserAppId".as_slice())
    {
        return Err(invalid.into());
    }
    use std::fmt::Write;
    let (uid, shared) = match (
        fields.contains_key(b"userId".as_slice()),
        fields.contains_key(b"sharedUserId".as_slice()),
    ) {
        (true, false) => (int(b"userId")?, false),
        (false, true) => (int(b"sharedUserId")?, true),
        _ => return Err(invalid.into()),
    };
    let (before, after) = if shared { ("- ", "") } else { ("", " -") };
    writeln!(
        roster,
        "{name} {before}{uid}{after} {version} {target} {flags} {private} {path}"
    )
    .expect("writing into a String");
    let (directory, leaf) = if name == "android" {
        ("/data/system", "")
    } else if private & PRIVATE_FLAG_DEFAULT_TO_DE_STORAGE as u32 != 0 {
        ("/data/user_de/0/", name)
    } else {
        ("/data/user/0/", name)
    };
    let seinfo = system_se_info(name, sdk_sandbox, private, target);
    let debug = u8::from(flags & FLAG_DEBUGGABLE as u32 != 0);
    let shell = u8::from(private & PRIVATE_FLAG_PROFILEABLE_BY_SHELL as u32 != 0);
    // review_product_apk checks the default profileable value in the
    // sealed image. System takes precedence over product for installer.
    let row = format!("{name} {uid} {debug} {directory}{leaf} {seinfo} none {shell} {version} 1 @system\n");
    Ok(Some(row))
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LaunchState {
    pub(crate) single_app_image: bool,
    pub(crate) data: Option<[u64; 2]>,
    pub(crate) package: PackageState,
    pub(crate) shell_visible: bool,
}

fn data_inodes(fields: &Attributes<'_>) -> io::Result<Option<[u64; 2]>> {
    let invalid = io::ErrorKind::InvalidData;
    let inode = |bytes: &[u8]| -> io::Result<u64> {
        let value = i64::from_be_bytes(bytes.try_into().map_err(|_| invalid)?);
        if value <= 0 {
            return Err(invalid.into());
        }
        Ok(value as u64)
    };
    match (
        fields.get(b"ceDataInode".as_slice()),
        fields.get(b"deDataInode".as_slice()),
    ) {
        (Some((8, ce)), Some((8, de))) => {
            let pair = [inode(ce)?, inode(de)?];
            if pair[0] == pair[1] {
                return Err(invalid.into());
            }
            Ok(Some(pair))
        }
        (None, None) => Ok(None),
        _ => Err(invalid.into()),
    }
}

pub(crate) fn package_state(
    packages: &[u8],
    restrictions: &[u8],
    package: &str,
    version: i64,
    target_sdk: u16,
) -> io::Result<LaunchState> {
    PackageRecords::read(packages, package, version, target_sdk)?.state(restrictions)
}

impl PackageRecords<'_, '_> {
    fn state(&self, restrictions: &[u8]) -> io::Result<LaunchState> {
        let package = self.package;
        let target_sdk = self.target_sdk;
        let record = &self.installed;
        let records = &self.records;
        let single_app_image = records
            .keys()
            .copied()
            .filter(|name| *name != package.as_bytes())
            .eq(super::authority::SYSTEM_PACKAGE_NAMES
                .iter()
                .map(|name| name.as_bytes()));
        let users = records_with_flat_entry(
            restrictions,
            b"pkg",
            b"package-restrictions",
            package.as_bytes(),
        )?;
        let (first_install_time, stopped) = user_state(&users, package)?;
        // PMS notifies the installer when clearing notLaunched. The direct
        // profile cannot perform that delivery yet.
        if record.has_installer && users[package.as_bytes()].contains_key(b"nl".as_slice()) {
            return Err(io::ErrorKind::Unsupported.into());
        }
        Ok(LaunchState {
            single_app_image,
            data: data_inodes(&users[package.as_bytes()])?,
            shell_visible: record.core_shell && shell_installed(&users),
            package: PackageState {
                app_id: record.uid as i32,
                code_path: record.code_path.into(),
                first_install_time,
                stopped,
                last_update_time: record.updated,
                primary_cpu_abi: record.abi.map(str::to_owned),
                se_info: default_se_info(target_sdk.into()),
                splits: Vec::new(),
            },
        })
    }
}

/// PMS.notifyComponentUsed clears the first-launch markers together.
/// A subsequent use needs no write. The volume owner commits both replicas.
pub(crate) fn on_component_use(bytes: &[u8], package: &str) -> io::Result<Option<Vec<u8>>> {
    super::super::binary_xml::without_true_fields(
        bytes,
        b"pkg",
        b"package-restrictions",
        package.as_bytes(),
        &[b"stopped", b"nl"],
        |users| user_state(users, package).map(|(_, stopped)| stopped),
    )
}

fn time(fields: &Attributes<'_>, key: &[u8]) -> io::Result<i64> {
    let Some(&(9, value)) = fields.get(key) else {
        return Err(io::ErrorKind::InvalidData.into());
    };
    let millis = i64::from_be_bytes(value.try_into().map_err(|_| io::ErrorKind::InvalidData)?);
    if millis <= 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(millis)
}

/// The captured installed shell has only ordinary metadata. Unknown
/// restrictions, hidden, instant and uninstalled states suppress disclosure.
/// Component overrides do not change the visibility of the package itself.
fn shell_installed(users: &Records<'_>) -> bool {
    users.get(SHELL).is_some_and(|row| {
        row.iter().all(|(&key, &(kind, _))| {
            matches!(
                (key, kind),
                (b"name", 2)
                    | (b"first-install-time", 9)
                    | (b"ceDataInode" | b"deDataInode", 8)
                    | (b"install-reason", 6)
            )
        })
    })
}

/// Only the default user state emitted by Settings.writePackageRestrictionsLPr
/// and the two first-launch markers are supported. Do not clear either here.
fn user_state(users: &Records<'_>, package: &str) -> io::Result<(i64, bool)> {
    let fields = users
        .get(package.as_bytes())
        .ok_or(io::ErrorKind::NotFound)?;
    for (&key, &(kind, _)) in fields {
        match (key, kind) {
            (b"name", 2)
            | (b"first-install-time", 9)
            | (b"ceDataInode" | b"deDataInode", 8)
            | (b"install-reason", 6)
            | (b"stopped" | b"nl", 12) => (),
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "restrição do usuário fora do perfil",
                ));
            }
        }
    }
    let stopped = fields.contains_key(b"stopped".as_slice());
    if !stopped && fields.contains_key(b"nl".as_slice()) {
        return Err(io::ErrorKind::Unsupported.into());
    }
    Ok((time(fields, b"first-install-time")?, stopped))
}

#[cfg(test)]
pub(crate) use tests::stopped_installation;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_entire_document() {
        let mut data = b"ABX\0\x10\x32\xff\xff\0\x08packages\x32\xff\xff\0\x07package\x2f\xff\xff\0\x04name\0\x07android\x2f\xff\xff\0\x08codePath".to_vec();
        let path = b"/system/framework/framework-res.apk";
        data.extend([0, path.len() as u8]);
        data.extend(path);
        data.extend(b"\x9f\xff\xff\0\x02ft");
        data.extend(100000u64.to_be_bytes());
        let end = data.len();
        data.extend(b"\x33\0\x01\x33\0\0\x11");
        assert_eq!(framework_time(&data).unwrap(), Some(100000));
        for n in 0..data.len() - 1 {
            assert!(framework_time(&data[..n]).is_err());
        }
        let mut duplicate = data.clone();
        duplicate.splice(end..end, *b"\x1f\0\x02");
        assert!(framework_time(&duplicate).is_err());
        data[end + 2] = 55;
        assert!(framework_time(&data).is_err());
    }
    fn string(data: &mut Vec<u8>, value: &[u8]) {
        data.extend((value.len() as u16).to_be_bytes());
        data.extend(value);
    }
    fn field(data: &mut Vec<u8>, kind: u8, name: &[u8], value: &[u8]) {
        data.extend([kind << 4 | 15, 255, 255]);
        string(data, name);
        if kind == 2 {
            string(data, value);
        } else {
            data.extend(value);
        }
    }
    fn restrictions(extra: &[u8]) -> Vec<u8> {
        let mut bytes =
            b"ABX\0\x10\x32\xff\xff\0\x14package-restrictions\x32\xff\xff\0\x03pkg".to_vec();
        field(&mut bytes, 2, b"name", b"dev.test");
        field(&mut bytes, 9, b"first-install-time", &31i64.to_be_bytes());
        bytes.extend(extra);
        bytes.extend(b"\x33\0\x01\x33\0\0\x11");
        bytes
    }

    pub(crate) fn stopped_installation(
        app: crate::android::admission::AdmittedApp,
        installer: bool,
    ) -> (Vec<u8>, Vec<u8>) {
        let mut data = b"ABX\0\x10\x32\xff\xff\0\x08packages\x32\xff\xff\0\x07package".to_vec();
        let path = super::super::app_info::code_path(app.package(), &[1; 16], &[2; 16]);
        field(&mut data, 2, b"name", app.package().as_bytes());
        field(&mut data, 6, b"userId", &10009u32.to_be_bytes());
        field(&mut data, 9, b"ut", &42i64.to_be_bytes());
        field(&mut data, 8, b"version", &app.version().to_be_bytes());
        field(
            &mut data,
            6,
            b"targetSdkVersion",
            &i32::from(app.target_sdk()).to_be_bytes(),
        );
        field(&mut data, 2, b"codePath", path.as_bytes());
        if installer {
            field(&mut data, 2, b"installer", b"dev.installer");
        }
        data.extend(b"\x33\0\x01\x33\0\0\x11");
        let mut users =
            b"ABX\0\x10\x32\xff\xff\0\x14package-restrictions\x32\xff\xff\0\x03pkg".to_vec();
        field(&mut users, 2, b"name", app.package().as_bytes());
        field(&mut users, 12, b"stopped", &[]);
        field(&mut users, 12, b"nl", &[]);
        field(&mut users, 9, b"first-install-time", &31i64.to_be_bytes());
        users.extend(b"\x33\0\x01\x33\0\0\x11");
        (data, users)
    }

    #[test]
    fn shell_referrer_requires_both_core_identity_and_user_installation() {
        let id = 2000u32.to_be_bytes();
        let mut packages = Records::new();
        let mut shared = Records::new();
        let mut users = Records::new();
        assert!(!core_shell(&packages, &shared));
        assert!(!shell_installed(&users));
        let shell = packages.entry(SHELL).or_default();
        shell.insert(b"codePath", (2, b"/system/priv-app/Shell"));
        shell.insert(b"sharedUserId", (6, &id));
        assert!(!core_shell(&packages, &shared));
        shared
            .entry(b"android.uid.shell")
            .or_default()
            .insert(b"userId", (6, &id));
        assert!(core_shell(&packages, &shared));
        for (key, value) in [
            (b"userId".as_slice(), (6, id.as_slice())),
            (b"sharedUserId", (6, &[0, 0, 0, 1])),
            (b"codePath", (2, b"/data/app/Shell")),
        ] {
            let mut other = packages.clone();
            other.get_mut(SHELL).unwrap().insert(key, value);
            assert!(!core_shell(&other, &shared));
        }
        users.entry(SHELL).or_default().insert(b"name", (2, SHELL));
        assert!(shell_installed(&users));
        for (key, kind) in [
            (b"hidden".as_slice(), 12),
            (b"inst", 13),
            (b"instant-app", 12),
        ] {
            let mut restricted = users.clone();
            restricted.get_mut(SHELL).unwrap().insert(key, (kind, &[]));
            assert!(!shell_installed(&restricted));
        }
    }

    #[test]
    fn user_restrictions_are_not_lost_at_admission() {
        let user_state = |bytes: &[u8], package: &str| {
            let users = records_with_flat_entry(
                bytes,
                b"pkg",
                b"package-restrictions",
                package.as_bytes(),
            )?;
            super::user_state(&users, package)
        };
        let parse = |extra: &[u8]| user_state(&restrictions(extra), "dev.test");
        assert_eq!(parse(&[]).unwrap(), (31, false));
        let mut markers = Vec::new();
        field(&mut markers, 12, b"stopped", &[]);
        field(&mut markers, 12, b"nl", &[]);
        assert_eq!(parse(&markers).unwrap(), (31, true));
        for (kind, key) in [
            (13, b"inst".as_slice()),
            (12, b"hidden"),
            (12, b"suspended"),
            (13, b"stopped"),
            (12, b"nl"),
            (12, b"unknown"),
        ] {
            let mut extra = Vec::new();
            field(&mut extra, kind, key, &[]);
            assert!(parse(&extra).is_err());
        }
        let child = b"\x32\xff\xff\0\x13disabled-components\x33\0\x04";
        assert_eq!(parse(child).unwrap_err().kind(), io::ErrorKind::Unsupported);
        assert!(user_state(&restrictions(&[]), "dev.other").is_err());
    }

    #[test]
    fn first_use_reindexes_shared_names_and_only_unstops_the_target() {
        let mut flags = Vec::new();
        field(&mut flags, 12, b"stopped", &[]);
        for first in [false, true] {
            if first {
                field(&mut flags, 12, b"nl", &[]);
            }
            let mut bytes = restrictions(&flags);
            // Another pkg reuses the first pkg's interned tag and keys.
            let mut other = b"\x32\0\x01\x2f\0\x02".to_vec();
            string(&mut other, b"dev.other");
            other.extend(b"\x9f\0\x03");
            other.extend(45i64.to_be_bytes());
            other.extend(b"\xcf\0\x04");
            if first {
                other.extend(b"\xcf\0\x05");
            }
            other.extend(b"\x33\0\x01");
            bytes.splice(bytes.len() - 4..bytes.len() - 4, other);
            let changed = on_component_use(&bytes, "dev.test").unwrap().unwrap();
            let users = named_records(&changed, b"pkg", Some(b"package-restrictions")).unwrap();
            assert_eq!(user_state(&users, "dev.test").unwrap(), (31, false));
            assert_eq!(user_state(&users, "dev.other").unwrap(), (45, true));
            assert_eq!(
                users[b"dev.other".as_slice()].contains_key(b"nl".as_slice()),
                first
            );
            assert!(on_component_use(&changed, "dev.test").unwrap().is_none());
            assert!(on_component_use(&bytes[..bytes.len() - 3], "dev.test").is_err());
            assert!(on_component_use(&bytes, "dev.missing").is_err());
        }
    }

    #[test]
    fn first_use_preserves_unrelated_interned_values_and_opaque_bytes() {
        let mut flags = Vec::new();
        field(&mut flags, 12, b"stopped", &[]);
        let mut bytes = restrictions(&flags);
        // A nested pkg in another section has its own stopped marker. Its
        // key and value use the string removed from the outer record.
        let mut other = b"\x32\xff\xff\0\x05other\x32\0\x01\xcf\0\x04\x3f\0\x02\0\x04".to_vec();
        field(&mut other, 2, b"opaque", b"\xc0\x80\xed\xa0\x80");
        other.extend(b"\x33\0\x01\x33\0\x05");
        bytes.splice(bytes.len() - 4..bytes.len() - 4, other);
        let changed = on_component_use(&bytes, "dev.test").unwrap().unwrap();
        let all = named_records(&changed, b"pkg", None).unwrap();
        let nested = &all[b"stopped".as_slice()];
        assert_eq!(nested[b"stopped".as_slice()].0, 12);
        assert_eq!(nested[b"opaque".as_slice()].1, b"\xc0\x80\xed\xa0\x80");
        assert!(!user_state(&all, "dev.test").unwrap().1);
        for (kind, key) in [
            (12, b"hidden".as_slice()),
            (13, b"stopped"),
            (12, b"stopped"),
        ] {
            let mut bad = flags.clone();
            field(&mut bad, kind, key, &[]);
            assert!(on_component_use(&restrictions(&bad), "dev.test").is_err());
        }
    }

    #[test]
    fn package_identity_is_bound_to_the_typed_unshared_installation() {
        let path = super::super::app_info::code_path("dev.test", &[1; 16], &[2; 16]);
        let build = |uid: u32, kind, path: &str, extra: &[u8]| {
            let mut data = b"ABX\0\x10\x32\xff\xff\0\x08packages\x32\xff\xff\0\x07package".to_vec();
            field(&mut data, 2, b"name", b"dev.test");
            field(&mut data, kind, b"userId", &uid.to_be_bytes());
            field(&mut data, 9, b"ut", &42i64.to_be_bytes());
            field(&mut data, 8, b"version", &7i64.to_be_bytes());
            field(&mut data, 6, b"targetSdkVersion", &35i32.to_be_bytes());
            field(&mut data, 2, b"codePath", path.as_bytes());
            if extra == b"shared" {
                field(&mut data, 6, b"sharedUserId", &uid.to_be_bytes());
            }
            data.extend(b"\x33\0\x01");
            if extra == b"collision" {
                data.extend(b"\x32\0\x01");
                field(&mut data, 2, b"name", b"dev.other");
                field(&mut data, 6, b"userId", &uid.to_be_bytes());
                data.extend(b"\x33\0\x01");
            }
            data.extend(b"\x33\0\0\x11");
            data
        };
        let valid = build(10023, 6, &path, b"");
        assert_eq!(
            installation(&valid, "dev.test", 7, 35).unwrap(),
            Installation {
                uid: 10023,
                core_shell: false,
                has_installer: false,
                code_path: &path,
                updated: 42,
                abi: None,
            }
        );
        let state = package_state(&valid, &restrictions(&[]), "dev.test", 7, 35).unwrap();
        assert!(!state.shell_visible);
        assert!(!state.single_app_image);
        let state = state.package;
        assert_eq!(state.app_id, 10023);
        assert_eq!(state.first_install_time, 31);
        assert_eq!(state.last_update_time, 42);
        assert_eq!(state.se_info, "default:targetSdkVersion=35");
        assert!(installation(&valid, "dev.test", 8, 35).is_err());
        assert!(installation(&valid, "dev.test", 7, 36).is_err());
        assert!(installation(&valid, "dev.other", 7, 35).is_err());
        for invalid in [
            build(1000, 6, &path, b""),
            build(99001, 6, &path, b""),
            build(10023, 7, &path, b""),
            build(10023, 6, &path, b"shared"),
            build(10023, 6, &path, b"collision"),
            build(10023, 6, &format!("{path}/.."), b""),
            build(10023, 6, &path.replace("dev.test", "dev.other"), b""),
            valid[..valid.len() - 2].to_vec(),
        ] {
            assert!(installation(&invalid, "dev.test", 7, 35).is_err());
        }
    }
}
