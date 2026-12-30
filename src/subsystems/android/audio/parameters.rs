//! The device-free branch of AudioFlinger::setParameters, Android 15 r1.
//! This endpoint has no HAL grants. No setting can reach a host device.

use crate::core::constants::android::binder::INVALID_OPERATION;

use super::{Call, Reader, note, system_server};

pub(super) const NODE: u64 = 2;
pub(super) const NAME: &str = "media.audio_flinger";
pub(super) const DESCRIPTOR: &str = "android.media.IAudioFlingerService";
pub(super) const REGISTER: u32 = 23;
pub(super) const SET_BALANCE: u32 = 11;
pub(super) const SET_MIC_MUTE: u32 = 18;
pub(super) const GET_MIC_MUTE: u32 = 19;
pub(super) const SET_PARAMETERS: u32 = 21;
use crate::core::constants::android::binder::PERMISSION_DENIED;
use crate::core::constants::android::status::BAD_VALUE;
const NO_INIT: i32 = -19;

// AudioFlingerServerAdapter uses Status::fromStatusT. Errors are sent as
// TF_STATUS_CODE, not as a normal AIDL reply with an exception header.
pub(super) fn without_hal(call: &Call<'_>, screen: &mut u32) -> i32 {
    if !system_server(call) {
        return PERMISSION_DENIED;
    }
    let mut input = Reader::new(call.parcel);
    if input.interface(DESCRIPTOR).is_err() {
        return PERMISSION_DENIED;
    }
    if !call.objects.is_empty() {
        return BAD_VALUE;
    }
    if matches!(call.code, SET_BALANCE | SET_MIC_MUTE) {
        let Ok(value) = input.i32() else {
            return BAD_VALUE;
        };
        if !input.is_empty() || (call.code == SET_MIC_MUTE && !matches!(value, 0 | 1)) {
            return BAD_VALUE;
        }
        // AudioFlinger::initCheck fails before any changes without primary HAL.
        note(format_args!(
            "audio: no primary HAL method={} NO_INIT",
            call.code
        ));
        return NO_INIT;
    }
    let (Ok(io), Ok(parameters)) = (input.i32(), input.string()) else {
        return BAD_VALUE;
    };
    if !input.is_empty() {
        return BAD_VALUE;
    }
    if io != 0 {
        return INVALID_OPERATION;
    }
    match parameters.as_str() {
        "BT_SCO=off" | "A2dpSuspended=false" | "LeAudioSuspended=false" => {}
        "screen_state=on" | "screen_state=off" => {
            // AudioFlinger r1, setParameters. The service serializes calls
            // through &mut Policy. Bit 0 is off, bits 1..31 count transitions.
            let off = u32::from(parameters == "screen_state=off");
            if *screen & 1 != off {
                *screen = (*screen & !1).wrapping_add(2) | off;
            }
        }
        _ => return INVALID_OPERATION,
    }
    // Global parameters update local state even when no HAL can accept them.
    note(format_args!("audio: {parameters} NO_INIT"));
    NO_INIT
}

pub(super) const SET_MEMORY: u32 = 47;

#[derive(Debug, PartialEq)]
pub(super) struct Memory {
    low_ram: bool,
    total: i64,
    client_heap_bytes: usize,
}

// AudioFlinger.cpp setLowRamDevice: this is a limit, not an allocation.
pub(super) fn configure_memory(call: &Call<'_>, state: &mut Option<Memory>) -> Result<(), i32> {
    if !system_server(call) {
        return Err(PERMISSION_DENIED);
    }
    let mut input = Reader::new(call.parcel);
    input.interface(DESCRIPTOR).map_err(|_| PERMISSION_DENIED)?;
    let low_ram = match input.i32() {
        Ok(0) => false,
        Ok(1) => true,
        _ => return Err(BAD_VALUE),
    };
    let total = input.i64().map_err(|_| BAD_VALUE)?;
    if !call.objects.is_empty() || !input.is_empty() {
        return Err(BAD_VALUE);
    }
    if state.is_some() {
        return Err(INVALID_OPERATION);
    }
    let mib = if low_ram {
        1
    } else {
        match total >> 30 {
            ..=1 => 4,
            2 => 8,
            3 => 16,
            _ => 32,
        }
    };
    *state = Some(Memory {
        low_ram,
        total,
        client_heap_bytes: mib << 20,
    });
    note(format_args!(
        "audio: memory low_ram={low_ram} total={total} heap_mib={mib}"
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::binder::wire::Writer;
    #[test]
    fn memory_budget_is_privileged_and_set_once_at_android_thresholds() {
        for (low, gib, expected) in [
            (true, 8, 1),
            (false, 1, 4),
            (false, 2, 8),
            (false, 3, 16),
            (false, 4, 32),
        ] {
            let mut w = Writer::default();
            w.interface(DESCRIPTOR).i32(i32::from(low)).i64(gib << 30);
            let mut tx = Call {
                node: NODE,
                pid: 1,
                uid: 2000,
                security_context: b"u:r:shell:s0\0",
                code: SET_MEMORY,
                parcel: &w.bytes,
                objects: &[],
            };
            let mut state = None;
            assert_eq!(configure_memory(&tx, &mut state), Err(PERMISSION_DENIED));
            tx.uid = 1000;
            tx.security_context = b"u:r:system_server:s0\0";
            tx.parcel = &w.bytes[..w.bytes.len() - 1];
            assert_eq!(configure_memory(&tx, &mut state), Err(BAD_VALUE));
            tx.parcel = &w.bytes;
            configure_memory(&tx, &mut state).unwrap();
            assert_eq!(configure_memory(&tx, &mut state), Err(INVALID_OPERATION));
            assert_eq!(state.unwrap().client_heap_bytes, expected << 20);
        }
    }
    #[test]
    fn screen_state_is_local_even_when_no_device_accepts_the_change() {
        let mut screen = 0;
        for (io, key, expected, state) in [
            (0, "screen_state=on", NO_INIT, 0),
            (0, "screen_state=off", NO_INIT, 3),
            (0, "screen_state=off", NO_INIT, 3),
            (1, "screen_state=on", INVALID_OPERATION, 3),
            (0, "screen_state=on;x=y", INVALID_OPERATION, 3),
            (0, "screen_state=on", NO_INIT, 4),
        ] {
            let mut w = Writer::default();
            w.interface(DESCRIPTOR).i32(io).string(key);
            let mut call = Call {
                node: NODE,
                pid: 1,
                uid: 1000,
                security_context: b"u:r:system_server:s0\0",
                code: SET_PARAMETERS,
                parcel: &w.bytes,
                objects: &[],
            };
            let before = screen;
            call.uid = 2000;
            assert_eq!(without_hal(&call, &mut screen), PERMISSION_DENIED);
            assert_eq!(screen, before);
            call.uid = 1000;
            assert_eq!(without_hal(&call, &mut screen), expected);
            assert_eq!(screen, state);
        }
    }

    #[test]
    fn no_device_accepts_parameters_and_only_the_server_may_try() {
        for (io, key, expected) in [
            (0, "BT_SCO=off", NO_INIT),
            (0, "BT_SCO=on", INVALID_OPERATION),
            (3, "A2dpSuspended=false", INVALID_OPERATION),
        ] {
            let mut w = Writer::default();
            w.interface(DESCRIPTOR).i32(io).string(key);
            let mut call = Call {
                node: NODE,
                pid: 1,
                uid: 1000,
                security_context: b"u:r:system_server:s0\0",
                code: SET_PARAMETERS,
                parcel: &w.bytes,
                objects: &[],
            };
            assert_eq!(without_hal(&call, &mut 0), expected);
            call.objects = &[0];
            assert_eq!(without_hal(&call, &mut 0), BAD_VALUE);
            call.security_context = b"u:r:shell:s0\0";
            assert_eq!(without_hal(&call, &mut 0), PERMISSION_DENIED);
        }
    }
}
