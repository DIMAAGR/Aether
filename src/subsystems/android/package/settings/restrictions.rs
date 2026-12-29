//! Restrictions belong to the selected user. The installation alone
//! cannot answer whether the shell is visible or a first launch is pending.
use super::*;

pub(super) fn data_inodes(fields: &Attributes<'_>) -> io::Result<Option<[u64; 2]>> {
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
    pub(super) fn state(&self, restrictions: &[u8]) -> io::Result<LaunchState> {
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

pub(super) fn time(fields: &Attributes<'_>, key: &[u8]) -> io::Result<i64> {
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
pub(super) fn shell_installed(users: &Records<'_>) -> bool {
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
pub(super) fn user_state(users: &Records<'_>, package: &str) -> io::Result<(i64, bool)> {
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
