//! `BroadcastController` inside the admitted app: a receiver it registers
//! gets what the app itself sends, and so does one its manifest declares.
//! No other sender exists in the session.
use super::*;
use crate::android::binder::bundle::{self, PrivateExtras, Reply};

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
const FOREGROUND: i32 = 0x1000_0000;
const NO_ABORT: i32 = 0x0800_0000;
/// `BROADCAST_FG_TIMEOUT` and `BROADCAST_BG_TIMEOUT` of r1. Here they include
/// the start of a process, and a late receiver is passed over, not killed.
const FOREGROUND_TIMEOUT: Duration = Duration::from_secs(10);
const BACKGROUND_TIMEOUT: Duration = Duration::from_secs(60);

const BATTERY_CHANGED: &str = "android.intent.action.BATTERY_CHANGED";

/// The one sticky broadcast that reaches an app here. It says the same as
/// `BatteryManager` and `PowerManager`: a full battery on AC power.
fn battery() -> io::Result<Intent> {
    const FLAGS: i32 = 0x6000_0010; // as the reference sends it
    let units: Vec<u16> = "Li-ion".encode_utf16().collect();
    let mut extras = Writer::default();
    bundle::write(
        &mut extras,
        vec![
            ("status", Reply::Integer(5)), // BATTERY_STATUS_FULL
            ("health", Reply::Integer(2)), // BATTERY_HEALTH_GOOD
            ("present", Reply::Boolean(true)),
            ("level", Reply::Integer(100)),
            ("scale", Reply::Integer(100)),
            ("battery_low", Reply::Boolean(false)),
            ("plugged", Reply::Integer(1)), // BATTERY_PLUGGED_AC
            ("voltage", Reply::Integer(5000)),
            ("temperature", Reply::Integer(250)),
            ("technology", Reply::String(Some(&units))),
        ],
    );
    Ok(Intent {
        action: Some(BATTERY_CHANGED.into()),
        flags: FLAGS,
        content_user_hint: -2,
        extras: PrivateExtras::read(&mut Reader::new(&extras.bytes))?,
        ..Default::default()
    })
}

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

impl Results {
    fn read(request: &mut Reader<'_>) -> Result<Self, Refusal> {
        let code = request.i32().map_err(malformed)?;
        let data = request.nullable_string().map_err(malformed)?;
        let extras = match request.i32().map_err(malformed)? {
            0 => None,
            1 => PrivateExtras::read(request).map_err(malformed)?,
            _ => return Err(invalid()),
        };
        Ok(Self { code, data, extras })
    }

    /// Binders inside, which would not survive the way.
    fn references(&self) -> bool {
        (self.extras.as_ref()).is_some_and(|extras| {
            !extras.handles().is_empty() || extras.nodes().iter().any(|node| *node != 0)
        })
    }

    fn write(&self, w: &mut Writer) {
        w.i32(self.code);
        match &self.data {
            Some(data) => w.string(data),
            None => w.i32(-1),
        };
        match &self.extras {
            Some(extras) => {
                w.i32(1);
                extras.write(w);
            }
            None => {
                w.i32(0);
            }
        }
    }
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

/// `Parcel.writeStringArray`, where null is no entry.
fn strings(request: &mut Reader<'_>) -> Result<Vec<String>, Refusal> {
    let count = request.i32().map_err(malformed)?;
    if !(-1..=256).contains(&count) {
        return Err(invalid());
    }
    (0..count)
        .map(|_| request.string().map_err(malformed))
        .collect()
}

fn optional(request: &mut Reader<'_>) -> Result<Vec<String>, Refusal> {
    match request.i32().map_err(malformed)? {
        0 => Ok(Vec::new()),
        1 => strings(request),
        _ => Err(invalid()),
    }
}

impl Filter {
    /// `IntentFilter.writeToParcel` and the permission that follows it.
    fn read(request: &mut Reader<'_>, receiver: u32, pid: u32) -> Result<Self, Refusal> {
        let actions = strings(request)?;
        let categories = optional(request)?;
        let schemes = optional(request)?;
        let mut data = false;
        for _ in 0..3 {
            data |= !optional(request)?.is_empty();
        }
        // Scheme specific parts, authorities and paths.
        for _ in 0..3 {
            data |= request.i32().map_err(malformed)? != 0;
            if data {
                break;
            }
        }
        let mut permission = None;
        let mut priority = 0;
        if !data {
            priority = request.i32().map_err(malformed)?;
            // Partial types twice, verification, instant app, order.
            for _ in 0..5 {
                request.i32().map_err(malformed)?;
            }
            if request.i32().map_err(malformed)? != 0 {
                return Err(unanswered("receiver filter extras"));
            }
            if request.i32().map_err(malformed)? != 0 {
                return Err(unanswered("receiver filter groups"));
            }
            permission = request.nullable_string().map_err(malformed)?;
            let user = request.i32().map_err(malformed)?;
            let _exported = request.i32().map_err(malformed)?;
            finish(request)?;
            if !matches!(user, -2..=0) {
                return Err(Refusal::Exception(EX_SECURITY, "another user".into()));
            }
        }
        Ok(Self {
            receiver,
            pid,
            priority,
            actions,
            categories,
            data,
            schemes,
            permission,
        })
    }

    fn accepts(&self, intent: &Intent) -> bool {
        // `IntentFilter.matchData` without types, authorities or paths.
        let scheme = (intent.uri.as_ref()).and_then(|(_, uri)| Some(uri.split_once(':')?.0));
        !self.data
            && intent.mime_type.is_none()
            && match scheme {
                Some(scheme) => self.schemes.iter().any(|asked| asked == scheme),
                None => self.schemes.is_empty() && intent.uri.is_none(),
            }
            && (intent.action.as_ref()).is_some_and(|action| self.actions.contains(action))
            && (intent.categories.iter()).all(|category| self.categories.contains(category))
    }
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

    /// Whether a receiver asks for one of these actions.
    pub(super) fn listens(&self, actions: &[&str]) -> bool {
        (self.filters.iter())
            .any(|f| !f.data && f.actions.iter().any(|a| actions.contains(&a.as_str())))
    }

    pub(super) fn died(&mut self, receiver: u32) {
        self.filters.retain(|filter| filter.receiver != receiver);
        for record in &mut self.confirmed {
            let gone = |target: &mut Target| matches!(target, Target::Registered { receiver: r, .. } if *r == receiver);
            record.result_to.take_if(gone);
        }
    }
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(super) fn broadcast_call(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        let denied = |reason: &str| Refusal::Exception(EX_SECURITY, reason.into());
        request
            .interface(ACTIVITY_MANAGER)
            .map_err(|_| denied("interface"))?;
        if !self.session_client(call)
            || !FixturePrincipal::matches_visual_context(call.security_context)
        {
            return Err(denied("receiver outside the admitted session"));
        }
        if call.code == UNREGISTER {
            let receiver = request.handle().map_err(malformed)?;
            finish(request)?;
            let before = self.broadcasts.filters.len();
            self.broadcasts.filters.retain(|f| f.receiver != receiver);
            for _ in self.broadcasts.filters.len()..before {
                self.services.release(self.app, receiver);
            }
            return Ok(());
        }
        if Some(request.handle().map_err(malformed)?) != self.thread_of(call.pid) {
            return Err(denied("unknown application thread"));
        }
        if call.code == SEND {
            self.send_broadcast(call, request)?;
            reply.i32(0); // ActivityManager.BROADCAST_SUCCESS
            return Ok(());
        }
        let name = request.nullable_string().map_err(malformed)?;
        if name.as_ref() != Some(&self.start.bind.package_name) {
            return Err(denied("another calling package"));
        }
        let _feature = request.nullable_string().map_err(malformed)?;
        let _id = request.nullable_string().map_err(malformed)?;
        let receiver = request.nullable_handle().map_err(malformed)?;
        if request.i32().map_err(malformed)? != 1 {
            return Err(invalid());
        }
        let filter = Filter::read(request, receiver.unwrap_or_default(), call.pid)?;
        let sticky = !filter.data
            && filter
                .actions
                .iter()
                .any(|action| action == BATTERY_CHANGED);
        if receiver.is_some() {
            if self.broadcasts.filters.len() >= MAX_RECEIVERS {
                return Err(Refusal::Exception(
                    EX_ILLEGAL_STATE,
                    "Too many receivers, total of 1000".into(),
                ));
            }
            self.services.hold(self.app, filter.receiver)?;
            self.broadcasts.filters.push(filter);
        }
        if !sticky {
            reply.i32(0);
            return Ok(());
        }
        let battery = battery().map_err(malformed)?;
        reply.i32(1);
        battery.write(reply);
        // A receiver also gets it, besides the answer of the registration.
        match receiver {
            Some(receiver) => {
                let pid = call.pid;
                let delivery = Delivery {
                    intent: &battery,
                    results: &Results::default(),
                    ordered: false,
                    sticky: true,
                    assumed: true,
                };
                self.schedule_receiver(&Target::Registered { receiver, pid }, &delivery)
            }
            None => Ok(()),
        }
    }

    /// `IApplicationThread.scheduleReceiver` or `scheduleRegisteredReceiver`.
    fn schedule_receiver(
        &mut self,
        target: &Target,
        delivery: &Delivery<'_>,
    ) -> Result<(), Refusal> {
        let Some(process) = self.host_of(target) else {
            return Ok(());
        };
        let (code, parcel) = self.receiver_parcel(target, delivery);
        self.send_in(&process, code, parcel)
    }

    fn receiver_parcel(&self, target: &Target, delivery: &Delivery<'_>) -> (u32, Parcel) {
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(bind::DESCRIPTOR);
        match target {
            Target::Registered { receiver, .. } => {
                w.handle(&mut objects, *receiver);
                w.i32(1);
                delivery.intent.write(&mut w);
                delivery.results.write(&mut w);
                w.i32(i32::from(delivery.ordered));
                w.i32(i32::from(delivery.sticky));
            }
            Target::Declared(info) => {
                let class = info.component.item.name.clone().unwrap_or_default();
                let mut intent = delivery.intent.clone();
                intent.component = Some((self.start.bind.package_name.clone(), class));
                w.i32(1);
                intent.write(&mut w);
                w.i32(1);
                info.write_to(&mut w);
                w.i32(1);
                self.start.bind.compat.write(&mut w);
                delivery.results.write(&mut w);
                w.i32(i32::from(delivery.ordered));
            }
        }
        w.i32(i32::from(delivery.assumed));
        w.i32(0).i32(PROCESS_STATE_TOP).i32(-1).i32(-1);
        let code = match target {
            Target::Registered { .. } => SCHEDULE_REGISTERED,
            Target::Declared(_) => SCHEDULE_RECEIVER,
        };
        (code, Parcel::new(w.bytes, objects))
    }

    /// The process where the receiver runs.
    fn host_of(&self, target: &Target) -> Option<String> {
        let main = &self.start.bind.process_name;
        match target {
            Target::Registered { pid, .. } if *pid == self.start.pid => Some(main.clone()),
            Target::Registered { pid, .. } => self.companions.name(*pid).map(str::to_owned),
            Target::Declared(info) => Some(
                (info.component.process_name.as_ref())
                    .unwrap_or(main)
                    .clone(),
            ),
        }
    }

    fn send_broadcast(&mut self, call: &Call<'_>, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let _feature = request.nullable_string().map_err(malformed)?;
        let intent = Self::intent(request)?;
        let _type = request.nullable_string().map_err(malformed)?;
        let result_to = request.nullable_handle().map_err(malformed)?;
        let results = Results::read(request)?;
        if results.references() {
            return Err(unanswered("objects in the first result of a broadcast"));
        }
        let required = strings(request)?;
        let excluded = strings(request)?;
        let _packages = strings(request)?;
        let _operation = request.i32().map_err(malformed)?;
        if request.i32().map_err(malformed)? != 0 {
            bundle::envelope(request).map_err(malformed)?;
        }
        let ordered = request.i32().map_err(malformed)? != 0;
        let sticky = request.i32().map_err(malformed)? != 0;
        let user = request.i32().map_err(malformed)?;
        finish(request)?;
        if sticky || !matches!(user, -2..=0) {
            return Err(unanswered("sticky broadcast or one for another user"));
        }
        if !ordered && result_to.is_none() {
            return self.deliver_broadcast(&intent, &required, &excluded);
        }
        if self.broadcasts.confirmed.len() >= MAX_CONFIRMED {
            return Err(unanswered("too many broadcasts wait for an answer"));
        }
        let mut targets = self.receivers_of(&intent, &required, &excluded)?;
        // Stable, so a registered one precedes a declared one of its priority.
        targets.sort_by_key(|(priority, _)| std::cmp::Reverse(*priority));
        if let Some(handle) = result_to {
            self.services.hold(self.app, handle)?;
        }
        self.broadcasts.confirmed.push(Confirmed {
            intent,
            ordered,
            results,
            result_to: result_to.map(|receiver| Target::Registered {
                receiver,
                pid: call.pid,
            }),
            targets: targets.into_iter().map(|(_, target)| target).collect(),
            waiting: Vec::new(),
        });
        self.advance_broadcasts();
        Ok(())
    }

    /// `finishReceiver`, one-way, so only the thread says which process it is.
    pub(super) fn receiver_finished(&mut self, call: &Call<'_>) -> Result<(), Refusal> {
        let denied = |reason: &str| Refusal::Exception(EX_SECURITY, reason.into());
        if !self.session_notification(call) {
            return Err(denied("receiver outside the admitted session"));
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request
            .interface(ACTIVITY_MANAGER)
            .map_err(|_| denied("interface"))?;
        let thread = request.handle().map_err(malformed)?;
        let mut results = Results::read(&mut request)?;
        let abort = request.i32().map_err(malformed)? != 0;
        let _flags = request.i32().map_err(malformed)?;
        finish(&request)?;
        let process = if self.thread == Some(thread) {
            self.start.bind.process_name.clone()
        } else {
            (self.companions.of_thread(thread))
                .ok_or_else(|| denied("unknown application thread"))?
                .to_owned()
        };
        // It answers what it was given first, and that one was given up.
        if let Some(at) = self.broadcasts.late.iter().position(|p| *p == process) {
            self.broadcasts.late.swap_remove(at);
            return Ok(());
        }
        if results.references() {
            eprintln!("broadcasts: the result of a receiver loses its objects");
            results.extras = None;
        }
        let Some((record, at)) = (self.broadcasts.confirmed.iter_mut()).find_map(|record| {
            let at = record.waiting.iter().position(|(p, _)| *p == process)?;
            Some((record, at))
        }) else {
            return Ok(()); // as r1, "no active broadcast"
        };
        record.waiting.swap_remove(at);
        if record.ordered {
            record.results = results;
            if abort && record.intent.flags & NO_ABORT == 0 {
                record.targets.clear();
            }
        }
        self.advance_broadcasts();
        Ok(())
    }

    /// A process that ended answers nothing. The next receiver goes on with the
    /// result as it was.
    pub(super) fn receivers_ended(&mut self, process: &str) {
        self.broadcasts.late.retain(|late| late != process);
        for record in &mut self.broadcasts.confirmed {
            record.waiting.retain(|(waiting, _)| waiting != process);
        }
        self.advance_broadcasts();
    }

    /// Give up the receivers that did not answer in time, and say when the next
    /// one is due.
    pub(super) fn attend_broadcasts(&mut self) -> Option<Instant> {
        let now = Instant::now();
        let late = &mut self.broadcasts.late;
        let before = late.len();
        for record in &mut self.broadcasts.confirmed {
            record.waiting.retain_mut(|(process, due)| {
                if *due > now {
                    return true;
                }
                eprintln!("broadcasts: a receiver of {process} did not finish in time");
                // Each timeout consumes one future reply, even for the
                // same process. Transfer its name before removing the slot.
                late.push(std::mem::take(process));
                false
            });
        }
        if late.len() != before {
            self.advance_broadcasts();
        }
        (self.broadcasts.confirmed.iter())
            .flat_map(|record| record.waiting.iter().map(|(_, due)| *due))
            .min()
    }

    /// `BroadcastQueue`: a process handles one confirmed delivery at a time. An
    /// ordered broadcast waits for each receiver before the next.
    fn advance_broadcasts(&mut self) {
        let mut at = 0;
        while at < self.broadcasts.confirmed.len() {
            while let Some((next, process)) = self.next_receiver(at) {
                let target = self.broadcasts.confirmed[at].targets.remove(next);
                let Some(process) = process else {
                    continue;
                };
                let record = &self.broadcasts.confirmed[at];
                let limit = if record.intent.flags & FOREGROUND == 0 {
                    BACKGROUND_TIMEOUT
                } else {
                    FOREGROUND_TIMEOUT
                };
                let delivery = Delivery {
                    intent: &record.intent,
                    results: &record.results,
                    ordered: record.ordered,
                    sticky: false,
                    assumed: false,
                };
                // next_receiver just resolved this process. Finish encoding
                // from borrowed state before send_in can mutate the session.
                let (code, parcel) = self.receiver_parcel(&target, &delivery);
                match self.send_in(&process, code, parcel) {
                    Ok(()) => (self.broadcasts.confirmed[at].waiting)
                        .push((process, Instant::now() + limit)),
                    Err(Refusal::Exception(_, reason)) => {
                        eprintln!("broadcasts: receiver skipped: {reason}");
                    }
                }
            }
            let record = &self.broadcasts.confirmed[at];
            if !record.targets.is_empty() || !record.waiting.is_empty() {
                at += 1;
                continue;
            }
            let record = self.broadcasts.confirmed.remove(at);
            let Some(target) = record.result_to else {
                continue;
            };
            let delivery = Delivery {
                intent: &record.intent,
                results: &record.results,
                ordered: false,
                sticky: false,
                assumed: true,
            };
            if let Err(Refusal::Exception(_, reason)) = self.schedule_receiver(&target, &delivery) {
                eprintln!("broadcasts: result not delivered: {reason}");
            }
            if let Target::Registered { receiver, .. } = target {
                self.services.release(self.app, receiver);
            }
        }
    }

    /// The receiver whose turn it is, without a process if it is gone.
    fn next_receiver(&self, at: usize) -> Option<(usize, Option<String>)> {
        let record = &self.broadcasts.confirmed[at];
        if record.ordered && !record.waiting.is_empty() {
            return None;
        }
        let eligible = if record.ordered {
            1
        } else {
            record.targets.len()
        };
        (record.targets.iter().take(eligible).enumerate()).find_map(|(index, target)| {
            let process = match target {
                Target::Registered { receiver, .. }
                    if !self
                        .broadcasts
                        .filters
                        .iter()
                        .any(|f| f.receiver == *receiver) =>
                {
                    None
                }
                target => self.host_of(target),
            };
            let busy = process.as_ref().is_some_and(|process| {
                (self.broadcasts.confirmed.iter())
                    .any(|other| other.waiting.iter().any(|(waiting, _)| waiting == process))
            });
            (!busy).then_some((index, process))
        })
    }

    /// Who gets the Intent, each with its priority: those registered, in the
    /// order they registered, then those declared.
    fn receivers_of(
        &self,
        intent: &Intent,
        required: &[String],
        excluded: &[String],
    ) -> Result<Vec<(i32, Target)>, Refusal> {
        const REGISTERED_ONLY: i32 = 0x4000_0000;
        let own = |package: &String| *package == self.start.bind.package_name;
        if !intent.package.as_ref().is_none_or(own)
            || !(intent.component.as_ref()).is_none_or(|(package, _)| own(package))
        {
            return Ok(Vec::new());
        }
        let uid = self.start.uid;
        let granted = |permission: &String| {
            (self.start.permissions)
                .check(Some(permission), uid, 0, uid)
                .is_ok_and(|result| result == 0)
        };
        if !required.iter().all(granted) || excluded.iter().any(granted) {
            return Ok(Vec::new());
        }
        let declared = match &self.start.packages {
            Some(packages) if intent.flags & REGISTERED_ONLY == 0 => packages
                .own_receivers(&self.start.bind.info, intent)
                .map_err(|error| unanswered(error.to_string()))?,
            _ => Vec::new(),
        };
        let registered = (self.broadcasts.filters.iter())
            .filter(|_| intent.component.is_none())
            .filter(|f| f.accepts(intent) && f.permission.iter().all(granted))
            .map(|filter| {
                let (receiver, pid) = (filter.receiver, filter.pid);
                (filter.priority, Target::Registered { receiver, pid })
            });
        let declared = (declared.into_iter())
            .map(|(priority, info)| (priority, Target::Declared(Box::new(info))));
        Ok(registered.chain(declared).collect())
    }

    pub(super) fn deliver_broadcast(
        &mut self,
        intent: &Intent,
        required: &[String],
        excluded: &[String],
    ) -> Result<(), Refusal> {
        let delivery = Delivery {
            intent,
            results: &Results::default(),
            ordered: false,
            sticky: false,
            assumed: true,
        };
        for (_, target) in self.receivers_of(intent, required, excluded)? {
            let sent = self.schedule_receiver(&target, &delivery);
            let main = self.host_of(&target).is_some_and(|p| self.is_main(&p));
            if main || matches!(target, Target::Registered { .. }) {
                sent?;
            } else if let Err(Refusal::Exception(_, reason)) = sent {
                eprintln!("broadcasts: {reason}");
            }
        }
        Ok(())
    }
}
