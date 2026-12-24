//! Local Android `AccountManager` (`android.accounts.IAccountManager`, AET-201).
//!
//! Transaction codes follow `android-15.0.0_r1` `IAccountManager.aidl` (`204f128526c9a44c`).
//! Passwords, auth tokens and user data are never written to logs or CLI output.
//! On `keystore` builds, secrets are encrypted at rest with CryptoKit AES-GCM-256
//! wrapped by a device-bound Secure Enclave P-256 key (`key_wrapping`).
//! When no accounts exist on disk, queries return the exact empty answers with
//! zero cryptographic or disk overhead.
use super::*;
use std::{
    collections::BTreeMap,
    fs::{self, DirBuilder, OpenOptions},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

pub const DESCRIPTOR: &str = "android.accounts.IAccountManager";

// IAccountManager, android-15.0.0_r1 (204f128526c9a44c).
const GET_PASSWORD: u32 = 1;
const GET_USER_DATA: u32 = 2;
const GET_AUTHENTICATOR_TYPES: u32 = 3;
const GET_ACCOUNTS_FOR_PACKAGE: u32 = 4;
const GET_ACCOUNTS_BY_TYPE_FOR_PACKAGE: u32 = 5;
const GET_ACCOUNTS_AS_USER: u32 = 6;
const ADD_ACCOUNT_EXPLICITLY: u32 = 10;
const REMOVE_ACCOUNT_EXPLICITLY: u32 = 12;
const INVALIDATE_AUTH_TOKEN: u32 = 14;
const PEEK_AUTH_TOKEN: u32 = 15;
const SET_AUTH_TOKEN: u32 = 16;
const SET_PASSWORD: u32 = 17;
const CLEAR_PASSWORD: u32 = 18;
const SET_USER_DATA: u32 = 19;
const SET_ACCOUNT_VISIBILITY: u32 = 39;
const GET_ACCOUNT_VISIBILITY: u32 = 40;
const REGISTER_ACCOUNT_LISTENER: u32 = 42;
const UNREGISTER_ACCOUNT_LISTENER: u32 = 43;

/// `AccountManager.VISIBILITY_*` constants.
pub const VISIBILITY_UNDEFINED: i32 = 0;
pub const VISIBILITY_VISIBLE: i32 = 1;
pub const VISIBILITY_USER_MANAGED_VISIBLE: i32 = 2;
pub const VISIBILITY_USER_MANAGED_NOT_VISIBLE: i32 = 3;
pub const VISIBILITY_NOT_VISIBLE: i32 = 4;

const MAX_ACCOUNTS: usize = 64;
const MAX_FIELD_LEN: usize = 512;
const MAX_SECRET_LEN: usize = 8192;
const ACCOUNTS_REL_DIR: &str = "Library/Application Support/Aether/accounts";
#[cfg(feature = "keystore")]
const SECRETS_BINDING: &[u8] = b"Aether AccountManager secrets v1";

/// Public summary of a stored account. Never carries passwords, tokens or user data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountSummary {
    pub account_type: String,
    pub name: String,
    pub owner_package: String,
}

#[derive(Clone, Default)]
struct AccountRecord {
    account_type: String,
    name: String,
    owner_package: String,
    visibility: BTreeMap<String, i32>,
    password: Option<String>,
    user_data: BTreeMap<String, String>,
    auth_tokens: BTreeMap<String, String>,
}

impl AccountRecord {
    fn key(&self) -> (String, String) {
        (self.account_type.clone(), self.name.clone())
    }

    fn visible_to(&self, package: &str) -> bool {
        if self.owner_package == package {
            return true;
        }
        matches!(
            self.visibility.get(package).copied().unwrap_or(VISIBILITY_NOT_VISIBLE),
            VISIBILITY_VISIBLE | VISIBILITY_USER_MANAGED_VISIBLE
        )
    }

    fn has_secrets(&self) -> bool {
        self.password.is_some() || !self.user_data.is_empty() || !self.auth_tokens.is_empty()
    }
}

pub(super) fn known(code: u32) -> bool {
    matches!(
        code,
        GET_PASSWORD
            | GET_USER_DATA
            | GET_AUTHENTICATOR_TYPES
            | GET_ACCOUNTS_FOR_PACKAGE
            | GET_ACCOUNTS_BY_TYPE_FOR_PACKAGE
            | GET_ACCOUNTS_AS_USER
            | ADD_ACCOUNT_EXPLICITLY
            | REMOVE_ACCOUNT_EXPLICITLY
            | INVALIDATE_AUTH_TOKEN
            | PEEK_AUTH_TOKEN
            | SET_AUTH_TOKEN
            | SET_PASSWORD
            | CLEAR_PASSWORD
            | SET_USER_DATA
            | SET_ACCOUNT_VISIBILITY
            | GET_ACCOUNT_VISIBILITY
            | REGISTER_ACCOUNT_LISTENER
            | UNREGISTER_ACCOUNT_LISTENER
    )
}

fn accounts_dir(home: &Path) -> PathBuf {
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

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_FIELD_LEN
        && !value.bytes().any(|b| matches!(b, 0 | b'\n' | b'\r' | b'\t'))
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

fn serialize_secrets(records: &BTreeMap<(String, String), AccountRecord>) -> Vec<u8> {
    let mut out = Vec::new();
    let with_secrets: Vec<&AccountRecord> =
        records.values().filter(|r| r.has_secrets()).collect();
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

fn deserialize_secrets(
    bytes: &[u8],
    records: &mut BTreeMap<(String, String), AccountRecord>,
) -> io::Result<()> {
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
        for _ in 0..ud_count.min(64) {
            let k = decode_str(&mut cur)?;
            let v = decode_str(&mut cur)?;
            user_data.insert(k, v);
        }
        let tok_count = decode_u32(&mut cur)? as usize;
        let mut auth_tokens = BTreeMap::new();
        for _ in 0..tok_count.min(64) {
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
fn load_or_create_keys(dir: &Path) -> io::Result<(Vec<u8>, crate::platforms::key_wrapping::Envelope)> {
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
    crate::platforms::key_wrapping::open_message(&owner, SECRETS_BINDING, &env, combined, &mut out)?;
    Ok(out)
}

fn load_index(dir: &Path) -> BTreeMap<(String, String), AccountRecord> {
    let mut records = BTreeMap::new();
    let Ok(text) = fs::read_to_string(dir.join("index.tsv")) else {
        return records;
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
            ..Default::default()
        };
        records.insert(rec.key(), rec);
    }
    records
}

fn save_all(dir: &Path, records: &BTreeMap<(String, String), AccountRecord>) -> io::Result<()> {
    ensure_private_dir(dir)?;
    let mut index = String::new();
    for rec in records.values() {
        let vis: Vec<String> = rec
            .visibility
            .iter()
            .map(|(pkg, v)| format!("{pkg}={v}"))
            .collect();
        index.push_str(&format!(
            "{}\t{}\t{}\t{}\n",
            rec.account_type,
            rec.name,
            rec.owner_package,
            vis.join(",")
        ));
    }
    write_private(&dir.join("index.tsv"), index.as_bytes())?;
    let secrets_path = dir.join("secrets.bin");
    let any_secrets = records.values().any(AccountRecord::has_secrets);
    if !any_secrets {
        let _ = fs::remove_file(&secrets_path);
        return Ok(());
    }
    #[cfg(feature = "keystore")]
    {
        let mut plain = serialize_secrets(records);
        let sealed = encrypt_secrets(dir, &plain);
        plain.fill(0);
        write_private(&secrets_path, &sealed?)?;
    }
    #[cfg(not(feature = "keystore"))]
    {
        let _ = (records, secrets_path);
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "encrypted account storage requires the keystore feature",
        ));
    }
    Ok(())
}

/// Lists all stored accounts (public metadata only; never exposes secrets).
pub fn list_public(home: &Path) -> Vec<AccountSummary> {
    let dir = accounts_dir(home);
    if !dir.is_dir() {
        return Vec::new();
    }
    load_index(&dir)
        .into_values()
        .map(|r| AccountSummary {
            account_type: r.account_type,
            name: r.name,
            owner_package: r.owner_package,
        })
        .collect()
}

/// Removes one account and re-seals remaining encrypted secrets.
pub fn remove_account(home: &Path, account_type: &str, name: &str) -> io::Result<bool> {
    let dir = accounts_dir(home);
    if !dir.is_dir() {
        return Ok(false);
    }
    let mut store = Accounts::load_from(dir);
    let removed = store
        .records
        .remove(&(account_type.to_owned(), name.to_owned()))
        .is_some();
    if removed {
        store.persist()?;
    }
    Ok(removed)
}

/// Removes all accounts owned by an uninstalled authenticator package.
pub fn remove_by_owner(home: &Path, owner_package: &str) -> io::Result<usize> {
    let dir = accounts_dir(home);
    if !dir.is_dir() {
        return Ok(0);
    }
    let mut store = Accounts::load_from(dir);
    let before = store.records.len();
    store
        .records
        .retain(|_, rec| rec.owner_package != owner_package);
    let removed = before - store.records.len();
    if removed > 0 {
        store.persist()?;
    }
    Ok(removed)
}

#[derive(Default)]
pub(super) struct Accounts {
    dir: Option<PathBuf>,
    loaded: bool,
    records: BTreeMap<(String, String), AccountRecord>,
}

impl Accounts {
    #[cfg(test)]
    fn in_dir(dir: PathBuf) -> Self {
        Self::load_from(dir)
    }

    fn load_from(dir: PathBuf) -> Self {
        let mut records = load_index(&dir);
        #[cfg(feature = "keystore")]
        if !records.is_empty() {
            let secrets_path = dir.join("secrets.bin");
            if let Ok(sealed) = fs::read(&secrets_path)
                && let Ok(mut plain) = decrypt_secrets(&dir, &sealed)
            {
                let _ = deserialize_secrets(&plain, &mut records);
                plain.fill(0);
            }
        }
        Self {
            dir: Some(dir),
            loaded: true,
            records,
        }
    }

    fn ensure_loaded(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        if self.dir.is_none() {
            self.dir = std::env::home_dir()
                .filter(|p| p.is_absolute())
                .map(|h| accounts_dir(&h));
        }
        if let Some(dir) = self.dir.clone()
            && dir.is_dir()
        {
            *self = Self::load_from(dir);
        }
    }

    fn persist(&self) -> io::Result<()> {
        if let Some(dir) = &self.dir {
            save_all(dir, &self.records)?;
        }
        Ok(())
    }

    fn write_accounts(&self, reply: &mut Writer, filter_type: Option<&str>, viewer: &str) {
        let visible: Vec<&AccountRecord> = self
            .records
            .values()
            .filter(|rec| {
                filter_type.is_none_or(|t| rec.account_type == t) && rec.visible_to(viewer)
            })
            .collect();
        reply.i32(visible.len() as i32);
        for rec in visible {
            // Account.writeToParcel: presence(1), name, type, accessId(null)
            reply.i32(1).string(&rec.name).string(&rec.account_type).i32(-1);
        }
    }
}

fn read_account(request: &mut Reader<'_>) -> Result<(String, String), Refusal> {
    if request.i32().map_err(malformed)? == 0 {
        return Err(Refusal::Exception(EX_NULL_POINTER, "account is null".into()));
    }
    let name = request.string().map_err(malformed)?;
    let account_type = request.string().map_err(malformed)?;
    let _access_id = request.nullable_string().map_err(malformed)?;
    if !valid_id(&name) || !valid_id(&account_type) {
        return Err(Refusal::Exception(
            EX_ILLEGAL_ARGUMENT,
            "invalid account name or type".into(),
        ));
    }
    Ok((account_type, name))
}

fn write_nullable(reply: &mut Writer, value: Option<&str>) {
    match value {
        Some(text) => {
            reply.string(text);
        }
        None => {
            reply.i32(-1);
        }
    }
}

pub(super) fn answer(
    accounts: &mut Accounts,
    call: &Call<'_>,
    package: &str,
    request: &mut Reader<'_>,
    reply: &mut Writer,
) -> Result<(), Refusal> {
    accounts.ensure_loaded();
    let denied = || Refusal::Exception(EX_SECURITY, "account outside caller authenticator".into());
    match call.code {
        GET_AUTHENTICATOR_TYPES => {
            let user_id = request.i32().map_err(malformed)?;
            finish(request)?;
            if user_id != 0 {
                return Err(Refusal::Exception(EX_SECURITY, "invalid user".into()));
            }
            // Empty array when no authenticator descriptors are synthesized yet.
            reply.i32(0);
        }
        GET_ACCOUNTS_FOR_PACKAGE => {
            let target_pkg = request.nullable_string().map_err(malformed)?;
            let _uid = request.i32().map_err(malformed)?;
            let _op_pkg = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            let viewer = target_pkg.as_deref().unwrap_or(package);
            if viewer != package {
                return Err(denied());
            }
            accounts.write_accounts(reply, None, package);
        }
        GET_ACCOUNTS_BY_TYPE_FOR_PACKAGE => {
            let account_type = request.nullable_string().map_err(malformed)?;
            let target_pkg = request.nullable_string().map_err(malformed)?;
            let _op_pkg = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            let viewer = target_pkg.as_deref().unwrap_or(package);
            if viewer != package {
                return Err(denied());
            }
            accounts.write_accounts(reply, account_type.as_deref(), package);
        }
        GET_ACCOUNTS_AS_USER => {
            let account_type = request.nullable_string().map_err(malformed)?;
            let user_id = request.i32().map_err(malformed)?;
            let _op_pkg = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            if user_id != 0 {
                return Err(Refusal::Exception(EX_SECURITY, "invalid user".into()));
            }
            accounts.write_accounts(reply, account_type.as_deref(), package);
        }
        ADD_ACCOUNT_EXPLICITLY => {
            let (account_type, name) = read_account(request)?;
            let password = request.nullable_string().map_err(malformed)?;
            if let Some(pw) = &password
                && pw.len() > MAX_SECRET_LEN
            {
                return Err(Refusal::Exception(EX_ILLEGAL_ARGUMENT, "password too long".into()));
            }
            let mut user_data = BTreeMap::new();
            if request.i32().map_err(malformed)? != 0
                && let Some(extras) = crate::android::binder::bundle::PrivateExtras::read(request)
                    .map_err(malformed)?
            {
                for (k, v) in extras.entries().map_err(malformed)? {
                    if let crate::android::binder::bundle::Extra::Text(val) = v
                        && valid_id(&k)
                        && val.len() <= MAX_SECRET_LEN
                    {
                        user_data.insert(k, val);
                    }
                }
            }
            let _op_pkg = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            let key = (account_type.clone(), name.clone());
            if accounts.records.contains_key(&key) {
                reply.i32(0);
                return Ok(());
            }
            if accounts.records.len() >= MAX_ACCOUNTS {
                return Err(Refusal::Exception(
                    EX_ILLEGAL_ARGUMENT,
                    "too many accounts".into(),
                ));
            }
            accounts.records.insert(
                key,
                AccountRecord {
                    account_type,
                    name,
                    owner_package: package.to_owned(),
                    visibility: BTreeMap::new(),
                    password,
                    user_data,
                    auth_tokens: BTreeMap::new(),
                },
            );
            accounts
                .persist()
                .map_err(|_| Refusal::Exception(EX_ILLEGAL_STATE, "account persist failed".into()))?;
            reply.i32(1);
        }
        REMOVE_ACCOUNT_EXPLICITLY => {
            let key = read_account(request)?;
            finish(request)?;
            let owned = accounts
                .records
                .get(&key)
                .is_some_and(|r| r.owner_package == package);
            if !owned {
                if accounts.records.contains_key(&key) {
                    return Err(denied());
                }
                reply.i32(0);
                return Ok(());
            }
            accounts.records.remove(&key);
            accounts
                .persist()
                .map_err(|_| Refusal::Exception(EX_ILLEGAL_STATE, "account persist failed".into()))?;
            reply.i32(1);
        }
        GET_PASSWORD => {
            let key = read_account(request)?;
            finish(request)?;
            let rec = accounts.records.get(&key).ok_or_else(denied)?;
            if rec.owner_package != package {
                return Err(denied());
            }
            write_nullable(reply, rec.password.as_deref());
        }
        SET_PASSWORD => {
            let key = read_account(request)?;
            let password = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            let rec = accounts.records.get_mut(&key).ok_or_else(denied)?;
            if rec.owner_package != package {
                return Err(denied());
            }
            rec.password = password;
            accounts
                .persist()
                .map_err(|_| Refusal::Exception(EX_ILLEGAL_STATE, "account persist failed".into()))?;
        }
        CLEAR_PASSWORD => {
            let key = read_account(request)?;
            finish(request)?;
            let rec = accounts.records.get_mut(&key).ok_or_else(denied)?;
            if rec.owner_package != package {
                return Err(denied());
            }
            rec.password = None;
            accounts
                .persist()
                .map_err(|_| Refusal::Exception(EX_ILLEGAL_STATE, "account persist failed".into()))?;
        }
        GET_USER_DATA => {
            let key = read_account(request)?;
            let field = request.string().map_err(malformed)?;
            finish(request)?;
            let rec = accounts.records.get(&key).ok_or_else(denied)?;
            if rec.owner_package != package {
                return Err(denied());
            }
            write_nullable(reply, rec.user_data.get(&field).map(String::as_str));
        }
        SET_USER_DATA => {
            let key = read_account(request)?;
            let field = request.string().map_err(malformed)?;
            let value = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            if !valid_id(&field) {
                return Err(Refusal::Exception(EX_ILLEGAL_ARGUMENT, "invalid key".into()));
            }
            let rec = accounts.records.get_mut(&key).ok_or_else(denied)?;
            if rec.owner_package != package {
                return Err(denied());
            }
            match value {
                Some(val) if val.len() <= MAX_SECRET_LEN => {
                    rec.user_data.insert(field, val);
                }
                None => {
                    rec.user_data.remove(&field);
                }
                _ => {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_ARGUMENT,
                        "value too long".into(),
                    ));
                }
            }
            accounts
                .persist()
                .map_err(|_| Refusal::Exception(EX_ILLEGAL_STATE, "account persist failed".into()))?;
        }
        PEEK_AUTH_TOKEN => {
            let key = read_account(request)?;
            let token_type = request.string().map_err(malformed)?;
            finish(request)?;
            let rec = accounts.records.get(&key).ok_or_else(denied)?;
            if rec.owner_package != package {
                return Err(denied());
            }
            write_nullable(reply, rec.auth_tokens.get(&token_type).map(String::as_str));
        }
        SET_AUTH_TOKEN => {
            let key = read_account(request)?;
            let token_type = request.string().map_err(malformed)?;
            let token = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            if !valid_id(&token_type) {
                return Err(Refusal::Exception(
                    EX_ILLEGAL_ARGUMENT,
                    "invalid token type".into(),
                ));
            }
            let rec = accounts.records.get_mut(&key).ok_or_else(denied)?;
            if rec.owner_package != package {
                return Err(denied());
            }
            match token {
                Some(val) if val.len() <= MAX_SECRET_LEN => {
                    rec.auth_tokens.insert(token_type, val);
                }
                None => {
                    rec.auth_tokens.remove(&token_type);
                }
                _ => {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_ARGUMENT,
                        "token too long".into(),
                    ));
                }
            }
            accounts
                .persist()
                .map_err(|_| Refusal::Exception(EX_ILLEGAL_STATE, "account persist failed".into()))?;
        }
        INVALIDATE_AUTH_TOKEN => {
            let account_type = request.string().map_err(malformed)?;
            let token = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            if let Some(token) = token {
                let mut changed = false;
                for rec in accounts.records.values_mut() {
                    if rec.account_type == account_type && rec.owner_package == package {
                        let before = rec.auth_tokens.len();
                        rec.auth_tokens.retain(|_, v| v != &token);
                        changed |= rec.auth_tokens.len() != before;
                    }
                }
                if changed {
                    accounts.persist().map_err(|_| {
                        Refusal::Exception(EX_ILLEGAL_STATE, "account persist failed".into())
                    })?;
                }
            }
        }
        SET_ACCOUNT_VISIBILITY => {
            let key = read_account(request)?;
            let target_pkg = request.string().map_err(malformed)?;
            let vis = request.i32().map_err(malformed)?;
            finish(request)?;
            if !valid_id(&target_pkg) || !(0..=4).contains(&vis) {
                return Err(Refusal::Exception(
                    EX_ILLEGAL_ARGUMENT,
                    "invalid visibility".into(),
                ));
            }
            let rec = accounts.records.get_mut(&key).ok_or_else(denied)?;
            if rec.owner_package != package {
                return Err(denied());
            }
            rec.visibility.insert(target_pkg, vis);
            accounts
                .persist()
                .map_err(|_| Refusal::Exception(EX_ILLEGAL_STATE, "account persist failed".into()))?;
            reply.i32(1);
        }
        GET_ACCOUNT_VISIBILITY => {
            let key = read_account(request)?;
            let target_pkg = request.string().map_err(malformed)?;
            finish(request)?;
            let vis = accounts
                .records
                .get(&key)
                .filter(|r| r.owner_package == package || target_pkg == package)
                .and_then(|r| {
                    if r.owner_package == target_pkg {
                        Some(VISIBILITY_VISIBLE)
                    } else {
                        r.visibility.get(&target_pkg).copied()
                    }
                })
                .unwrap_or(VISIBILITY_UNDEFINED);
            reply.i32(vis);
        }
        REGISTER_ACCOUNT_LISTENER | UNREGISTER_ACCOUNT_LISTENER => {
            // Accepted without retaining listener across sessions.
        }
        _ => return Err(Refusal::Exception(EX_UNSUPPORTED_OPERATION, "account op".into())),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir() -> PathBuf {
        let mut id = [0u8; 8];
        crate::platforms::process::entropy(&mut id).unwrap();
        let hex: String = id.iter().map(|b| format!("{b:02x}")).collect();
        let path = std::env::temp_dir().join(format!("aether-accounts-test-{hex}"));
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn write_account(w: &mut Writer, name: &str, account_type: &str) {
        w.i32(1).string(name).string(account_type).i32(-1);
    }

    fn invoke(
        accounts: &mut Accounts,
        package: &str,
        code: u32,
        body: impl FnOnce(&mut Writer),
    ) -> Result<Vec<u8>, i32> {
        let mut w = Writer::default();
        w.interface(DESCRIPTOR);
        body(&mut w);
        let call = Call {
            node: ACCOUNT_NODE,
            pid: 2,
            security_context: b"",
            code,
            uid: 10_009,
            parcel: &w.bytes,
            objects: &[],
        };
        let mut req = Reader::with_objects(call.parcel, call.objects);
        req.interface(DESCRIPTOR).unwrap();
        let mut reply = Writer::default();
        answer(accounts, &call, package, &mut req, &mut reply)
            .map(|()| reply.bytes)
            .map_err(|Refusal::Exception(exc, _)| exc)
    }

    #[test]
    fn empty_store_returns_empty_lists_without_touching_disk() {
        let home = scratch_dir();
        let mut accounts = Accounts::in_dir(home.join("accounts"));
        let res = invoke(&mut accounts, "dev.app", GET_ACCOUNTS_AS_USER, |w| {
            w.i32(-1).i32(0).string("dev.app");
        })
        .unwrap();
        assert_eq!(res, 0i32.to_le_bytes());
        assert!(!home.join("accounts").exists());
        fs::remove_dir_all(&home).unwrap();
    }

    #[cfg(feature = "keystore")]
    #[test]
    fn accounts_persist_encrypted_enforce_visibility_and_clean_up_on_owner_uninstall() {
        let home = scratch_dir();
        let dir = accounts_dir(&home);
        let secret_pw = "synthetic-password-never-plaintext-991";
        let secret_tok = "synthetic-oauth-token-never-plaintext-773";

        {
            let mut accounts = Accounts::in_dir(dir.clone());
            // Owner creates account with password.
            let added = invoke(&mut accounts, "org.auth.own", ADD_ACCOUNT_EXPLICITLY, |w| {
                write_account(w, "alice@example.invalid", "org.auth.type");
                w.string(secret_pw).i32(0).string("org.auth.own");
            })
            .unwrap();
            assert_eq!(added, 1i32.to_le_bytes());

            // Set auth token & user data.
            invoke(&mut accounts, "org.auth.own", SET_AUTH_TOKEN, |w| {
                write_account(w, "alice@example.invalid", "org.auth.type");
                w.string("oauth2").string(secret_tok);
            })
            .unwrap();
            invoke(&mut accounts, "org.auth.own", SET_USER_DATA, |w| {
                write_account(w, "alice@example.invalid", "org.auth.type");
                w.string("display").string("Alice");
            })
            .unwrap();

            // Another package cannot read password, token, or see the account yet.
            assert_eq!(
                invoke(&mut accounts, "com.other.app", GET_PASSWORD, |w| {
                    write_account(w, "alice@example.invalid", "org.auth.type");
                }),
                Err(EX_SECURITY)
            );
            assert_eq!(
                invoke(&mut accounts, "com.other.app", PEEK_AUTH_TOKEN, |w| {
                    write_account(w, "alice@example.invalid", "org.auth.type");
                    w.string("oauth2");
                }),
                Err(EX_SECURITY)
            );
            let hidden = invoke(&mut accounts, "com.other.app", GET_ACCOUNTS_AS_USER, |w| {
                w.i32(-1).i32(0).string("com.other.app");
            })
            .unwrap();
            assert_eq!(hidden, 0i32.to_le_bytes());

            // Owner grants visibility to com.other.app.
            invoke(&mut accounts, "org.auth.own", SET_ACCOUNT_VISIBILITY, |w| {
                write_account(w, "alice@example.invalid", "org.auth.type");
                w.string("com.other.app").i32(VISIBILITY_VISIBLE);
            })
            .unwrap();
            let shown = invoke(&mut accounts, "com.other.app", GET_ACCOUNTS_AS_USER, |w| {
                w.i32(-1).i32(0).string("com.other.app");
            })
            .unwrap();
            let mut r = Reader::new(&shown);
            assert_eq!((r.i32().unwrap(), r.i32().unwrap()), (1, 1));
            assert_eq!(r.string().unwrap(), "alice@example.invalid");
            assert_eq!(r.string().unwrap(), "org.auth.type");
        }

        // Verify passwords & tokens NEVER appear in plaintext on disk!
        let index_bytes = fs::read(dir.join("index.tsv")).unwrap();
        let secrets_bytes = fs::read(dir.join("secrets.bin")).unwrap();
        assert!(!index_bytes.windows(secret_pw.len()).any(|w| w == secret_pw.as_bytes()));
        assert!(!index_bytes.windows(secret_tok.len()).any(|w| w == secret_tok.as_bytes()));
        assert!(!secrets_bytes.windows(secret_pw.len()).any(|w| w == secret_pw.as_bytes()));
        assert!(!secrets_bytes.windows(secret_tok.len()).any(|w| w == secret_tok.as_bytes()));

        // Reload in a fresh session and confirm encrypted secrets decrypt cleanly for owner.
        {
            let mut reloaded = Accounts::in_dir(dir.clone());
            let pw = invoke(&mut reloaded, "org.auth.own", GET_PASSWORD, |w| {
                write_account(w, "alice@example.invalid", "org.auth.type");
            })
            .unwrap();
            assert_eq!(Reader::new(&pw).string().unwrap(), secret_pw);
            let tok = invoke(&mut reloaded, "org.auth.own", PEEK_AUTH_TOKEN, |w| {
                write_account(w, "alice@example.invalid", "org.auth.type");
                w.string("oauth2");
            })
            .unwrap();
            assert_eq!(Reader::new(&tok).string().unwrap(), secret_tok);
        }

        // Public listing shows metadata only; removing owner removes its accounts.
        let summary = list_public(&home);
        assert_eq!(summary.len(), 1);
        assert_eq!(summary[0].owner_package, "org.auth.own");
        assert_eq!(remove_by_owner(&home, "org.auth.own").unwrap(), 1);
        assert!(list_public(&home).is_empty());

        fs::remove_dir_all(&home).unwrap();
    }
}
