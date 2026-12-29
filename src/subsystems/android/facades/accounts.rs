//! Local Android `AccountManager` (`android.accounts.IAccountManager`, AET-201).
//!
//! Transaction codes follow `android-15.0.0_r1` `IAccountManager.aidl` (`204f128526c9a44c`).
//! Passwords, auth tokens and user data are never written to logs or CLI output.
//! On `keystore` builds, secrets are encrypted at rest with CryptoKit AES-GCM-256
//! wrapped by a device-bound Secure Enclave P-256 key (`key_wrapping`).
//! When no accounts exist on disk, queries return the exact empty answers with
//! zero cryptographic or disk overhead.
//!
//! What an app may do with a type of account depends on the installed app that
//! declares its authenticator. The calls that go through the authenticator are
//! in `activity::authority::accounts`, which can bind its service.
use super::*;
use crate::android::package::authenticator::Registered;
use std::collections::BTreeMap;

#[cfg(test)]
mod tests;
mod vault;
pub(super) use vault::Vault as Accounts;
use vault::{AccountRecord, MAX_ENTRIES, MAX_SECRET_LEN, Records, valid_id};
pub use vault::{
    AccountSummary, TokenGrant, list_public, list_token_grants, remove_account, remove_by_owner,
    revoke_tokens, set_shown,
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
const GET_PREVIOUS_NAME: u32 = 31;
const GET_PACKAGES_AND_VISIBILITY: u32 = 37;
const ADD_ACCOUNT_WITH_VISIBILITY: u32 = 38;
const SET_ACCOUNT_VISIBILITY: u32 = 39;
const GET_ACCOUNT_VISIBILITY: u32 = 40;
const GET_ACCOUNTS_AND_VISIBILITY: u32 = 41;
const REGISTER_ACCOUNT_LISTENER: u32 = 42;
const UNREGISTER_ACCOUNT_LISTENER: u32 = 43;

/// `AccountManager.VISIBILITY_*` constants.
pub const VISIBILITY_UNDEFINED: i32 = 0;
pub const VISIBILITY_VISIBLE: i32 = 1;
pub const VISIBILITY_USER_MANAGED_VISIBLE: i32 = 2;
pub const VISIBILITY_NOT_VISIBLE: i32 = 3;
pub const VISIBILITY_USER_MANAGED_NOT_VISIBLE: i32 = 4;

/// `AccountManager.PACKAGE_NAME_KEY_LEGACY_*`: the answer for the apps that
/// the authenticator did not name.
const LEGACY_VISIBLE: &str = "android:accounts:key_legacy_visible";
const LEGACY_NOT_VISIBLE: &str = "android:accounts:key_legacy_not_visible";

/// `resolveAccountVisibility` for an app that is not the authenticator. Those
/// that Android sees as holding a legacy permission are not told apart here,
/// and are the ones that see less.
fn resolved(record: Option<&AccountRecord>, package: &str) -> i32 {
    let named = |name: &str| {
        record
            .and_then(|record| record.visibility.get(name).copied())
            .filter(|visibility| *visibility != VISIBILITY_UNDEFINED)
    };
    named(package)
        .or_else(|| named(LEGACY_NOT_VISIBLE))
        .unwrap_or(VISIBILITY_USER_MANAGED_NOT_VISIBLE)
}

fn is_visible(visibility: i32) -> bool {
    matches!(
        visibility,
        VISIBILITY_VISIBLE | VISIBILITY_USER_MANAGED_VISIBLE
    )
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
            | GET_PREVIOUS_NAME
            | GET_PACKAGES_AND_VISIBILITY
            | ADD_ACCOUNT_WITH_VISIBILITY
            | GET_ACCOUNTS_AND_VISIBILITY
            | SET_ACCOUNT_VISIBILITY
            | GET_ACCOUNT_VISIBILITY
            | REGISTER_ACCOUNT_LISTENER
            | UNREGISTER_ACCOUNT_LISTENER
    ) || crate::android::activity::authority::asks_authenticator(code)
}

impl From<io::Error> for Refusal {
    /// Never what was read: the message is only the reason.
    fn from(error: io::Error) -> Self {
        eprintln!("accounts: {error}");
        Self::Exception(EX_ILLEGAL_STATE, "account storage".into())
    }
}

/// What the authenticators that are installed allow to this app.
#[derive(Clone, Copy)]
struct Types<'a>(&'a [Registered]);

impl<'a> Types<'a> {
    fn of(self, account_type: &str) -> Option<&'a Registered> {
        (self.0.iter()).find(|known| known.authenticator.account_type == account_type)
    }

    fn managed(self, account_type: &str) -> bool {
        self.of(account_type).is_some_and(|known| known.managed)
    }
}

impl Accounts {
    /// Whether this call needs to know which authenticators are installed.
    /// Without accounts there is nothing to filter.
    pub(super) fn asks_types(&mut self, code: u32) -> bool {
        match code {
            GET_ACCOUNTS_FOR_PACKAGE | GET_ACCOUNTS_BY_TYPE_FOR_PACKAGE | GET_ACCOUNTS_AS_USER => {
                !self.read().is_ok_and(BTreeMap::is_empty)
            }
            INVALIDATE_AUTH_TOKEN
            | GET_PREVIOUS_NAME
            | REGISTER_ACCOUNT_LISTENER
            | UNREGISTER_ACCOUNT_LISTENER => false,
            _ => true,
        }
    }

    pub(super) fn token(
        &mut self,
        key: &(String, String),
        kind: &str,
    ) -> io::Result<Option<String>> {
        let record = self.read()?.get(key);
        Ok(record.and_then(|record| record.auth_tokens.get(kind).cloned()))
    }

    pub(super) fn save_token(
        &mut self,
        key: &(String, String),
        kind: &str,
        token: &str,
    ) -> io::Result<()> {
        self.change(|records| match records.get_mut(key) {
            Some(record) => put(&mut record.auth_tokens, kind, Some(token.to_owned()))
                .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput)),
            None => Ok(()),
        })
    }

    /// `updateLastAuthenticatedTime`. Whether there is such an account.
    pub(super) fn confirmed(&mut self, key: &(String, String), now_ms: i64) -> io::Result<bool> {
        self.change(|records| {
            let record = records.get_mut(key);
            Ok(record
                .map(|record| record.authenticated_ms = now_ms)
                .is_some())
        })
    }

    pub(super) fn authenticated(&mut self, key: &(String, String)) -> io::Result<Option<i64>> {
        Ok(self.read()?.get(key).map(|record| record.authenticated_ms))
    }

    pub(super) fn remove(&mut self, key: &(String, String)) -> io::Result<bool> {
        self.change(|records| Ok(records.remove(key).is_some()))
    }
}

/// What the account sessions of the authority use.
impl<A: App> Facades<'_, A> {
    #[cfg(test)]
    pub(crate) fn with_accounts_in(mut self, directory: std::path::PathBuf) -> Self {
        self.accounts = Accounts::at(directory);
        self
    }

    pub(crate) fn asks_account_types(&mut self, code: u32) -> bool {
        self.accounts.asks_types(code)
    }

    pub(crate) fn set_account_types(&mut self, types: std::sync::Arc<[Registered]>) {
        self.account_types = types;
    }

    pub(crate) fn account_types(&self) -> &[Registered] {
        &self.account_types
    }

    /// A saved token. One that cannot be read is asked for again.
    pub(crate) fn account_token(&mut self, key: &(String, String), kind: &str) -> Option<String> {
        self.accounts.token(key, kind).unwrap_or_else(|error| {
            eprintln!("accounts: {error}");
            None
        })
    }

    /// Whether the user lets `package` have the tokens `kind` of this account.
    /// What cannot be read allows nothing.
    pub(crate) fn account_token_allowed(
        &mut self,
        key: &(String, String),
        package: &str,
        kind: &str,
    ) -> bool {
        let grant = (package.to_owned(), kind.to_owned());
        match self.accounts.read() {
            Ok(records) => (records.get(key))
                .is_some_and(|record| record.token_grants.contains(&grant)),
            Err(error) => {
                eprintln!("accounts: {error}");
                false
            }
        }
    }

    /// The user chose the account for `package`, which may see it from now on.
    /// Whether there is one that it may get.
    pub(crate) fn show_account(
        &mut self,
        key: &(String, String),
        package: &str,
        managed: bool,
    ) -> io::Result<bool> {
        self.accounts.change(|records| {
            let Some(record) = records.get_mut(key) else {
                return Ok(false);
            };
            let now = resolved(Some(record), package);
            if managed || is_visible(now) {
                return Ok(true);
            }
            if now != VISIBILITY_USER_MANAGED_NOT_VISIBLE
                || record.visibility.len() >= MAX_ENTRIES
            {
                return Ok(false);
            }
            (record.visibility).insert(package.to_owned(), VISIBILITY_USER_MANAGED_VISIBLE);
            Ok::<_, io::Error>(true)
        })
    }

    /// `grantAppPermission`. Whether there is such an account.
    pub(crate) fn allow_account_token(
        &mut self,
        key: &(String, String),
        package: &str,
        kind: &str,
    ) -> io::Result<bool> {
        self.accounts.change(|records| {
            let Some(record) = records.get_mut(key) else {
                return Ok(false);
            };
            if record.token_grants.len() >= MAX_ENTRIES || kind.len() > MAX_SECRET_LEN {
                return Err(io::Error::from(io::ErrorKind::InvalidInput));
            }
            (record.token_grants).insert((package.to_owned(), kind.to_owned()));
            Ok(true)
        })
    }

    pub(crate) fn save_account_token(
        &mut self,
        key: &(String, String),
        kind: &str,
        token: &str,
    ) -> io::Result<()> {
        self.accounts.save_token(key, kind, token)
    }

    pub(crate) fn account_confirmed(
        &mut self,
        key: &(String, String),
        now_ms: i64,
    ) -> io::Result<bool> {
        self.accounts.confirmed(key, now_ms)
    }

    pub(crate) fn account_authenticated(
        &mut self,
        key: &(String, String),
    ) -> io::Result<Option<i64>> {
        self.accounts.authenticated(key)
    }

    /// The names of a type that an app gets, with how it sees each. `hidden`
    /// adds those that the user could still show to it.
    pub(crate) fn accounts_shown(
        &mut self,
        account_type: &str,
        package: &str,
        managed: bool,
        hidden: bool,
    ) -> io::Result<Vec<(String, i32)>> {
        let of_type = |rec: &&AccountRecord| rec.account_type == account_type;
        let records = self.accounts.read()?;
        Ok(records
            .values()
            .filter(of_type)
            .filter_map(|rec| {
                let visibility = match managed {
                    true => VISIBILITY_VISIBLE,
                    false => resolved(Some(rec), package),
                };
                (is_visible(visibility)
                    || hidden && visibility == VISIBILITY_USER_MANAGED_NOT_VISIBLE)
                    .then(|| (rec.name.clone(), visibility))
            })
            .collect())
    }

    /// Whether it was renamed. Not when the new name is taken.
    pub(crate) fn rename_account(
        &mut self,
        key: &(String, String),
        name: &str,
    ) -> io::Result<bool> {
        if !valid_id(name) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.accounts.change(|records| {
            let new = (key.0.clone(), name.to_owned());
            if records.contains_key(&new) {
                return Ok(false);
            }
            let Some(mut record) = records.remove(key) else {
                return Ok(false);
            };
            record.previous_name = Some(std::mem::replace(&mut record.name, name.to_owned()));
            records.insert(new, record);
            Ok(true)
        })
    }

    /// Whether accounts changed since the last time, and whether a listener
    /// of this app waits for one of those.
    pub(crate) fn account_news(&mut self, package: &str) -> Option<bool> {
        let news = self.accounts.take_news();
        if news.is_empty() {
            return None;
        }
        if self.account_listeners.is_empty() {
            // LOGIN_ACCOUNTS_CHANGED still goes out for a nonempty batch.
            return Some(false);
        }
        let types = Types(&self.account_types);
        let waits = news.iter().any(|record| {
            (types.managed(&record.account_type) || is_visible(resolved(Some(record), package)))
                && self.account_listeners.iter().any(|wanted| {
                    (wanted.as_ref()).is_none_or(|types| types.contains(&record.account_type))
                })
        });
        Some(waits)
    }

    /// Notice what another session changed.
    pub(crate) fn refresh_accounts(&mut self) {
        if let Err(error) = self.accounts.read() {
            eprintln!("accounts: {error}");
        }
    }

    pub(crate) fn remove_account(&mut self, key: &(String, String)) -> io::Result<bool> {
        self.accounts.remove(key)
    }
}

/// Set or remove one entry of an account, within the limits of the store.
fn put(
    entries: &mut BTreeMap<String, String>,
    key: &str,
    value: Option<String>,
) -> Result<(), Refusal> {
    let Some(value) = value else {
        entries.remove(key);
        return Ok(());
    };
    // The type of a token may name every scope that it opens.
    let invalid = || {
        Refusal::Exception(EX_ILLEGAL_ARGUMENT, "account entry outside the limits".into())
    };
    if key.is_empty() || key.len() > MAX_SECRET_LEN || value.len() > MAX_SECRET_LEN {
        return Err(invalid());
    }
    if let Some(current) = entries.get_mut(key) {
        *current = value;
    } else if entries.len() >= MAX_ENTRIES {
        return Err(invalid());
    } else {
        entries.insert(key.to_owned(), value);
    }
    Ok(())
}

fn write_accounts<'a>(reply: &mut Writer, accounts: impl Iterator<Item = &'a AccountRecord>) {
    write_filtered(reply, accounts, |reply, rec| {
        // Account.writeToParcel: presence(1), name, type, accessId(null)
        reply
            .i32(1)
            .string(&rec.name)
            .string(&rec.account_type)
            .i32(-1);
    });
}

// A filtered array or map has no known count until the final item.
// Use an index across reallocations and evaluate each visibility exactly once.
fn write_filtered<T>(
    reply: &mut Writer,
    items: impl Iterator<Item = T>,
    mut emit: impl FnMut(&mut Writer, T),
) {
    let start = reply.bytes.len();
    reply.i32(0);
    let mut count = 0usize;
    for item in items {
        emit(reply, item);
        count += 1;
    }
    reply.bytes[start..start + 4].copy_from_slice(&(count as i32).to_le_bytes());
}

fn read_account(request: &mut Reader<'_>) -> Result<(String, String), Refusal> {
    match nullable_account(request) {
        Ok(Some(key)) => Ok(key),
        Ok(None) => Err(Refusal::Exception(
            EX_NULL_POINTER,
            "account is null".into(),
        )),
        Err(error) if error.kind() == io::ErrorKind::InvalidInput => Err(Refusal::Exception(
            EX_ILLEGAL_ARGUMENT,
            "invalid account name or type".into(),
        )),
        Err(error) => Err(malformed(error)),
    }
}

/// The type and the name.
pub(crate) fn nullable_account(request: &mut Reader<'_>) -> io::Result<Option<(String, String)>> {
    if request.i32()? == 0 {
        return Ok(None);
    }
    let name = request.string()?;
    let account_type = request.string()?;
    let _access_id = request.nullable_string()?;
    if !valid_id(&name) || !valid_id(&account_type) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(Some((account_type, name)))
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

// `Parcel.writeValue`.
const VAL_STRING: i32 = 0;
const VAL_INTEGER: i32 = 1;
const VAL_PARCELABLE: i32 = 4;

/// `writeMap` of package names and visibilities.
fn visibilities(request: &mut Reader<'_>) -> io::Result<Vec<(String, i32)>> {
    let count = request.i32()?;
    if count == -1 {
        return Ok(Vec::new());
    }
    if !(0..=MAX_ENTRIES as i32).contains(&count) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    (0..count)
        .map(|_| {
            if request.i32()? != VAL_STRING {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let target = request.string()?;
            if request.i32()? != VAL_INTEGER {
                return Err(io::ErrorKind::InvalidData.into());
            }
            Ok((target, request.i32()?))
        })
        .collect()
}

fn check_visibility(target: &str, visibility: i32) -> Result<(), Refusal> {
    let known = VISIBILITY_UNDEFINED..=VISIBILITY_USER_MANAGED_NOT_VISIBLE;
    if !valid_id(target) || target.contains(['=', ',']) || !known.contains(&visibility) {
        return Err(Refusal::Exception(
            EX_ILLEGAL_ARGUMENT,
            "invalid visibility".into(),
        ));
    }
    Ok(())
}

fn now_ms() -> i64 {
    (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH))
        .map_or(0, |time| time.as_millis() as i64)
}

/// What an app listens to: some types, or `None` for all.
pub(super) type Listeners = Vec<Option<Vec<String>>>;

pub(super) fn answer(
    accounts: &mut Accounts,
    listeners: &mut Listeners,
    types: &[Registered],
    call: &Call<'_>,
    package: &str,
    request: &mut Reader<'_>,
    reply: &mut Writer,
) -> Result<(), Refusal> {
    let types = Types(types);
    let denied = || Refusal::Exception(EX_SECURITY, "account outside caller authenticator".into());
    // `isAccountManagedByCaller`, before whether the account exists.
    let own = |account_type: &str| types.managed(account_type).then_some(()).ok_or_else(denied);
    let this_user = |user_id: i32| match user_id {
        0 => Ok(()),
        _ => Err(Refusal::Exception(EX_SECURITY, "invalid user".into())),
    };
    match call.code {
        GET_AUTHENTICATOR_TYPES => {
            let user_id = request.i32().map_err(malformed)?;
            finish(request)?;
            this_user(user_id)?;
            let visible = types.0.iter().filter(|known| known.visible);
            write_filtered(reply, visible, |reply, known| {
                let authenticator = &known.authenticator;
                reply
                    .i32(1)
                    .string(&authenticator.account_type)
                    .string(&authenticator.package)
                    .i32(authenticator.label)
                    .i32(authenticator.icon)
                    .i32(authenticator.small_icon)
                    .i32(authenticator.preferences)
                    .i32(authenticator.custom_tokens.into());
            });
        }
        GET_ACCOUNTS_FOR_PACKAGE => {
            let target = request.nullable_string().map_err(malformed)?;
            let _uid = request.i32().map_err(malformed)?;
            let _op_pkg = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            if target.is_some_and(|target| target != package) {
                return Err(denied());
            }
            let seen = |rec: &&AccountRecord| {
                types.managed(&rec.account_type) || is_visible(resolved(Some(rec), package))
            };
            write_accounts(reply, accounts.read()?.values().filter(seen));
        }
        GET_ACCOUNTS_BY_TYPE_FOR_PACKAGE => {
            let account_type = request.nullable_string().map_err(malformed)?;
            let target = request.nullable_string().map_err(malformed)?;
            let _op_pkg = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            let target = target.as_deref().unwrap_or(package);
            // Only an authenticator asks what another app sees.
            let seen = |rec: &&AccountRecord| {
                let managed = types.managed(&rec.account_type);
                match &account_type {
                    Some(wanted) => {
                        managed
                            && rec.account_type == *wanted
                            && (target == package
                                || resolved(Some(rec), target) != VISIBILITY_NOT_VISIBLE)
                    }
                    None => {
                        target == package && (managed || is_visible(resolved(Some(rec), package)))
                    }
                }
            };
            write_accounts(reply, accounts.read()?.values().filter(seen));
        }
        GET_ACCOUNTS_AS_USER => {
            let account_type = request.nullable_string().map_err(malformed)?;
            let user_id = request.i32().map_err(malformed)?;
            let _op_pkg = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            this_user(user_id)?;
            let seen = |rec: &&AccountRecord| {
                account_type
                    .as_ref()
                    .is_none_or(|wanted| rec.account_type == *wanted)
                    && types.of(&rec.account_type).is_some_and(|known| {
                        known.managed || is_visible(resolved(Some(rec), package))
                    })
            };
            write_accounts(reply, accounts.read()?.values().filter(seen));
        }
        ADD_ACCOUNT_EXPLICITLY | ADD_ACCOUNT_WITH_VISIBILITY => {
            let key = read_account(request)?;
            let password = request.nullable_string().map_err(malformed)?;
            if password
                .as_ref()
                .is_some_and(|text| text.len() > MAX_SECRET_LEN)
            {
                return Err(Refusal::Exception(
                    EX_ILLEGAL_ARGUMENT,
                    "password too long".into(),
                ));
            }
            let mut user_data = BTreeMap::new();
            if request.i32().map_err(malformed)? != 0
                && let Some(extras) = crate::android::binder::bundle::PrivateExtras::read(request)
                    .map_err(malformed)?
            {
                for (k, v) in extras.whole_entries().map_err(malformed)? {
                    if let crate::android::binder::bundle::Extra::Text(val) = v {
                        put(&mut user_data, &k, Some(val))?;
                    }
                }
            }
            let mut visibility = BTreeMap::new();
            if call.code == ADD_ACCOUNT_WITH_VISIBILITY {
                for (target, value) in visibilities(request).map_err(malformed)? {
                    check_visibility(&target, value)?;
                    visibility.insert(target, value);
                }
            }
            let _op_pkg = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            let owner = types
                .of(&key.0)
                .filter(|known| known.managed)
                .ok_or_else(denied)?;
            let record = AccountRecord {
                account_type: key.0.clone(),
                name: key.1.clone(),
                owner_package: owner.authenticator.package.clone(),
                password,
                user_data,
                visibility,
                authenticated_ms: now_ms(),
                ..Default::default()
            };
            let added = accounts.change(|records: &mut Records| {
                if records.contains_key(&key) {
                    return Ok::<_, Refusal>(false);
                }
                records.insert(key.clone(), record.clone());
                Ok(true)
            })?;
            reply.i32(added.into());
        }
        REMOVE_ACCOUNT_EXPLICITLY => {
            let key = read_account(request)?;
            finish(request)?;
            own(&key.0)?;
            reply.i32(accounts.remove(&key)?.into());
        }
        GET_PASSWORD => {
            let key = read_account(request)?;
            finish(request)?;
            own(&key.0)?;
            let record = accounts.read()?.get(&key);
            write_nullable(reply, record.and_then(|rec| rec.password.as_deref()));
        }
        SET_PASSWORD | CLEAR_PASSWORD => {
            let key = read_account(request)?;
            let password = match call.code {
                SET_PASSWORD => request.nullable_string().map_err(malformed)?,
                _ => None,
            };
            finish(request)?;
            own(&key.0)?;
            if password
                .as_ref()
                .is_some_and(|text| text.len() > MAX_SECRET_LEN)
            {
                return Err(Refusal::Exception(
                    EX_ILLEGAL_ARGUMENT,
                    "password too long".into(),
                ));
            }
            accounts.change(|records| {
                if let Some(rec) = records.get_mut(&key) {
                    // `setPasswordInternal` forgets what the old one gave.
                    rec.password.clone_from(&password);
                    rec.auth_tokens.clear();
                }
                Ok::<_, Refusal>(())
            })?;
            accounts.touch(&key);
        }
        GET_USER_DATA => {
            let key = read_account(request)?;
            let field = request.string().map_err(malformed)?;
            finish(request)?;
            own(&key.0)?;
            let record = accounts.read()?.get(&key);
            write_nullable(
                reply,
                record.and_then(|rec| rec.user_data.get(&field).map(String::as_str)),
            );
        }
        SET_USER_DATA | SET_AUTH_TOKEN => {
            let key = read_account(request)?;
            let field = request.string().map_err(malformed)?;
            let value = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            own(&key.0)?;
            accounts.change(|records| match records.get_mut(&key) {
                None => Ok(()),
                Some(rec) if call.code == SET_USER_DATA => {
                    put(&mut rec.user_data, &field, value.clone())
                }
                Some(rec) => put(&mut rec.auth_tokens, &field, value.clone()),
            })?;
        }
        PEEK_AUTH_TOKEN => {
            let key = read_account(request)?;
            let kind = request.string().map_err(malformed)?;
            finish(request)?;
            own(&key.0)?;
            write_nullable(reply, accounts.token(&key, &kind)?.as_deref());
        }
        INVALIDATE_AUTH_TOKEN => {
            // Whoever has a token may say that it does not work any more.
            let account_type = request.string().map_err(malformed)?;
            let token = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            if let Some(token) = token {
                accounts.change(|records| {
                    for rec in records
                        .values_mut()
                        .filter(|r| r.account_type == account_type)
                    {
                        rec.auth_tokens.retain(|_, known| *known != token);
                    }
                    Ok::<_, Refusal>(())
                })?;
            }
        }
        SET_ACCOUNT_VISIBILITY => {
            let key = read_account(request)?;
            let target = request.string().map_err(malformed)?;
            let visibility = request.i32().map_err(malformed)?;
            finish(request)?;
            own(&key.0)?;
            check_visibility(&target, visibility)?;
            let set = accounts.change(|records| {
                let Some(rec) = records.get_mut(&key) else {
                    return Ok::<_, Refusal>(false);
                };
                if !rec.visibility.contains_key(&target) && rec.visibility.len() >= MAX_ENTRIES {
                    return Ok(false);
                }
                rec.visibility.insert(target.clone(), visibility);
                Ok(true)
            })?;
            reply.i32(set.into());
        }
        GET_ACCOUNT_VISIBILITY => {
            let key = read_account(request)?;
            let target = request.string().map_err(malformed)?;
            finish(request)?;
            own(&key.0)?;
            let record = accounts.read()?.get(&key);
            reply.i32(match target.as_str() {
                LEGACY_VISIBLE => record
                    .and_then(|rec| rec.visibility.get(&target).copied())
                    .filter(|set| *set != VISIBILITY_UNDEFINED)
                    .unwrap_or(VISIBILITY_USER_MANAGED_VISIBLE),
                name if name == package => VISIBILITY_VISIBLE,
                name => resolved(record, name),
            });
        }
        GET_PREVIOUS_NAME => {
            let key = read_account(request)?;
            finish(request)?;
            // Android answers any app. Here only those that see the account.
            let record = accounts.read()?.get(&key).filter(|record| {
                types.managed(&key.0) || is_visible(resolved(Some(record), package))
            });
            write_nullable(reply, record.and_then(|rec| rec.previous_name.as_deref()));
        }
        GET_PACKAGES_AND_VISIBILITY => {
            let key = read_account(request)?;
            finish(request)?;
            own(&key.0)?;
            let set = (accounts.read()?.get(&key)).map(|rec| &rec.visibility);
            reply.i32(set.map_or(0, |entries| entries.len() as i32));
            for (target, visibility) in set.into_iter().flatten() {
                reply
                    .i32(VAL_STRING)
                    .string(target)
                    .i32(VAL_INTEGER)
                    .i32(*visibility);
            }
        }
        GET_ACCOUNTS_AND_VISIBILITY => {
            let target = request.nullable_string().map_err(malformed)?;
            let account_type = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            let account_type = account_type.ok_or_else(denied)?;
            own(&account_type)?;
            let target = target.unwrap_or_default();
            let of_type = |rec: &&AccountRecord| rec.account_type == account_type;
            let found = accounts.read()?.values().filter(of_type);
            write_filtered(reply, found, |reply, rec| {
                // Parcel.writeValue counts only the payload after this length.
                reply.i32(VAL_PARCELABLE);
                let start = reply.bytes.len();
                reply
                    .i32(0)
                    .string("android.accounts.Account")
                    .string(&rec.name)
                    .string(&rec.account_type)
                    .i32(-1);
                let len = (reply.bytes.len() - start - 4) as i32;
                reply.bytes[start..start + 4].copy_from_slice(&len.to_le_bytes());
                reply.i32(VAL_INTEGER).i32(match target == package {
                    true => VISIBILITY_VISIBLE,
                    false => resolved(Some(rec), &target),
                });
            });
        }
        REGISTER_ACCOUNT_LISTENER | UNREGISTER_ACCOUNT_LISTENER => {
            let types = match request.i32().map_err(malformed)? {
                -1 => None,
                count @ 0..=64 => Some(
                    (0..count)
                        .map(|_| request.string())
                        .collect::<io::Result<Vec<_>>>()
                        .map_err(malformed)?,
                ),
                _ => return Err(malformed(io::ErrorKind::InvalidData.into())),
            };
            let _op_pkg = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            if call.code == REGISTER_ACCOUNT_LISTENER {
                if listeners.len() >= MAX_ENTRIES {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_STATE,
                        "too many listeners".into(),
                    ));
                }
                // What is there now is not news.
                accounts.read()?;
                listeners.push(types);
            } else if let Some(at) = listeners.iter().position(|known| *known == types) {
                listeners.swap_remove(at);
            }
        }
        _ => {
            return Err(Refusal::Exception(
                EX_UNSUPPORTED_OPERATION,
                "account op".into(),
            ));
        }
    }
    Ok(())
}
