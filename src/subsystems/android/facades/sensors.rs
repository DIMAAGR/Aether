//! `sensorservice` of a computer without motion or environment sensors.
//! Without the service, `SensorManager` waits for it for six minutes on the
//! thread that asked. An empty list is what r1 answers without sensors.
use super::*;

pub(super) const DESCRIPTOR: &str = "android.gui.SensorServer";
pub(super) const GET_SENSOR_LIST: u32 = 1;
pub(super) const GET_DYNAMIC_SENSOR_LIST: u32 = 4;
pub(super) const GET_RUNTIME_SENSOR_LIST: u32 = 7;

pub(super) fn known(code: u32) -> bool {
    matches!(
        code,
        GET_SENSOR_LIST | GET_DYNAMIC_SENSOR_LIST | GET_RUNTIME_SENSOR_LIST
    )
}

/// The native reply has no exception header. The zero that the caller of this
/// function already wrote is the number of sensors.
pub(super) fn answer(call: &Call<'_>, request: &mut Reader<'_>) -> Result<(), Refusal> {
    request.nullable_string().map_err(malformed)?;
    if call.code == GET_RUNTIME_SENSOR_LIST {
        request.i32().map_err(malformed)?; // virtual device
    }
    finish(request)
}
