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

mod protocol;
mod session;
mod visibility;

pub(super) use protocol::answer;
pub(crate) use protocol::nullable_account;
use protocol::put;
#[cfg(test)]
use protocol::{VAL_INTEGER, VAL_STRING, visibilities};
pub(super) use visibility::known;
use visibility::{resolved, is_visible};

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

impl From<io::Error> for Refusal {
    /// Never what was read: the message is only the reason.
    fn from(error: io::Error) -> Self {
        note(format_args!("accounts: {error}"));
        Self::Exception(EX_ILLEGAL_STATE, "account storage".into())
    }
}

/// What the authenticators that are installed allow to this app.
#[derive(Clone, Copy)]
struct Types<'a>(&'a [Registered]);

/// What the account sessions of the authority use.
impl<A: App> Facades<'_, A> {
    #[cfg(test)]
    pub(crate) fn with_accounts_in(mut self, directory: std::path::PathBuf) -> Self {
        self.accounts = Accounts::at(directory);
        self
    }
}

pub(super) type Listeners = Vec<Option<Vec<String>>>;
