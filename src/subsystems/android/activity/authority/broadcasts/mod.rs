//! `BroadcastController` inside the admitted app: a receiver it registers
//! gets what the app itself sends, and so does one its manifest declares.
//! No other sender exists in the session.
use super::*;
use crate::android::binder::bundle::{self, PrivateExtras, Reply};

mod delivery;
mod filters;
use filters::strings;

const REGISTER: u32 = 19;
const UNREGISTER: u32 = 20;
const SEND: u32 = 22;
const SCHEDULE_RECEIVER: u32 = 1;
const SCHEDULE_REGISTERED: u32 = 14;
const MAX_RECEIVERS: usize = 1000;
/// `finishReceiver`, one-way.
pub(super) const FINISH: u32 = 24;
/// Broadcasts that wait for their receivers at once. r1 has no such limit.
const MAX_CONFIRMED: usize = 1000;
/// `Intent.FLAG_RECEIVER_FOREGROUND` and `FLAG_RECEIVER_NO_ABORT`.
use crate::core::constants::android::intent::RECEIVER_FOREGROUND as FOREGROUND;
const NO_ABORT: i32 = 0x0800_0000;
/// `BROADCAST_FG_TIMEOUT` and `BROADCAST_BG_TIMEOUT` of r1. Here they include
/// the start of a process, and a late receiver is passed over, not killed.
const FOREGROUND_TIMEOUT: Duration = Duration::from_secs(10);
const BACKGROUND_TIMEOUT: Duration = Duration::from_secs(60);

use crate::core::constants::android::intent::ACTION_BATTERY_CHANGED as BATTERY_CHANGED;

pub(super) fn answers(code: u32) -> bool {
    matches!(code, REGISTER | UNREGISTER | SEND)
}

struct Filter {
    receiver: u32,
    /// The process that registered it.
    pid: u32,
    priority: i32,
    actions: Vec<String>,
    categories: Vec<String>,
    /// Schemes, types or paths. No broadcast here carries them.
    data: bool,
    /// The schemes it asks for, when it asks for nothing else of the data.
    schemes: Vec<String>,
    permission: Option<String>,
}

#[derive(Default)]
pub(super) struct Broadcasts {
    filters: Vec<Filter>,
    /// Those whose receivers say when they finish, the oldest first.
    confirmed: Vec<Confirmed>,
    /// Processes that still owe the answer to a delivery that was given up.
    late: Vec<String>,
}

enum Target {
    Registered { receiver: u32, pid: u32 },
    Declared(Box<crate::android::package::parcel_info::ActivityInfo>),
}

/// The result code, data and extras that go from receiver to receiver.
#[derive(Default)]
struct Results {
    code: i32,
    data: Option<String>,
    extras: Option<PrivateExtras>,
}

struct Delivery<'a> {
    intent: &'a Intent,
    results: &'a Results,
    ordered: bool,
    sticky: bool,
    /// The receiver does not say when it finishes.
    assumed: bool,
}

/// An ordered broadcast, or one whose sender waits for the result.
struct Confirmed {
    intent: Intent,
    ordered: bool,
    results: Results,
    result_to: Option<Target>,
    targets: Vec<Target>,
    /// Processes with a delivery, and until when they may take.
    waiting: Vec<(String, Instant)>,
}

fn invalid() -> Refusal {
    malformed(io::ErrorKind::InvalidData.into())
}

impl Broadcasts {
    /// As if the time of every delivery had run out.
    #[cfg(test)]
    pub(super) fn expire(&mut self) {
        for record in &mut self.confirmed {
            for (_, due) in &mut record.waiting {
                *due = Instant::now();
            }
        }
    }
}
