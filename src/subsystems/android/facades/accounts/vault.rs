//! Where the accounts of every app are kept. Each open app has a process of
//! its own over the same files, so what is in memory is only a copy: a change
//! takes the lock, reads what is there now, and then writes.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

const MAX_ACCOUNTS: usize = 64;
/// The entries that one account keeps, of each kind.
pub(super) const MAX_ENTRIES: usize = 512;
const MAX_FIELD_LEN: usize = 512;
pub(super) const MAX_SECRET_LEN: usize = 8192;
const ACCOUNTS_REL_DIR: &str = "Library/Application Support/Aether/accounts";
#[cfg(feature = "keystore")]
const SECRETS_BINDING: &[u8] = b"Aether AccountManager secrets v1";

pub(super) type Records = BTreeMap<(String, String), AccountRecord>;

/// Public summary of a stored account. Never carries passwords, tokens or user data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountSummary {
    pub account_type: String,
    pub name: String,
    pub owner_package: String,
}

#[derive(Clone, Default, PartialEq)]
pub(super) struct AccountRecord {
    pub(super) account_type: String,
    pub(super) name: String,
    pub(super) owner_package: String,
    pub(super) visibility: BTreeMap<String, i32>,
    pub(super) password: Option<String>,
    pub(super) user_data: BTreeMap<String, String>,
    pub(super) auth_tokens: BTreeMap<String, String>,
    /// `System.currentTimeMillis` of the last time that it was confirmed.
    pub(super) authenticated_ms: i64,
    /// What it was called before the last `renameAccount`.
    pub(super) previous_name: Option<String>,
    /// The apps that the user lets have the tokens of a type, besides those of
    /// the owner: package and type.
    pub(super) token_grants: BTreeSet<(String, String)>,
}

/// Any text as a part of the index, without what separates the others.
fn escape(out: &mut String, text: &str) {
    use std::fmt::Write;
    for c in text.chars() {
        match c {
            '%' | ',' | '\t' | '\n' | '\r' => {
                write!(out, "%{:02x}", c as u32).expect("writing into a String")
            }
            _ => out.push(c),
        }
    }
}

fn unescape(text: &str) -> Option<String> {
    let mut parts = text.split('%');
    let mut out = parts.next()?.to_owned();
    for part in parts {
        let code = u8::from_str_radix(part.get(..2)?, 16).ok()?;
        out.push(code as char);
        out.push_str(&part[2..]);
    }
    Some(out)
}

impl AccountRecord {
    pub(super) fn key(&self) -> (String, String) {
        (self.account_type.clone(), self.name.clone())
    }

    // Both ordinary and forced notifications need only the identity and
    // visibility seen by account_news. Never hold credentials in the queue.
    fn notice(&self) -> Self {
        Self {
            account_type: self.account_type.clone(),
            name: self.name.clone(),
            visibility: self.visibility.clone(),
            ..Default::default()
        }
    }

    fn has_secrets(&self) -> bool {
        self.password.is_some() || !self.user_data.is_empty() || !self.auth_tokens.is_empty()
    }
}

pub(super) fn accounts_dir(home: &Path) -> PathBuf {
    home.join(ACCOUNTS_REL_DIR)
}

fn ensure_private_dir(dir: &Path) -> io::Result<()> {
    if !dir.exists() {
        if let Some(parent) = dir.parent() {
            fs::create_dir_all(parent)?;
        }
        DirBuilder::new().mode(0o700).create(dir)?;
    }
    Ok(())
}

fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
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

pub(super) fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_FIELD_LEN
        && !value
            .bytes()
            .any(|b| matches!(b, 0 | b'\n' | b'\r' | b'\t'))
}

fn encode_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn encode_str(out: &mut Vec<u8>, s: &str) {
    encode_u32(out, s.len() as u32);
    out.extend_from_slice(s.as_bytes());
}

fn decode_u32(buf: &mut &[u8]) -> io::Result<u32> {
    if buf.len() < 4 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let (head, rest) = buf.split_at(4);
    *buf = rest;
    Ok(u32::from_le_bytes(head.try_into().unwrap()))
}

fn decode_str(buf: &mut &[u8]) -> io::Result<String> {
    let len = decode_u32(buf)? as usize;
    if len > MAX_SECRET_LEN || buf.len() < len {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let (head, rest) = buf.split_at(len);
    *buf = rest;
    String::from_utf8(head.to_vec()).map_err(|_| io::ErrorKind::InvalidData.into())
}

fn serialize_secrets(records: &Records) -> Vec<u8> {
    let mut out = Vec::new();
    let with_secrets: Vec<&AccountRecord> = records.values().filter(|r| r.has_secrets()).collect();
    encode_u32(&mut out, 1); // format version
    encode_u32(&mut out, with_secrets.len() as u32);
    for rec in with_secrets {
        encode_str(&mut out, &rec.account_type);
        encode_str(&mut out, &rec.name);
        match &rec.password {
            Some(pw) => {
                encode_u32(&mut out, 1);
                encode_str(&mut out, pw);
            }
            None => encode_u32(&mut out, 0),
        }
        encode_u32(&mut out, rec.user_data.len() as u32);
        for (k, v) in &rec.user_data {
            encode_str(&mut out, k);
            encode_str(&mut out, v);
        }
        encode_u32(&mut out, rec.auth_tokens.len() as u32);
        for (k, v) in &rec.auth_tokens {
            encode_str(&mut out, k);
            encode_str(&mut out, v);
        }
    }
    out
}

fn deserialize_secrets(bytes: &[u8], records: &mut Records) -> io::Result<()> {
    let mut cur = bytes;
    if decode_u32(&mut cur)? != 1 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let count = decode_u32(&mut cur)? as usize;
    if count > MAX_ACCOUNTS {
        return Err(io::ErrorKind::InvalidData.into());
    }
    for _ in 0..count {
        let account_type = decode_str(&mut cur)?;
        let name = decode_str(&mut cur)?;
        let has_pw = decode_u32(&mut cur)?;
        let password = if has_pw == 1 {
            Some(decode_str(&mut cur)?)
        } else {
            None
        };
        let ud_count = decode_u32(&mut cur)? as usize;
        let mut user_data = BTreeMap::new();
        if ud_count > MAX_ENTRIES {
            return Err(io::ErrorKind::InvalidData.into());
        }
        for _ in 0..ud_count {
            let k = decode_str(&mut cur)?;
            let v = decode_str(&mut cur)?;
            user_data.insert(k, v);
        }
        let tok_count = decode_u32(&mut cur)? as usize;
        let mut auth_tokens = BTreeMap::new();
        if tok_count > MAX_ENTRIES {
            return Err(io::ErrorKind::InvalidData.into());
        }
        for _ in 0..tok_count {
            let k = decode_str(&mut cur)?;
            let v = decode_str(&mut cur)?;
            auth_tokens.insert(k, v);
        }
        if let Some(rec) = records.get_mut(&(account_type, name)) {
            rec.password = password;
            rec.user_data = user_data;
            rec.auth_tokens = auth_tokens;
        }
    }
    Ok(())
}

#[cfg(feature = "keystore")]
fn load_or_create_keys(
    dir: &Path,
) -> io::Result<(Vec<u8>, crate::platforms::key_wrapping::Envelope)> {
    use crate::platforms::key_wrapping;
    let owner_path = dir.join("owner.key");
    let env_path = dir.join("wrap.env");
    if owner_path.is_file() && env_path.is_file() {
        let owner = fs::read(&owner_path)?;
        let env_bytes = fs::read(&env_path)?;
        let env: key_wrapping::Envelope = env_bytes
            .try_into()
            .map_err(|_| io::ErrorKind::InvalidData)?;
        key_wrapping::verify(&owner, SECRETS_BINDING, &env)?;
        return Ok((owner, env));
    }
    let owner = key_wrapping::create()?;
    let mut raw = [0u8; 32];
    crate::platforms::process::entropy(&mut raw)?;
    let env = key_wrapping::seal(&owner, SECRETS_BINDING, &raw)?;
    raw.fill(0);
    write_private(&owner_path, &owner)?;
    write_private(&env_path, &env)?;
    Ok((owner, env))
}

#[cfg(feature = "keystore")]
fn encrypt_secrets(dir: &Path, plain: &[u8]) -> io::Result<Vec<u8>> {
    let (owner, env) = load_or_create_keys(dir)?;
    crate::platforms::key_wrapping::seal_message(&owner, SECRETS_BINDING, &env, plain)
}

#[cfg(feature = "keystore")]
fn decrypt_secrets(dir: &Path, combined: &[u8]) -> io::Result<Vec<u8>> {
    let owner = fs::read(dir.join("owner.key"))?;
    let env_bytes = fs::read(dir.join("wrap.env"))?;
    let env: crate::platforms::key_wrapping::Envelope = env_bytes
        .try_into()
        .map_err(|_| io::ErrorKind::InvalidData)?;
    let plain_len = combined
        .len()
        .checked_sub(28)
        .filter(|&n| n > 0)
        .ok_or(io::ErrorKind::InvalidData)?;
    let mut out = vec![0u8; plain_len];
    crate::platforms::key_wrapping::open_message(
        &owner,
        SECRETS_BINDING,
        &env,
        combined,
        &mut out,
    )?;
    Ok(out)
}

fn load_index(dir: &Path) -> io::Result<Records> {
    let mut records = BTreeMap::new();
    let text = match fs::read_to_string(dir.join("index.tsv")) {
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

fn save_all(dir: &Path, records: &Records) -> io::Result<()> {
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
        write_private(&dir.join("index.tsv"), index.as_bytes())?;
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
        write_private(&dir.join("index.tsv"), index.as_bytes())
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
fn load(dir: &Path) -> io::Result<Records> {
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

/// The inode, the time and the size of the index. Each write makes a new file.
type Stamp = (u64, i64, i64, u64);

fn stamp(dir: &Path) -> io::Result<Option<Stamp>> {
    match fs::metadata(dir.join("index.tsv")) {
        Ok(known) => Ok(Some((
            known.ino(),
            known.mtime(),
            known.mtime_nsec(),
            known.size(),
        ))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn lock(dir: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(dir.join("lock"))
}

#[derive(Default)]
pub(in super::super) struct Vault {
    dir: Option<PathBuf>,
    /// The version of the index that `records` holds.
    seen: Option<Stamp>,
    records: Records,
    /// Whether `records` was ever read, so that a difference is a change.
    loaded: bool,
    /// The accounts that Android would tell the apps about, as they were and
    /// as they are, since the last time that somebody took them.
    news: Vec<AccountRecord>,
}

/// What a change broadcast is about. User data, tokens and the time of the
/// last confirmation change in silence.
fn told(old: &Records, new: &Records) -> Vec<AccountRecord> {
    let same = |a: &AccountRecord, b: &AccountRecord| {
        a.password == b.password && a.visibility == b.visibility
    };
    let gone = (old.iter()).filter(|(key, was)| new.get(key).is_none_or(|now| !same(was, now)));
    let came = (new.iter()).filter(|(key, now)| old.get(key).is_none_or(|was| !same(was, now)));
    gone.chain(came)
        .map(|(_, record)| record.notice())
        .collect()
}

impl Vault {
    pub(super) fn at(dir: PathBuf) -> Self {
        Self {
            dir: Some(dir),
            ..Default::default()
        }
    }

    fn directory(&mut self) -> io::Result<PathBuf> {
        if self.dir.is_none() {
            self.dir = std::env::home_dir()
                .filter(|p| p.is_absolute())
                .map(|h| accounts_dir(&h));
        }
        self.dir.clone().ok_or(io::ErrorKind::NotFound.into())
    }

    /// The caller has the lock, or there is nothing to lock.
    fn refresh(&mut self, dir: &Path) -> io::Result<()> {
        let now = stamp(dir)?;
        if now != self.seen {
            // Keep the stamp paired with the cached records until load succeeds.
            // Otherwise a later missing index can look like a hit after an error.
            let records = match now {
                Some(_) => load(dir)?,
                None => Records::new(),
            };
            self.replace(records);
            self.seen = now;
        }
        Ok(())
    }

    fn replace(&mut self, records: Records) {
        if self.loaded {
            self.news.extend(told(&self.records, &records));
        }
        self.records = records;
    }

    /// Tell of this account although nothing that shows changed.
    pub(super) fn touch(&mut self, key: &(String, String)) {
        if let Some(record) = self.records.get(key) {
            self.news.push(record.notice());
        }
    }

    pub(super) fn take_news(&mut self) -> Vec<AccountRecord> {
        std::mem::take(&mut self.news)
    }

    /// The accounts as they are now. Without any, nothing is opened.
    pub(super) fn read(&mut self) -> io::Result<&Records> {
        let dir = self.directory()?;
        if stamp(&dir)? != self.seen {
            if dir.is_dir() {
                let lock = lock(&dir)?;
                lock.lock_shared()?;
                self.refresh(&dir)?;
            } else {
                self.seen = None;
                self.replace(Records::new());
            }
        }
        self.loaded = true;
        Ok(&self.records)
    }

    /// Change the accounts, all of it or nothing. `edit` may run twice, first
    /// on no accounts at all.
    pub(super) fn change<T, E: From<io::Error>>(
        &mut self,
        mut edit: impl FnMut(&mut Records) -> Result<T, E>,
    ) -> Result<T, E> {
        let dir = self.directory()?;
        if self.read()?.is_empty() {
            // One that changes nothing leaves no directory behind.
            let mut empty = Records::new();
            let answer = edit(&mut empty)?;
            if empty.is_empty() {
                return Ok(answer);
            }
        }
        ensure_private_dir(&dir)?;
        let lock = lock(&dir)?;
        lock.lock()?;
        self.refresh(&dir)?;
        let mut changed = self.records.clone();
        let answer = edit(&mut changed)?;
        if changed.len() > MAX_ACCOUNTS {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "too many accounts").into());
        }
        if changed != self.records {
            save_all(&dir, &changed)?;
            self.seen = stamp(&dir)?;
            self.replace(changed);
        }
        Ok(answer)
    }
}

/// Lists all stored accounts (public metadata only; never exposes secrets).
pub fn list_public(home: &Path) -> io::Result<Vec<AccountSummary>> {
    Ok(load_index(&accounts_dir(home))?
        .into_values()
        .map(|r| AccountSummary {
            account_type: r.account_type,
            name: r.name,
            owner_package: r.owner_package,
        })
        .collect())
}

/// Removes one account and re-seals remaining encrypted secrets.
pub fn remove_account(home: &Path, account_type: &str, name: &str) -> io::Result<bool> {
    let key = (account_type.to_owned(), name.to_owned());
    Vault::at(accounts_dir(home)).change(|records| Ok(records.remove(&key).is_some()))
}

/// An app that the user lets have the tokens of an account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenGrant {
    pub account_type: String,
    pub name: String,
    pub package: String,
    pub token_type: String,
}

pub fn list_token_grants(home: &Path) -> io::Result<Vec<TokenGrant>> {
    let records = load_index(&accounts_dir(home))?.into_values();
    Ok(records
        .flat_map(|record| {
            let (account_type, name) = (record.account_type, record.name);
            (record.token_grants.into_iter()).map(move |(package, token_type)| TokenGrant {
                account_type: account_type.clone(),
                name: name.clone(),
                package,
                token_type,
            })
        })
        .collect())
}

/// Takes back every token of the account that the user let `package` have.
/// How many there were.
pub fn revoke_tokens(
    home: &Path,
    account_type: &str,
    name: &str,
    package: &str,
) -> io::Result<usize> {
    let key = (account_type.to_owned(), name.to_owned());
    Vault::at(accounts_dir(home)).change(|records| {
        Ok(records.get_mut(&key).map_or(0, |record| {
            let before = record.token_grants.len();
            record.token_grants.retain(|(granted, _)| granted != package);
            before - record.token_grants.len()
        }))
    })
}

/// The user lets `package` see the account, or hides it again, as the settings
/// of Android do. `None` when there is no such account. What its authenticator
/// decided for good is not for the user to change.
pub fn set_shown(
    home: &Path,
    account_type: &str,
    name: &str,
    package: &str,
    shown: bool,
) -> io::Result<Option<()>> {
    let key = (account_type.to_owned(), name.to_owned());
    let refused = |reason: &str| Err(io::Error::new(io::ErrorKind::PermissionDenied, reason));
    if !package.contains('.') || !valid_id(package) || package.contains(['=', ',', ':']) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid package"));
    }
    Vault::at(accounts_dir(home)).change(|records| {
        let Some(record) = records.get_mut(&key) else {
            return Ok(None);
        };
        if record.owner_package == package {
            return refused("the authenticator always sees its accounts");
        }
        let now = super::resolved(Some(record), package);
        if super::is_visible(now) == shown {
            return Ok(Some(()));
        }
        if matches!(now, super::VISIBILITY_VISIBLE | super::VISIBILITY_NOT_VISIBLE) {
            return refused("the authenticator decided this for good");
        }
        if !record.visibility.contains_key(package) && record.visibility.len() >= MAX_ENTRIES {
            return refused("too many apps for one account");
        }
        let value = match shown {
            true => super::VISIBILITY_USER_MANAGED_VISIBLE,
            false => super::VISIBILITY_USER_MANAGED_NOT_VISIBLE,
        };
        record.visibility.insert(package.to_owned(), value);
        Ok(Some(()))
    })
}

/// Removes all accounts owned by an uninstalled authenticator package, and
/// what the user or the owner of an account let the package have. How many
/// accounts there were.
pub fn remove_by_owner(home: &Path, owner_package: &str) -> io::Result<usize> {
    Vault::at(accounts_dir(home)).change(|records| {
        let before = records.len();
        records.retain(|_, rec| rec.owner_package != owner_package);
        for record in records.values_mut() {
            record.token_grants.retain(|(package, _)| package != owner_package);
            record.visibility.remove(owner_package);
        }
        Ok(before - records.len())
    })
}
