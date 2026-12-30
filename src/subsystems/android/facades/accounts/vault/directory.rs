//! Publish the account index only after the required secrets have been stored.
use crate::core::constants::android::storage as storage_paths;
use super::*;

pub(in super::super) fn accounts_dir(home: &Path) -> PathBuf {
    home.join(crate::core::constants::paths::APPLICATION_SUPPORT)
        .join("accounts")
}

pub(super) fn ensure_private_dir(dir: &Path) -> io::Result<()> {
    if !dir.exists() {
        if let Some(parent) = dir.parent() {
            fs::create_dir_all(parent)?;
        }
        DirBuilder::new().mode(0o700).create(dir)?;
    }
    Ok(())
}

pub(super) fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&tmp, path)
}

pub(super) fn load_index(dir: &Path) -> io::Result<Records> {
    let mut records = BTreeMap::new();
    let text = match fs::read_to_string(dir.join(storage_paths::ACCOUNTS_INDEX)) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(records),
        Err(error) => return Err(error),
    };
    for line in text.lines() {
        let mut parts = line.split('\t');
        let (Some(account_type), Some(name), Some(owner_package)) =
            (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        if !valid_id(account_type) || !valid_id(name) || !valid_id(owner_package) {
            continue;
        }
        let mut visibility = BTreeMap::new();
        if let Some(vis_field) = parts.next() {
            for pair in vis_field.split(',').filter(|s| !s.is_empty()) {
                if let Some((pkg, code)) = pair.split_once('=')
                    && valid_id(pkg)
                    && let Ok(val) = code.parse::<i32>()
                {
                    visibility.insert(pkg.to_owned(), val);
                }
            }
        }
        let rec = AccountRecord {
            account_type: account_type.to_owned(),
            name: name.to_owned(),
            owner_package: owner_package.to_owned(),
            visibility,
            authenticated_ms: parts.next().and_then(|ms| ms.parse().ok()).unwrap_or(0),
            previous_name: (parts.next().filter(|name| !name.is_empty())).map(str::to_owned),
            token_grants: (parts.next().unwrap_or_default().split(','))
                .filter_map(|pair| pair.split_once('='))
                .filter(|(package, _)| valid_id(package))
                .filter_map(|(package, kind)| Some((package.to_owned(), unescape(kind)?)))
                .collect(),
            ..Default::default()
        };
        records.insert(rec.key(), rec);
    }
    Ok(records)
}

pub(super) fn save_all(dir: &Path, records: &Records) -> io::Result<()> {
    ensure_private_dir(dir)?;
    let mut index = String::new();
    use std::fmt::Write;
    for rec in records.values() {
        write!(index, "{}\t{}\t{}\t", rec.account_type, rec.name, rec.owner_package)
            .expect("writing into a String");
        for (i, (package, visibility)) in rec.visibility.iter().enumerate() {
            if i != 0 {
                index.push(',');
            }
            write!(index, "{package}={visibility}").expect("writing into a String");
        }
        write!(
            index,
            "\t{}\t{}\t",
            rec.authenticated_ms,
            rec.previous_name.as_deref().unwrap_or_default()
        )
        .expect("writing into a String");
        for (i, (package, kind)) in rec.token_grants.iter().enumerate() {
            if i != 0 {
                index.push(',');
            }
            index.push_str(package);
            index.push('=');
            escape(&mut index, kind);
        }
        index.push('\n');
    }
    let secrets_path = dir.join("secrets.bin");
    // The index goes last: until it is there, the accounts are the old ones.
    if !records.values().any(AccountRecord::has_secrets) {
        write_private(&dir.join(storage_paths::ACCOUNTS_INDEX), index.as_bytes())?;
        return match fs::remove_file(&secrets_path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    #[cfg(feature = "keystore")]
    {
        let mut plain = serialize_secrets(records);
        let sealed = encrypt_secrets(dir, &plain);
        plain.fill(0);
        write_private(&secrets_path, &sealed?)?;
        write_private(&dir.join(storage_paths::ACCOUNTS_INDEX), index.as_bytes())
    }
    #[cfg(not(feature = "keystore"))]
    {
        let _ = (records, secrets_path, index);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "encrypted account storage requires the keystore feature",
        ))
    }
}

/// All of it, secrets included. What cannot be opened is an error: going on
/// without the secrets would erase them with the next change.
pub(super) fn load(dir: &Path) -> io::Result<Records> {
    #[cfg_attr(not(feature = "keystore"), allow(unused_mut))]
    let mut records = load_index(dir)?;
    #[cfg(feature = "keystore")]
    if !records.is_empty() {
        match fs::read(dir.join("secrets.bin")) {
            Ok(sealed) => {
                let mut plain = decrypt_secrets(dir, &sealed)?;
                let read = deserialize_secrets(&plain, &mut records);
                plain.fill(0);
                read?;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(records)
}

pub(super) fn lock(dir: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(dir.join("lock"))
}
