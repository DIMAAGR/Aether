//! A new account from the list where the user chooses one. The authenticator
//! is asked as by `addAccount`, its screen opens over the Activity that waits,
//! and the account goes to it as if it had been in the list.
use super::{
    choice::{Hears, Key, Offer},
    *,
};
use crate::core::constants::android::parcel::INTENT_CLASS;

const MAX_ADDING: usize = 8;

pub(super) struct Adding {
    id: u64,
    token: Token,
    /// What the Activity that asked called its request.
    request: Option<i32>,
    back: Vec<Offer>,
    account_type: String,
    /// What the app could get before. Some authenticators only say that they
    /// are done, and the new account is the one that was not there.
    /// None means the list could not be read. Only a successful snapshot,
    /// including an empty one, can prove that a name was absent.
    before: Option<Vec<String>>,
    screen: Screen,
}

enum Screen {
    None,
    /// In the session of another app, which tells its end.
    There,
    /// Until another Activity can open.
    Waits(Box<LaunchActivity>),
    Open(u64),
}

enum End {
    Made(Key),
    Canceled,
    Failed,
}

/// The screen that an authenticator answers with, if it needs one.
pub(super) fn screen_in(result: &PrivateExtras) -> Option<io::Result<Intent>> {
    let entries = match result.whole_entries() {
        Ok(entries) => entries,
        Err(error) => return Some(Err(error)),
    };
    let (_, value) = entries.iter().find(|(key, _)| key == KEY_INTENT)?;
    let Extra::Parcelable(value) = value else {
        return Some(Err(io::ErrorKind::InvalidData.into()));
    };
    let objects = result.objects_in(value);
    let mut body = Reader::with_objects(value, &objects);
    Some(body.string().and_then(|class| match class.as_str() {
        INTENT_CLASS => Intent::read_activity(&mut body),
        _ => Err(io::ErrorKind::InvalidData.into()),
    }))
}

impl<A: App> ActivityAuthority<'_, A> {
    fn names_of(&mut self, account_type: &str, managed: bool) -> Option<Vec<String>> {
        let package = &self.start.bind.package_name;
        let shown = self
            .facades
            .as_mut()?
            .accounts_shown(account_type, package, managed, true)
            .ok()?;
        Some(shown.into_iter().map(|(name, _)| name).collect())
    }

    /// The user wants a new account. `back` is the list that it was chosen
    /// from, which returns if the user leaves the screen of the authenticator.
    pub(in super::super) fn add_chosen(
        &mut self,
        token: Token,
        ask: Ask,
        request: Option<i32>,
        back: Vec<Offer>,
    ) {
        self.find_authenticators(ADD_ACCOUNT);
        let known = self.authenticator(&ask.account_type);
        let Some(known) = known.filter(|_| self.accounts.adding.len() < MAX_ADDING) else {
            self.adding_failed(token, request);
            return;
        };
        self.accounts.issued += 1;
        let id = self.accounts.issued;
        let before = self.names_of(&ask.account_type, known.managed);
        self.accounts.adding.push(Adding {
            id,
            token,
            request,
            back,
            account_type: ask.account_type.clone(),
            before,
            screen: Screen::None,
        });
        let asker = Asker::Adding { id };
        let package = self.start.bind.package_name.clone();
        if known.authenticator.package == package {
            self.open_account_session(known, ask, asker, true, &package);
        } else {
            self.ask_other_authenticator(&known.authenticator.package, ask, asker);
        }
    }

    fn adding(&mut self, id: u64) -> Option<&mut Adding> {
        self.accounts
            .adding
            .iter_mut()
            .find(|adding| adding.id == id)
    }

    /// What the authenticator says first, which should be a screen. From then
    /// on only the result of the screen counts.
    pub(in super::super) fn adding_told(&mut self, id: u64, outcome: &Outcome) {
        self.adding_reply(id, outcome, screen_in);
    }

    /// A continuing local session already decoded the screen for its record.
    /// Other replies decode only after checking that the addition still waits.
    pub(super) fn adding_reply(
        &mut self,
        id: u64,
        outcome: &Outcome,
        screen_for: impl FnOnce(&PrivateExtras) -> Option<io::Result<Intent>>,
    ) {
        if !matches!(self.adding(id), Some(adding) if matches!(adding.screen, Screen::None)) {
            return;
        }
        let screen = match outcome {
            Outcome::Result(result) => screen_for(result),
            Outcome::Error(consent::CANCELED, _) => return self.added(id, End::Canceled),
            _ => None,
        };
        let Some(screen) = screen else {
            // Android 15 r1 says so of an account made without a screen too.
            return self.added(id, End::Failed);
        };
        let opened = (screen.map_err(malformed)).and_then(|mut intent| {
            // The result has to come back, and a new task gives none.
            intent.flags &= !super::super::handoff::NEW_TASK;
            let package = intent.component.as_ref().map(|(package, _)| package);
            if package != Some(&self.start.bind.package_name) {
                if let Some(adding) = self.adding(id) {
                    adding.screen = Screen::There;
                }
                return self.open_for_adding(intent, id);
            }
            self.keep_extras(&mut intent)?;
            let launch = self.own_screen_launch(intent)?;
            if let Some(adding) = self.adding(id) {
                adding.screen = Screen::Waits(launch);
            }
            self.show_adding();
            Ok(0)
        });
        let reason = match opened {
            Ok(0) => return,
            Ok(code) => format!("start={code}"),
            Err(Refusal::Exception(_, reason)) => reason,
        };
        eprintln!("accounts: screen of the authenticator: {reason}");
        self.added(id, End::Failed);
    }

    /// The screen of the authenticator is gone, with `RESULT_OK` or not.
    pub(in super::super) fn adding_left(&mut self, id: u64, done: bool, data: Option<&Intent>) {
        let Some(adding) = self.adding(id).filter(|_| done) else {
            return self.added(id, End::Canceled);
        };
        let account_type = adding.account_type.clone();
        let entries = (data.and_then(|data| data.extras.as_ref()))
            .and_then(|extras| extras.whole_entries().ok())
            .unwrap_or_default();
        // The name that the authenticator gives counts only for its own type.
        let named = text(&entries, ACCOUNT_NAME)
            .filter(|_| text(&entries, ACCOUNT_TYPE) == Some(&account_type));
        let name = if let Some(name) = named {
            Some(name.to_owned())
        } else if let Some(before) = adding.before.take() {
            // This terminal transition consumes the snapshot. The authenticator
            // and visible accounts may have changed while the screen was open.
            let managed = self
                .authenticator(&account_type)
                .is_some_and(|known| known.managed);
            self.names_of(&account_type, managed)
                .and_then(|now| now.into_iter().find(|name| !before.contains(name)))
        } else {
            None
        };
        let end = name.map_or(End::Canceled, |name| End::Made((account_type, name)));
        self.added(id, end);
    }

    /// Open the screen that waits, and see whether an open one is gone.
    pub(in super::super) fn show_adding(&mut self) {
        let arriving = self.arriving();
        let gone = |adding: &&Adding| match adding.screen {
            Screen::Open(token) => arriving != Some(token) && !self.lives(Token::Node(token)),
            _ => false,
        };
        if let Some(id) = (self.accounts.adding.iter().find(gone)).map(|adding| adding.id) {
            self.added(id, End::Canceled);
        }
        if !self.takes_another() {
            return;
        }
        let waits = |adding: &&mut Adding| matches!(adding.screen, Screen::Waits(_));
        let Some(adding) = self.accounts.adding.iter_mut().find(waits) else {
            return;
        };
        let id = adding.id;
        let Screen::Waits(launch) = std::mem::replace(&mut adding.screen, Screen::There) else {
            return;
        };
        match (self.visit(launch, None), self.arriving(), self.adding(id)) {
            (Ok(0), Some(token), Some(adding)) => adding.screen = Screen::Open(token),
            _ => self.added(id, End::Failed),
        }
    }

    /// An Activity of this app finished. It may be the one that adds.
    pub(in super::super) fn adding_finished(
        &mut self,
        token: u64,
        code: i32,
        data: Option<&Intent>,
    ) {
        let open = |adding: &&Adding| matches!(adding.screen, Screen::Open(at) if at == token);
        if let Some(id) = (self.accounts.adding.iter().find(open)).map(|adding| adding.id) {
            self.adding_left(id, code == consent::RESULT_OK, data);
        }
    }

    fn added(&mut self, id: u64, end: End) {
        let adding = &mut self.accounts.adding;
        let Some(at) = adding.iter().position(|adding| adding.id == id) else {
            return;
        };
        let adding = adding.remove(at);
        self.forget_adding(id);
        let hears = Hears::Activity(adding.request);
        match end {
            End::Made(key) => self.conclude_choice(adding.token, Some(key), hears),
            End::Failed => self.adding_failed(adding.token, adding.request),
            End::Canceled if adding.back.is_empty() => {
                self.conclude_choice(adding.token, None, hears);
            }
            End::Canceled => self.choose_again(adding.token, adding.back, hears),
        }
    }

    fn adding_failed(&mut self, token: Token, request: Option<i32>) {
        eprintln!("accounts: no new account");
        if let Some(request) = request.filter(|_| self.lives(token))
            && let Err(Refusal::Exception(_, reason)) =
                self.deliver_result(token, choice::failure(request))
        {
            eprintln!("accounts: failure not delivered: {reason}");
        }
    }
}
