//! Services of other installed apps (AET-200, ADR 105). The other app runs in
//! a session of its own, and a bridge gives it a place in this one.
//!
//! The side that binds decides at once from the manifest of the other app, as
//! `ActiveServices.retrieveServiceLocked` does, and then sends the request
//! without waiting. Neither session ever waits for the other one, so two apps
//! that bind each other at the same time cannot stop both.
use super::{
    accounts::{Ask, Asker, Outcome},
    services::{Holder, put_intent},
    *,
};
use crate::android::package::{
    authenticator::Registered,
    authority::{Other, Subject},
};

mod changes;
mod identity;
pub(super) mod providers;
mod screens;
pub(crate) use providers::OtherProvider;

/// What the two sessions tell each other. Only the composition holds the
/// objects that take these calls. An app never receives one.
pub(crate) const LINK: &str = "aether.INeighbor";
/// The participant of the other app arrived, with its root.
pub(crate) const ARRIVED: u32 = u32::from_be_bytes(*b"_ANA");
const BIND: u32 = u32::from_be_bytes(*b"_ANB");
const UNBIND: u32 = u32::from_be_bytes(*b"_ANU");
const PROVIDE: u32 = u32::from_be_bytes(*b"_ANP");
const PROVIDED: u32 = u32::from_be_bytes(*b"_ANV");
const UNPROVIDE: u32 = u32::from_be_bytes(*b"_ANX");
/// Who came, so that this session can speak to it first.
const VISIT: u32 = u32::from_be_bytes(*b"_ANH");
const CHANGED: u32 = u32::from_be_bytes(*b"_ANC");
/// To a visitor, when it comes and again when this session begins to end:
/// whether it stays. What it did not do by then is for the next one.
const STAYS: u32 = u32::from_be_bytes(*b"_ANT");
/// A request for the authenticator of the other app, and its outcome.
const ACCOUNT: u32 = u32::from_be_bytes(*b"_ANK");
const ACCOUNT_DONE: u32 = u32::from_be_bytes(*b"_ANL");
/// A screen of the other app, and its result.
const SCREEN: u32 = u32::from_be_bytes(*b"_ANS");
/// The screen opened. One that did not may still open in another session.
const SCREEN_OPEN: u32 = u32::from_be_bytes(*b"_ANO");
const SCREEN_DONE: u32 = u32::from_be_bytes(*b"_ANR");
/// Sent by this side of the bridge, which could not be built.
pub(crate) const FAILED: u32 = u32::from_be_bytes(*b"_ANF");

const MAX_NEIGHBORS: usize = 64;
const MAX_LINKS: usize = 512;
/// An app that is not open has this long to get ready.
const ARRIVAL: Duration = Duration::from_secs(60);
const RETRY: Duration = Duration::from_secs(1);
const RETRY_FACTOR: u32 = 4;
const MAX_RETRIES: u32 = 4;
/// How long a session without a window stays after its last use.
const LINGER: Duration = Duration::from_secs(5);

/// Result of checking and executing a verified silent update (`UPDATE_PACKAGES_WITHOUT_USER_ACTION`).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum SilentUpdateOutcome {
    /// Target was already installed by this installer/update owner with compatible
    /// signature and non-downgrading version, and was updated in place.
    Updated { package: String },
    /// Not eligible for silent update (e.g. first install or different installer);
    /// caller must obtain explicit user confirmation in Aether Installer.
    NeedsUserAction,
    /// Target is installed, but the staged APK is incompatible (signature mismatch
    /// or version downgrade).
    Incompatible(String),
}

/// The other installed apps, as the composition knows them.
pub(crate) trait Others: Send {
    /// The UID an app that this one may see has in this session.
    fn uid(&mut self, package: &str) -> io::Result<Option<u32>>;
    /// The class of the service an Intent names in another app, or why this
    /// app may not use it. `holds` answers for the permissions of this app.
    fn service(
        &mut self,
        intent: &Intent,
        holds: &dyn Fn(&str) -> bool,
    ) -> io::Result<Option<Result<String, String>>>;
    /// Whether another app that this one sees has this Activity, or why this
    /// app may not open it.
    fn activity(
        &mut self,
        _package: &str,
        _class: &str,
        _holds: &dyn Fn(&str) -> bool,
    ) -> io::Result<Option<Result<(), String>>> {
        Ok(None)
    }
    /// Whether the manifest of this app lets it see the other one.
    fn sees(&mut self, _package: &str) -> bool {
        false
    }
    /// The provider of an authority in another app that this one sees.
    fn provider(
        &mut self,
        authority: &str,
        holds: &dyn Fn(&str) -> bool,
    ) -> io::Result<Option<OtherProvider>>;
    /// What this app may read of another one that it sees.
    fn installed(&mut self, package: &str) -> io::Result<Option<Other>>;
    /// The room that this app, or another one that it sees, takes.
    fn occupied(&mut self, _package: &str) -> io::Result<Option<super::Occupied>> {
        Ok(None)
    }
    /// The WebView of the device, which this app sees from now on. Only a
    /// package with the code that this version of Aether knows.
    fn web_provider(&mut self) -> io::Result<Option<Other>> {
        Ok(None)
    }
    /// All other installed package names visible to this app under Android
    /// package visibility rules.
    fn visible_packages(&mut self) -> io::Result<Vec<String>> {
        Ok(Vec::new())
    }
    /// Attempts a verified silent in-place update when the caller satisfies
    /// Android 15 `UPDATE_PACKAGES_WITHOUT_USER_ACTION` rules. First installs
    /// always return `NeedsUserAction`.
    fn silent_update(
        &mut self,
        _apk_path: &std::path::Path,
        _installer_package: &str,
        _package_source: i32,
    ) -> io::Result<SilentUpdateOutcome> {
        Ok(SilentUpdateOutcome::NeedsUserAction)
    }
    /// What changed since the last call among the apps that this one sees.
    /// `None` stops following them, and the folders are followed as well.
    fn changed_packages(
        &mut self,
        _folders: Option<&[std::path::PathBuf]>,
    ) -> io::Result<Vec<super::ChangedPackage>> {
        Ok(Vec::new())
    }
    /// Readable once something may have changed.
    fn packages_signal(&self) -> Option<std::os::fd::BorrowedFd<'_>> {
        None
    }
    /// Whether the stored APK of an installed app has this SHA-256.
    fn has_apk(&self, _digest: &str) -> bool {
        false
    }
    /// The authenticators of every installed app, this one included. One
    /// type has one authenticator.
    fn authenticators(&mut self) -> io::Result<std::sync::Arc<[Registered]>> {
        Ok(Default::default())
    }
    /// The UID of another app, even one that this one may not see.
    fn uid_of_any(&mut self, package: &str) -> io::Result<Option<u32>> {
        self.uid(package)
    }
    /// Whether one certificate signed this app and the one with this UID.
    fn shares_signature(&mut self, _uid: u32) -> bool {
        false
    }
    /// The app that has this UID in this session.
    fn package(&self, uid: u32) -> Option<String>;
    /// Start bringing the other app in. It says `ARRIVED` when it is here.
    fn reach(&mut self, package: &str) -> io::Result<()>;
    /// The process of this app is ready, so others may come in.
    fn ready(&mut self);
    /// Whether the app with this UID may use a service of this one that asks
    /// for this permission.
    fn admits(&mut self, uid: u32, permission: Option<&str>) -> bool;
}

struct Link {
    connection: u32,
    intent: Intent,
    flags: i64,
}

/// A request for the authenticator of the other app.
struct Asked {
    id: u32,
    ask: Ask,
    asker: Asker,
    /// It answered with a screen, and goes on there.
    on_screen: bool,
}

struct Neighbor {
    package: String,
    uid: u32,
    /// The root of the other session, while the bridge stands.
    root: Option<u32>,
    links: Vec<Link>,
    wanted: Vec<providers::Wanted>,
    accounts: Vec<Asked>,
    screens: Vec<screens::Wanted>,
    /// What the session that is here said last of itself, if anything.
    stays: Option<bool>,
    /// When to give up waiting for it, or to try again.
    due: Option<Instant>,
    asked: bool,
    tries: u32,
}

#[derive(Default)]
pub(super) struct Neighbors {
    known: Vec<Neighbor>,
    /// When a session without a window ends, unless somebody needs it.
    unused: Option<Instant>,
    /// Another app already used this session.
    attended: bool,
    /// The process of the app takes requests from now on.
    ready: bool,
    /// What other apps asked before, with each connection held.
    early: Vec<(Intent, u32, i64)>,
    /// The same for the authenticator, with each session held.
    early_accounts: Vec<(u32, u32, u32, Ask)>,
    issued_accounts: u32,
    providers: providers::Providers,
    screens: screens::Screens,
    /// The sessions that came here, by the UID that each has in this one.
    visitors: Vec<(u32, u32)>,
    /// The visitors know that this session ends.
    farewell: bool,
}

impl Neighbors {
    /// The session ends and lets go of the other apps.
    pub(super) fn close<A: App>(&mut self, app: &A) {
        for neighbor in self.known.drain(..) {
            if let Some(root) = neighbor.root {
                let _ = app.forget(root, false);
            }
        }
    }
}

/// The package an Intent names, when it is not `own`.
pub(super) fn other_package<'a>(intent: &'a Intent, own: &str) -> Option<&'a str> {
    let component = intent.component.as_ref().map(|(package, _)| package);
    (component.or(intent.package.as_ref()))
        .map(String::as_str)
        .filter(|package| *package != own)
}

/// Whether this app holds a permission of the platform.
fn holds(
    permissions: &crate::android::permissions::Permissions,
    uid: u32,
) -> impl Fn(&str) -> bool {
    move |name| {
        (permissions.check(Some(name), uid, 0, uid))
            .is_ok_and(|answer| answer == crate::android::permissions::PERMISSION_GRANTED)
    }
}

impl<A: App> ActivityAuthority<'_, A> {
    /// The place of another app here, which may not be open yet.
    fn neighbor(&mut self, package: String, uid: u32) -> Result<usize, Refusal> {
        let known = &mut self.neighbors.known;
        if let Some(at) = known.iter().position(|n| n.package == package) {
            return Ok(at);
        }
        if known.len() >= MAX_NEIGHBORS {
            return Err(unanswered("too many other apps"));
        }
        known.push(Neighbor {
            package,
            uid,
            root: None,
            links: Vec::new(),
            wanted: Vec::new(),
            accounts: Vec::new(),
            screens: Vec::new(),
            stays: None,
            due: None,
            asked: false,
            tries: 0,
        });
        Ok(known.len() - 1)
    }

    /// `bindService` of another app: the answer of `IActivityManager`, which
    /// is negative for a service that exists and is not for this app.
    pub(super) fn bind_other(
        &mut self,
        intent: Intent,
        connection: u32,
        flags: i64,
    ) -> Result<i32, Refusal> {
        let Some(others) = &mut self.start.others else {
            return Ok(0);
        };
        let failed = |error: io::Error| unanswered(format!("another app: {error}"));
        let package = other_package(&intent, &self.start.bind.package_name)
            .ok_or_else(|| unanswered("no other app named"))?
            .to_owned();
        let Some(uid) = others.uid(&package).map_err(failed)? else {
            eprintln!("neighbors: {package} is not visible");
            return Ok(0);
        };
        let found = (others)
            .service(&intent, &holds(&self.start.permissions, self.start.uid))
            .map_err(failed)?;
        match found {
            None => return Ok(0),
            Some(Err(reason)) => {
                eprintln!("neighbors: {package}: {reason}");
                return Ok(-1);
            }
            Some(Ok(_)) => {}
        }
        let known = &self.neighbors.known;
        if known.iter().map(|n| n.links.len()).sum::<usize>() >= MAX_LINKS {
            return Err(unanswered("too many service connections"));
        }
        let at = self.neighbor(package, uid)?;
        if let Err(refusal) = self.services.hold(self.app, connection) {
            self.leave_neighbor(at);
            return Err(refusal);
        }
        self.neighbors.known[at].links.push(Link {
            connection,
            intent,
            flags,
        });
        if self.neighbors.known[at].root.is_some() {
            let last = self.neighbors.known[at].links.len() - 1;
            self.ask(at, last);
        } else {
            self.reach(at);
        }
        Ok(1)
    }

    /// Bring the other app in, unless it is already on the way.
    fn reach(&mut self, at: usize) {
        let neighbor = &mut self.neighbors.known[at];
        if neighbor.asked || neighbor.due.is_some() {
            return;
        }
        let asked = match &mut self.start.others {
            Some(others) => others.reach(&neighbor.package),
            None => Err(io::ErrorKind::NotConnected.into()),
        };
        match asked {
            Ok(()) => {
                neighbor.asked = true;
                neighbor.due = Some(Instant::now() + ARRIVAL);
            }
            Err(error) => {
                eprintln!("neighbors: {}: {error}", neighbor.package);
                self.lost(at);
            }
        }
    }

    /// The other app is not here. While somebody wants it, it is brought
    /// back as Android restarts the process of a bound service.
    fn lost(&mut self, at: usize) {
        let neighbor = &mut self.neighbors.known[at];
        let was_here = neighbor.root.take().is_some();
        neighbor.asked = false;
        neighbor.due = None;
        let comes_back = was_here && neighbor.tries < MAX_RETRIES;
        self.lose_providers(at, comes_back);
        let stays = self.neighbors.known[at].stays.take();
        let accounts = std::mem::take(&mut self.neighbors.known[at].accounts);
        let (kept, gone): (Vec<_>, Vec<_>) =
            (accounts.into_iter()).partition(|asked| {
                comes_back && !asked.on_screen && stays != Some(true)
            });
        self.neighbors.known[at].accounts = kept;
        for asked in gone {
            // The user left the screen, and nobody can answer any more. The
            // app of Android would wait for as long as it wants to.
            let error = if asked.on_screen && stays == Some(false) {
                Outcome::Error(accounts::CANCELED, "canceled".into())
            } else {
                // Like a session of Android whose authenticator went away.
                Outcome::Error(1, "disconnected".into())
            };
            self.tell_asker(asked.asker, &error);
        }
        self.lose_screens(at, comes_back);
        if self.leave_neighbor(at) {
            return;
        }
        let neighbor = &mut self.neighbors.known[at];
        if neighbor.tries < MAX_RETRIES {
            neighbor.due = Some(Instant::now() + RETRY * RETRY_FACTOR.pow(neighbor.tries));
            neighbor.tries += 1;
        } else {
            eprintln!("neighbors: {} does not stay open", neighbor.package);
        }
    }

    fn ask(&self, at: usize, index: usize) {
        let neighbor = &self.neighbors.known[at];
        let (Some(root), Some(link)) = (neighbor.root, neighbor.links.get(index)) else {
            return;
        };
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(LINK);
        put_intent(&mut w, &link.intent);
        w.handle(&mut objects, link.connection);
        w.i64(link.flags);
        if let Err(error) = self.app.send(root, BIND, Parcel::new(w.bytes, objects)) {
            eprintln!("neighbors: {}: {error}", neighbor.package);
        }
    }

    /// Ask the authenticator of another app, in the session of that app. The
    /// response is already held.
    pub(super) fn ask_other_authenticator(&mut self, package: &str, ask: Ask, asker: Asker) {
        // Android binds an authenticator that the app itself cannot see.
        let uid = (self.start.others.as_mut())
            .and_then(|others| others.uid_of_any(package).transpose())
            .unwrap_or_else(|| Err(io::ErrorKind::NotFound.into()));
        let place = uid
            .map_err(|error| unanswered(error.to_string()))
            .and_then(|uid| self.neighbor(package.to_owned(), uid));
        let at = match place {
            Ok(at) => at,
            Err(Refusal::Exception(_, reason)) => {
                eprintln!("neighbors: {package}: {reason}");
                self.tell_asker(asker, &Outcome::Error(1, "bind failure".into()));
                return;
            }
        };
        self.neighbors.issued_accounts = self.neighbors.issued_accounts.wrapping_add(1);
        let id = self.neighbors.issued_accounts;
        self.neighbors.known[at].accounts.push(Asked {
            id,
            ask,
            asker,
            on_screen: false,
        });
        if self.neighbors.known[at].root.is_some() {
            let last = self.neighbors.known[at].accounts.len() - 1;
            self.send_account(at, last);
        } else {
            self.reach(at);
        }
    }

    fn send_account(&self, at: usize, index: usize) {
        let neighbor = &self.neighbors.known[at];
        let (Some(root), Some(asked)) = (neighbor.root, neighbor.accounts.get(index)) else {
            return;
        };
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(LINK).i32(asked.id as i32);
        push_binder(&mut w, &mut objects, ACTIVITY_MANAGER_NODE);
        asked.ask.write(&mut w);
        if let Err(error) = self.app.send(root, ACCOUNT, Parcel::new(w.bytes, objects)) {
            eprintln!("neighbors: {}: {error}", neighbor.package);
        }
    }

    fn account_asked(&mut self, uid: u32, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let id = request.i32().map_err(malformed)? as u32;
        let session = request.handle().map_err(malformed)?;
        let ask = Ask::receive(request).map_err(malformed)?;
        if self.ends() {
            // Its screen would lose the window, and its answer the way back.
            return Ok(());
        }
        self.neighbors.attended = true;
        if !self.neighbors.ready && self.neighbors.early_accounts.len() >= MAX_LINKS {
            return Err(unanswered("too many account requests"));
        }
        self.services.hold(self.app, session)?;
        if self.neighbors.ready {
            self.account_for_other(uid, session, id, ask);
        } else {
            self.neighbors.early_accounts.push((uid, session, id, ask));
        }
        Ok(())
    }

    pub(super) fn answer_other_account(&self, session: u32, id: u32, outcome: &Outcome) {
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(LINK).i32(id as i32);
        outcome.write(&mut w, &mut objects);
        if let Err(error) = (self.app).send(session, ACCOUNT_DONE, Parcel::new(w.bytes, objects))
        {
            eprintln!("neighbors: account: {error}");
        }
    }

    fn account_done(&mut self, uid: u32, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let id = request.i32().map_err(malformed)? as u32;
        let mut outcome = Outcome::receive(request).map_err(malformed)?;
        if let Outcome::Result(result) = &mut outcome {
            self.keep_bundle(result)?;
        }
        let known = &mut self.neighbors.known;
        let found = known.iter().enumerate().find_map(|(at, neighbor)| {
            let index = neighbor.accounts.iter().position(|asked| asked.id == id);
            index.filter(|_| neighbor.uid == uid).map(|index| (at, index))
        });
        let Some((at, index)) = found else {
            return Ok(());
        };
        if outcome.continues(&known[at].accounts[index].ask) {
            known[at].accounts[index].on_screen = true;
            let asker = known[at].accounts[index].asker;
            self.tell(asker, &outcome);
            return Ok(());
        }
        let asked = known[at].accounts.swap_remove(index);
        if let Some(facades) = &mut self.facades {
            facades.refresh_accounts();
        }
        // Leave first: what it says may ask this same app for a screen.
        self.leave_neighbor(at);
        self.tell_asker(asked.asker, &outcome);
        Ok(())
    }

    /// The user made the account, or gave up. The authenticator may never say
    /// so itself.
    pub(super) fn forget_adding(&mut self, id: u64) {
        for at in (0..self.neighbors.known.len()).rev() {
            let accounts = &mut self.neighbors.known[at].accounts;
            let before = accounts.len();
            accounts.retain(|asked| asked.asker != Asker::Adding { id });
            if accounts.len() != before {
                self.leave_neighbor(at);
            }
        }
    }

    /// The process that asked is gone. Its response is not held any more.
    pub(super) fn forget_asked(&mut self, handle: u32) {
        for at in (0..self.neighbors.known.len()).rev() {
            let accounts = &mut self.neighbors.known[at].accounts;
            let before = accounts.len();
            accounts.retain(|asked| asked.asker.handle() != Some(handle));
            if accounts.len() != before {
                self.leave_neighbor(at);
            }
        }
        (self.neighbors.early_accounts).retain(|(_, session, ..)| *session != handle);
    }

    /// Whether this connection was to another app.
    pub(super) fn unbind_other(&mut self, connection: u32) -> bool {
        self.drop_links(connection, false)
    }

    fn drop_links(&mut self, connection: u32, died: bool) -> bool {
        let mut found = false;
        let mut at = 0;
        while at < self.neighbors.known.len() {
            let neighbor = &mut self.neighbors.known[at];
            let before = neighbor.links.len();
            neighbor.links.retain(|link| link.connection != connection);
            let gone = before - neighbor.links.len();
            if gone == 0 {
                at += 1;
                continue;
            }
            found = true;
            // Its death crosses the bridge by itself.
            if let Some(root) = neighbor.root.filter(|_| !died) {
                let mut w = Writer::default();
                let mut objects = Vec::new();
                w.interface(LINK).handle(&mut objects, connection);
                if let Err(error) = self.app.send(root, UNBIND, Parcel::new(w.bytes, objects)) {
                    eprintln!("neighbors: unbind: {error}");
                }
            }
            // What died leaves the services with its notification.
            for _ in 0..if died { 0 } else { gone } {
                self.services.release(self.app, connection);
            }
            if !self.leave_neighbor(at) {
                at += 1;
            }
        }
        found
    }

    /// Let go of an app that nobody uses. The bridge ends with its root.
    fn leave_neighbor(&mut self, at: usize) -> bool {
        let neighbor = &self.neighbors.known[at];
        if !neighbor.links.is_empty()
            || !neighbor.wanted.is_empty()
            || !neighbor.accounts.is_empty()
            || !neighbor.screens.is_empty()
        {
            return false;
        }
        let neighbor = self.neighbors.known.swap_remove(at);
        if let Some(root) = neighbor.root
            && let Err(error) = self.app.forget(root, false)
        {
            eprintln!("neighbors: release {}: {error}", neighbor.package);
        }
        true
    }

    /// Calls of another app, or of the bridge that stands for it. The broker
    /// gives the UID, which no app of this session has.
    pub(super) fn neighbor_call(&mut self, call: &Call<'_>) -> bool {
        if call.node != ACTIVITY_MANAGER_NODE
            || !matches!(
                call.code,
                ARRIVED
                    | BIND
                    | UNBIND
                    | PROVIDE
                    | PROVIDED
                    | UNPROVIDE
                    | VISIT
                    | CHANGED
                    | STAYS
                    | ACCOUNT
                    | ACCOUNT_DONE
                    | SCREEN
                    | SCREEN_OPEN
                    | SCREEN_DONE
                    | FAILED
            )
            || call.uid == self.start.uid
            || !self.active()
        {
            return false;
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        let result = (request.interface(LINK).map_err(malformed)).and_then(|()| match call.code {
            ARRIVED => self.arrived(call.uid, &mut request),
            BIND => self.bind_for_other(call.uid, &mut request),
            PROVIDE => self.provide(call.uid, &mut request),
            PROVIDED => self.provided(call.uid, &mut request),
            UNPROVIDE => self.unprovide(&mut request),
            VISIT => self.visited(call.uid, &mut request),
            CHANGED => self.told_of_change(call.uid, &mut request),
            STAYS => self.told_if_it_stays(call.uid, &mut request),
            ACCOUNT => self.account_asked(call.uid, &mut request),
            ACCOUNT_DONE => self.account_done(call.uid, &mut request),
            SCREEN => self.screen_asked(call, &mut request),
            SCREEN_OPEN => self.screen_opened(call.uid, &mut request),
            SCREEN_DONE => self.screen_done(call, &mut request),
            FAILED => {
                let waits = |n: &Neighbor| n.uid == call.uid && n.root.is_none() && n.asked;
                if let Some(at) = self.neighbors.known.iter().position(waits) {
                    self.lost(at);
                }
                Ok(())
            }
            _ => {
                let connection = request.handle().map_err(malformed)?;
                finish(&request)?;
                self.forget_early(connection, false);
                self.unbind_service(Holder::App(connection)).map(drop)
            }
        });
        if let Err(Refusal::Exception(_, reason)) = result {
            eprintln!("neighbors: uid={} code={}: {reason}", call.uid, call.code);
        }
        true
    }

    fn forget_early(&mut self, connection: u32, died: bool) {
        let early = &mut self.neighbors.early;
        let before = early.len();
        early.retain(|(_, handle, _)| *handle != connection);
        for _ in 0..if died { 0 } else { before - early.len() } {
            self.services.release(self.app, connection);
        }
    }

    fn arrived(&mut self, uid: u32, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let root = request.handle().map_err(malformed)?;
        finish(request)?;
        // Nobody waits for it any more. Its root is not kept, so it leaves.
        let Some(at) = (self.neighbors.known.iter()).position(|n| n.uid == uid && n.root.is_none())
        else {
            return Ok(());
        };
        (self.app.watch(root)).map_err(|error| unanswered(format!("arrival: {error}")))?;
        let neighbor = &mut self.neighbors.known[at];
        neighbor.root = Some(root);
        neighbor.asked = false;
        neighbor.due = None;
        self.announce(root);
        for index in 0..self.neighbors.known[at].links.len() {
            self.ask(at, index);
        }
        for index in 0..self.neighbors.known[at].wanted.len() {
            self.ask_provider(at, index);
        }
        for index in 0..self.neighbors.known[at].accounts.len() {
            self.send_account(at, index);
        }
        for index in 0..self.neighbors.known[at].screens.len() {
            self.ask_screen(at, index);
        }
        Ok(())
    }

    /// `bindService` of an app in another session, for a service of this one.
    fn bind_for_other(&mut self, uid: u32, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let intent = Self::intent(request)?;
        let connection = request.handle().map_err(malformed)?;
        let flags = request.i64().map_err(malformed)?;
        finish(request)?;
        let Some((class, info)) = self.service_info(&intent)? else {
            return Err(unanswered("no such service"));
        };
        let admitted = info.component.exported
            && (self.start.others.as_mut())
                .is_some_and(|others| others.admits(uid, info.permission.as_deref()));
        if !admitted {
            return Err(Refusal::Exception(
                EX_SECURITY,
                format!("{class} is not for this app"),
            ));
        }
        self.neighbors.attended = true;
        if self.neighbors.ready {
            return self.bind_own(intent, Holder::App(connection), flags).map(drop);
        }
        if self.neighbors.early.len() >= MAX_LINKS {
            return Err(unanswered("too many service connections"));
        }
        self.services.hold(self.app, connection)?;
        self.neighbors.early.push((intent, connection, flags));
        Ok(())
    }

    /// The process of the app is ready for its first component.
    pub(super) fn admit_neighbors(&mut self) {
        self.neighbors.ready = true;
        if let Some(others) = &mut self.start.others {
            others.ready();
        }
        for (intent, connection, flags) in std::mem::take(&mut self.neighbors.early) {
            let bound = self.bind_own(intent, Holder::App(connection), flags);
            if let Err(Refusal::Exception(_, reason)) = bound {
                eprintln!("neighbors: {reason}");
            }
            self.services.release(self.app, connection);
        }
        for (uid, session, id, ask) in std::mem::take(&mut self.neighbors.early_accounts) {
            self.account_for_other(uid, session, id, ask);
        }
        for (uid, id, session, authority) in std::mem::take(&mut self.neighbors.providers.early) {
            self.provide_now(uid, id, session, &authority);
        }
        self.show_screens();
    }

    /// The bridge to another app ended, or a connection it had of this one.
    pub(super) fn neighbor_died(&mut self, handle: u32) {
        let ended = (self.neighbors.known.iter()).position(|n| n.root == Some(handle));
        if let Some(at) = ended {
            if let Err(error) = self.app.forget(handle, true) {
                eprintln!("neighbors: release a dead app: {error}");
            }
            self.lost(at);
            return;
        }
        self.provider_died(handle);
        self.neighbors.screens.forget(handle);
        self.forget_early(handle, true);
        (self.neighbors.visitors).retain(|(_, visitor)| *visitor != handle);
        let providers = &mut self.neighbors.providers;
        providers.leases.retain(|lease| lease.session != handle);
        providers
            .early
            .retain(|(_, _, session, _)| *session != handle);
        self.forget_waiting(handle, None);
        self.drop_links(handle, true);
    }

    /// Try again what is due. Answers when something is due next.
    pub(super) fn attend_neighbors(&mut self) -> Option<Instant> {
        self.take_leave();
        self.show_screens();
        let now = Instant::now();
        // One that nobody needs any more leaves the list as it is lost.
        for at in (0..self.neighbors.known.len()).rev() {
            let neighbor = &mut self.neighbors.known[at];
            if neighbor.due.is_none_or(|due| due > now) {
                continue;
            }
            neighbor.due = None;
            if neighbor.asked {
                eprintln!("neighbors: {} did not answer", neighbor.package);
                self.lost(at);
            } else {
                self.reach(at);
            }
        }
        let leaving = self.leave_when_unused(now);
        (self.neighbors.known.iter())
            .filter_map(|neighbor| neighbor.due)
            .chain(leaving)
            .min()
    }

    /// A session without a window exists for others and ends without them.
    /// Under host memory pressure (`Warning` or `Critical`), an idle attended
    /// background session terminates immediately instead of lingering.
    fn leave_when_unused(&mut self, now: Instant) -> Option<Instant> {
        self.leave_if_idle(now, || {
            crate::platforms::memory_pressure::PressureLevel::current()
                .unwrap_or(crate::platforms::memory_pressure::PressureLevel::Normal)
        })
    }

    #[cfg(test)]
    pub(super) fn leave_when_unused_at(
        &mut self,
        now: Instant,
        pressure: crate::platforms::memory_pressure::PressureLevel,
    ) -> Option<Instant> {
        self.leave_if_idle(now, || pressure)
    }

    fn leave_if_idle(
        &mut self,
        now: Instant,
        pressure: impl FnOnce() -> crate::platforms::memory_pressure::PressureLevel,
    ) -> Option<Instant> {
        if !self.start.background || !(self.state == State::Attached || self.asleep()) {
            return None;
        }
        if self.services.in_use()
            || !self.neighbors.providers.leases.is_empty()
            || self.others_wait()
            || !self.neighbors.screens.is_empty()
        {
            self.neighbors.unused = None;
            return None;
        }
        // Host pressure can shorten linger only after the first request.
        if let Some(pressure) = self.neighbors.attended.then(pressure)
            && pressure != crate::platforms::memory_pressure::PressureLevel::Normal
        {
            eprintln!(
                "neighbors: ending idle background session under memory pressure ({pressure:?})"
            );
            self.state = State::Destroyed;
            return Some(now);
        }
        // The first request comes only after the app is ready.
        let wait = if self.neighbors.attended {
            LINGER
        } else {
            ARRIVAL
        };
        let due = *self.neighbors.unused.get_or_insert(now + wait);
        if due > now {
            return Some(due);
        }
        self.state = State::Destroyed;
        // The wait that follows must end at once to see it.
        Some(now)
    }
}

#[cfg(test)]
mod tests;
