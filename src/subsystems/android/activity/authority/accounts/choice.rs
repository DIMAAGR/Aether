//! `ChooseTypeAndAccountActivity` and `ChooseAccountActivity` of Android 15
//! r1: the user says which of the accounts an app gets. The window of the app
//! asks, and the list comes from the stored accounts, never from the app.
use super::{consent::line, *};
use crate::android::activity::transaction::ActivityResult;

/// The screen that `AccountManager.newChooseAccountIntent` names.
const SCREEN: (&str, &str) = ("android", "android.accounts.ChooseTypeAndAccountActivity");
/// A longer list would not fit in one request to the window.
const MAX_CHOICES: usize = 64;

/// Type and name.
pub(in super::super) type Key = (String, String);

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
#[derive(Debug, Default, PartialEq)]
struct Accepts {
    accounts: Option<Vec<Key>>,
    types: Option<Vec<String>>,
    selected: Option<Key>,
}

fn account(value: &[u8]) -> io::Result<Key> {
    let mut value = Reader::new(value);
    if value.string()? != "android.accounts.Account" {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let name = value.string()?;
    Ok((value.string()?, name))
}

impl Accepts {
    fn read(intent: &Intent) -> io::Result<Self> {
        let mut accepts = Self::default();
        let entries = match &intent.extras {
            Some(extras) => extras.whole_entries()?,
            None => Vec::new(),
        };
        for (key, value) in entries {
            match (key.as_str(), value) {
                ("allowableAccounts", Extra::Parcelables(list)) => {
                    let list = list.into_iter().map(account);
                    accepts.accounts = Some(list.collect::<io::Result<_>>()?);
                }
                ("allowableAccountTypes", Extra::Strings(types)) => accepts.types = Some(types),
                ("selectedAccount", Extra::Parcelable(value)) => {
                    accepts.selected = Some(account(value)?);
                }
                // A filter that is not understood would show too much.
                ("allowableAccounts" | "allowableAccountTypes", _) => {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                _ => {}
            }
        }
        Ok(accepts)
    }
}

pub(in super::super) fn is_screen(intent: &Intent) -> bool {
    (intent.component.as_ref())
        .is_some_and(|(package, class)| (package.as_str(), class.as_str()) == SCREEN)
}

pub(in super::super) fn label((account_type, name): &Key) -> String {
    format!("{} ({})", line(name), line(account_type))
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
    /// The accounts that the screen shows, the one already selected first.
    pub(in super::super) fn account_choices(&mut self, intent: &Intent) -> io::Result<Vec<Key>> {
        self.find_authenticators(GET_ACCOUNT_BY_FEATURES);
        let accepts = Accepts::read(intent)?;
        let package = self.start.bind.package_name.clone();
        let facades = (self.facades.as_mut()).ok_or(io::ErrorKind::NotConnected)?;
        let known: Vec<_> = (facades.account_types().iter())
            .map(|known| (known.authenticator.account_type.clone(), known.managed))
            .filter(|(name, _)| {
                accepts
                    .types
                    .as_ref()
                    .is_none_or(|types| types.contains(name))
            })
            .collect();
        let mut choices = Vec::new();
        for (account_type, managed) in known {
            let shown = facades.accounts_shown(&account_type, &package, managed, true)?;
            choices.extend(
                shown
                    .into_iter()
                    .map(|(name, _)| (account_type.clone(), name)),
            );
        }
        choices.retain(|key| {
            accepts
                .accounts
                .as_ref()
                .is_none_or(|all| all.contains(key))
        });
        choices.sort_by_key(|key| accepts.selected.as_ref() != Some(key));
        choices.truncate(MAX_CHOICES);
        Ok(choices)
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
    let data = key.and_then(|key| chosen(key).ok()).map(|extras| {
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
