//! `GrantCredentialsPermissionActivity` of Android 15 r1: the user lets an app
//! have the tokens of an account that belongs to another one.
//!
//! The app gets the Intent of that screen, as in Android, but the window of
//! the app asks. What is allowed comes from the request that waits here and
//! never from the Intent, which the app can change.
use super::*;
use crate::android::{
    activity::transaction::ActivityResult,
    binder::bundle::{VAL_PARCELABLE, java_hash},
};

/// Where the screen of the system is.
const SCREEN: (&str, &str) = (
    "android",
    "android.accounts.GrantCredentialsPermissionActivity",
);
/// `AccountManager.ERROR_CODE_CANCELED`.
pub(in super::super) const CANCELED: i32 = 4;
/// `AccountManager` asks again when the result has it.
const RETRY: &str = "retry";
pub(super) const RESULT_OK: i32 = -1;

/// A token that waits for the user.
pub(super) struct Consent {
    id: u64,
    key: (String, String),
    kind: String,
    /// Who hears of the answer, unless the app only wanted the screen.
    response: Option<u32>,
}

/// One short line of what other apps chose, without what could reorder it.
pub(super) fn line(text: &str) -> String {
    const LONGEST: usize = 80;
    let plain = |c: &char| {
        !c.is_control()
            && !matches!(c, '\u{200e}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    let mut shown: String = text.chars().filter(plain).take(LONGEST + 1).collect();
    if let Some((end, _)) = shown.char_indices().nth(LONGEST) {
        shown.replace_range(end.., "…");
    }
    shown
}

/// A Bundle whose values are already written, in the order of `ArrayMap`.
fn bundle_of(mut entries: Vec<(&str, i32, Writer, Vec<u64>)>) -> io::Result<PrivateExtras> {
    entries.sort_by_key(|(key, ..)| java_hash(key));
    let (mut body, mut objects) = (Writer::default(), Vec::new());
    body.i32(entries.len() as i32);
    for (key, kind, value, inside) in entries {
        body.string(key).i32(kind);
        if kind == VAL_PARCELABLE {
            body.i32(value.bytes.len() as i32);
        }
        let start = body.bytes.len() as u64;
        objects.extend(inside.into_iter().map(|at| start + at));
        body.bytes.extend(value.bytes);
    }
    // Read back, so that the objects inside are known as such.
    let mut whole = Writer::default();
    PrivateExtras::of(body.bytes).write(&mut whole);
    const HEAD: u64 = 8;
    let objects: Vec<u64> = objects.into_iter().map(|at| HEAD + at).collect();
    PrivateExtras::read(&mut Reader::with_objects(&whole.bytes, &objects))?
        .ok_or_else(|| io::ErrorKind::InvalidData.into())
}

/// `newGrantCredentialsPermissionIntent`, without the category that only the
/// notification of the system reads.
fn screen(consent: &Consent, uid: u32) -> io::Result<PrivateExtras> {
    const VAL_STRING: i32 = 0;
    const VAL_INTEGER: i32 = 1;
    let (mut account, mut kind, mut response, mut asker) = (
        Writer::default(),
        Writer::default(),
        Writer::default(),
        Writer::default(),
    );
    account.string("android.accounts.Account");
    account
        .string(&consent.key.1)
        .string(&consent.key.0)
        .i32(-1);
    kind.string(&consent.kind);
    let mut object = Vec::new();
    response.string("android.accounts.AccountAuthenticatorResponse");
    push_binder(&mut response, &mut object, FIRST_ACCOUNT_NODE + consent.id);
    asker.i32(uid as i32);
    let intent = Intent {
        component: Some((SCREEN.0.into(), SCREEN.1.into())),
        flags: super::super::handoff::NEW_TASK,
        content_user_hint: -2,
        extras: Some(bundle_of(vec![
            ("account", VAL_PARCELABLE, account, Vec::new()),
            ("authTokenType", VAL_STRING, kind, Vec::new()),
            ("response", VAL_PARCELABLE, response, object),
            ("uid", VAL_INTEGER, asker, Vec::new()),
        ])?),
        ..Default::default()
    };
    let (mut value, mut objects) = (Writer::default(), Vec::new());
    value.string("android.content.Intent");
    intent.write_with_objects(&mut value, &mut objects, |_| true);
    bundle_of(vec![(KEY_INTENT, VAL_PARCELABLE, value, objects)])
}

impl Consent {
    pub(super) fn id(&self) -> u64 {
        self.id
    }
}

impl Sessions {
    fn consent(&self, id: u64) -> Option<&Consent> {
        self.consents.iter().find(|consent| consent.id == id)
    }

    /// The request whose screen `intent` opens.
    pub(in super::super) fn consent_of(&self, intent: &Intent) -> Option<u64> {
        let (package, class) = intent.component.as_ref()?;
        if (package.as_str(), class.as_str()) != SCREEN {
            return None;
        }
        let nodes = intent.extras.as_ref()?.nodes();
        (self.consents.iter())
            .map(|consent| consent.id)
            .find(|id| nodes.contains(&(FIRST_ACCOUNT_NODE + id)))
    }
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(super) fn token_allowed(&mut self, ask: &Ask, package: &str) -> bool {
        let (Some(key), Some(kind)) = (ask.account(), &ask.kind) else {
            return false;
        };
        (self.facades.as_mut()).is_some_and(|f| f.account_token_allowed(&key, package, kind))
    }

    /// The user has to allow the token first. `response` is already held.
    pub(super) fn ask_consent(&mut self, ask: &Ask, response: u32) {
        self.accounts.issued += 1;
        let consent = Consent {
            id: self.accounts.issued,
            key: ask.account().unwrap_or_default(),
            kind: ask.kind.clone().unwrap_or_default(),
            response: ask.launch.then_some(response),
        };
        let outcome = match screen(&consent, self.start.uid) {
            Ok(screen) => Outcome::Result(screen),
            Err(error) => {
                eprintln!("accounts: screen: {error}");
                Outcome::Error(REMOTE_EXCEPTION, "remote exception".into())
            }
        };
        let shown = matches!(outcome, Outcome::Result(_));
        if shown {
            if self.accounts.consents.len() == MAX_SESSIONS {
                // One that the app never opened.
                let oldest = self.accounts.consents[0].id;
                self.end_consent(oldest, false);
            }
            let waits = consent.response.is_some();
            self.accounts.consents.push(consent);
            self.account_response(response, &outcome);
            if waits {
                return;
            }
        } else {
            self.account_response(response, &outcome);
        }
        self.services.release(self.app, response);
    }

    /// What the window asks, or nothing if the request is over.
    pub(in super::super) fn consent_purpose(&self, id: u64) -> Option<String> {
        let consent = self.accounts.consent(id)?;
        let (account_type, name) = &consent.key;
        Some(format!(
            "use a conta “{}” ({}) para “{}”",
            line(name),
            line(account_type),
            line(&consent.kind)
        ))
    }

    /// The user answered, or nobody could ask. Whether the app may have the
    /// token now.
    pub(in super::super) fn end_consent(&mut self, id: u64, allow: bool) -> bool {
        let consents = &mut self.accounts.consents;
        let Some(at) = consents.iter().position(|consent| consent.id == id) else {
            return false;
        };
        let consent = consents.remove(at);
        let package = self.start.bind.package_name.clone();
        let saved = allow
            && (self.facades.as_mut()).is_some_and(|facades| {
                facades
                    .allow_account_token(&consent.key, &package, &consent.kind)
                    .unwrap_or_else(|error| {
                        eprintln!("accounts: the choice was not saved: {error}");
                        false
                    })
            });
        eprintln!("accounts: token consent allowed={saved}");
        if let Some(response) = consent.response {
            let retry = PrivateExtras::default().with(&[], &[(RETRY, Extra::Boolean(true))]);
            let outcome = match retry {
                Ok(retry) if saved => Outcome::Result(retry),
                _ => Outcome::Error(CANCELED, "canceled".into()),
            };
            self.account_response(response, &outcome);
            self.services.release(self.app, response);
        }
        saved
    }

    /// The app that waited is gone.
    pub(super) fn drop_consents(&mut self, response: u32) {
        let gone = |consent: &Consent| consent.response == Some(response);
        while let Some(at) = self.accounts.consents.iter().position(gone) {
            self.accounts.consents.remove(at);
            self.services.release(self.app, response);
        }
    }

    /// `setResult` of the screen.
    pub(in super::super) fn consent_result(&self, request: i32, allowed: bool) -> ActivityResult {
        let retry = PrivateExtras::default().with(&[], &[(RETRY, Extra::Boolean(true))]);
        ActivityResult {
            who: None,
            request,
            code: if allowed { RESULT_OK } else { 0 },
            data: retry.ok().filter(|_| allowed).map(|extras| {
                Box::new(Intent {
                    content_user_hint: -2,
                    extras: Some(extras),
                    ..Default::default()
                })
            }),
        }
    }
}
