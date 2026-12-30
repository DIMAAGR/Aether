use crate::core::constants::android::parcel::INTENT_CLASS;
use super::*;

impl Sessions {
    pub(in super::super) fn tell(&self, id: u64, binder: Option<u32>) {
        self.news.borrow_mut().push((id, binder));
    }

    /// Whether an authenticator here answered this app with that screen.
    pub(in super::super) fn offered(&self, asker: u32, screen: &Intent) -> bool {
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
    pub(in super::super) fn passes(&self, node: u64) -> bool {
        self.waits(node) || (self.handed_over.iter()).any(|id| FIRST_ACCOUNT_NODE + id == node)
    }

    /// Whether this is the binder of a session that still waits, or of the
    /// screen where the user allows a token.
    pub(in super::super) fn waits(&self, node: u64) -> bool {
        (self.live.iter().map(|session| session.id))
            .chain(self.consents.iter().map(|consent| consent.id()))
            .any(|id| FIRST_ACCOUNT_NODE + id == node)
    }
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(super) fn open_account_session(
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
    pub(in super::super) fn attend_accounts(&mut self) {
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
    pub(in super::super) fn account_answered(&mut self, call: &Call<'_>) -> bool {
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
        let Some(at) = self
            .accounts
            .live
            .iter()
            .position(|session| session.id == id)
        else {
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
                    .is_ok_and(|class| class == INTENT_CLASS);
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
    pub(in super::super) fn tell_asker(&mut self, asker: Asker, outcome: &Outcome) {
        self.tell(asker, outcome);
        self.release_asker(asker);
    }

    fn release_asker(&mut self, asker: Asker) {
        if let Some(handle) = asker.handle() {
            self.services.release(self.app, handle);
        }
    }

    pub(in super::super) fn tell(&mut self, asker: Asker, outcome: &Outcome) {
        match asker {
            Asker::Own { response, .. } => self.account_response(response, outcome),
            Asker::Other { session, id, .. } => self.answer_other_account(session, id, outcome),
            Asker::Adding { id } => self.adding_told(id, outcome),
        }
    }

    /// `IAccountManagerResponse` of this app.
    pub(in super::super) fn account_response(&mut self, response: u32, outcome: &Outcome) {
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
                let choices = names
                    .iter()
                    .map(of_type)
                    .map(choice::Offer::Account)
                    .collect();
                self.request_choice(choices, choice::Hears::Response(response));
                return;
            }
        };
        if let Err(error) = (self.app).send(response, code, Parcel::new(w.bytes, objects)) {
            eprintln!("accounts: response: {error}");
        }
    }

    /// Who asked is gone, so nobody needs the answer.
    pub(in super::super) fn account_asker_died(&mut self, handle: u32) {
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
