//! Revalidate the index under the exclusive lock before applying a staged change.
use crate::core::constants::android::storage as storage_paths;
use super::*;

fn stamp(dir: &Path) -> io::Result<Option<Stamp>> {
    match fs::metadata(dir.join(storage_paths::ACCOUNTS_INDEX)) {
        Ok(known) => Ok(Some((
            known.ino(),
            known.mtime(),
            known.mtime_nsec(),
            known.size(),
        ))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// What a change broadcast is about. User data, tokens and the time of the
/// last confirmation change in silence.
fn told(old: &Records, new: &Records) -> Vec<AccountRecord> {
    let same = |a: &AccountRecord, b: &AccountRecord| {
        a.password == b.password && a.visibility == b.visibility
    };
    let gone = (old.iter()).filter(|(key, was)| new.get(key).is_none_or(|now| !same(was, now)));
    let came = (new.iter()).filter(|(key, now)| old.get(key).is_none_or(|was| !same(was, now)));
    gone.chain(came)
        .map(|(_, record)| record.notice())
        .collect()
}

impl Vault {
    pub(in super::super) fn at(dir: PathBuf) -> Self {
        Self {
            dir: Some(dir),
            ..Default::default()
        }
    }

    fn directory(&mut self) -> io::Result<PathBuf> {
        if self.dir.is_none() {
            self.dir = std::env::home_dir()
                .filter(|p| p.is_absolute())
                .map(|h| accounts_dir(&h));
        }
        self.dir.clone().ok_or(io::ErrorKind::NotFound.into())
    }

    /// The caller has the lock, or there is nothing to lock.
    fn refresh(&mut self, dir: &Path) -> io::Result<()> {
        let now = stamp(dir)?;
        if now != self.seen {
            // Keep the stamp paired with the cached records until load succeeds.
            // Otherwise a later missing index can look like a hit after an error.
            let records = match now {
                Some(_) => load(dir)?,
                None => Records::new(),
            };
            self.replace(records);
            self.seen = now;
        }
        Ok(())
    }

    fn replace(&mut self, records: Records) {
        if self.loaded {
            self.news.extend(told(&self.records, &records));
        }
        self.records = records;
    }

    /// Tell of this account although nothing that shows changed.
    pub(in super::super) fn touch(&mut self, key: &(String, String)) {
        if let Some(record) = self.records.get(key) {
            self.news.push(record.notice());
        }
    }

    pub(in super::super) fn take_news(&mut self) -> Vec<AccountRecord> {
        std::mem::take(&mut self.news)
    }

    /// The accounts as they are now. Without any, nothing is opened.
    pub(in super::super) fn read(&mut self) -> io::Result<&Records> {
        let dir = self.directory()?;
        self.read_in(&dir)
    }

    // Share only the path within a change. The stamp and both lock
    // boundaries still matter when another writer replaces the index.
    fn read_in(&mut self, dir: &Path) -> io::Result<&Records> {
        if stamp(dir)? != self.seen {
            if dir.is_dir() {
                let lock = lock(dir)?;
                lock.lock_shared()?;
                self.refresh(dir)?;
            } else {
                self.seen = None;
                self.replace(Records::new());
            }
        }
        self.loaded = true;
        Ok(&self.records)
    }

    /// Change the accounts, all of it or nothing. `edit` may run twice, first
    /// on no accounts at all.
    pub(in super::super) fn change<T, E: From<io::Error>>(
        &mut self,
        mut edit: impl FnMut(&mut Records) -> Result<T, E>,
    ) -> Result<T, E> {
        let dir = self.directory()?;
        if self.read_in(&dir)?.is_empty() {
            // One that changes nothing leaves no directory behind.
            let mut empty = Records::new();
            let answer = edit(&mut empty)?;
            if empty.is_empty() {
                return Ok(answer);
            }
        }
        ensure_private_dir(&dir)?;
        let lock = lock(&dir)?;
        lock.lock()?;
        self.refresh(&dir)?;
        let mut changed = self.records.clone();
        let answer = edit(&mut changed)?;
        if changed.len() > MAX_ACCOUNTS {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "too many accounts").into());
        }
        if changed != self.records {
            save_all(&dir, &changed)?;
            self.seen = stamp(&dir)?;
            self.replace(changed);
        }
        Ok(answer)
    }
}

/// Lists all stored accounts (public metadata only; never exposes secrets).
pub fn list_public(home: &Path) -> io::Result<Vec<AccountSummary>> {
    Ok(load_index(&accounts_dir(home))?
        .into_values()
        .map(|r| AccountSummary {
            account_type: r.account_type,
            name: r.name,
            owner_package: r.owner_package,
        })
        .collect())
}

/// Removes one account and re-seals remaining encrypted secrets.
pub fn remove_account(home: &Path, account_type: &str, name: &str) -> io::Result<bool> {
    let key = (account_type.to_owned(), name.to_owned());
    Vault::at(accounts_dir(home)).change(|records| Ok(records.remove(&key).is_some()))
}

pub fn list_token_grants(home: &Path) -> io::Result<Vec<TokenGrant>> {
    let records = load_index(&accounts_dir(home))?.into_values();
    Ok(records
        .flat_map(|record| {
            let (account_type, name) = (record.account_type, record.name);
            (record.token_grants.into_iter()).map(move |(package, token_type)| TokenGrant {
                account_type: account_type.clone(),
                name: name.clone(),
                package,
                token_type,
            })
        })
        .collect())
}

/// Takes back every token of the account that the user let `package` have.
/// How many there were.
pub fn revoke_tokens(
    home: &Path,
    account_type: &str,
    name: &str,
    package: &str,
) -> io::Result<usize> {
    let key = (account_type.to_owned(), name.to_owned());
    Vault::at(accounts_dir(home)).change(|records| {
        Ok(records.get_mut(&key).map_or(0, |record| {
            let before = record.token_grants.len();
            record.token_grants.retain(|(granted, _)| granted != package);
            before - record.token_grants.len()
        }))
    })
}

/// The user lets `package` see the account, or hides it again, as the settings
/// of Android do. `None` when there is no such account. What its authenticator
/// decided for good is not for the user to change.
pub fn set_shown(
    home: &Path,
    account_type: &str,
    name: &str,
    package: &str,
    shown: bool,
) -> io::Result<Option<()>> {
    let key = (account_type.to_owned(), name.to_owned());
    let refused = |reason: &str| Err(io::Error::new(io::ErrorKind::PermissionDenied, reason));
    if !package.contains('.') || !valid_id(package) || package.contains(['=', ',', ':']) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid package"));
    }
    Vault::at(accounts_dir(home)).change(|records| {
        let Some(record) = records.get_mut(&key) else {
            return Ok(None);
        };
        if record.owner_package == package {
            return refused("the authenticator always sees its accounts");
        }
        let now = super::super::resolved(Some(record), package);
        if super::super::is_visible(now) == shown {
            return Ok(Some(()));
        }
        if matches!(now, super::super::VISIBILITY_VISIBLE | super::super::VISIBILITY_NOT_VISIBLE) {
            return refused("the authenticator decided this for good");
        }
        if record.visibility.len() >= MAX_ENTRIES && !record.visibility.contains_key(package) {
            return refused("too many apps for one account");
        }
        let value = match shown {
            true => super::super::VISIBILITY_USER_MANAGED_VISIBLE,
            false => super::super::VISIBILITY_USER_MANAGED_NOT_VISIBLE,
        };
        record.visibility.insert(package.to_owned(), value);
        Ok(Some(()))
    })
}

/// Removes all accounts owned by an uninstalled authenticator package, and
/// what the user or the owner of an account let the package have. How many
/// accounts there were.
pub fn remove_by_owner(home: &Path, owner_package: &str) -> io::Result<usize> {
    Vault::at(accounts_dir(home)).change(|records| {
        let before = records.len();
        records.retain(|_, rec| rec.owner_package != owner_package);
        for record in records.values_mut() {
            record.token_grants.retain(|(package, _)| package != owner_package);
            record.visibility.remove(owner_package);
        }
        Ok(before - records.len())
    })
}
