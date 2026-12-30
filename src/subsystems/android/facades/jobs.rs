//! `JobScheduler`, answered by the activity authority. Only which calls exist.

pub(super) use crate::core::constants::android::interfaces::JOB_SCHEDULER as DESCRIPTOR;

pub(super) fn known(code: u32) -> bool {
    matches!(code, 1 | 2 | 4..=11)
}
