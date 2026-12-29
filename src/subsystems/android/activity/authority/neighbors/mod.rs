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

mod accounts;
mod catalog;
mod links;
pub(crate) use catalog::Others;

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
    #[cfg(test)]
    pub(super) fn leave_when_unused_at(
        &mut self,
        now: Instant,
        pressure: crate::platforms::memory_pressure::PressureLevel,
    ) -> Option<Instant> {
        self.leave_if_idle(now, || pressure)
    }
}

#[cfg(test)]
mod tests;
