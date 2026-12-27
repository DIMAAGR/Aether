//! What `ActivityManager` tells an app about the device memory and about its
//! own processes. It sees none of another app, as in r1 since API 22.
use super::*;
use crate::platforms::memory_pressure::{HostMemory, PressureLevel};

pub(super) const GET_MEMORY_INFO: u32 = 78;
pub(super) const GET_RUNNING_APP_PROCESSES: u32 = 87;
pub(super) const GET_MY_MEMORY_STATE: u32 = 132;
pub(super) const SET_RENDER_THREAD: u32 = 209;
pub(super) const GET_HISTORICAL_PROCESS_EXIT_REASONS: u32 = 228;
pub(super) const FROZEN_BINDER_TRANSACTION_DETECTED: u32 = 258;

/// The levels of the reference on 2026-12-22, for a device of this class.
const LOW_MEMORY: i64 = 0x0d80_0000;
const VISIBLE_APP: i64 = 0x05a0_0000;
const FOREGROUND_APP: i64 = 0x0480_0000;

const IMPORTANCE_FOREGROUND: i32 = 100;
const IMPORTANCE_SERVICE: i32 = 300;
const PROCESS_STATE_TOP: i32 = 2;
const PROCESS_STATE_SERVICE: i32 = 10;
/// `RunningAppProcessInfo.FLAG_HAS_ACTIVITIES`.
const HAS_ACTIVITIES: i32 = 1 << 2;

pub(super) fn answers(code: u32) -> bool {
    matches!(
        code,
        GET_MEMORY_INFO
            | GET_RUNNING_APP_PROCESSES
            | GET_MY_MEMORY_STATE
            | SET_RENDER_THREAD
            | GET_HISTORICAL_PROCESS_EXIT_REASONS
    )
}

impl<A: App> ActivityAuthority<'_, A> {
    /// `RunningAppProcessInfo` after the name of the process.
    fn write_state(
        &self,
        reply: &mut Writer,
        pid: u32,
        main: bool,
        packages: impl FnOnce(&mut Writer),
    ) {
        let (flags, importance, state) = if main {
            (HAS_ACTIVITIES, IMPORTANCE_FOREGROUND, PROCESS_STATE_TOP)
        } else {
            (0, IMPORTANCE_SERVICE, PROCESS_STATE_SERVICE)
        };
        reply.i32(pid as i32).i32(self.start.uid as i32);
        packages(reply);
        reply
            .i32(-1) // no package dependencies
            .i32(flags)
            .i32(0) // last trim level
            .i32(importance)
            .i32(0) // LRU position, for background processes
            .i32(0)
            .i32(0) // no other process keeps it important
            .i32(-1) // ComponentName.writeToParcel(null)
            .i32(0)
            .i32(state)
            .i32(i32::from(main)) // focused
            .i64(0);
    }

    pub(super) fn process_call(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        request.interface(ACTIVITY_MANAGER).map_err(malformed)?;
        if call.code == SET_RENDER_THREAD {
            // The thread that r1 raises to a real time class of the kernel.
            // Here the Mac schedules it by what it does.
            request.i32().map_err(malformed)?;
            return finish(request);
        }
        if call.code == GET_HISTORICAL_PROCESS_EXIT_REASONS {
            let package = request.nullable_string().map_err(malformed)?;
            let _pid = request.i32().map_err(malformed)?;
            let _max_num = request.i32().map_err(malformed)?;
            let user = request.i32().map_err(malformed)?;
            finish(request)?;
            if user != 0 || !call.objects.is_empty() {
                return Err(Refusal::Exception(
                    EX_SECURITY,
                    "exit reasons outside the admitted session".into(),
                ));
            }
            if let Some(package) = package.as_deref()
                && package != self.start.bind.package_name
            {
                return Err(Refusal::Exception(
                    EX_SECURITY,
                    "exit reasons of another package".into(),
                ));
            }
            // No historical process exit records are persisted across sessions.
            // Empty ParceledListSlice: non-null marker followed by size 0.
            reply.i32(1).i32(0);
            return Ok(());
        }
        finish(request)?;
        if call.code == GET_MY_MEMORY_STATE {
            // The process that asks, whose names the caller already has.
            let main = call.pid == self.start.pid;
            reply.i32(1).i32(-1);
            self.write_state(reply, call.pid, main, |reply| {
                reply.i32(-1); // no packages
            });
            return Ok(());
        }
        if call.code == GET_MEMORY_INFO {
            let host = |e: io::Error| unanswered(format!("memory: {e}"));
            let memory = HostMemory::current().map_err(host)?;
            // Pages of files are given back on demand, as `Cached` is.
            let free = memory.free.saturating_add(memory.file_backed);
            let pressed = PressureLevel::current().map_err(host)? != PressureLevel::Normal;
            reply
                .i32(1)
                .i64(memory.total as i64) // advertised
                .i64(free.min(memory.total) as i64)
                .i64(memory.total as i64)
                .i64(LOW_MEMORY)
                .i32(i32::from(pressed))
                .i64(LOW_MEMORY) // hidden applications
                .i64(LOW_MEMORY) // secondary servers
                .i64(VISIBLE_APP)
                .i64(FOREGROUND_APP);
            return Ok(());
        }
        let bind = &self.start.bind;
        let own = (bind.process_name.as_str(), self.start.pid);
        let processes: Vec<_> = (std::iter::once(own).filter(|_| !self.asleep()))
            .chain(self.companions.processes())
            .collect();
        reply.i32(processes.len() as i32);
        for (name, pid) in processes {
            reply.i32(1).string(name);
            self.write_state(reply, pid, pid == self.start.pid, |reply| {
                reply.i32(1).string(&bind.package_name);
            });
        }
        Ok(())
    }
}
