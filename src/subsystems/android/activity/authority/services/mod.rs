//! `ActiveServices` for the services of the admitted app, in any of its
//! processes. Those of another package are in `neighbors`.

use crate::core::constants::android::version::UPSIDE_DOWN_CAKE;

use super::*;
use crate::android::package::parcel_info::ServiceInfo;
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

mod binding;
mod dispatch;
mod foreground;
mod registry;
mod start;

/// The tokens of `ServiceRecord`, never recycled.
pub(crate) const FIRST_SERVICE_NODE: u64 = 1 << 34;
const MAX_SERVICES: usize = 64;
const MAX_CONNECTIONS: usize = 512;

// IActivityManager.
const START_SERVICE: u32 = 34;
const STOP_SERVICE: u32 = 35;
const BIND_SERVICE: u32 = 36;
const BIND_SERVICE_INSTANCE: u32 = 37;
const UNBIND_SERVICE: u32 = 39;
const PUBLISH_SERVICE: u32 = 40;
const STOP_SERVICE_TOKEN: u32 = 50;
pub(super) const SERVICE_DONE_EXECUTING: u32 = 62;
const UNBIND_FINISHED: u32 = 73;
pub(crate) const SET_SERVICE_FOREGROUND: u32 = 75;
const GET_FOREGROUND_SERVICE_TYPE: u32 = 76;
/// `Service.stopForeground`.
const STOP_FOREGROUND_REMOVE: i32 = 1;
const STOP_FOREGROUND_DETACH: i32 = 2;
const PEEK_SERVICE: u32 = 88;

// IApplicationThread.
const SCHEDULE_CREATE_SERVICE: u32 = 3;
const SCHEDULE_STOP_SERVICE: u32 = 4;
const SCHEDULE_SERVICE_ARGS: u32 = 8;
const SCHEDULE_BIND_SERVICE: u32 = 11;
const SCHEDULE_UNBIND_SERVICE: u32 = 12;

const CONNECTION: &str = "android.app.IServiceConnection";
const START_ARGS: &str = "android.app.ServiceStartArgs";
pub(super) use crate::core::constants::android::activity::BIND_AUTO_CREATE;
const TYPE_MANIFEST: i32 = -1;
/// `ActivityThread.SERVICE_DONE_EXECUTING_*`.
const DONE_START: i32 = 1;
/// `ActivityManagerConstants`: when a service whose process died returns.
const RESTART_DELAY: Duration = Duration::from_secs(1);
const RESTART_FACTOR: u32 = 4;
const RESTART_RESET: Duration = Duration::from_secs(60);
const MAX_CRASHES: u32 = 16;
const MAX_DELIVERIES: u8 = 3;

pub(super) fn answers(code: u32) -> bool {
    matches!(
        code,
        START_SERVICE
            | STOP_SERVICE
            | BIND_SERVICE
            | BIND_SERVICE_INSTANCE
            | UNBIND_SERVICE
            | PUBLISH_SERVICE
            | STOP_SERVICE_TOKEN
            | UNBIND_FINISHED
            | SET_SERVICE_FOREGROUND
            | GET_FOREGROUND_SERVICE_TYPE
            | PEEK_SERVICE
    )
}

/// Who a connection tells of its service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Holder {
    /// The `IServiceConnection` of an app.
    App(u32),
    /// A session of the account service, which binds the authenticator.
    Account(u64),
    /// A run of a scheduled job.
    Job(u64),
}

struct Connection {
    holder: Holder,
    auto_create: bool,
}

/// `IntentBindRecord`: one `onBind` for every equal Intent.
struct Binding {
    intent: Intent,
    requested: bool,
    /// What `onBind` returned, once the app published it.
    published: Option<Option<u32>>,
    bound: bool,
    rebind: bool,
    connections: Vec<Connection>,
}

/// `ServiceRecord.StartItem`. A restart without an Intent has none.
#[derive(Clone)]
struct StartItem {
    id: i32,
    intent: Option<Intent>,
    deliveries: u8,
}

struct Record {
    token: u64,
    class: String,
    info: ServiceInfo,
    running: bool,
    started: bool,
    last_start: i32,
    pending: VecDeque<StartItem>,
    delivered: Vec<StartItem>,
    /// `onStartCommand` asked to run again without an Intent.
    sticky: bool,
    crashes: u32,
    /// When it may run again, after its process died.
    restart: Option<Instant>,
    /// The last of these times, and the wait that led to it.
    restarted: Option<Instant>,
    delay: Duration,
    /// The type while it runs in the foreground.
    foreground: Option<i32>,
    /// The id of the notification it still holds, zero for none.
    notice: i32,
    bindings: Vec<Binding>,
}

#[derive(Default)]
pub(super) struct Services {
    live: Vec<Record>,
    issued: u64,
    /// Binders of the app held past the call that brought them.
    held: Vec<(u32, usize)>,
}

fn denied(reason: &str) -> Refusal {
    Refusal::Exception(EX_SECURITY, reason.into())
}

/// `Intent.filterEquals`.
fn same_filter(a: &Intent, b: &Intent) -> bool {
    a.action == b.action
        && a.uri.as_ref().map(|(_, uri)| uri) == b.uri.as_ref().map(|(_, uri)| uri)
        && a.mime_type == b.mime_type
        && a.identifier == b.identifier
        && a.package == b.package
        && a.component == b.component
        && a.categories.len() == b.categories.len()
        && a.categories.iter().all(|c| b.categories.contains(c))
}

pub(super) fn put_intent(writer: &mut Writer, intent: &Intent) {
    writer.i32(1);
    intent.write(writer);
}

fn put_intent_with_objects(
    writer: &mut Writer,
    objects: &mut Vec<u64>,
    intent: &Intent,
    allow_node: impl Fn(u64) -> bool,
) {
    writer.i32(1);
    intent.write_with_objects(writer, objects, allow_node);
}

impl Services {
    #[cfg(test)]
    pub(super) fn last(&self) -> u64 {
        self.issued - 1
    }
}
