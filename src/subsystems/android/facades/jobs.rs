//! `JobScheduler` of a session that runs no job. A request is refused with
//! the result r1 has for it, `RESULT_FAILURE`, so no app counts on work that
//! will not happen. Nothing is ever pending.
use super::*;

pub(super) const DESCRIPTOR: &str = "android.app.job.IJobScheduler";
pub(super) const SCHEDULE: u32 = 1;
const ENQUEUE: u32 = 2;
const CANCEL: u32 = 4;
const CANCEL_ALL: u32 = 5;
const CANCEL_ALL_IN_NAMESPACE: u32 = 6;
const GET_ALL_PENDING: u32 = 7;
const GET_ALL_PENDING_IN_NAMESPACE: u32 = 8;
const GET_PENDING: u32 = 9;
const GET_PENDING_REASON: u32 = 10;
const CAN_RUN_USER_INITIATED: u32 = 11;

const RESULT_FAILURE: i32 = 0;
const PENDING_JOB_REASON_INVALID_JOB_ID: i32 = -2;

pub(super) fn known(code: u32) -> bool {
    matches!(code, SCHEDULE | ENQUEUE | CANCEL..=CAN_RUN_USER_INITIATED)
}

pub(super) fn answer(
    call: &Call<'_>,
    package: &str,
    request: &mut Reader<'_>,
    reply: &mut Writer,
) -> Result<(), Refusal> {
    if matches!(call.code, SCHEDULE | ENQUEUE) {
        request.nullable_string().map_err(malformed)?; // namespace
        if request.i32().map_err(malformed)? != 1 {
            return Err(Refusal::Exception(EX_NULL_POINTER, "null job".into()));
        }
        // The JobInfo is not read: whatever it asks for is not going to run.
        eprintln!(
            "jobs: not scheduled, no job runs in the session uid={}",
            call.uid
        );
        reply.i32(RESULT_FAILURE);
        return Ok(());
    }
    if !matches!(call.code, CANCEL_ALL | GET_ALL_PENDING) {
        let name = request.nullable_string().map_err(malformed)?;
        if call.code == CAN_RUN_USER_INITIATED && name.as_deref() != Some(package) {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "job package outside session".into(),
            ));
        }
    }
    if matches!(call.code, CANCEL | GET_PENDING | GET_PENDING_REASON) {
        request.i32().map_err(malformed)?; // job id
    }
    finish(request)?;
    if !call.objects.is_empty() {
        return Err(malformed(io::ErrorKind::InvalidData.into()));
    }
    match call.code {
        CANCEL | CANCEL_ALL | CANCEL_ALL_IN_NAMESPACE => {}
        // A non-null, empty ParceledListSlice.
        GET_ALL_PENDING_IN_NAMESPACE => {
            reply.i32(1).i32(0);
        }
        GET_PENDING_REASON => {
            reply.i32(PENDING_JOB_REASON_INVALID_JOB_ID);
        }
        // An empty map, a null job or false.
        _ => {
            reply.i32(0);
        }
    }
    Ok(())
}
