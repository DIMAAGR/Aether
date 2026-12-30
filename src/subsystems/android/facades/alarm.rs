//! `AlarmManager` while the app runs. Requests go through the checks of r1
//! `AlarmManagerService`, and an alarm fires at the start of its window. No
//! alarm outlives the session or wakes the Mac.
use super::*;
use crate::{
    android::activity::authority::FIRST_SENDER_NODE,
    platforms::process::{Clock, clock_time},
};
use std::time::{Duration, Instant};

pub(super) const DESCRIPTOR: &str = "android.app.IAlarmManager";
pub(super) const SET: u32 = 1;
const SET_TIME: u32 = 2;
const SET_TIME_ZONE: u32 = 3;
pub(super) const REMOVE: u32 = 4;
const REMOVE_ALL: u32 = 5;
const GET_NEXT_WAKE_FROM_IDLE: u32 = 6;
pub(super) const GET_NEXT_ALARM_CLOCK: u32 = 7;
pub(super) const CAN_SCHEDULE_EXACT: u32 = 8;
const HAS_SCHEDULE_EXACT: u32 = 9;

const ELAPSED_REALTIME: i32 = 3;
const FLAG_PRIORITIZE: i32 = 1 << 6;
/// `AlarmManager.RTC`: this type and the one below it follow the wall clock.
const RTC: i32 = 1;
const MIN_FUTURITY: i64 = 5_000;
const MIN_INTERVAL: i64 = 60_000;
const MAX_INTERVAL: i64 = 365 * 86_400_000;
const MAX_ALARMS_PER_UID: usize = 500;
const LISTENER: &str = "android.app.IAlarmListener";
pub(super) const COMPLETE: &str = "android.app.IAlarmCompleteListener";
pub(super) const ALARM_COMPLETE: u32 = 1;

/// `System.currentTimeMillis` and `SystemClock.elapsedRealtime`.
#[derive(Clone, Copy)]
pub(crate) struct Now {
    pub(crate) wall: i64,
    pub(crate) elapsed: i64,
}

impl Now {
    pub(crate) fn read() -> io::Result<Self> {
        let millis = |clock| {
            let (seconds, nanos) = clock_time(clock)?;
            Ok::<_, io::Error>(seconds * 1000 + nanos / 1_000_000)
        };
        Ok(Self {
            wall: millis(Clock::Realtime)?,
            elapsed: millis(Clock::BootTime)?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Target {
    Sender(u64),
    Listener(u32),
}

struct Armed {
    target: Target,
    kind: i32,
    trigger: i64,
    /// Elapsed time before which r1 fires nothing an app just asked for.
    earliest: i64,
    interval: i64,
    clock: Option<(i64, Option<u64>)>,
}

impl Armed {
    /// How long is left, in milliseconds.
    fn left(&self, now: Now) -> i64 {
        let clock = if self.kind <= RTC {
            now.wall
        } else {
            now.elapsed
        };
        (self.trigger.saturating_sub(clock)).max(self.earliest - now.elapsed)
    }
}

#[derive(Default)]
pub(super) struct Alarms {
    armed: Vec<Armed>,
    pub(super) exact: ExactAlarms,
}

impl Alarms {
    /// The targets that are due, oldest first. A repeating alarm stays.
    pub(super) fn due(&mut self, now: Now) -> Vec<Target> {
        let mut due = Vec::new();
        self.armed.retain_mut(|alarm| {
            let left = alarm.left(now);
            if left > 0 {
                return true;
            }
            due.push((left, alarm.target));
            if alarm.interval > 0 {
                let missed = -left / alarm.interval + 1;
                alarm.trigger = (alarm.trigger).saturating_add(missed * alarm.interval);
            }
            alarm.interval > 0
        });
        due.sort_by_key(|(left, _)| *left);
        due.into_iter().map(|(_, target)| target).collect()
    }

    pub(super) fn next(&self, now: Now) -> Option<Instant> {
        let left = self.armed.iter().map(|alarm| alarm.left(now)).min()?;
        // Wake once a day at most, whatever the app asked for.
        let left = left.clamp(0, 86_400_000) as u64;
        Instant::now().checked_add(Duration::from_millis(left))
    }

    fn remove<A: App>(&mut self, app: &A, matches: impl Fn(&Target) -> bool) {
        self.armed.retain(|alarm| {
            if !matches(&alarm.target) {
                return true;
            }
            if let Target::Listener(handle) = alarm.target
                && let Err(error) = app.forget(handle, false)
            {
                note(format_args!("alarm: release listener: {error}"));
            }
            false
        });
    }

    pub(super) fn clear<A: App>(&mut self, app: &A) {
        self.remove(app, |_| true);
    }

    pub(super) fn died(&mut self, cookie: u64) -> Option<u32> {
        let at = (self.armed.iter()).position(
            |alarm| matches!(alarm.target, Target::Listener(h) if u64::from(h) == cookie),
        )?;
        self.armed.swap_remove(at);
        u32::try_from(cookie).ok()
    }
}

/// `doAlarm` of a listener, which confirms through `COMPLETE_NODE`.
pub(super) fn notify<A: App>(app: &A, handle: u32) {
    let mut w = Writer::default();
    let mut objects = Vec::new();
    w.interface(LISTENER);
    push_binder(&mut w, &mut objects, ALARM_COMPLETE_NODE);
    let sent = app.send(handle, 1, Parcel::new(w.bytes, objects));
    if let Err(error) = sent.and(app.forget(handle, false)) {
        note(format_args!("alarm: listener: {error}"));
    }
}

/// Whether r1 lets the package set exact alarms.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ExactAlarms {
    /// `isExactAlarmChangeEnabled`: apps before S need no permission.
    pub(crate) restricted: bool,
    /// `hasUseExactAlarmInternal`, or `hasScheduleExactAlarmInternal`, which
    /// follows the consent of the user in Aether Settings.
    pub(crate) granted: bool,
}

pub(super) fn known(code: u32) -> bool {
    matches!(code, SET..=HAS_SCHEDULE_EXACT)
}

fn security(reason: impl Into<String>) -> Refusal {
    Refusal::Exception(EX_SECURITY, reason.into())
}

fn owned(name: Option<&str>, package: &str, uid: u32) -> Result<(), Refusal> {
    if name == Some(package) {
        Ok(())
    } else {
        Err(security(format!(
            "Package {} does not belong to the calling uid {uid}",
            name.unwrap_or("null")
        )))
    }
}

/// The target of a `PendingIntent`, which only the session creates.
fn sender(request: &mut Reader<'_>) -> Result<u64, Refusal> {
    match request.nullable_local_binder().map_err(malformed)? {
        Some(node) if node >= FIRST_SENDER_NODE => Ok(node),
        _ => Err(malformed(io::ErrorKind::InvalidData.into())),
    }
}

fn present(request: &mut Reader<'_>) -> Result<bool, Refusal> {
    match request.i32().map_err(malformed)? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(malformed(io::ErrorKind::InvalidData.into())),
    }
}

fn operation(request: &mut Reader<'_>) -> Result<Option<u64>, Refusal> {
    present(request)?.then(|| sender(request)).transpose()
}

fn set<A: App>(
    alarms: &mut Alarms,
    app: &A,
    call: &Call<'_>,
    package: &str,
    request: &mut Reader<'_>,
) -> Result<(), Refusal> {
    let name = request.nullable_string().map_err(malformed)?;
    let kind = request.i32().map_err(malformed)?;
    let trigger = request.i64().map_err(malformed)?;
    let window = request.i64().map_err(malformed)?;
    let interval = request.i64().map_err(malformed)?;
    let flags = request.i32().map_err(malformed)?;
    let operation = operation(request)?;
    let handle = request.nullable_handle().map_err(malformed)?;
    let listener = handle.is_some();
    request.nullable_string().map_err(malformed)?; // listener tag
    owned(name.as_deref(), package, call.uid)?;
    if present(request)? {
        return Err(security("AlarmManager.set: UPDATE_DEVICE_STATS"));
    }
    let clock = present(request)?;
    let mut shown = None;
    if clock {
        let time = request.i64().map_err(malformed)?;
        // writeParcelable: the class name, then the PendingIntent.
        let show = match request.nullable_string().map_err(malformed)?.as_deref() {
            None => None,
            Some(PENDING_INTENT) => Some(sender(request)?),
            Some(_) => return Err(malformed(io::ErrorKind::InvalidData.into())),
        };
        shown = Some((time, show));
    }
    finish(request)?;
    let illegal = |reason: String| Refusal::Exception(EX_ILLEGAL_ARGUMENT, reason);
    if interval != 0 && listener {
        return Err(illegal("Repeating alarms cannot use AlarmReceivers".into()));
    }
    if flags & FLAG_PRIORITIZE != 0 {
        return Err(security(
            "AlarmManager.setPrioritized: SCHEDULE_PRIORITIZED_ALARM",
        ));
    }
    if (window == 0 || clock) && alarms.exact.restricted && !listener && !alarms.exact.granted {
        return Err(security(format!(
            "Caller {package} needs to hold android.permission.SCHEDULE_EXACT_ALARM or \
             android.permission.USE_EXACT_ALARM to set exact alarms."
        )));
    }
    let target = match (operation, handle) {
        (Some(node), None) => Target::Sender(node),
        (None, Some(handle)) => Target::Listener(handle),
        _ => return Ok(()), // r1 ignores neither and both
    };
    if !(0..=ELAPSED_REALTIME).contains(&kind) {
        return Err(illegal(format!("Invalid alarm type {kind}")));
    }
    let now = Now::read().map_err(|error| unanswered(error.to_string()))?;
    // set is the sole insertion path. Each target has at most one alarm.
    // Append a replacement last so ties still fire in registration order.
    if let Some(at) = alarms.armed.iter().position(|alarm| alarm.target == target) {
        alarms.armed.remove(at);
    } else if let Target::Listener(handle) = target {
        (app.watch(handle)).map_err(|_| unanswered("dead alarm listener"))?;
    }
    if alarms.armed.len() >= MAX_ALARMS_PER_UID {
        if let Target::Listener(handle) = target {
            let _ = app.forget(handle, false);
        }
        return Err(Refusal::Exception(
            EX_ILLEGAL_STATE,
            format!("Maximum limit of concurrent alarms {MAX_ALARMS_PER_UID} reached"),
        ));
    }
    #[cfg(feature = "counter-audit")]
    note(format_args!(
        "alarm: set {target:?} type={kind} in={} interval={interval} clock={clock}",
        trigger - if kind <= RTC { now.wall } else { now.elapsed }
    ));
    alarms.armed.push(Armed {
        target,
        kind,
        trigger: trigger.max(0),
        earliest: now.elapsed + MIN_FUTURITY,
        interval: match interval {
            ..=0 => 0,
            _ => interval.clamp(MIN_INTERVAL, MAX_INTERVAL),
        },
        clock: shown,
    });
    Ok(())
}

const PENDING_INTENT: &str = "android.app.PendingIntent";

pub(super) fn answer<A: App>(
    alarms: &mut Alarms,
    app: &A,
    call: &Call<'_>,
    package: &str,
    request: &mut Reader<'_>,
    reply: &mut Writer,
    offsets: &mut Vec<u64>,
) -> Result<(), Refusal> {
    match call.code {
        SET => return set(alarms, app, call, package, request),
        SET_TIME | SET_TIME_ZONE => {
            return Err(security("the session cannot change the clock"));
        }
        REMOVE => {
            let node = operation(request)?;
            let handle = request.nullable_handle().map_err(malformed)?;
            finish(request)?;
            alarms.remove(app, |target| match target {
                Target::Sender(sender) => Some(*sender) == node,
                Target::Listener(listener) => Some(*listener) == handle,
            });
            return Ok(());
        }
        REMOVE_ALL => {
            let name = request.nullable_string().map_err(malformed)?;
            owned(name.as_deref(), package, call.uid)?;
            finish(request)?;
            alarms.clear(app);
            return Ok(());
        }
        GET_NEXT_WAKE_FROM_IDLE => {
            reply.i64(i64::MAX);
        }
        GET_NEXT_ALARM_CLOCK => {
            if !matches!(request.i32().map_err(malformed)?, 0 | USER_CURRENT) {
                return Err(security("another user"));
            }
            match alarms.armed.iter().filter_map(|alarm| alarm.clock).min() {
                Some((time, show)) => {
                    reply.i32(1).i64(time);
                    match show {
                        Some(node) => {
                            reply.string(PENDING_INTENT);
                            push_binder(reply, offsets, node);
                        }
                        None => {
                            reply.i32(-1);
                        }
                    }
                }
                None => {
                    reply.i32(0);
                }
            }
        }
        CAN_SCHEDULE_EXACT => {
            let name = request.nullable_string().map_err(malformed)?;
            owned(name.as_deref(), package, call.uid)?;
            reply.i32(i32::from(!alarms.exact.restricted || alarms.exact.granted));
        }
        // hasScheduleExactAlarm is about the permission nobody granted.
        _ => {
            let name = request.nullable_string().map_err(malformed)?;
            owned(name.as_deref(), package, call.uid)?;
            if request.i32().map_err(malformed)? != 0 {
                return Err(security("another user"));
            }
            reply.i32(0);
        }
    }
    finish(request)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn armed(target: Target, kind: i32, trigger: i64, interval: i64) -> Armed {
        Armed {
            target,
            kind,
            trigger,
            earliest: 5_000,
            interval,
            clock: None,
        }
    }

    #[test]
    fn each_alarm_follows_its_own_clock_and_never_fires_early() {
        let (wall, elapsed) = (Target::Sender(1), Target::Listener(2));
        let mut alarms = Alarms {
            armed: vec![
                armed(wall, 0, 1_000_010_000, 0),
                armed(elapsed, 3, 0, 60_000),
            ],
            ..Default::default()
        };
        let at = |wall, elapsed| Now { wall, elapsed };
        assert_eq!(alarms.due(at(1_000_009_999, 4_999)), []);
        // Asked for the past, it still waits what r1 makes every app wait.
        assert_eq!(alarms.due(at(1_000_009_999, 5_000)), [elapsed]);
        // The wall clock went forward. The oldest one comes first.
        assert_eq!(alarms.due(at(1_000_010_000, 200_000)), [elapsed, wall]);
        // It repeats once, not once for each missed interval.
        assert_eq!(alarms.due(at(1_000_010_000, 200_001)), []);
        assert_eq!(alarms.due(at(1_000_010_000, 240_000)), [elapsed]);
        assert_eq!(alarms.armed.len(), 1);
        assert_eq!(alarms.died(7), None);
        assert_eq!(alarms.died(2), Some(2));
        assert!(alarms.next(at(0, 0)).is_none());
    }
}
