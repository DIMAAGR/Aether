//! `ChooseTypeAndAccountActivity` and `ChooseAccountActivity` of Android 15
//! r1: the user says which of the accounts an app gets. The window of the app
//! asks, and the list comes from the stored accounts, never from the app.
use super::{consent::line, *};
use crate::android::activity::transaction::ActivityResult;
use crate::core::constants::android::identity::PLATFORM_PACKAGE;
use crate::core::constants::android::parcel::ACCOUNT_CLASS;

/// The screen that `AccountManager.newChooseAccountIntent` names.
const SCREEN: (&str, &str) = (
    PLATFORM_PACKAGE,
    "android.accounts.ChooseTypeAndAccountActivity",
);
/// A longer list would not fit in one request to the window.
const MAX_CHOICES: usize = 64;

/// Type and name.
pub(in super::super) type Key = (String, String);

/// One line of the list.
#[derive(Clone)]
pub(in super::super) enum Offer {
    Account(Key),
    /// A new account, with what the authenticator is asked.
    Add(Box<Ask>),
}

/// Who hears which account it is.
pub(in super::super) enum Hears {
    /// The Activity that asked with this request code, if it wants a result.
    Activity(Option<i32>),
    /// An `IAccountManagerResponse`, held until then.
    Response(u32),
    /// The process that asked is gone.
    Nobody,
}

/// What an app accepts, from the extras of `newChooseAccountIntent`.
#[derive(Default)]
struct Accepts {
    accounts: Option<Vec<Key>>,
    types: Option<Vec<String>>,
    selected: Option<Key>,
    /// Of a new account.
    options: Option<PrivateExtras>,
    kind: Option<String>,
    features: Option<Vec<String>>,
}

fn account(value: &[u8]) -> io::Result<Key> {
    let mut value = Reader::new(value);
    if value.string()? != ACCOUNT_CLASS {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let name = value.string()?;
    Ok((value.string()?, name))
}

impl Accepts {
    fn read(intent: &Intent) -> io::Result<Self> {
        let mut accepts = Self::default();
        let Some(extras) = &intent.extras else {
            return Ok(accepts);
        };
        accepts.options = extras.visit_with_inner("addAccountOptions", |key, value| {
            match (key.as_str(), value) {
                ("allowableAccounts", Extra::Parcelables(list)) => {
                    let list = list.into_iter().map(account);
                    accepts.accounts = Some(list.collect::<io::Result<_>>()?);
                }
                ("allowableAccountTypes", Extra::Strings(types)) => accepts.types = Some(types),
                ("selectedAccount", Extra::Parcelable(value)) => {
                    accepts.selected = Some(account(value)?);
                }
                ("authTokenType", Extra::Text(kind)) => accepts.kind = Some(kind),
                ("addAccountRequiredFeatures", Extra::Strings(features)) => {
                    accepts.features = Some(features);
                }
                // A filter that is not understood would show too much.
                ("allowableAccounts" | "allowableAccountTypes", _) => {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                _ => {}
            }
            Ok(())
        })?;
        Ok(accepts)
    }
}

pub(in super::super) fn is_screen(intent: &Intent) -> bool {
    (intent.component.as_ref())
        .is_some_and(|(package, class)| (package.as_str(), class.as_str()) == SCREEN)
}

pub(in super::super) fn label(offer: &Offer) -> String {
    match offer {
        Offer::Account((account_type, name)) => {
            format!("{} ({})", line(name), line(account_type))
        }
        Offer::Add(ask) => format!("Adicionar conta ({})", line(&ask.account_type)),
    }
}

fn chosen(key: &Key) -> io::Result<PrivateExtras> {
    PrivateExtras::default().with(
        &[],
        &[
            (ACCOUNT_NAME, Extra::Text(key.1.clone())),
            (ACCOUNT_TYPE, Extra::Text(key.0.clone())),
        ],
    )
}

impl<A: App> ActivityAuthority<'_, A> {
    /// What the screen shows: the accounts, the one already selected first, and
    /// a new one of each type.
    pub(in super::super) fn account_choices(&mut self, intent: &Intent) -> io::Result<Vec<Offer>> {
        self.find_authenticators(GET_ACCOUNT_BY_FEATURES);
        let accepts = Accepts::read(intent)?;
        let package = &self.start.bind.package_name;
        let facades = (self.facades.as_mut()).ok_or(io::ErrorKind::NotConnected)?;
        // Own only the admitted type names across mutable visibility reads.
        let known: Vec<_> = (facades.account_types().iter())
            .filter(|known| {
                accepts
                    .types
                    .as_ref()
                    .is_none_or(|types| types.contains(&known.authenticator.account_type))
            })
            .map(|known| (known.authenticator.account_type.clone(), known.managed))
            .collect();
        // Keep stable order within each group. Later types can still supply
        // the selected account or report a visibility error after either fills.
        let mut selected = Vec::new();
        let mut others = Vec::new();
        for (account_type, managed) in &known {
            let shown = facades.accounts_shown(account_type, package, *managed, true)?;
            for (name, _) in shown {
                let matches = |key: &Key| key.0 == *account_type && key.1 == name;
                let group = if accepts.selected.as_ref().is_some_and(matches) {
                    &mut selected
                } else {
                    &mut others
                };
                if group.len() < MAX_CHOICES
                    && accepts
                        .accounts
                        .as_ref()
                        .is_none_or(|all| all.iter().any(matches))
                {
                    group.push((account_type.clone(), name));
                }
            }
        }
        let mut offers: Vec<_> = selected
            .into_iter()
            .chain(others)
            .take(MAX_CHOICES)
            .map(Offer::Account)
            .collect();
        offers.extend(
            known
                .into_iter()
                .take(MAX_CHOICES)
                .map(|(account_type, _)| {
                    Offer::Add(Box::new(Ask {
                        code: ADD_ACCOUNT,
                        account_type,
                        kind: accepts.kind.clone(),
                        features: accepts.features.clone(),
                        options: accepts.options.clone(),
                        launch: true,
                        ..Default::default()
                    }))
                }),
        );
        Ok(offers)
    }

    /// The user chose, or nobody did. From now on the app sees the account.
    pub(in super::super) fn account_chosen(&mut self, key: Option<Key>) -> Option<Key> {
        let key = key?;
        let managed = (self.authenticator(&key.0)).is_some_and(|known| known.managed);
        let package = self.start.bind.package_name.clone();
        let shown = (self.facades.as_mut())?.show_account(&key, &package, managed);
        match shown {
            Ok(true) => Some(key),
            Ok(false) => None,
            Err(error) => {
                eprintln!("accounts: the choice was not saved: {error}");
                None
            }
        }
    }

    pub(in super::super) fn tell_choice(&mut self, response: u32, key: Option<&Key>) {
        let outcome = match key.map(chosen) {
            Some(Ok(result)) => Outcome::Result(result),
            _ => Outcome::Error(consent::CANCELED, "canceled".into()),
        };
        self.account_response(response, &outcome);
        self.services.release(self.app, response);
    }
}

/// `setResult` of the screen.
pub(in super::super) fn result(request: i32, key: Option<&Key>) -> ActivityResult {
    answer(request, key.and_then(|key| chosen(key).ok()))
}

/// What Android says when the authenticator made no use of its chance.
pub(in super::super) fn failure(request: i32) -> ActivityResult {
    let message = Extra::Text("error communicating with server".into());
    let extras = PrivateExtras::default().with(&[], &[("errorMessage", message)]);
    answer(request, extras.ok())
}

fn answer(request: i32, extras: Option<PrivateExtras>) -> ActivityResult {
    let data = extras.map(|extras| {
        Box::new(Intent {
            content_user_hint: -2,
            extras: Some(extras),
            ..Default::default()
        })
    });
    ActivityResult {
        who: None,
        request,
        code: if data.is_some() {
            consent::RESULT_OK
        } else {
            0
        },
        data,
    }
}
