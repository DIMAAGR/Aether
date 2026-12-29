//! The other processes of the app, those `android:process` names. One starts
//! when a service, provider or receiver declared there is needed, and lives until it
//! ends by itself or the session does. An app that declares none pays nothing.
use super::*;

mod members;
mod providers;
use providers::notify_waiting;

const MAX_COMPANIONS: usize = 8;
/// What waits for a process that is still starting.
const MAX_QUEUED: usize = 256;

/// A process the composition started, and when.
pub(crate) struct StartedProcess {
    pub(crate) pid: u32,
    pub(crate) elapsed_millis: i64,
    pub(crate) uptime_millis: i64,
}

/// Starts one more process of the app, with this start sequence. The
/// processes end when it is dropped.
pub(crate) type SpawnProcess = Option<Box<dyn FnMut(u64) -> io::Result<StartedProcess> + Send>>;

struct Companion {
    pid: u32,
    sequence: i64,
    thread: Option<u32>,
    /// `finishAttachApplication` arrived, so its components may start.
    ready: bool,
    published: bool,
    // Indexed in the order validated by published_providers.
    handles: Vec<Option<u32>>,
    waiting: Vec<ProviderRequest>,
    bind: BindApplication,
    queued: Vec<(u32, Parcel)>,
}

struct ProviderRequest {
    waiter: Waiter,
    index: usize,
}

enum Waiter {
    /// Another process of this app, by its `IApplicationThread`.
    Thread { thread: u32, authority: String },
    /// An app in another session, with the number of its request.
    Session { session: u32, id: u32 },
}

#[derive(Default)]
pub(super) struct Companions {
    live: Vec<Companion>,
    issued: i64,
    /// Providers of these processes, watched until their death arrives.
    providers: Vec<u32>,
}

fn unavailable(reason: impl std::fmt::Display) -> Refusal {
    Refusal::Exception(EX_ILLEGAL_STATE, format!("process: {reason}"))
}
