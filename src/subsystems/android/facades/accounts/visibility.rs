//! Visibility and token decisions depend on the current authenticator set.
use super::*;

/// `resolveAccountVisibility` for an app that is not the authenticator. Those
/// that Android sees as holding a legacy permission are not told apart here,
/// and are the ones that see less.
pub(super) fn resolved(record: Option<&AccountRecord>, package: &str) -> i32 {
    let named = |name: &str| {
        record
            .and_then(|record| record.visibility.get(name).copied())
            .filter(|visibility| *visibility != VISIBILITY_UNDEFINED)
    };
    named(package)
        .or_else(|| named(LEGACY_NOT_VISIBLE))
        .unwrap_or(VISIBILITY_USER_MANAGED_NOT_VISIBLE)
}

pub(super) fn is_visible(visibility: i32) -> bool {
    matches!(
        visibility,
        VISIBILITY_VISIBLE | VISIBILITY_USER_MANAGED_VISIBLE
    )
}

pub(in super::super) fn known(code: u32) -> bool {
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

impl<'a> Types<'a> {
    pub(super) fn of(self, account_type: &str) -> Option<&'a Registered> {
        (self.0.iter()).find(|known| known.authenticator.account_type == account_type)
    }

    pub(super) fn managed(self, account_type: &str) -> bool {
        self.of(account_type).is_some_and(|known| known.managed)
    }
}

impl Accounts {
    /// Whether this call needs to know which authenticators are installed.
    /// Without accounts there is nothing to filter.
    pub(in super::super) fn asks_types(&mut self, code: u32) -> bool {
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

    pub(in super::super) fn token(
        &mut self,
        key: &(String, String),
        kind: &str,
    ) -> io::Result<Option<String>> {
        let record = self.read()?.get(key);
        Ok(record.and_then(|record| record.auth_tokens.get(kind).cloned()))
    }

    pub(in super::super) fn save_token(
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
    pub(in super::super) fn confirmed(
        &mut self,
        key: &(String, String),
        now_ms: i64,
    ) -> io::Result<bool> {
        self.change(|records| {
            let record = records.get_mut(key);
            Ok(record
                .map(|record| record.authenticated_ms = now_ms)
                .is_some())
        })
    }

    pub(in super::super) fn authenticated(
        &mut self,
        key: &(String, String),
    ) -> io::Result<Option<i64>> {
        Ok(self.read()?.get(key).map(|record| record.authenticated_ms))
    }

    pub(in super::super) fn remove(&mut self, key: &(String, String)) -> io::Result<bool> {
        self.change(|records| Ok(records.remove(key).is_some()))
    }
}
