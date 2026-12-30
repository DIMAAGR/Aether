//! `Activity.requestPermissions` in a live session: the host window asks the
//! user, the answer is recorded for the next sessions and the Activity that
//! asked receives the result. Also the calls of `IPermissionManager` an app
//! makes about itself. The rules are those of `permissions::requests`.

use crate::core::constants::android::activity::RESULT_OK;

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

mod choices;
mod prompt;
pub(crate) use prompt::known;
