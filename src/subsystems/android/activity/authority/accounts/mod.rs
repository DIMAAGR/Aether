//! `AccountManagerService.Session` of Android 15 r1: the calls that go through
//! the authenticator of an account (AET-201).
//!
//! In Android only the system talks to an authenticator, and the app that asked
//! hears only of the result. Each app has a session of its own here, so a
//! request for the authenticator of another app goes to the session of that
//! one, whose authority binds the service, keeps the token and checks what came
//! back. The app that asked never has an object of the other one.

use crate::core::constants::android::parcel::EX_NULL_POINTER;

use super::{neighbors::other_package, services::Holder, *};
use crate::android::{
    binder::bundle::{Extra, PrivateExtras},
    package::authenticator::{ACTION, Registered},
};

mod discovery;
mod protocol;
mod session;
use discovery::search_outcome;
pub(crate) use protocol::answers;
pub(super) use protocol::owns;
use protocol::{bundle, put_strings, put_text, searches};

mod adding;
pub(super) mod choice;
mod consent;
pub(super) use consent::CANCELED;

/// The binder of each session, never recycled.
pub(super) const FIRST_ACCOUNT_NODE: u64 = 1 << 37;
const LAST_ACCOUNT_NODE: u64 = 1 << 38;
const MAX_SESSIONS: usize = 64;

// IAccountManager.
const HAS_FEATURES: u32 = 7;
const GET_ACCOUNT_BY_FEATURES: u32 = 8;
const GET_ACCOUNTS_BY_FEATURES: u32 = 9;
const REMOVE_ACCOUNT: u32 = 11;
const GET_AUTH_TOKEN: u32 = 21;
const ADD_ACCOUNT: u32 = 22;
const UPDATE_CREDENTIALS: u32 = 24;
const EDIT_PROPERTIES: u32 = 25;
const CONFIRM_CREDENTIALS: u32 = 26;
const RENAME_ACCOUNT: u32 = 30;

const RESPONSE: &str = "android.accounts.IAccountManagerResponse";
const AUTHENTICATOR: &str = "android.accounts.IAccountAuthenticator";
const AUTHENTICATOR_RESPONSE: &str = "android.accounts.IAccountAuthenticatorResponse";
// Both responses start with onResult. The authenticator's has one more.
const ON_RESULT: u32 = 1;
const ON_ERROR: u32 = 2;
const AUTHENTICATOR_ON_CONTINUED: u32 = 2;
const AUTHENTICATOR_ON_ERROR: u32 = 3;

// AccountManager.ERROR_CODE_*.
const REMOTE_EXCEPTION: i32 = 1;
const INVALID_RESPONSE: i32 = 5;
const BAD_ARGUMENTS: i32 = 7;

const ACCOUNT_NAME: &str = "authAccount";
const ACCOUNT_TYPE: &str = "accountType";
const AUTH_TOKEN: &str = "authtoken";
const BOOLEAN_RESULT: &str = "booleanResult";
const KEY_INTENT: &str = "intent";
const ERROR_CODE: &str = "errorCode";
const ERROR_MESSAGE: &str = "errorMessage";
const LAST_AUTHENTICATED: &str = "lastAuthenticatedTime";

use crate::core::constants::android::activity::BIND_AUTO_CREATE;

/// What an app asked of an authenticator.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Ask {
    code: u32,
    account_type: String,
    name: Option<String>,
    /// `authTokenType`, or the new name.
    kind: Option<String>,
    features: Option<Vec<String>>,
    options: Option<PrivateExtras>,
    /// The caller waits for the result of the screen that it opens.
    launch: bool,
    notify: bool,
}

/// What the app that asked hears in the end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    Result(PrivateExtras),
    Error(i32, String),
    /// The user chooses one of these accounts, of the type and with the names.
    /// The window of the app that asked shows them.
    Choose(String, Vec<String>),
}

/// Who hears of the outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Asker {
    /// The `IAccountManagerResponse` of this app, and its process.
    Own { response: u32, pid: u32 },
    /// The session of another app, with the number it gave to the request.
    Other { uid: u32, session: u32, id: u32 },
    /// The list of accounts in this window, which the user adds one to.
    Adding { id: u64 },
}

struct Session {
    id: u64,
    ask: Ask,
    asker: Asker,
    /// The screen that the authenticator already answered with, while its
    /// result is still to come.
    screen: Option<(String, String)>,
    /// Only for a search.
    search: Search,
}

/// `GetAccountsByTypeAndFeatureSession`: the accounts that the app may get,
/// the ones that have the features, and who tells.
#[derive(Default)]
struct Search {
    left: std::collections::VecDeque<(String, i32)>,
    found: Vec<(String, i32)>,
    authenticator: Option<u32>,
}

#[derive(Default)]
pub(super) struct Sessions {
    live: Vec<Session>,
    /// Tokens that the user did not allow yet, the oldest first.
    consents: Vec<consent::Consent>,
    /// Accounts that the user is making for this app.
    adding: Vec<adding::Adding>,
    /// Of all of them, so that no binder is used twice.
    issued: u64,
    /// Sessions that ended with a screen for the app, the oldest first.
    handed_over: std::collections::VecDeque<u64>,
    /// What the services told of the connections of these sessions.
    news: std::cell::RefCell<Vec<(u64, Option<u32>)>>,
}

impl Sessions {
    #[cfg(test)]
    pub(super) fn offer(&mut self, uid: u32, screen: &Intent) {
        self.live.push(Session {
            id: 0,
            ask: Ask::default(),
            asker: Asker::Other {
                uid,
                session: 71,
                id: 1,
            },
            screen: screen.component.clone(),
            search: Search::default(),
        });
    }
}

/// The text under `key`, if the authenticator gave a text there.
fn text<'a>(entries: &'a [(String, Extra<'_>)], key: &str) -> Option<&'a str> {
    entries.iter().find_map(|(name, value)| match value {
        Extra::Text(text) if name == key && !text.is_empty() => Some(text.as_str()),
        _ => None,
    })
}

fn has(entries: &[(String, Extra<'_>)], key: &str) -> bool {
    entries.iter().any(|(name, _)| name == key)
}

fn now_ms() -> i64 {
    (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH))
        .map_or(0, |time| time.as_millis() as i64)
}
