//! `JobScheduler`, answered by the activity authority. Only which calls exist.

pub(super) const DESCRIPTOR: &str = "android.app.job.IJobScheduler";

pub(super) fn known(code: u32) -> bool {
    matches!(code, 1 | 2 | 4..=11)
}
