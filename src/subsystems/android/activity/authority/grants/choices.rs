use super::*;

fn failed(what: &str, Refusal::Exception(_, reason): Refusal) {
    eprintln!("activity-authority: {what}: {reason}");
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(in super::super) fn choice_answered(&mut self, index: u16) -> io::Result<()> {
        let request = (self.requests.asking.take()).ok_or(io::ErrorKind::InvalidData)?;
        let About::Account(choices, hears) = request.about else {
            return Err(io::ErrorKind::InvalidData.into());
        };
        let index = usize::from(index);
        let offer = choices.get(index).cloned();
        self.take_offer(request.token, offer, choices, hears);
        Ok(())
    }

    pub(super) fn take_offer(
        &mut self,
        token: Token,
        offer: Option<choice::Offer>,
        back: Vec<choice::Offer>,
        hears: choice::Hears,
    ) {
        let key = match (offer, &hears) {
            (Some(choice::Offer::Add(ask)), choice::Hears::Activity(request)) => {
                return self.add_chosen(token, *ask, *request, back);
            }
            (Some(choice::Offer::Account(key)), _) => Some(key),
            _ => None,
        };
        self.conclude_choice(token, key, hears);
    }

    pub(in super::super) fn conclude_choice(
        &mut self,
        token: Token,
        key: Option<choice::Key>,
        hears: choice::Hears,
    ) {
        let key = match hears {
            choice::Hears::Nobody => None,
            _ => self.account_chosen(key),
        };
        eprintln!("accounts: account chosen={}", key.is_some());
        match hears {
            choice::Hears::Response(response) => self.tell_choice(response, key.as_ref()),
            choice::Hears::Activity(Some(wanted)) if self.lives(token) => {
                let result = choice::result(wanted, key.as_ref());
                if let Err(refusal) = self.deliver_result(token, result) {
                    failed("account not delivered", refusal);
                }
            }
            _ => {}
        }
    }

    /// The process that waited for the user is gone, and its object with it.
    pub(in super::super) fn drop_choices(&mut self, handle: u32) {
        let gone = |request: &Request| matches!(request.about, About::Account(_, choice::Hears::Response(response)) if response == handle);
        self.requests.waiting.retain(|request| !gone(request));
        if let Some(asking) = self.requests.asking.as_mut().filter(|asking| gone(asking))
            && let About::Account(_, hears) = &mut asking.about
        {
            // Its list is still on screen.
            *hears = choice::Hears::Nobody;
        }
    }

    pub(super) fn request_result(
        &self,
        about: About,
        allowed: bool,
    ) -> Result<ActivityResult, Refusal> {
        let (who, code, names) = match about {
            About::Permissions(who, code, names) => (who, code, names),
            About::Token(_, wanted) => {
                return Ok(self.consent_result(wanted.unwrap_or(-1), allowed));
            }
            About::Account(..) => return Ok(choice::result(-1, None)),
        };
        let uid = self.start.uid;
        let states = (names.iter())
            .map(|name| self.start.permissions.check(Some(name), uid, 0, uid))
            .collect::<io::Result<Vec<_>>>()
            .map_err(|_| unanswered("permission outside the admitted profile"))?;
        eprintln!(
            "activity-authority: permission request answered, granted {} of {}",
            (states.iter())
                .filter(|state| **state == PERMISSION_GRANTED)
                .count(),
            states.len()
        );
        Ok(ActivityResult {
            who: Some(who),
            request: code,
            code: RESULT_OK,
            data: Some(Box::new(Intent {
                action: Some(REQUEST_PERMISSIONS.into()),
                content_user_hint: -2,
                extras: Some(PrivateExtras::answers((NAMES, &names), (RESULTS, &states))),
                ..Default::default()
            })),
        })
    }

    pub(super) fn conclude(&mut self, request: Request, allowed: bool) {
        let token = request.token;
        if let About::Account(_, hears) = request.about {
            return self.conclude_choice(token, None, hears);
        }
        let mut allowed = allowed;
        if let About::Token(id, wanted) = request.about {
            // The app hears of it even if the Activity left.
            allowed = self.end_consent(id, allowed);
            if wanted.is_none() {
                return;
            }
        }
        if !self.lives(token) {
            return; // It left without waiting for the answer.
        }
        if let Err(refusal) = self
            .request_result(request.about, allowed)
            .and_then(|result| self.deliver_result(token, result))
        {
            failed("permission result not delivered", refusal);
        }
    }

    /// Put the next prompt on screen, once the Activity that asked is there.
    /// Returns when to look again without another event.
    pub(in super::super) fn advance_requests(&mut self) -> Option<Instant> {
        if self.requests.waiting.is_empty() || self.requests.asking.is_some() {
            return None;
        }
        if !self.active() || self.drain.as_ref().is_some_and(|d| d.deadline.is_some()) {
            self.requests.waiting.clear();
            return None;
        }
        while let Some(at) =
            (self.requests.waiting.iter()).position(|request| !self.lives(request.token))
        {
            if let Some(request) = self.requests.waiting.remove(at) {
                self.conclude(request, false);
            }
        }
        while self.state == State::Resumed {
            let top = self.token();
            let at = (self.requests.waiting.iter()).position(|request| request.token == top)?;
            if !self.window_presented {
                let limit = self.requests.waiting[at].since + PATIENCE;
                if Instant::now() < limit {
                    return Some(limit);
                }
            } else if let Some(actions) = &mut self.start.actions {
                if actions.pending().is_some() {
                    return None; // Another panel is up. Its answer is an event.
                }
                let request = &self.requests.waiting[at];
                let user = &self.start.user_choices;
                let shown = if let About::Account(choices, _) = &request.about {
                    let labels: Vec<_> = choices.iter().map(choice::label).collect();
                    actions.choose_account(&user.name, &labels)
                } else {
                    let prompt = request.prompts.front()?;
                    let (kept, delivered) = match request.about {
                        About::Token(..) => (Kept::ForAccount, true),
                        _ if user.store.is_some() => (Kept::InSettings, prompt.delivered()),
                        _ => (Kept::WhileOpen, prompt.delivered()),
                    };
                    actions.ask_permission(kept, &user.name, &prompt.purpose, delivered)
                };
                match shown {
                    Ok(true) => {
                        self.requests.asking = self.requests.waiting.remove(at);
                        return None;
                    }
                    Ok(false) => eprintln!("activity-authority: the window refused the prompt"),
                    Err(error) => eprintln!("activity-authority: permission prompt: {error}"),
                }
            }
            // Nobody was asked, so nothing is recorded.
            let request = self.requests.waiting.remove(at)?;
            self.conclude(request, false);
        }
        None
    }

    /// The user answered the prompt on screen, or it went away.
    pub(in super::super) fn permission_answered(&mut self, allow: Option<bool>) -> io::Result<()> {
        let mut request = (self.requests.asking.take()).ok_or(io::ErrorKind::InvalidData)?;
        let prompt = (request.prompts.pop_front()).ok_or(io::ErrorKind::InvalidData)?;
        match allow {
            _ if matches!(request.about, About::Token(..)) => {
                self.conclude(request, allow == Some(true));
                return Ok(());
            }
            Some(allow) => {
                let decision = (self.start.permissions).answer(self.start.uid, &prompt, allow);
                self.record(&prompt.permissions, decision);
            }
            None => request.prompts.clear(),
        }
        if request.prompts.is_empty() {
            self.conclude(request, false);
        } else if self.lives(request.token) {
            self.requests.waiting.push_front(request);
        }
        Ok(())
    }

    /// An answer that cannot be saved still holds in this session.
    pub(super) fn record(&self, names: &[String], decision: Decision) {
        if let (false, Some(store)) = (names.is_empty(), &self.start.user_choices.store) {
            let names: Vec<_> = names.iter().map(String::as_str).collect();
            if let Err(error) = (store.save)(&names, decision) {
                eprintln!("activity-authority: permission choice not saved: {error}");
            }
        }
    }

    /// What the user allowed in Aether Settings since the session opened.
    pub(super) fn refresh_choices(&mut self) {
        let Some(store) = &self.start.user_choices.store else {
            return;
        };
        let uid = self.start.uid;
        let applied = (store.load)().and_then(|choices| {
            self.start.permissions.apply(uid, &choices)?;
            Ok(choices.get(ALL_FILES) == Some(Decision::Allow))
        });
        if matches!(applied, Ok(true)) && self.start.permissions.may_open_all_files(uid) {
            self.open_all_files();
        }
        if let Err(error) = applied {
            eprintln!("activity-authority: permission choices kept as they were: {error}");
            self.start.user_choices.store = None;
        }
    }

    /// r1 gives the access to a running app, and ends it to take it away.
    fn open_all_files(&mut self) {
        let Some(open) = &mut self.start.open_storage else {
            return;
        };
        match open() {
            Ok(()) => {
                self.start.permissions.open_all_files(self.start.uid);
                if let Some(facades) = &mut self.facades {
                    facades.allow_all_files();
                }
            }
            Err(error) => {
                eprintln!("activity-authority: all files wait for the next launch: {error}");
                self.start.open_storage = None;
            }
        }
    }

    pub(in super::super) fn refresh_all_files(&mut self) {
        if self.start.permissions.may_open_all_files(self.start.uid) {
            self.refresh_choices();
        }
    }

    /// Whether the app may install others, with every choice an app op reads
    /// up to date. One reading of the record answers for both, unless opening
    /// the storage ran in between: that leaves the authority.
    pub(in super::super) fn app_op_choices(&mut self) -> bool {
        let uid = self.start.uid;
        if self.start.permissions.install_packages(uid).is_none() {
            self.refresh_all_files();
            return false;
        }
        let waits = |start: &Start| {
            start.open_storage.is_some() && start.permissions.may_open_all_files(uid)
        };
        let waited = waits(&self.start);
        let allowed = self.install_packages_allowed();
        if waited && !waits(&self.start) {
            return self.install_packages_allowed();
        }
        allowed
    }

    /// The user is back from Aether Settings. r1 stopped the Activity
    /// meanwhile: it hears `onResume` again, after the result it waits for.
    pub(in super::super) fn settings_left(&mut self) -> io::Result<()> {
        let (token, wanted) = self.away.take().ok_or(io::ErrorKind::InvalidData)?;
        self.refresh_choices();
        self.source_answered();
        if !self.accepts_host_result(token) {
            return Ok(());
        }
        let told = match wanted {
            // The settings of r1 end without a result.
            Some(request) => self.deliver(token, request, 0, None),
            None if self.state == State::Resumed && self.token() == token => {
                self.schedule(&[Item::NoResults { token }])
            }
            None => Ok(()),
        };
        told.map_err(|_| io::Error::other("return from the settings"))
    }

    /// Read the record again only for an answer it could change.
    pub(in super::super) fn refresh_for(&mut self, permission: &str) {
        if self.start.permissions.undecided(self.start.uid, permission) {
            self.refresh_choices();
        }
    }

    pub(in super::super) fn notifications_allowed(&mut self) -> bool {
        self.refresh_for(POST_NOTIFICATIONS);
        let uid = self.start.uid;
        self.start.holds(POST_NOTIFICATIONS, uid)
    }

    pub(in super::super) fn exact_alarms_allowed(&mut self) -> bool {
        let uid = self.start.uid;
        match self.start.permissions.exact_alarms(uid) {
            Some(false) => {
                self.refresh_choices();
                self.start.permissions.exact_alarms(uid) == Some(true)
            }
            current => current == Some(true),
        }
    }

    /// These choices can be revoked while the application runs. A positive
    /// answer still needs a refresh when backed by Settings. Without a store,
    /// nothing can change the local answer between the two reads.
    fn revocable(&mut self, read: impl Fn(&Permissions, u32) -> Option<bool>) -> bool {
        let uid = self.start.uid;
        let Some(current) = read(&self.start.permissions, uid) else {
            return false;
        };
        if self.start.user_choices.store.is_none() {
            return current;
        }
        self.refresh_choices();
        read(&self.start.permissions, uid) == Some(true)
    }

    pub(in super::super) fn install_packages_allowed(&mut self) -> bool {
        self.revocable(Permissions::install_packages)
    }

    pub(in super::super) fn installs_offered(&mut self) -> bool {
        self.revocable(Permissions::may_offer_installs)
    }

    pub(in super::super) fn battery_optimization_allowed(&mut self) -> bool {
        self.revocable(Permissions::battery_optimization)
    }
}
