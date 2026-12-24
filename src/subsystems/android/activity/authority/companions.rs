//! The other processes of the app, those `android:process` names. One starts
//! when a service or receiver declared there is needed, and lives until it
//! ends by itself or the session does. An app that declares none pays nothing.
use super::*;

const MAX_COMPANIONS: usize = 8;
/// What waits for a process that is still starting.
const MAX_QUEUED: usize = 256;

/// A process the composition started, and when.
pub(crate) struct StartedProcess {
    pub(crate) pid: u32,
    pub(crate) elapsed_millis: i64,
    pub(crate) uptime_millis: i64,
}

/// Starts one more process of the app, with this start sequence. The
/// processes end when it is dropped.
pub(crate) type SpawnProcess = Option<Box<dyn FnMut(u64) -> io::Result<StartedProcess> + Send>>;

struct Companion {
    pid: u32,
    sequence: i64,
    thread: Option<u32>,
    /// `finishAttachApplication` arrived, so its components may start.
    ready: bool,
    published: bool,
    bind: BindApplication,
    queued: Vec<(u32, Parcel)>,
}

#[derive(Default)]
pub(super) struct Companions {
    live: Vec<Companion>,
    issued: i64,
    /// Providers of these processes, watched until their death arrives.
    providers: Vec<u32>,
}

impl Companions {
    fn of(&self, pid: u32) -> Option<&Companion> {
        self.live.iter().find(|companion| companion.pid == pid)
    }

    pub(super) fn contains(&self, pid: u32) -> bool {
        self.of(pid).is_some()
    }

    pub(super) fn name(&self, pid: u32) -> Option<&str> {
        self.of(pid)
            .map(|companion| companion.bind.process_name.as_str())
    }

    pub(super) fn processes(&self) -> impl Iterator<Item = (&str, u32)> {
        (self.live.iter()).map(|companion| (companion.bind.process_name.as_str(), companion.pid))
    }

    /// The session ends and takes them with it.
    pub(super) fn close<A: App>(&mut self, app: &A) {
        let threads = self.live.drain(..).filter_map(|companion| companion.thread);
        for handle in threads.chain(self.providers.drain(..)) {
            let _ = app.forget(handle, false);
        }
    }
}

fn unavailable(reason: impl std::fmt::Display) -> Refusal {
    Refusal::Exception(EX_ILLEGAL_STATE, format!("process: {reason}"))
}

impl<A: App> ActivityAuthority<'_, A> {
    /// The `IApplicationThread` of the calling process.
    pub(super) fn thread_of(&self, pid: u32) -> Option<u32> {
        if pid == self.start.pid {
            self.thread
        } else {
            self.companions.of(pid)?.thread
        }
    }

    pub(super) fn is_main(&self, process: &str) -> bool {
        self.start.bind.process_name == process
    }

    /// `ProcessList.startProcessLocked`, for a process that is not running.
    pub(super) fn ensure_process(&mut self, process: &str) -> Result<(), Refusal> {
        let running = |c: &Companion| c.bind.process_name == process;
        if self.is_main(process) || self.companions.live.iter().any(running) {
            return Ok(());
        }
        if self.companions.live.len() >= MAX_COMPANIONS {
            return Err(unavailable("too many processes of the app"));
        }
        let packages = (self.start.packages.as_ref()).ok_or_else(|| unanswered("no packages"))?;
        if !packages.declares_process(
            self.start.uid,
            &self.start.bind.package_name,
            process,
        ) {
            return Err(Refusal::Exception(
                EX_SECURITY,
                format!("undeclared process {process}"),
            ));
        }
        let providers = packages
            .providers_in(&self.start.bind.info, process)
            .map_err(unavailable)?;
        let spawn = (self.start.spawn.as_mut())
            .ok_or_else(|| unavailable("this session has one process"))?;
        let sequence = self.start.start_seq + self.companions.issued + 1;
        let started = spawn(sequence as u64).map_err(unavailable)?;
        self.companions.issued += 1;
        self.companions.live.push(Companion {
            pid: started.pid,
            sequence,
            thread: None,
            ready: false,
            published: false,
            bind: BindApplication {
                process_name: process.to_owned(),
                providers,
                start_elapsed_millis: started.elapsed_millis,
                start_uptime_millis: started.uptime_millis,
                ..self.start.bind.clone()
            },
            queued: Vec::new(),
        });
        Ok(())
    }

    /// Call the thread of a process, starting it when it does not run. What
    /// is sent before it can receive waits in order.
    pub(super) fn send_in(
        &mut self,
        process: &str,
        code: u32,
        parcel: Parcel,
    ) -> Result<(), Refusal> {
        if self.is_main(process) {
            return self.send(code, parcel);
        }
        self.ensure_process(process)?;
        let companion = (self.companions.live.iter_mut())
            .find(|companion| companion.bind.process_name == process)
            .expect("ensured above");
        match companion.thread.filter(|_| companion.ready) {
            Some(thread) => {
                // Its end arrives as a death. This session goes on.
                if let Err(error) = self.app.send(thread, code, parcel) {
                    eprintln!("processes: {process} code={code}: {error}");
                }
            }
            None if companion.queued.len() < MAX_QUEUED => companion.queued.push((code, parcel)),
            None => return Err(unavailable("too much waits for the process")),
        }
        Ok(())
    }

    /// The calls of a process about its own start.
    pub(super) fn companion_call(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        request
            .interface(ACTIVITY_MANAGER)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
        let at = (self.companions.live.iter())
            .position(|companion| companion.pid == call.pid)
            .ok_or_else(|| Refusal::Exception(EX_SECURITY, "unknown process".into()))?;
        let companion = &self.companions.live[at];
        let out_of_order = || unavailable("call out of order");
        match call.code {
            ATTACH_APPLICATION => {
                let thread = request.handle().map_err(malformed)?;
                let sequence = request.i64().map_err(malformed)?;
                finish(request)?;
                if companion.thread.is_some() {
                    return Err(out_of_order());
                }
                if thread == 0 || sequence != companion.sequence {
                    return Err(Refusal::Exception(EX_SECURITY, "unknown start".into()));
                }
                let parcel = (companion.bind)
                    .parcel(self.start.font_map.as_ref())
                    .map_err(|error| unanswered(format!("bindApplication: {error}")))?;
                self.app.watch(thread).map_err(unavailable)?;
                self.companions.live[at].thread = Some(thread);
                self.app
                    .send(thread, bind::BIND_APPLICATION, parcel)
                    .map_err(unavailable)
            }
            PUBLISH_CONTENT_PROVIDERS => {
                let (Some(thread), false, false) =
                    (companion.thread, companion.ready, companion.published)
                else {
                    return Err(out_of_order());
                };
                let handles = published_providers(&companion.bind, thread, call, request)?;
                for handle in handles {
                    self.app.watch(handle).map_err(unavailable)?;
                    self.companions.providers.push(handle);
                }
                self.companions.live[at].published = true;
                Ok(())
            }
            FINISH_ATTACH_APPLICATION => {
                let sequence = request.i64().map_err(malformed)?;
                let _created = request.i64().map_err(malformed)?;
                finish(request)?;
                let (Some(thread), false) = (companion.thread, companion.ready) else {
                    return Err(out_of_order());
                };
                if sequence != companion.sequence
                    || companion.bind.providers.is_empty() == companion.published
                {
                    return Err(out_of_order());
                }
                let companion = &mut self.companions.live[at];
                companion.ready = true;
                for (code, parcel) in std::mem::take(&mut companion.queued) {
                    self.app.send(thread, code, parcel).map_err(unavailable)?;
                }
                Ok(())
            }
            code => Err(unanswered(format!("process code {code}"))),
        }
    }

    /// A binder of one of these processes died, or the process itself.
    pub(super) fn companion_died(&mut self, handle: u32) {
        let known = self.companions.providers.iter().position(|p| *p == handle);
        if let Some(at) = known {
            self.companions.providers.swap_remove(at);
        }
        let ended = (self.companions.live.iter())
            .position(|companion| companion.thread == Some(handle))
            .map(|at| self.companions.live.remove(at));
        if known.is_none() && ended.is_none() {
            return;
        }
        if let Err(error) = self.app.forget(handle, true) {
            eprintln!("processes: release a dead binder: {error}");
        }
        if let Some(companion) = ended {
            eprintln!("processes: {} ended", companion.bind.process_name);
            self.process_ended(&companion.bind.process_name);
        }
    }
}
