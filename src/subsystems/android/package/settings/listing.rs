//! Build the package list without re-reading identities or changing the
//! order in which platform and application records reach the guest.
use crate::core::constants::android::storage as storage_paths;
use super::*;

impl<'a, 'p> PackageRecords<'a, 'p> {
    // Settings.writePackageListLPrInternal for the pinned, single-app product.
    // Only identity fields are pinned. Install times, signatures and other
    // unrelated ABX state do not participate in this projection.
    pub(super) fn list(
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

pub(super) fn system_se_info(name: &str, sdk_sandbox: &str, private: u32, target: u32) -> String {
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
        (storage_paths::SYSTEM_DATA_DIR, "")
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
