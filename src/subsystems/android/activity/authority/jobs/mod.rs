//! `JobSchedulerService` for the app of a session with a window (ADR 118).
//!
//! A job runs while the app is open, when its delay, deadline, network and
//! charge allow it. It ends with the session, as r1 ends it with a force
//! stop. Nothing here polls: the session wakes for the next time a job names
//! and for a change of the network.

use crate::core::constants::android::parcel::EX_NULL_POINTER;
use crate::core::constants::android::version::UPSIDE_DOWN_CAKE;

use super::services::Holder;
use super::*;
use crate::android::{
    binder::bundle::PrivateExtras,
    facades::{Capabilities, Now},
};
use std::{cell::RefCell, time::Duration};

mod constraints;
mod execution;
mod protocol;

/// One `IJobCallback` for each run, never used again.
pub(super) const FIRST_JOB_NODE: u64 = 1 << 38;
const LAST_JOB_NODE: u64 = 1 << 39;

use crate::core::constants::android::interfaces::JOB_SCHEDULER as DESCRIPTOR;
const SCHEDULE: u32 = 1;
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
const RESULT_SUCCESS: i32 = 1;
const REASON_EXECUTING: i32 = -1;
const REASON_INVALID_JOB_ID: i32 = -2;
const REASON_UNDEFINED: i32 = 0;
const REASON_CONNECTIVITY: i32 = 6;
const REASON_DEVICE_IDLE: i32 = 8;
const REASON_MINIMUM_LATENCY: i32 = 9;

const JOB_INFO: &str = "android.app.job.JobInfo";
const COMPONENT: &str = "android.content.ComponentName";
use crate::core::constants::android::permission::BIND_JOB_SERVICE;
use crate::core::constants::android::permission::RECEIVE_BOOT_COMPLETED as BOOT_COMPLETED;
use crate::core::constants::android::permission::ACCESS_NETWORK_STATE as NETWORK_STATE;

const CONSTRAINT_DEVICE_IDLE: i32 = 1 << 2;
const FLAG_EXPEDITED: i32 = 1 << 4;
const FLAG_USER_INITIATED: i32 = 1 << 5;
const BACKOFF_LINEAR: i32 = 0;

/// `JobSchedulerService.MAX_JOBS_PER_APP`.
const MAX_JOBS: usize = 150;
/// `JobConcurrencyManager` on a device with this much memory.
const MAX_RUNNING: usize = 16;
const MINUTE: i64 = 60_000;
/// `JobInfo.MIN_BACKOFF_MILLIS` and `MAX_BACKOFF_DELAY_MILLIS`.
const BACKOFF: std::ops::RangeInclusive<i64> = 10_000..=5 * 60 * MINUTE;
const MIN_PERIOD: i64 = 15 * MINUTE;
const MIN_FLEX: i64 = 5 * MINUTE;
/// `RUNTIME_FREE_QUOTA_MAX_LIMIT_MS`, then `OP_TIMEOUT_MILLIS` to stop.
const MAX_RUN: i64 = 30 * MINUTE;
const STOP_TIMEOUT: i64 = 8_000;

const SERVICE: &str = "android.app.job.IJobService";
const START_JOB: u32 = 1;
const STOP_JOB: u32 = 2;

const CALLBACK: &str = "android.app.job.IJobCallback";
const ACKNOWLEDGE_START: u32 = 3;
const ACKNOWLEDGE_STOP: u32 = 4;
const DEQUEUE_WORK: u32 = 5;
const COMPLETE_WORK: u32 = 6;
const JOB_FINISHED: u32 = 7;
const SET_NOTIFICATION: u32 = 10;

/// `JobParameters.STOP_REASON_*` with its `INTERNAL_STOP_REASON_*`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    Cancelled,
    Timeout,
    Network,
}

struct Run {
    id: u64,
    /// The `IJobService`, once the service gave it.
    service: Option<u32>,
    /// When it has run for too long, or did not stop.
    until: i64,
    stopping: Option<Stop>,
}

/// What the app asked, as it wrote it and as it is read.
#[derive(Default)]
struct Asked {
    parcel: Vec<u8>,
    id: i32,
    extras: PrivateExtras,
    transient: PrivateExtras,
    component: (String, String),
    constraints: i32,
    network: Option<Capabilities>,
    latency: i64,
    deadline: Option<i64>,
    /// The interval and how much of its end the job may use.
    period: Option<(i64, i64)>,
    persisted: bool,
    backoff: (i64, i32),
    flags: i32,
}

struct Job {
    namespace: Option<String>,
    asked: Asked,
    /// In `SystemClock.elapsedRealtime`.
    earliest: i64,
    latest: Option<i64>,
    failures: u32,
    run: Option<Run>,
}

#[derive(Default)]
pub(super) struct Jobs {
    all: Vec<Job>,
    issued: u64,
    /// What the services told of the connections of these runs.
    news: RefCell<Vec<(u64, Option<u32>)>>,
}

pub(super) fn owns(node: u64) -> bool {
    (FIRST_JOB_NODE..LAST_JOB_NODE).contains(&node)
}

pub(super) fn known(code: u32) -> bool {
    matches!(code, 1..=SET_NOTIFICATION | PING | INTERFACE)
}

impl Jobs {
    pub(super) fn tell(&self, id: u64, service: Option<u32>) {
        self.news.borrow_mut().push((id, service));
    }

    /// `getPendingJobs`: with the ones that run, without the replaced ones.
    fn pending(&self) -> impl Iterator<Item = &Job> {
        self.all.iter().filter(|job| !job.cancelled())
    }

    fn running(&self, id: u64) -> Option<usize> {
        let same = |job: &Job| job.run.as_ref().is_some_and(|run| run.id == id);
        self.all.iter().position(same)
    }
}

fn denied(reason: &str) -> Refusal {
    Refusal::Exception(EX_SECURITY, reason.into())
}

fn elapsed() -> Result<i64, Refusal> {
    let now = Now::read().map_err(|error| unanswered(error.to_string()))?;
    Ok(now.elapsed)
}
