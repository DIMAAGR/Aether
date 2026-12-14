//! The device-free branch of AudioFlinger::setParameters, Android 15 r1.
//! This endpoint has no HAL grants. No setting can reach a host device.
use super::{Call, Reader, system_server};

pub(super) const NODE: u64 = 2;
pub(super) const NAME: &str = "media.audio_flinger";
pub(super) const DESCRIPTOR: &str = "android.media.IAudioFlingerService";
pub(super) const REGISTER: u32 = 23;
pub(super) const SET_PARAMETERS: u32 = 21;
const PERMISSION_DENIED: i32 = -1;
const BAD_VALUE: i32 = -22;
const INVALID_OPERATION: i32 = -38;
const NO_INIT: i32 = -19;

// AudioFlingerServerAdapter uses Status::fromStatusT. Errors are sent as
// TF_STATUS_CODE, not as a normal AIDL reply with an exception header.
pub(super) fn without_hal(call: &Call<'_>) -> i32 {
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
    let (Ok(io), Ok(parameters)) = (input.i32(), input.string()) else {
        return BAD_VALUE;
    };
    if !input.is_empty() {
        return BAD_VALUE;
    }
    if io != 0
        || !matches!(
            parameters.as_str(),
            "BT_SCO=off" | "A2dpSuspended=false" | "LeAudioSuspended=false"
        )
    {
        return INVALID_OPERATION;
    }
    // AUDIO_IO_HANDLE_NONE iterates every opened device. The initial NO_INIT
    // survives when there are none. These keys have no local side effects.
    eprintln!("audio: {parameters} NO_INIT");
    NO_INIT
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::binder::wire::Writer;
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
            assert_eq!(without_hal(&call), expected);
            call.objects = &[0];
            assert_eq!(without_hal(&call), BAD_VALUE);
            call.security_context = b"u:r:shell:s0\0";
            assert_eq!(without_hal(&call), PERMISSION_DENIED);
        }
    }
}
