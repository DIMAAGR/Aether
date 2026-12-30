use crate::core::constants::android::parcel::ACCOUNT_CLASS;
use super::*;

/// A Bundle with `KEY_ACCOUNTS`.
fn account_list(account_type: &str, names: &[(String, i32)]) -> PrivateExtras {
    use crate::core::constants::android::parcel::VAL_PARCELABLEARRAY;
    let mut list = Writer::default();
    list.i32(names.len() as i32);
    for (name, _) in names {
        list.string(ACCOUNT_CLASS);
        list.string(name).string(account_type).i32(-1);
    }
    let mut w = Writer::default();
    w.i32(1).string("accounts").i32(VAL_PARCELABLEARRAY);
    w.i32(list.bytes.len() as i32).bytes.extend(list.bytes);
    PrivateExtras::of(w.bytes)
}

/// The answer to a search that is over.
pub(super) fn search_outcome(ask: &Ask, found: &[(String, i32)]) -> Outcome {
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

impl<A: App> ActivityAuthority<'_, A> {
    /// The installed authenticators, for the calls that need them.
    pub(in super::super) fn find_authenticators(&mut self, code: u32) {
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

    pub(super) fn authenticator(&self, account_type: &str) -> Option<Registered> {
        (self.facades.as_ref()?.account_types().iter())
            .find(|known| known.authenticator.account_type == account_type)
            .cloned()
    }

    /// `IAccountManager`, for the calls that end with a response.
    pub(in super::super) fn account_call(&mut self, call: &Call<'_>) -> Parcel {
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
    pub(in super::super) fn account_for_other(
        &mut self,
        uid: u32,
        session: u32,
        id: u32,
        ask: Ask,
    ) {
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
    pub(super) fn tell_account_news(&mut self) {
        use crate::core::constants::android::intent::REGISTERED_ONLY;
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
}
