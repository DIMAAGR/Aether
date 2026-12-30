//! The authority uses these operations after verifying the calling process.
use super::*;

impl<A: App> Facades<'_, A> {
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
            note(format_args!("accounts: {error}"));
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
                note(format_args!("accounts: {error}"));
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
            note(format_args!("accounts: {error}"));
        }
    }

    pub(crate) fn remove_account(&mut self, key: &(String, String)) -> io::Result<bool> {
        self.accounts.remove(key)
    }
}
