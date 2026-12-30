//! `PowerManager` of a session on a plugged-in host window: always
//! interactive, never saving power, with no thermal pressure reported.
//! A wake lock is checked and accepted, but it does not keep the Mac awake.
use super::*;

pub(super) const DESCRIPTOR: &str = "android.os.IPowerManager";
pub(super) const IDLE_DESCRIPTOR: &str = "android.os.IDeviceIdleController";
pub(super) const THERMAL_DESCRIPTOR: &str = "android.os.IThermalService";

pub(super) const ACQUIRE_WAKE_LOCK: u32 = 1;
const RELEASE_WAKE_LOCK: u32 = 3;
pub(super) const IS_WAKE_LOCK_LEVEL_SUPPORTED: u32 = 10;
pub(super) const IS_INTERACTIVE: u32 = 17;
const IS_DISPLAY_INTERACTIVE: u32 = 18;
pub(super) const IS_POWER_SAVE_MODE: u32 = 20;
const IS_DEVICE_IDLE_MODE: u32 = 33;
const IS_LIGHT_DEVICE_IDLE_MODE: u32 = 34;

const IS_WHITELISTED_EXCEPT_IDLE: u32 = 16;
pub(super) const IS_WHITELISTED: u32 = 17;

pub(super) const GET_THERMAL_STATUS: u32 = 8;
const GET_THERMAL_HEADROOM: u32 = 11;

pub(super) fn known(node: u64, code: u32) -> bool {
    match node {
        POWER_NODE => matches!(
            code,
            ACQUIRE_WAKE_LOCK
                | RELEASE_WAKE_LOCK
                | IS_WAKE_LOCK_LEVEL_SUPPORTED
                | IS_INTERACTIVE
                | IS_DISPLAY_INTERACTIVE
                | IS_POWER_SAVE_MODE
                | IS_DEVICE_IDLE_MODE
                | IS_LIGHT_DEVICE_IDLE_MODE
        ),
        DEVICE_IDLE_NODE => matches!(code, IS_WHITELISTED_EXCEPT_IDLE | IS_WHITELISTED),
        _ => matches!(code, GET_THERMAL_STATUS | GET_THERMAL_HEADROOM),
    }
}

fn security(reason: &str) -> Refusal {
    Refusal::Exception(EX_SECURITY, reason.into())
}

fn acquire(allowed: bool, package: &str, request: &mut Reader<'_>) -> Result<(), Refusal> {
    let token = request.nullable_handle().map_err(malformed)?;
    request.i32().map_err(malformed)?; // level and flags
    let tag = request.nullable_string().map_err(malformed)?;
    let name = request.nullable_string().map_err(malformed)?;
    if request.i32().map_err(malformed)? != 0 {
        return Err(security("wake lock: UPDATE_DEVICE_STATS")); // WorkSource
    }
    request.nullable_string().map_err(malformed)?; // history tag
    request.i32().map_err(malformed)?; // display
    request.nullable_handle().map_err(malformed)?; // callback
    finish(request)?;
    if token.is_none() || tag.is_none() {
        return Err(Refusal::Exception(
            EX_ILLEGAL_ARGUMENT,
            "wake lock without a token or tag".into(),
        ));
    }
    if name.as_deref() != Some(package) {
        return Err(security("wake lock of another package"));
    }
    if !allowed {
        return Err(security("Neither user nor process has WAKE_LOCK."));
    }
    note(format_args!(
        "power: wake lock accepted, the host may still sleep"
    ));
    Ok(())
}

pub(super) fn answer(
    wake_lock: bool,
    battery_optimization: bool,
    call: &Call<'_>,
    package: &str,
    request: &mut Reader<'_>,
    reply: &mut Writer,
) -> Result<(), Refusal> {
    match (call.node, call.code) {
        (POWER_NODE, ACQUIRE_WAKE_LOCK) => return acquire(wake_lock, package, request),
        (POWER_NODE, RELEASE_WAKE_LOCK) => {
            request.nullable_handle().map_err(malformed)?;
            request.i32().map_err(malformed)?;
            if !wake_lock {
                return Err(security("Neither user nor process has WAKE_LOCK."));
            }
        }
        (POWER_NODE, IS_WAKE_LOCK_LEVEL_SUPPORTED) => {
            // Partial, dim, bright, full, doze and draw. No proximity sensor.
            let level = request.i32().map_err(malformed)?;
            reply.i32(i32::from(matches!(level, 1 | 6 | 10 | 26 | 64 | 128)));
        }
        (POWER_NODE, IS_INTERACTIVE) => {
            reply.i32(1);
        }
        (POWER_NODE, IS_DISPLAY_INTERACTIVE) => {
            reply.i32(i32::from(request.i32().map_err(malformed)? == 0));
        }
        (DEVICE_IDLE_NODE, _) => {
            // Only true when the user explicitly exempted this app from battery optimizations.
            let asked = request.nullable_string().map_err(malformed)?;
            let exempt = battery_optimization && asked.as_deref() == Some(package);
            reply.i32(i32::from(exempt));
        }
        (THERMAL_NODE, GET_THERMAL_HEADROOM) => {
            request.i32().map_err(malformed)?;
            reply.i32(f32::NAN.to_bits() as i32);
        }
        // Power saving, idle modes, and THERMAL_STATUS_NONE.
        _ => {
            reply.i32(0);
        }
    }
    finish(request)
}
