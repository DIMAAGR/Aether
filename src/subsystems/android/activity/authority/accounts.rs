//! `AccountManagerService.Session` of Android 15 r1: the calls that go through
//! the authenticator of an account (AET-201).
//!
//! In Android only the system talks to an authenticator, and the app that asked
//! hears only of the result. Each app has a session of its own here, so a
//! request for the authenticator of another app goes to the session of that
//! one, whose authority binds the service, keeps the token and checks what came
//! back. The app that asked never has an object of the other one.
use super::{neighbors::other_package, services::Holder, *};
use crate::android::{
    binder::bundle::{Extra, PrivateExtras},
    package::authenticator::{ACTION, Registered},
};

mod adding;
pub(super) mod choice;
mod consent;
pub(super) use consent::CANCELED;

const EX_NULL_POINTER: i32 = -4;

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

const BIND_AUTO_CREATE: i64 = 1;

pub(crate) fn answers(code: u32) -> bool {
    matches!(
        code,
        HAS_FEATURES
            | GET_ACCOUNT_BY_FEATURES
            | GET_ACCOUNTS_BY_FEATURES
            | EDIT_PROPERTIES
            | RENAME_ACCOUNT
            | REMOVE_ACCOUNT
            | GET_AUTH_TOKEN
            | ADD_ACCOUNT
            | UPDATE_CREDENTIALS
            | CONFIRM_CREDENTIALS
    )
}

/// The calls that name a type and no account.
fn about_type(code: u32) -> bool {
    matches!(
        code,
        GET_ACCOUNT_BY_FEATURES | GET_ACCOUNTS_BY_FEATURES | ADD_ACCOUNT | EDIT_PROPERTIES
    )
}

/// The calls that ask the authenticator about one account after the other.
fn searches(code: u32) -> bool {
    matches!(code, GET_ACCOUNT_BY_FEATURES | GET_ACCOUNTS_BY_FEATURES)
}

pub(super) fn owns(node: u64) -> bool {
    (FIRST_ACCOUNT_NODE..LAST_ACCOUNT_NODE).contains(&node)
}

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

fn put_text(w: &mut Writer, text: Option<&str>) {
    match text {
        Some(text) => w.string(text),
        None => w.i32(-1),
    };
}

fn put_strings(w: &mut Writer, strings: Option<&[String]>) {
    w.i32(strings.map_or(-1, |strings| strings.len() as i32));
    for string in strings.unwrap_or_default() {
        w.string(string);
    }
}

fn strings(request: &mut Reader<'_>) -> io::Result<Option<Vec<String>>> {
    // A null list is a count of its own.
    if Reader::new(request.rest().get(..4).unwrap_or_default()).i32()? == -1 {
        request.i32()?;
        return Ok(None);
    }
    request.list(Reader::string).map(Some)
}

/// `writeTypedObject` of a Bundle.
fn bundle(request: &mut Reader<'_>) -> io::Result<Option<PrivateExtras>> {
    match request.i32()? {
        0 => Ok(None),
        _ => PrivateExtras::read(request),
    }
}

impl Ask {
    /// The arguments after the response, in the order of the AIDL.
    fn read(code: u32, request: &mut Reader<'_>) -> Result<Self, Refusal> {
        let mut ask = Self {
            code,
            ..Default::default()
        };
        let bad = |what: &str| Refusal::Exception(EX_ILLEGAL_ARGUMENT, format!("{what} is null"));
        if about_type(code) {
            ask.account_type = (request.nullable_string().map_err(malformed)?)
                .ok_or_else(|| bad("accountType"))?;
        } else if let Some((account_type, name)) =
            facades::accounts::nullable_account(request).map_err(malformed)?
        {
            (ask.account_type, ask.name) = (account_type, Some(name));
        } else {
            return Err(bad("account"));
        }
        let flag = |request: &mut Reader<'_>| request.i32().map(|word| word != 0);
        let mut user = 0;
        (|| {
            match code {
                HAS_FEATURES => {
                    ask.features = strings(request)?;
                    user = request.i32()?;
                    request.nullable_string()?;
                }
                GET_ACCOUNT_BY_FEATURES | GET_ACCOUNTS_BY_FEATURES => {
                    ask.features = strings(request)?;
                    request.nullable_string()?;
                }
                EDIT_PROPERTIES => ask.launch = flag(request)?,
                RENAME_ACCOUNT => ask.kind = request.nullable_string()?,
                REMOVE_ACCOUNT => {
                    ask.launch = flag(request)?;
                    user = request.i32()?;
                }
                CONFIRM_CREDENTIALS => {
                    ask.options = bundle(request)?;
                    ask.launch = flag(request)?;
                    user = request.i32()?;
                }
                _ => {
                    ask.kind = request.nullable_string()?;
                    if code == ADD_ACCOUNT {
                        ask.features = strings(request)?;
                    }
                    if code == GET_AUTH_TOKEN {
                        ask.notify = flag(request)?;
                    }
                    ask.launch = flag(request)?;
                    ask.options = bundle(request)?;
                }
            }
            io::Result::Ok(())
        })()
        .map_err(malformed)?;
        finish(request)?;
        if user != 0 {
            return Err(Refusal::Exception(EX_SECURITY, "invalid user".into()));
        }
        if code == HAS_FEATURES && ask.features.is_none() {
            return Err(bad("features"));
        }
        Ok(ask)
    }

    /// Between two sessions. Objects of the app do not go along.
    pub(super) fn write(&self, w: &mut Writer) {
        w.i32(self.code as i32).string(&self.account_type);
        put_text(w, self.name.as_deref());
        put_text(w, self.kind.as_deref());
        put_strings(w, self.features.as_deref());
        w.i32(self.launch.into()).i32(self.notify.into());
        w.i32(self.options.is_some().into());
        if let Some(options) = &self.options {
            options.write(w);
        }
    }

    pub(super) fn receive(request: &mut Reader<'_>) -> io::Result<Self> {
        let ask = Self {
            code: request.i32()? as u32,
            account_type: request.string()?,
            name: request.nullable_string()?,
            kind: request.nullable_string()?,
            features: strings(request)?,
            launch: request.i32()? != 0,
            notify: request.i32()? != 0,
            options: bundle(request)?,
        };
        if !request.is_empty()
            || !answers(ask.code)
            || ask.code == RENAME_ACCOUNT
            || ask.name.is_none() != about_type(ask.code)
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(ask)
    }

    fn account(&self) -> Option<(String, String)> {
        Some((self.account_type.clone(), self.name.clone()?))
    }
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

impl Outcome {
    pub(super) fn write(&self, w: &mut Writer, objects: &mut Vec<u64>) {
        match self {
            Self::Result(result) => {
                w.i32(0);
                result.write_with_objects(w, objects, |_| false);
            }
            Self::Error(code, message) => {
                w.i32(1).i32(*code).string(message);
            }
            Self::Choose(account_type, names) => {
                w.i32(2).string(account_type);
                put_strings(w, Some(names));
            }
        }
    }

    pub(super) fn receive(request: &mut Reader<'_>) -> io::Result<Self> {
        let outcome = match request.i32()? {
            0 => Self::Result(PrivateExtras::read(request)?.ok_or(io::ErrorKind::InvalidData)?),
            1 => Self::Error(request.i32()?, request.string()?),
            2 => Self::Choose(request.string()?, request.list(Reader::string)?),
            _ => return Err(io::ErrorKind::InvalidData.into()),
        };
        match request.is_empty() {
            true => Ok(outcome),
            false => Err(io::ErrorKind::InvalidData.into()),
        }
    }
}

impl Outcome {
    /// The app opens a screen first, and the result of the screen follows.
    pub(super) fn continues(&self, ask: &Ask) -> bool {
        let Self::Result(result) = self else {
            return false;
        };
        ask.launch
            && !matches!(ask.code, HAS_FEATURES)
            && (result.whole_entries()).is_ok_and(|entries| has(&entries, KEY_INTENT))
    }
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

impl Asker {
    pub(super) fn handle(self) -> Option<u32> {
        match self {
            Self::Own { response, .. } => Some(response),
            Self::Other { session, .. } => Some(session),
            Self::Adding { .. } => None,
        }
    }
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

/// A Bundle with `KEY_ACCOUNTS`.
fn account_list(account_type: &str, names: &[(String, i32)]) -> PrivateExtras {
    const VAL_PARCELABLEARRAY: i32 = 16;
    let mut list = Writer::default();
    list.i32(names.len() as i32);
    for (name, _) in names {
        list.string("android.accounts.Account");
        list.string(name).string(account_type).i32(-1);
    }
    let mut w = Writer::default();
    w.i32(1).string("accounts").i32(VAL_PARCELABLEARRAY);
    w.i32(list.bytes.len() as i32).bytes.extend(list.bytes);
    PrivateExtras::of(w.bytes)
}

/// The answer to a search that is over.
fn search_outcome(ask: &Ask, found: &[(String, i32)]) -> Outcome {
    /// `VISIBILITY_USER_MANAGED_NOT_VISIBLE`: the user chooses it first.
    const USER_MAY_SHOW: i32 = facades::accounts::VISIBILITY_USER_MANAGED_NOT_VISIBLE;
    if ask.code == GET_ACCOUNTS_BY_FEATURES {
        return Outcome::Result(account_list(&ask.account_type, found));
    }
    let entries = match found {
        [] => Vec::new(),
        [(name, visibility)] if *visibility != USER_MAY_SHOW => vec![
            (ACCOUNT_NAME, Extra::Text(name.clone())),
            (ACCOUNT_TYPE, Extra::Text(ask.account_type.clone())),
        ],
        // `startChooseAccountActivityWithAccounts`.
        _ => {
            let names = found.iter().map(|(name, _)| name.clone()).collect();
            return Outcome::Choose(ask.account_type.clone(), names);
        }
    };
    match PrivateExtras::default().with(&[], &entries) {
        Ok(result) => Outcome::Result(result),
        Err(_) => Outcome::Error(INVALID_RESPONSE, "account".into()),
    }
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
    pub(super) fn tell(&self, id: u64, binder: Option<u32>) {
        self.news.borrow_mut().push((id, binder));
    }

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

    /// Whether an authenticator here answered this app with that screen.
    pub(super) fn offered(&self, asker: u32, screen: &Intent) -> bool {
        screen.component.is_some()
            && self.live.iter().any(|session| {
                matches!(session.asker, Asker::Other { uid, .. } if uid == asker)
                    && session.screen == screen.component
            })
    }

    /// The app opens the screen itself, so `Session.onResult` of r1 closes the
    /// session at once. The Intent still carries its object, which now does
    /// nothing.
    fn handed_over(&mut self, id: u64) {
        const KEPT: usize = 1024;
        if self.handed_over.len() == KEPT {
            self.handed_over.pop_front();
        }
        self.handed_over.push_back(id);
    }

    /// Whether an Intent may carry this object of a session: one that waits, or
    /// one that ended when it gave a screen to the app.
    pub(super) fn passes(&self, node: u64) -> bool {
        self.waits(node) || (self.handed_over.iter()).any(|id| FIRST_ACCOUNT_NODE + id == node)
    }

    /// Whether this is the binder of a session that still waits, or of the
    /// screen where the user allows a token.
    pub(super) fn waits(&self, node: u64) -> bool {
        (self.live.iter().map(|session| session.id))
            .chain(self.consents.iter().map(|consent| consent.id()))
            .any(|id| FIRST_ACCOUNT_NODE + id == node)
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

impl<A: App> ActivityAuthority<'_, A> {
    /// The installed authenticators, for the calls that need them.
    pub(super) fn find_authenticators(&mut self, code: u32) {
        let Some(facades) = &mut self.facades else {
            return;
        };
        if !answers(code) && !facades.asks_account_types(code) {
            return;
        }
        let found = match &mut self.start.others {
            Some(others) => others.authenticators(),
            None => Ok(Default::default()),
        };
        // Without them no app owns a type, so nothing is allowed.
        facades.set_account_types(found.unwrap_or_else(|error| {
            eprintln!("accounts: authenticators: {error}");
            Default::default()
        }));
    }

    fn authenticator(&self, account_type: &str) -> Option<Registered> {
        (self.facades.as_ref()?.account_types().iter())
            .find(|known| known.authenticator.account_type == account_type)
            .cloned()
    }

    /// `IAccountManager`, for the calls that end with a response.
    pub(super) fn account_call(&mut self, call: &Call<'_>) -> Parcel {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        let asked = (request.interface(facades::accounts::DESCRIPTOR))
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))
            .and_then(|()| request.handle().map_err(malformed))
            .and_then(|response| Ok((response, Ask::read(call.code, &mut request)?)))
            .and_then(|(response, ask)| self.ask_account(call, response, ask));
        let mut reply = Writer::default();
        match asked {
            Ok(()) => {
                reply.i32(0);
            }
            Err(Refusal::Exception(exception, reason)) => {
                eprintln!("accounts: code={}: {reason}", call.code);
                reply.i32(exception).string(&reason).i32(0);
            }
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    fn ask_account(&mut self, call: &Call<'_>, response: u32, ask: Ask) -> Result<(), Refusal> {
        let denied = |reason: &str| Refusal::Exception(EX_SECURITY, reason.into());
        let known = self.authenticator(&ask.account_type);
        let managed = known.as_ref().is_some_and(|known| known.managed);
        match ask.code {
            REMOVE_ACCOUNT | EDIT_PROPERTIES | RENAME_ACCOUNT if !managed => {
                return Err(denied("this app does not own the type"));
            }
            RENAME_ACCOUNT => return self.rename_account(response, &ask),
            GET_ACCOUNT_BY_FEATURES | GET_ACCOUNTS_BY_FEATURES
                if known.is_none() || ask.features.as_ref().is_none_or(Vec::is_empty) =>
            {
                // Nothing to ask the authenticator.
                let package = &self.start.bind.package_name;
                let hidden = ask.code == GET_ACCOUNT_BY_FEATURES;
                let found = (self.facades.as_mut().filter(|_| known.is_some()))
                    .map(|f| f.accounts_shown(&ask.account_type, package, managed, hidden))
                    .transpose()
                    .map_err(|error| unanswered(error.to_string()))?
                    .unwrap_or_default();
                self.services.hold(self.app, response)?;
                self.account_response(response, &search_outcome(&ask, &found));
                self.services.release(self.app, response);
                return Ok(());
            }
            // Any app may ask, even of an account that it does not see. The
            // reference answers too.
            HAS_FEATURES if known.is_none() => {
                return Err(denied("nobody declares accounts of this type"));
            }
            GET_AUTH_TOKEN => {
                let named = (ask.options.as_ref())
                    .and_then(|options| options.whole_entries().ok())
                    .is_some_and(|options| {
                        text(&options, "androidPackageName") == Some(&self.start.bind.package_name)
                    });
                if !named {
                    return Err(denied("the caller is another package"));
                }
            }
            _ => {}
        }
        self.services.hold(self.app, response)?;
        let asker = Asker::Own {
            response,
            pid: call.pid,
        };
        let Some(known) = known else {
            self.tell_asker(
                asker,
                &Outcome::Error(REMOTE_EXCEPTION, "bind failure".into()),
            );
            return Ok(());
        };
        if ask.code == GET_AUTH_TOKEN && ask.kind.is_none() {
            let error = Outcome::Error(BAD_ARGUMENTS, "authTokenType is null".into());
            self.tell_asker(asker, &error);
            return Ok(());
        }
        let package = self.start.bind.package_name.clone();
        if ask.code == GET_AUTH_TOKEN
            && !managed
            && !known.authenticator.custom_tokens
            && !self.token_allowed(&ask, &package)
        {
            self.ask_consent(&ask, response);
            return Ok(());
        }
        if known.authenticator.package == package {
            self.open_account_session(known, ask, asker, managed, &package);
        } else {
            self.ask_other_authenticator(&known.authenticator.package, ask, asker);
        }
        Ok(())
    }

    /// The session of another app asks the authenticator of this one.
    pub(super) fn account_for_other(&mut self, uid: u32, session: u32, id: u32, ask: Ask) {
        self.find_authenticators(ask.code);
        let asker = Asker::Other { uid, session, id };
        let own = &self.start.bind.package_name;
        let known = (self.authenticator(&ask.account_type))
            .filter(|known| known.authenticator.package == *own);
        let Some(known) = known else {
            self.tell_asker(
                asker,
                &Outcome::Error(REMOTE_EXCEPTION, "bind failure".into()),
            );
            return;
        };
        let others = self.start.others.as_mut();
        let (caller, managed) = others.map_or((None, false), |others| {
            (others.package(uid), others.shares_signature(uid))
        });
        // The other session already refused these. This one does not rely on it.
        let refused = match (ask.code, &caller) {
            (_, None) => true,
            (REMOVE_ACCOUNT | EDIT_PROPERTIES, _) => !managed,
            (GET_AUTH_TOKEN, Some(caller)) => !(ask.options.as_ref())
                .and_then(|options| options.whole_entries().ok())
                .is_some_and(|options| text(&options, "androidPackageName") == Some(caller)),
            _ => false,
        };
        if refused {
            eprintln!("accounts: uid={uid} code={} refused", ask.code);
            self.tell_asker(
                asker,
                &Outcome::Error(REMOTE_EXCEPTION, "not allowed".into()),
            );
            return;
        }
        self.open_account_session(known, ask, asker, managed, &caller.unwrap_or_default());
    }

    fn rename_account(&mut self, response: u32, ask: &Ask) -> Result<(), Refusal> {
        let name = (ask.kind.as_deref()).filter(|name| name.encode_utf16().count() <= 200);
        let (Some(name), Some(key), Some(facades)) = (name, ask.account(), self.facades.as_mut())
        else {
            return Err(Refusal::Exception(
                EX_ILLEGAL_ARGUMENT,
                "account name".into(),
            ));
        };
        let renamed = facades.rename_account(&key, name);
        if !renamed.map_err(|error| unanswered(error.to_string()))? {
            // Android goes on with the account that it did not get.
            return Err(Refusal::Exception(
                EX_NULL_POINTER,
                "account not renamed".into(),
            ));
        }
        let result = PrivateExtras::default().with(
            &[],
            &[
                (ACCOUNT_NAME, Extra::Text(name.into())),
                (ACCOUNT_TYPE, Extra::Text(key.0)),
            ],
        );
        self.services.hold(self.app, response)?;
        self.account_response(response, &Outcome::Result(result.map_err(malformed)?));
        self.services.release(self.app, response);
        Ok(())
    }

    /// Tell the app that accounts changed, whoever changed them.
    fn tell_account_news(&mut self) {
        const REGISTERED_ONLY: i32 = 0x4000_0000;
        // Before the boot is over only registered ones, and background too.
        const LOGIN_FLAGS: i32 = 0x0500_0000;
        let package = &self.start.bind.package_name;
        let Some(waits) = self.facades.as_mut().and_then(|f| f.account_news(package)) else {
            return;
        };
        let told = Intent {
            action: Some("android.accounts.LOGIN_ACCOUNTS_CHANGED".into()),
            flags: LOGIN_FLAGS,
            content_user_hint: -2,
            ..Default::default()
        };
        let seen = waits.then(|| Intent {
            action: Some("android.accounts.action.VISIBLE_ACCOUNTS_CHANGED".into()),
            flags: REGISTERED_ONLY,
            package: Some(package.clone()),
            content_user_hint: -2,
            ..Default::default()
        });
        for intent in seen.iter().chain([&told]) {
            if let Err(Refusal::Exception(_, reason)) = self.deliver_broadcast(intent, &[], &[]) {
                eprintln!("accounts: broadcast: {reason}");
            }
        }
    }

    fn open_account_session(
        &mut self,
        known: Registered,
        mut ask: Ask,
        asker: Asker,
        managed: bool,
        caller: &str,
    ) {
        let custom = known.authenticator.custom_tokens;
        if ask.code == GET_AUTH_TOKEN && !custom {
            // The session that asked already had the user allow it. This one
            // reads the choice itself.
            if !managed && !self.token_allowed(&ask, caller) {
                let error = Outcome::Error(REMOTE_EXCEPTION, "not allowed".into());
                self.tell_asker(asker, &error);
                return;
            }
            let key = ask.account().unwrap_or_default();
            let kind = ask.kind.clone().unwrap_or_default();
            let saved = (self.facades.as_mut()).and_then(|f| f.account_token(&key, &kind));
            if let Some(token) = saved {
                let result = PrivateExtras::default().with(
                    &[],
                    &[
                        (AUTH_TOKEN, Extra::Text(token)),
                        (ACCOUNT_NAME, Extra::Text(key.1)),
                        (ACCOUNT_TYPE, Extra::Text(key.0)),
                    ],
                );
                let outcome = result.map_or_else(
                    |_| Outcome::Error(INVALID_RESPONSE, "saved token".into()),
                    Outcome::Result,
                );
                self.tell_asker(asker, &outcome);
                return;
            }
        }
        if matches!(ask.code, GET_AUTH_TOKEN | ADD_ACCOUNT) {
            let (uid, pid) = match asker {
                Asker::Own { pid, .. } => (self.start.uid, pid),
                Asker::Other { uid, .. } => (uid, 0),
                Asker::Adding { .. } => (self.start.uid, self.start.pid),
            };
            let options = ask.options.take().unwrap_or_default();
            let mut added = vec![
                ("callerUid", Extra::Integer(uid as i32)),
                ("callerPid", Extra::Integer(pid as i32)),
            ];
            if ask.notify {
                added.push(("notifyOnAuthFailure", Extra::Boolean(true)));
            }
            match options.with(&[], &added) {
                Ok(options) => ask.options = Some(options),
                Err(_) => {
                    let error = Outcome::Error(BAD_ARGUMENTS, "options not understood".into());
                    self.tell_asker(asker, &error);
                    return;
                }
            }
        }
        if self.accounts.live.len() >= MAX_SESSIONS {
            self.tell_asker(
                asker,
                &Outcome::Error(REMOTE_EXCEPTION, "too many requests".into()),
            );
            return;
        }
        let mut search = Search::default();
        if searches(ask.code) {
            let hidden = ask.code == GET_ACCOUNT_BY_FEATURES;
            let shown = (self.facades.as_mut())
                .map(|f| f.accounts_shown(&ask.account_type, caller, managed, hidden));
            match shown {
                Some(Ok(shown)) => search.left = shown.into(),
                _ => {
                    let error = Outcome::Error(REMOTE_EXCEPTION, "account storage".into());
                    self.tell_asker(asker, &error);
                    return;
                }
            }
        }
        self.accounts.issued += 1;
        let id = self.accounts.issued;
        self.accounts.live.push(Session {
            id,
            ask,
            asker,
            screen: None,
            search,
        });
        let intent = Intent {
            action: Some(ACTION.into()),
            component: Some((known.authenticator.package, known.authenticator.class)),
            content_user_hint: -2,
            ..Default::default()
        };
        let bound = self.bind_own(intent, Holder::Account(id), BIND_AUTO_CREATE);
        if !matches!(bound, Ok(true)) {
            if let Err(Refusal::Exception(_, reason)) = bound {
                eprintln!("accounts: authenticator: {reason}");
            }
            self.end_account(
                id,
                Some(Outcome::Error(REMOTE_EXCEPTION, "bind failure".into())),
            );
        }
    }

    /// What the services told since the last time.
    pub(super) fn attend_accounts(&mut self) {
        loop {
            let news = std::mem::take(&mut *self.accounts.news.borrow_mut());
            if news.is_empty() {
                break;
            }
            for (id, binder) in news {
                let Some(binder) = binder else {
                    let error = Outcome::Error(REMOTE_EXCEPTION, "disconnected".into());
                    self.end_account(id, Some(error));
                    continue;
                };
                if let Some(session) = self.accounts.live.iter_mut().find(|s| s.id == id) {
                    session.search.authenticator = Some(binder);
                }
                if let Err(error) = self.run_account(id, binder) {
                    eprintln!("accounts: authenticator: {error}");
                    let error = Outcome::Error(REMOTE_EXCEPTION, "remote exception".into());
                    self.end_account(id, Some(error));
                }
            }
        }
        self.tell_account_news();
    }

    fn run_account(&mut self, id: u64, authenticator: u32) -> io::Result<()> {
        let Some(session) = self.accounts.live.iter().find(|session| session.id == id) else {
            return Ok(());
        };
        let ask = &session.ask;
        let account = match session.search.left.front() {
            Some((name, _)) => Some(name),
            None if searches(ask.code) => {
                let outcome = search_outcome(ask, &session.search.found);
                self.end_account(id, Some(outcome));
                return Ok(());
            }
            None => ask.name.as_ref(),
        };
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(AUTHENTICATOR);
        push_binder(&mut w, &mut objects, FIRST_ACCOUNT_NODE + id);
        if let Some(name) = account {
            w.i32(1).string(name).string(&ask.account_type).i32(-1);
        } else {
            w.string(&ask.account_type);
        }
        if matches!(ask.code, ADD_ACCOUNT | GET_AUTH_TOKEN | UPDATE_CREDENTIALS) {
            put_text(&mut w, ask.kind.as_deref());
        }
        if matches!(ask.code, ADD_ACCOUNT | HAS_FEATURES) || searches(ask.code) {
            put_strings(&mut w, ask.features.as_deref());
        }
        if !matches!(ask.code, HAS_FEATURES | REMOVE_ACCOUNT | EDIT_PROPERTIES)
            && !searches(ask.code)
        {
            w.i32(ask.options.is_some().into());
            if let Some(options) = &ask.options {
                options.write(&mut w);
            }
        }
        // IAccountAuthenticator.
        let code = match ask.code {
            ADD_ACCOUNT => 1,
            CONFIRM_CREDENTIALS => 2,
            GET_AUTH_TOKEN => 3,
            UPDATE_CREDENTIALS => 5,
            EDIT_PROPERTIES => 6,
            HAS_FEATURES | GET_ACCOUNT_BY_FEATURES | GET_ACCOUNTS_BY_FEATURES => 7,
            _ => 8,
        };
        (self.app).send(authenticator, code, Parcel::new(w.bytes, objects))
    }

    /// `IAccountAuthenticatorResponse`. Whether the call was for a session.
    pub(super) fn account_answered(&mut self, call: &Call<'_>) -> bool {
        if !owns(call.node) {
            return false;
        }
        if !self.session_notification(call) {
            eprintln!("accounts: rejected answer of an authenticator");
            return true;
        }
        let id = call.node - FIRST_ACCOUNT_NODE;
        let mut request = Reader::with_objects(call.parcel, call.objects);
        let outcome = (request.interface(AUTHENTICATOR_RESPONSE)).and_then(|()| match call.code {
            ON_RESULT => {
                let result = bundle(&mut request)?;
                Ok(Some(result.map_or_else(
                    || Outcome::Error(INVALID_RESPONSE, "null bundle returned".into()),
                    Outcome::Result,
                )))
            }
            AUTHENTICATOR_ON_CONTINUED => Ok(None),
            AUTHENTICATOR_ON_ERROR => {
                let code = request.i32()?;
                let message = request.nullable_string()?.unwrap_or_default();
                Ok(Some(Outcome::Error(code, message)))
            }
            _ => Err(io::ErrorKind::Unsupported.into()),
        });
        match outcome {
            Ok(None) => {}
            Ok(Some(Outcome::Result(result))) => self.account_result(id, result),
            Ok(Some(error)) => self.end_account(id, Some(error)),
            Err(error) => {
                eprintln!("accounts: answer code={}: {error}", call.code);
                let error = Outcome::Error(INVALID_RESPONSE, "invalid response".into());
                self.end_account(id, Some(error));
            }
        }
        true
    }

    fn account_result(&mut self, id: u64, result: PrivateExtras) {
        let Some(at) = self.accounts.live.iter().position(|session| session.id == id) else {
            return;
        };
        let session = &self.accounts.live[at];
        if searches(session.ask.code) {
            self.searched(id, &result);
            return;
        }
        // Borrow the request in place without copying features or opaque
        // options. After processing, find any surviving session by ID again.
        let (code, asker) = (session.ask.code, session.asker);
        match self.account_outcome(at, result) {
            Ok((outcome, true)) => {
                if let Some(session) = self.accounts.live.iter_mut().find(|s| s.id == id)
                    && let Outcome::Result(result) = &outcome
                {
                    let screen = adding::screen_in(result);
                    if let Asker::Adding { id } = asker {
                        // Keep just the identity here. The opener needs the full
                        // Intent with its objects, or the original decoding error.
                        session.screen = screen
                            .as_ref()
                            .and_then(|result| result.as_ref().ok())
                            .and_then(|intent| intent.component.clone());
                        return self.adding_reply(id, &outcome, |_| screen);
                    }
                    session.screen = screen
                        .and_then(Result::ok)
                        .and_then(|intent| intent.component);
                }
                // The screen brings the result later, through this session.
                self.tell(asker, &outcome);
            }
            Ok((outcome, false)) => {
                if matches!(&outcome, Outcome::Result(result) if adding::screen_in(result).is_some())
                {
                    self.accounts.handed_over(id);
                }
                self.end_account(id, Some(outcome));
            }
            Err(error) => {
                eprintln!("accounts: result code={code}: {error}");
                let error = Outcome::Error(INVALID_RESPONSE, "invalid response".into());
                self.end_account(id, Some(error));
            }
        }
    }

    /// One account of a search was answered. Go on with the next.
    fn searched(&mut self, id: u64, result: &PrivateExtras) {
        let has = result.whole_entries().is_ok_and(|entries| {
            (entries.iter())
                .any(|(key, value)| key == BOOLEAN_RESULT && *value == Extra::Boolean(true))
        });
        let Some(session) = self.accounts.live.iter_mut().find(|s| s.id == id) else {
            return;
        };
        let search = &mut session.search;
        search.found.extend(search.left.pop_front().filter(|_| has));
        let Some(authenticator) = search.authenticator else {
            return;
        };
        if let Err(error) = self.run_account(id, authenticator) {
            eprintln!("accounts: authenticator: {error}");
            let error = Outcome::Error(REMOTE_EXCEPTION, "remote exception".into());
            self.end_account(id, Some(error));
        }
    }

    /// `Session.onResult` and what each call does before it. The flag tells
    /// that the session goes on.
    fn account_outcome(
        &mut self,
        session_index: usize,
        result: PrivateExtras,
    ) -> io::Result<(Outcome, bool)> {
        let ask = &self.accounts.live[session_index].ask;
        let entries = result.whole_entries()?;
        // Two values of one key could show one to this check and the other to
        // the app.
        for (at, (key, _)) in entries.iter().enumerate() {
            if entries[..at].iter().any(|(other, _)| other == key) {
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
        let yes = entries
            .iter()
            .any(|(key, value)| key == BOOLEAN_RESULT && *value == Extra::Boolean(true));
        let facades = (self.facades.as_mut()).ok_or(io::ErrorKind::NotConnected)?;
        if ask.code == HAS_FEATURES {
            let result =
                PrivateExtras::default().with(&[], &[(BOOLEAN_RESULT, Extra::Boolean(yes))])?;
            return Ok((Outcome::Result(result), false));
        }
        let account = ask.account();
        let screen = has(&entries, KEY_INTENT);
        if let (REMOVE_ACCOUNT, true, false, Some(key)) = (ask.code, yes, screen, &account) {
            facades.remove_account(key)?;
        }
        let given = (text(&entries, ACCOUNT_TYPE)).zip(text(&entries, ACCOUNT_NAME));
        if let (GET_AUTH_TOKEN, Some(token)) = (ask.code, text(&entries, AUTH_TOKEN)) {
            let Some((account_type, name)) = given else {
                let reason = "the type and name should not be empty";
                return Ok((Outcome::Error(INVALID_RESPONSE, reason.into()), false));
            };
            let custom = (facades.account_types().iter())
                .find(|known| known.authenticator.account_type == ask.account_type)
                .is_some_and(|known| known.authenticator.custom_tokens);
            // An authenticator only keeps what belongs to its own type.
            if !custom && account_type == ask.account_type {
                let key = (account_type.to_owned(), name.to_owned());
                facades.save_account_token(&key, ask.kind.as_deref().unwrap_or_default(), token)?;
            }
        }
        let mut added = Vec::new();
        if let Some(key) = &account
            && matches!(ask.code, CONFIRM_CREDENTIALS | UPDATE_CREDENTIALS)
        {
            if yes || given.is_some() {
                facades.account_confirmed(key, now_ms())?;
            }
            if ask.code == CONFIRM_CREDENTIALS {
                let time = facades.account_authenticated(key)?.unwrap_or(-1);
                added.push((LAST_AUTHENTICATED, Extra::Long(time)));
            }
        }
        if screen && !self.own_screen(&entries) {
            let reason = "invalid intent in bundle returned";
            return Ok((Outcome::Error(INVALID_RESPONSE, reason.into()), false));
        }
        let error = entries.iter().find_map(|(key, value)| match value {
            Extra::Integer(code) if key == ERROR_CODE && *code > 0 => Some(*code),
            _ => None,
        });
        if let Some(code) = error {
            let message = text(&entries, ERROR_MESSAGE).unwrap_or_default().to_owned();
            return Ok((Outcome::Error(code, message), false));
        }
        let removed: &[&str] = match ask.code {
            GET_AUTH_TOKEN => &[],
            _ => &[AUTH_TOKEN],
        };
        let mut shown = result.with(removed, &added)?;
        let continues = screen && ask.launch;
        // The screen answers through an object of this session.
        (self.keep_bundle(&mut shown)).map_err(|_| io::ErrorKind::NotConnected)?;
        Ok((Outcome::Result(shown), continues))
    }

    /// `checkKeyIntent`: an authenticator may only open its own screens, and
    /// may not lend what the system reaches.
    fn own_screen(&self, entries: &[(String, Extra<'_>)]) -> bool {
        const GRANTS: i32 = 0x1 | 0x2 | 0x40 | 0x80;
        entries
            .iter()
            .filter(|(key, _)| key == KEY_INTENT)
            .all(|(_, value)| {
                let Extra::Parcelable(bytes) = value else {
                    return false;
                };
                let mut body = Reader::new(bytes);
                let named = body
                    .string()
                    .is_ok_and(|class| class == "android.content.Intent");
                named
                    && Intent::read_activity(&mut body).is_ok_and(|intent| {
                        intent.flags & GRANTS == 0
                            && intent.component.is_some()
                            && other_package(&intent, &self.start.bind.package_name).is_none()
                    })
            })
    }

    /// Tell the app and leave the session, which may already be gone.
    fn end_account(&mut self, id: u64, outcome: Option<Outcome>) {
        let live = &mut self.accounts.live;
        let Some(at) = live.iter().position(|session| session.id == id) else {
            return;
        };
        let session = live.swap_remove(at);
        if let Some(outcome) = outcome {
            self.tell_asker(session.asker, &outcome);
        } else {
            self.release_asker(session.asker);
        }
        if let Err(Refusal::Exception(_, reason)) = self.unbind_service(Holder::Account(id)) {
            eprintln!("accounts: unbind: {reason}");
        }
    }

    /// The outcome, after which who asked is not held any more.
    pub(super) fn tell_asker(&mut self, asker: Asker, outcome: &Outcome) {
        self.tell(asker, outcome);
        self.release_asker(asker);
    }

    fn release_asker(&mut self, asker: Asker) {
        if let Some(handle) = asker.handle() {
            self.services.release(self.app, handle);
        }
    }

    pub(super) fn tell(&mut self, asker: Asker, outcome: &Outcome) {
        match asker {
            Asker::Own { response, .. } => self.account_response(response, outcome),
            Asker::Other { session, id, .. } => self.answer_other_account(session, id, outcome),
            Asker::Adding { id } => self.adding_told(id, outcome),
        }
    }

    /// `IAccountManagerResponse` of this app.
    pub(super) fn account_response(&mut self, response: u32, outcome: &Outcome) {
        // A choice retains the response for later. Only immediate replies
        // need a parcel and the IAccountManagerResponse token.
        let reply = || {
            let mut w = Writer::default();
            w.interface(RESPONSE);
            w
        };
        let mut objects = Vec::new();
        let (code, w) = match outcome {
            Outcome::Result(result) => {
                let mut w = reply();
                w.i32(1);
                result.write_with_objects(&mut w, &mut objects, |node| self.accounts.passes(node));
                (ON_RESULT, w)
            }
            Outcome::Error(code, message) => {
                let mut w = reply();
                w.i32(*code).string(message);
                (ON_ERROR, w)
            }
            Outcome::Choose(account_type, names) => {
                // It hears after the user, so it is held for that too.
                if let Err(Refusal::Exception(_, reason)) = self.services.hold(self.app, response) {
                    eprintln!("accounts: response: {reason}");
                    return;
                }
                let of_type = |name: &String| (account_type.clone(), name.clone());
                let choices = names.iter().map(of_type).map(choice::Offer::Account).collect();
                self.request_choice(choices, choice::Hears::Response(response));
                return;
            }
        };
        if let Err(error) = (self.app).send(response, code, Parcel::new(w.bytes, objects)) {
            eprintln!("accounts: response: {error}");
        }
    }

    /// Who asked is gone, so nobody needs the answer.
    pub(super) fn account_asker_died(&mut self, handle: u32) {
        self.drop_consents(handle);
        self.drop_choices(handle);
        let gone: Vec<u64> = (self.accounts.live.iter())
            .filter(|session| session.asker.handle() == Some(handle))
            .map(|session| session.id)
            .collect();
        for id in gone {
            self.end_account(id, None);
        }
    }
}
