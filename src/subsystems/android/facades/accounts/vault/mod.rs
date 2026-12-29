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

mod codec;
mod directory;
mod revision;

use codec::{escape, unescape};
#[cfg(feature = "keystore")]
use codec::{decrypt_secrets, deserialize_secrets, encrypt_secrets, serialize_secrets};
pub(super) use codec::valid_id;
pub(super) use directory::accounts_dir;
use directory::{ensure_private_dir, load, load_index, lock, save_all};
#[cfg(feature = "keystore")]
use directory::write_private;
pub use revision::{
    list_public, list_token_grants, remove_account, remove_by_owner, revoke_tokens, set_shown,
};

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

/// The inode, the time and the size of the index. Each write makes a new file.
type Stamp = (u64, i64, i64, u64);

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

/// An app that the user lets have the tokens of an account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenGrant {
    pub account_type: String,
    pub name: String,
    pub package: String,
    pub token_type: String,
}
