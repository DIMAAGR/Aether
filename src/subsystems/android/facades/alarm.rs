//! `AlarmManager` of a session that fires no alarm. Requests go through the
//! checks of r1 `AlarmManagerService`, so an app sees the refusals it would
//! see on a device. What passes is reported and dropped: nothing is armed.
use super::*;
use crate::android::activity::authority::FIRST_SENDER_NODE;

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
fn sender(request: &mut Reader<'_>) -> Result<(), Refusal> {
    match request.nullable_local_binder().map_err(malformed)? {
        Some(node) if node >= FIRST_SENDER_NODE => Ok(()),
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

fn operation(request: &mut Reader<'_>) -> Result<bool, Refusal> {
    let operation = present(request)?;
    if operation {
        sender(request)?;
    }
    Ok(operation)
}

fn set(
    exact: ExactAlarms,
    call: &Call<'_>,
    package: &str,
    request: &mut Reader<'_>,
) -> Result<(), Refusal> {
    let name = request.nullable_string().map_err(malformed)?;
    let kind = request.i32().map_err(malformed)?;
    request.i64().map_err(malformed)?; // trigger time
    let window = request.i64().map_err(malformed)?;
    let interval = request.i64().map_err(malformed)?;
    let flags = request.i32().map_err(malformed)?;
    let operation = operation(request)?;
    let listener = request.nullable_handle().map_err(malformed)?.is_some();
    request.nullable_string().map_err(malformed)?; // listener tag
    owned(name.as_deref(), package, call.uid)?;
    if present(request)? {
        return Err(security("AlarmManager.set: UPDATE_DEVICE_STATS"));
    }
    let clock = present(request)?;
    if clock {
        request.i64().map_err(malformed)?;
        // writeParcelable: the class name, then the PendingIntent.
        match request.nullable_string().map_err(malformed)?.as_deref() {
            None => {}
            Some("android.app.PendingIntent") => sender(request)?,
            Some(_) => return Err(malformed(io::ErrorKind::InvalidData.into())),
        }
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
    if (window == 0 || clock) && exact.restricted && !listener && !exact.granted {
        return Err(security(format!(
            "Caller {package} needs to hold android.permission.SCHEDULE_EXACT_ALARM or \
             android.permission.USE_EXACT_ALARM to set exact alarms."
        )));
    }
    if operation == listener {
        return Ok(()); // r1 ignores neither and both
    }
    if !(0..=ELAPSED_REALTIME).contains(&kind) {
        return Err(illegal(format!("Invalid alarm type {kind}")));
    }
    eprintln!(
        "alarm: not armed, no alarm fires in the session uid={} clock={clock}",
        call.uid
    );
    Ok(())
}

pub(super) fn answer(
    exact: ExactAlarms,
    call: &Call<'_>,
    package: &str,
    request: &mut Reader<'_>,
    reply: &mut Writer,
) -> Result<(), Refusal> {
    match call.code {
        SET => return set(exact, call, package, request),
        SET_TIME | SET_TIME_ZONE => {
            return Err(security("the session cannot change the clock"));
        }
        REMOVE => {
            operation(request)?;
            request.nullable_handle().map_err(malformed)?;
        }
        REMOVE_ALL => {
            let name = request.nullable_string().map_err(malformed)?;
            owned(name.as_deref(), package, call.uid)?;
        }
        GET_NEXT_WAKE_FROM_IDLE => {
            reply.i64(i64::MAX);
        }
        GET_NEXT_ALARM_CLOCK => {
            if !matches!(request.i32().map_err(malformed)?, 0 | USER_CURRENT) {
                return Err(security("another user"));
            }
            reply.i32(0);
        }
        CAN_SCHEDULE_EXACT => {
            let name = request.nullable_string().map_err(malformed)?;
            owned(name.as_deref(), package, call.uid)?;
            reply.i32(i32::from(!exact.restricted || exact.granted));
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
