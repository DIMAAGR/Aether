//! `Activity.requestPermissions` in a live session: the host window asks the
//! user, the answer is recorded for the next sessions and the Activity that
//! asked receives the result. Also the calls of `IPermissionManager` an app
//! makes about itself. The rules are those of `permissions::requests`.
use super::{accounts::choice, *};
use crate::android::{
    activity::transaction::ActivityResult,
    binder::bundle::PrivateExtras,
    intent::Intent,
    permissions::{
        PERMISSION_DENIED, PERMISSION_GRANTED,
        decisions::{Decision, Decisions},
        requests::{ALL_FILES, Prompt},
    },
};
use crate::platforms::window_actions::Kept;
use std::collections::VecDeque;

pub(super) const REQUEST_PERMISSIONS: &str = "android.content.pm.action.REQUEST_PERMISSIONS";
pub(super) const NAMES: &str = "android.content.pm.extra.REQUEST_PERMISSIONS_NAMES";
const RESULTS: &str = "android.content.pm.extra.REQUEST_PERMISSIONS_RESULTS";
const POST_NOTIFICATIONS: &str = "android.permission.POST_NOTIFICATIONS";
const RESULT_OK: i32 = -1;
// IPermissionManager.aidl, android-15.0.0_r1.
const GET_PERMISSION_INFO: u32 = 3;
const SHOULD_SHOW_RATIONALE: u32 = 18;
const CHECK_PERMISSION: u32 = 30;
/// `PackageManager.GET_META_DATA`.
const GET_META_DATA: i32 = 0x80;
/// `VirtualDeviceManager.PERSISTENT_DEVICE_ID_DEFAULT`.
const DEFAULT_DEVICE: &str = "default:0";
/// r1 keeps one request per Activity.
const MAX_REQUESTS: usize = 8;
/// An Activity that never draws still gets its answer.
const PATIENCE: Duration = Duration::from_secs(5);

type Load = Box<dyn Fn() -> io::Result<Decisions> + Send>;
type Save = Box<dyn Fn(&[&str], Decision) -> io::Result<()> + Send>;

/// The recorded choices of an installed app. A disposable session has none.
pub(crate) struct ChoiceStore {
    pub(crate) load: Load,
    pub(crate) save: Save,
}

#[derive(Default)]
pub(crate) struct UserChoices {
    /// The name of the app, as its launcher shows it.
    pub(crate) name: String,
    pub(crate) store: Option<ChoiceStore>,
}

/// Opens the whole shared storage to the process of the app.
pub(crate) type OpenStorage = Option<Box<dyn FnMut() -> io::Result<()> + Send>>;

/// What the user is asked about.
enum About {
    /// `Activity.requestPermissions`: `resultWho`, the request code and the
    /// names.
    Permissions(String, i32, Vec<String>),
    /// The token that waits under this number, and the request code of an
    /// Activity that wants the result of the screen.
    Token(u64, Option<i32>),
    /// One of these accounts.
    Account(Vec<choice::Offer>, choice::Hears),
}

struct Request {
    token: Token,
    about: About,
    prompts: VecDeque<Prompt>,
    since: Instant,
}

#[derive(Default)]
pub(super) struct Requests {
    waiting: VecDeque<Request>,
    /// The request whose first prompt is on screen.
    asking: Option<Request>,
}

#[cfg(test)]
impl Requests {
    /// As if every request had waited for its Activity long enough.
    #[cfg(feature = "keystore")]
    pub(super) fn expire(&mut self) {
        for request in &mut self.waiting {
            request.since -= PATIENCE;
        }
    }
}

pub(crate) fn known(code: u32) -> bool {
    matches!(
        code,
        GET_PERMISSION_INFO | SHOULD_SHOW_RATIONALE | CHECK_PERMISSION
    )
}

fn failed(what: &str, Refusal::Exception(_, reason): Refusal) {
    eprintln!("activity-authority: {what}: {reason}");
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(super) fn request_permissions(
        &mut self,
        code: i32,
        who: String,
        names: Vec<String>,
    ) -> Result<i32, Refusal> {
        self.refresh_choices();
        let (prompts, extended) = self.start.permissions.plan(self.start.uid, &names);
        self.record(&extended, Decision::Allow);
        let request = Request {
            token: self.token(),
            about: About::Permissions(who, code, names),
            prompts: prompts.into(),
            since: Instant::now(),
        };
        if request.prompts.is_empty()
            || self.start.actions.is_none()
            || self.requests.waiting.len() == MAX_REQUESTS
        {
            // Answered at once with the current state, as the r1
            // PermissionController does when there is nothing to ask. The
            // Activity on top does not change, not even in a transition.
            let token = request.token;
            let result = self.request_result(request.about, false)?;
            self.schedule(&[Item::Result { token, result }])?;
        } else {
            self.requests.waiting.push_back(request);
        }
        Ok(0)
    }

    /// The app opened the screen where the user allows a token.
    pub(super) fn request_consent(&mut self, id: u64, wanted: Option<i32>) -> Result<i32, Refusal> {
        let request = Request {
            token: self.token(),
            about: About::Token(id, wanted),
            prompts: (self.consent_purpose(id))
                .map(|purpose| Prompt {
                    purpose,
                    permissions: Vec::new(),
                })
                .into_iter()
                .collect(),
            since: Instant::now(),
        };
        if request.prompts.is_empty()
            || self.start.actions.is_none()
            || self.requests.waiting.len() == MAX_REQUESTS
        {
            self.conclude(request, false);
        } else {
            self.requests.waiting.push_back(request);
        }
        Ok(0)
    }

    /// Which account the app gets. Without a window nobody can say.
    pub(super) fn request_choice(&mut self, mut choices: Vec<choice::Offer>, hears: choice::Hears) {
        // With nothing to choose from, Android goes on to the new account.
        if matches!(choices[..], [choice::Offer::Add(_)]) {
            return self.take_offer(self.token(), choices.pop(), Vec::new(), hears);
        }
        self.choose_again(self.token(), choices, hears);
    }

    pub(super) fn choose_again(
        &mut self,
        token: Token,
        choices: Vec<choice::Offer>,
        hears: choice::Hears,
    ) {
        let request = Request {
            token,
            prompts: VecDeque::new(),
            since: Instant::now(),
            about: About::Account(choices, hears),
        };
        if matches!(&request.about, About::Account(choices, _) if choices.is_empty())
            || self.start.actions.is_none()
            || self.requests.waiting.len() == MAX_REQUESTS
        {
            self.conclude(request, false);
        } else {
            self.requests.waiting.push_back(request);
        }
    }

    /// The user answered the list on screen. `u16::MAX` is nobody.
    pub(super) fn choice_answered(&mut self, index: u16) -> io::Result<()> {
        let request = (self.requests.asking.take()).ok_or(io::ErrorKind::InvalidData)?;
        let About::Account(choices, hears) = request.about else {
            return Err(io::ErrorKind::InvalidData.into());
        };
        let index = usize::from(index);
        let offer = choices.get(index).cloned();
        self.take_offer(request.token, offer, choices, hears);
        Ok(())
    }

    fn take_offer(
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

    pub(super) fn conclude_choice(&mut self, token: Token, key: Option<choice::Key>, hears: choice::Hears) {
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
    pub(super) fn drop_choices(&mut self, handle: u32) {
        let gone = |request: &Request| matches!(request.about, About::Account(_, choice::Hears::Response(response)) if response == handle);
        self.requests.waiting.retain(|request| !gone(request));
        if let Some(asking) = self.requests.asking.as_mut().filter(|asking| gone(asking))
            && let About::Account(_, hears) = &mut asking.about
        {
            // Its list is still on screen.
            *hears = choice::Hears::Nobody;
        }
    }

    fn request_result(&self, about: About, allowed: bool) -> Result<ActivityResult, Refusal> {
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
                extras: Some(PrivateExtras::answers(
                    (NAMES, &names),
                    (RESULTS, &states),
                )),
                ..Default::default()
            })),
        })
    }

    fn conclude(&mut self, request: Request, allowed: bool) {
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
    pub(super) fn advance_requests(&mut self) -> Option<Instant> {
        if self.requests.waiting.is_empty() || self.requests.asking.is_some() {
            return None;
        }
        if !self.active() || self.drain.as_ref().is_some_and(|d| d.deadline.is_some()) {
            self.requests.waiting.clear();
            return None;
        }
        while let Some(at) = (self.requests.waiting.iter())
            .position(|request| !self.lives(request.token))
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
    pub(super) fn permission_answered(&mut self, allow: Option<bool>) -> io::Result<()> {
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
    fn record(&self, names: &[String], decision: Decision) {
        if let (false, Some(store)) = (names.is_empty(), &self.start.user_choices.store) {
            let names: Vec<_> = names.iter().map(String::as_str).collect();
            if let Err(error) = (store.save)(&names, decision) {
                eprintln!("activity-authority: permission choice not saved: {error}");
            }
        }
    }

    /// What the user allowed in Aether Settings since the session opened.
    fn refresh_choices(&mut self) {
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

    pub(super) fn refresh_all_files(&mut self) {
        if self.start.permissions.may_open_all_files(self.start.uid) {
            self.refresh_choices();
        }
    }

    /// The user is back from Aether Settings. r1 stopped the Activity
    /// meanwhile: it hears `onResume` again, after the result it waits for.
    pub(super) fn settings_left(&mut self) -> io::Result<()> {
        let (token, wanted) = self.away.take().ok_or(io::ErrorKind::InvalidData)?;
        self.refresh_choices();
        self.source_answered();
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
    pub(super) fn refresh_for(&mut self, permission: &str) {
        if self.start.permissions.undecided(self.start.uid, permission) {
            self.refresh_choices();
        }
    }

    pub(super) fn notifications_allowed(&mut self) -> bool {
        self.refresh_for(POST_NOTIFICATIONS);
        let uid = self.start.uid;
        (self.start.permissions)
            .check(Some(POST_NOTIFICATIONS), uid, 0, uid)
            .is_ok_and(|state| state == PERMISSION_GRANTED)
    }

    pub(super) fn exact_alarms_allowed(&mut self) -> bool {
        let uid = self.start.uid;
        match self.start.permissions.exact_alarms(uid) {
            Some(false) => {
                self.refresh_choices();
                self.start.permissions.exact_alarms(uid) == Some(true)
            }
            current => current == Some(true),
        }
    }

    // Unlike exact alarms, a declared source can also lose approval while
    // the app is running. Refresh even when the current answer is positive.
    pub(super) fn install_packages_allowed(&mut self) -> bool {
        let uid = self.start.uid;
        if self.start.permissions.install_packages(uid).is_none() {
            return false;
        }
        self.refresh_choices();
        self.start.permissions.install_packages(uid) == Some(true)
    }

    pub(super) fn installs_offered(&mut self) -> bool {
        let uid = self.start.uid;
        if self.start.permissions.may_offer_installs(uid).is_none() {
            return false;
        }
        self.refresh_choices();
        self.start.permissions.may_offer_installs(uid) == Some(true)
    }

    pub(super) fn battery_optimization_allowed(&mut self) -> bool {
        let uid = self.start.uid;
        if self.start.permissions.battery_optimization(uid).is_none() {
            return false;
        }
        self.refresh_choices();
        self.start.permissions.battery_optimization(uid) == Some(true)
    }

    pub(super) fn permission_manager(&mut self, call: &Call<'_>) -> Parcel {
        let mut reply = Writer::default();
        if call.code == GET_PERMISSION_INFO {
            match self.permission_info(call) {
                Ok(Some(info)) => {
                    reply.i32(0).i32(1);
                    info.write_to(&mut reply);
                }
                Ok(None) => {
                    reply.i32(0).i32(0);
                }
                Err(Refusal::Exception(exception, reason)) => {
                    eprintln!(
                        "activity-authority: unanswered permissionmgr code={} exception={exception} reason={reason:?}",
                        call.code
                    );
                    reply.i32(exception).string(&reason).i32(0);
                }
            }
            return Parcel::new(reply.bytes, Vec::new());
        }
        match self.own_permission(call) {
            Ok(answer) => {
                reply.i32(0).i32(answer);
            }
            Err(Refusal::Exception(exception, reason)) => {
                eprintln!(
                    "activity-authority: unanswered permissionmgr code={} exception={exception} reason={reason:?}",
                    call.code
                );
                reply.i32(exception).string(&reason).i32(0);
            }
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    fn permission_info(
        &self,
        call: &Call<'_>,
    ) -> Result<Option<crate::android::package::parcel_info::PermissionInfo>, Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request
            .interface(facades::PERMISSION_MANAGER)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
        let name = request.nullable_string().map_err(malformed)?;
        let package = request.nullable_string().map_err(malformed)?;
        let flags = request.i32().map_err(malformed)?;
        finish(&request)?;
        if !call.objects.is_empty() {
            return Err(unanswered("objects in getPermissionInfo"));
        }
        if package.as_deref() != Some(self.start.bind.package_name.as_str()) {
            return Err(unanswered("permission info for another package"));
        }
        if flags & !GET_META_DATA != 0 {
            return Err(unanswered("unsupported getPermissionInfo flags"));
        }
        let Some(name) = name else {
            return Ok(None);
        };
        let Some(def) = self.start.permissions.definition(&name) else {
            return Ok(None);
        };
        Ok(Some(crate::android::package::parcel_info::PermissionInfo::of(def.clone())))
    }

    fn own_permission(&mut self, call: &Call<'_>) -> Result<i32, Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request
            .interface(facades::PERMISSION_MANAGER)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
        let package = request.nullable_string().map_err(malformed)?;
        let permission = request.nullable_string().map_err(malformed)?;
        let default_device = if call.code == CHECK_PERMISSION {
            let device = request.nullable_string().map_err(malformed)?;
            device.is_none_or(|device| device == DEFAULT_DEVICE)
        } else {
            request.i32().map_err(malformed)? == 0
        };
        let user = request.i32().map_err(malformed)?;
        finish(&request)?;
        if !default_device || user != 0 || !call.objects.is_empty() {
            return Err(unanswered("another device or user"));
        }
        if package.as_deref() != Some(self.start.bind.package_name.as_str()) {
            return Err(unanswered("permission of another package"));
        }
        let Some(permission) = permission else {
            return match call.code {
                CHECK_PERMISSION => Ok(PERMISSION_DENIED),
                _ => Ok(0),
            };
        };
        self.refresh_for(&permission);
        let uid = self.start.uid;
        if call.code == CHECK_PERMISSION {
            return (self.start.permissions)
                .check(Some(&permission), uid, 0, uid)
                .map_err(|_| unanswered("permission check outside the admitted profile"));
        }
        Ok(i32::from(
            self.start.permissions.rationale(uid, &permission),
        ))
    }
}
