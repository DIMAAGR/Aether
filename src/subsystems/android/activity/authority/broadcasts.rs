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
    actions: Vec<String>,
    categories: Vec<String>,
    /// Schemes, types or paths. No broadcast here carries them.
    data: bool,
    permission: Option<String>,
}

#[derive(Default)]
pub(super) struct Broadcasts(Vec<Filter>);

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
        let mut data = false;
        for _ in 0..4 {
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
        if !data {
            // Priority, partial types twice, verification, instant app, order.
            for _ in 0..6 {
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
            actions,
            categories,
            data,
            permission,
        })
    }

    fn accepts(&self, intent: &Intent) -> bool {
        !self.data
            && (intent.action.as_ref()).is_some_and(|action| self.actions.contains(action))
            && (intent.categories.iter()).all(|category| self.categories.contains(category))
    }
}

impl Broadcasts {
    pub(super) fn died(&mut self, receiver: u32) {
        self.0.retain(|filter| filter.receiver != receiver);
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
            let before = self.broadcasts.0.len();
            self.broadcasts.0.retain(|f| f.receiver != receiver);
            for _ in self.broadcasts.0.len()..before {
                self.services.release(self.app, receiver);
            }
            return Ok(());
        }
        if Some(request.handle().map_err(malformed)?) != self.thread_of(call.pid) {
            return Err(denied("unknown application thread"));
        }
        if call.code == SEND {
            self.send_broadcast(request)?;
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
            if self.broadcasts.0.len() >= MAX_RECEIVERS {
                return Err(Refusal::Exception(
                    EX_ILLEGAL_STATE,
                    "Too many receivers, total of 1000".into(),
                ));
            }
            self.services.hold(self.app, filter.receiver)?;
            self.broadcasts.0.push(filter);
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
            Some(receiver) => self.send_registered(receiver, call.pid, &battery, true),
            None => Ok(()),
        }
    }

    fn send_registered(
        &mut self,
        receiver: u32,
        pid: u32,
        intent: &Intent,
        sticky: bool,
    ) -> Result<(), Refusal> {
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(bind::DESCRIPTOR);
        w.handle(&mut objects, receiver);
        w.i32(1);
        intent.write(&mut w);
        // Result code, data and extras. Not ordered, and the app does not
        // confirm the delivery.
        w.i32(0).i32(-1).i32(0).i32(0).i32(i32::from(sticky)).i32(1);
        w.i32(0).i32(PROCESS_STATE_TOP).i32(-1).i32(-1);
        let parcel = Parcel::new(w.bytes, objects);
        if pid == self.start.pid {
            return self.send(SCHEDULE_REGISTERED, parcel);
        }
        // A process that ended meanwhile receives nothing.
        match self.companions.name(pid).map(str::to_owned) {
            Some(process) => self.send_in(&process, SCHEDULE_REGISTERED, parcel),
            None => Ok(()),
        }
    }

    fn send_broadcast(&mut self, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let _feature = request.nullable_string().map_err(malformed)?;
        let intent = Self::intent(request)?;
        let _type = request.nullable_string().map_err(malformed)?;
        let result_to = request.nullable_handle().map_err(malformed)?;
        let _code = request.i32().map_err(malformed)?;
        let _data = request.nullable_string().map_err(malformed)?;
        if request.i32().map_err(malformed)? != 0 {
            crate::android::binder::bundle::envelope(request).map_err(malformed)?;
        }
        let required = strings(request)?;
        let excluded = strings(request)?;
        let _packages = strings(request)?;
        let _operation = request.i32().map_err(malformed)?;
        if request.i32().map_err(malformed)? != 0 {
            crate::android::binder::bundle::envelope(request).map_err(malformed)?;
        }
        let ordered = request.i32().map_err(malformed)? != 0;
        let sticky = request.i32().map_err(malformed)? != 0;
        let user = request.i32().map_err(malformed)?;
        finish(request)?;
        if ordered || sticky || result_to.is_some() || !matches!(user, -2..=0) {
            return Err(unanswered("ordered, sticky or answered broadcast"));
        }
        self.deliver_broadcast(&intent, &required, &excluded)
    }

    pub(super) fn deliver_broadcast(
        &mut self,
        intent: &Intent,
        required: &[String],
        excluded: &[String],
    ) -> Result<(), Refusal> {
        const REGISTERED_ONLY: i32 = 0x4000_0000;
        let own = |package: &String| *package == self.start.bind.package_name;
        if !intent.package.as_ref().is_none_or(own)
            || !(intent.component.as_ref()).is_none_or(|(package, _)| own(package))
        {
            return Ok(());
        }
        let uid = self.start.uid;
        let granted = |permission: &String| {
            (self.start.permissions)
                .check(Some(permission), uid, 0, uid)
                .is_ok_and(|result| result == 0)
        };
        if !required.iter().all(granted) || excluded.iter().any(granted) {
            return Ok(());
        }
        let declared = match &self.start.packages {
            Some(packages) if intent.flags & REGISTERED_ONLY == 0 => packages
                .own_receivers(&self.start.bind.info, intent)
                .map_err(|error| unanswered(error.to_string()))?,
            _ => Vec::new(),
        };
        let receivers: Vec<(u32, u32)> = (self.broadcasts.0.iter())
            .filter(|_| intent.component.is_none())
            .filter(|f| f.accepts(intent) && f.permission.iter().all(granted))
            .map(|filter| (filter.receiver, filter.pid))
            .collect();
        for (receiver, pid) in receivers {
            self.send_registered(receiver, pid, intent, false)?;
        }
        for info in declared {
            let class = info.component.item.name.clone().unwrap_or_default();
            let own = &self.start.bind.process_name;
            let process = (info.component.process_name.as_ref())
                .unwrap_or(own)
                .clone();
            let mut intent = intent.clone();
            intent.component = Some((self.start.bind.package_name.clone(), class));
            let mut w = Writer::default();
            w.interface(bind::DESCRIPTOR).i32(1);
            intent.write(&mut w);
            w.i32(1);
            info.write_to(&mut w);
            w.i32(1);
            self.start.bind.compat.write(&mut w);
            // Result code, data and extras. Not ordered, no confirmation.
            w.i32(0).i32(-1).i32(0).i32(0).i32(1);
            w.i32(0).i32(PROCESS_STATE_TOP).i32(-1).i32(-1);
            let sent = self.send_in(
                &process,
                SCHEDULE_RECEIVER,
                Parcel::new(w.bytes, Vec::new()),
            );
            if self.is_main(&process) {
                sent?;
            } else if let Err(Refusal::Exception(_, reason)) = sent {
                eprintln!("broadcasts: {reason}");
            }
        }
        Ok(())
    }
}
