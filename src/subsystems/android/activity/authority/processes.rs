//! What `ActivityManager` tells an app about the device memory and about its
//! own processes. It sees none of another app, as in r1 since API 22.
use super::*;
use crate::platforms::memory_pressure::{HostMemory, PressureLevel};

pub(super) const GET_MEMORY_INFO: u32 = 78;
pub(super) const GET_RUNNING_APP_PROCESSES: u32 = 87;

/// The levels of the reference on 2026-12-22, for a device of this class.
const LOW_MEMORY: i64 = 0x0d80_0000;
const VISIBLE_APP: i64 = 0x05a0_0000;
const FOREGROUND_APP: i64 = 0x0480_0000;

const IMPORTANCE_FOREGROUND: i32 = 100;
const IMPORTANCE_SERVICE: i32 = 300;
const PROCESS_STATE_TOP: i32 = 2;
const PROCESS_STATE_SERVICE: i32 = 10;

pub(super) fn answers(code: u32) -> bool {
    matches!(code, GET_MEMORY_INFO | GET_RUNNING_APP_PROCESSES)
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(super) fn process_call(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        request.interface(ACTIVITY_MANAGER).map_err(malformed)?;
        finish(request)?;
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
        let processes: Vec<_> = std::iter::once(own)
            .chain(self.companions.processes())
            .collect();
        reply.i32(processes.len() as i32);
        for (name, pid) in processes {
            let main = pid == self.start.pid;
            let (importance, state) = if main {
                (IMPORTANCE_FOREGROUND, PROCESS_STATE_TOP)
            } else {
                (IMPORTANCE_SERVICE, PROCESS_STATE_SERVICE)
            };
            reply.i32(1).string(name);
            reply.i32(pid as i32).i32(self.start.uid as i32);
            reply.i32(1).string(&bind.package_name);
            reply
                .i32(-1) // no package dependencies
                .i32(0) // flags
                .i32(0) // last trim level
                .i32(importance)
                .i32(0) // LRU position, for background processes
                .i32(0)
                .i32(0); // no other process keeps it important
            reply.i32(-1); // ComponentName.writeToParcel(null)
            reply
                .i32(0)
                .i32(state)
                .i32(i32::from(main)) // focused
                .i64(0);
        }
        Ok(())
    }
}
