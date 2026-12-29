//! `ActiveServices` for the services of the admitted app, in any of its
//! processes. Those of another package are in `neighbors`.
use super::*;
use crate::android::package::parcel_info::ServiceInfo;
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

/// The tokens of `ServiceRecord`, never recycled.
pub(crate) const FIRST_SERVICE_NODE: u64 = 1 << 34;
const MAX_SERVICES: usize = 64;
const MAX_CONNECTIONS: usize = 512;

// IActivityManager.
const START_SERVICE: u32 = 34;
const STOP_SERVICE: u32 = 35;
const BIND_SERVICE: u32 = 36;
const BIND_SERVICE_INSTANCE: u32 = 37;
const UNBIND_SERVICE: u32 = 39;
const PUBLISH_SERVICE: u32 = 40;
const STOP_SERVICE_TOKEN: u32 = 50;
pub(super) const SERVICE_DONE_EXECUTING: u32 = 62;
const UNBIND_FINISHED: u32 = 73;
pub(crate) const SET_SERVICE_FOREGROUND: u32 = 75;
const GET_FOREGROUND_SERVICE_TYPE: u32 = 76;
/// `Service.stopForeground`.
const STOP_FOREGROUND_REMOVE: i32 = 1;
const STOP_FOREGROUND_DETACH: i32 = 2;
const PEEK_SERVICE: u32 = 88;

// IApplicationThread.
const SCHEDULE_CREATE_SERVICE: u32 = 3;
const SCHEDULE_STOP_SERVICE: u32 = 4;
const SCHEDULE_SERVICE_ARGS: u32 = 8;
const SCHEDULE_BIND_SERVICE: u32 = 11;
const SCHEDULE_UNBIND_SERVICE: u32 = 12;

const CONNECTION: &str = "android.app.IServiceConnection";
const START_ARGS: &str = "android.app.ServiceStartArgs";
pub(super) const BIND_AUTO_CREATE: i64 = 1;
const TYPE_MANIFEST: i32 = -1;
/// `ActivityThread.SERVICE_DONE_EXECUTING_*`.
const DONE_START: i32 = 1;
/// `ActivityManagerConstants`: when a service whose process died returns.
const RESTART_DELAY: Duration = Duration::from_secs(1);
const RESTART_FACTOR: u32 = 4;
const RESTART_RESET: Duration = Duration::from_secs(60);
const MAX_CRASHES: u32 = 16;
const MAX_DELIVERIES: u8 = 3;
const UPSIDE_DOWN_CAKE: i32 = 34;

pub(super) fn answers(code: u32) -> bool {
    matches!(
        code,
        START_SERVICE
            | STOP_SERVICE
            | BIND_SERVICE
            | BIND_SERVICE_INSTANCE
            | UNBIND_SERVICE
            | PUBLISH_SERVICE
            | STOP_SERVICE_TOKEN
            | UNBIND_FINISHED
            | SET_SERVICE_FOREGROUND
            | GET_FOREGROUND_SERVICE_TYPE
            | PEEK_SERVICE
    )
}

/// Who a connection tells of its service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Holder {
    /// The `IServiceConnection` of an app.
    App(u32),
    /// A session of the account service, which binds the authenticator.
    Account(u64),
    /// A run of a scheduled job.
    Job(u64),
}

struct Connection {
    holder: Holder,
    auto_create: bool,
}

/// `IntentBindRecord`: one `onBind` for every equal Intent.
struct Binding {
    intent: Intent,
    requested: bool,
    /// What `onBind` returned, once the app published it.
    published: Option<Option<u32>>,
    bound: bool,
    rebind: bool,
    connections: Vec<Connection>,
}

/// `ServiceRecord.StartItem`. A restart without an Intent has none.
#[derive(Clone)]
struct StartItem {
    id: i32,
    intent: Option<Intent>,
    deliveries: u8,
}

struct Record {
    token: u64,
    class: String,
    info: ServiceInfo,
    running: bool,
    started: bool,
    last_start: i32,
    pending: VecDeque<StartItem>,
    delivered: Vec<StartItem>,
    /// `onStartCommand` asked to run again without an Intent.
    sticky: bool,
    crashes: u32,
    /// When it may run again, after its process died.
    restart: Option<Instant>,
    /// The last of these times, and the wait that led to it.
    restarted: Option<Instant>,
    delay: Duration,
    /// The type while it runs in the foreground.
    foreground: Option<i32>,
    /// The id of the notification it still holds, zero for none.
    notice: i32,
    bindings: Vec<Binding>,
}

#[derive(Default)]
pub(super) struct Services {
    live: Vec<Record>,
    issued: u64,
    /// Binders of the app held past the call that brought them.
    held: Vec<(u32, usize)>,
}

fn denied(reason: &str) -> Refusal {
    Refusal::Exception(EX_SECURITY, reason.into())
}

/// `Intent.filterEquals`.
fn same_filter(a: &Intent, b: &Intent) -> bool {
    a.action == b.action
        && a.uri.as_ref().map(|(_, uri)| uri) == b.uri.as_ref().map(|(_, uri)| uri)
        && a.mime_type == b.mime_type
        && a.identifier == b.identifier
        && a.package == b.package
        && a.component == b.component
        && a.categories.len() == b.categories.len()
        && a.categories.iter().all(|c| b.categories.contains(c))
}

pub(super) fn put_intent(writer: &mut Writer, intent: &Intent) {
    writer.i32(1);
    intent.write(writer);
}

fn put_intent_with_objects(
    writer: &mut Writer,
    objects: &mut Vec<u64>,
    intent: &Intent,
    allow_node: impl Fn(u64) -> bool,
) {
    writer.i32(1);
    intent.write_with_objects(writer, objects, allow_node);
}

impl Services {
    fn find(&mut self, token: u64) -> Option<&mut Record> {
        self.live.iter_mut().find(|record| record.token == token)
    }

    #[cfg(test)]
    pub(super) fn last(&self) -> u64 {
        self.issued - 1
    }

    pub(super) fn in_use(&self) -> bool {
        !self.live.is_empty()
    }

    pub(super) fn hold<A: App>(&mut self, app: &A, handle: u32) -> Result<(), Refusal> {
        if let Some((_, count)) = self.held.iter_mut().find(|(held, _)| *held == handle) {
            *count += 1;
            return Ok(());
        }
        app.watch(handle)
            .map_err(|_| Refusal::Exception(EX_ILLEGAL_STATE, "dead service binder".into()))?;
        self.held.push((handle, 1));
        Ok(())
    }

    fn hold_connection<A: App>(&mut self, app: &A, holder: Holder) -> Result<(), Refusal> {
        match holder {
            Holder::App(handle) => self.hold(app, handle),
            Holder::Account(_) | Holder::Job(_) => Ok(()),
        }
    }

    fn release_connection<A: App>(&mut self, app: &A, holder: Holder) {
        if let Holder::App(handle) = holder {
            self.release(app, handle);
        }
    }

    pub(super) fn release<A: App>(&mut self, app: &A, handle: u32) {
        let Some(at) = self.held.iter().position(|(held, _)| *held == handle) else {
            return;
        };
        self.held[at].1 -= 1;
        if self.held[at].1 == 0 {
            self.held.swap_remove(at);
            if let Err(error) = app.forget(handle, false) {
                eprintln!("services: release binder: {error}");
            }
        }
    }

    /// The session ends and the process goes with its services.
    pub(super) fn close<A: App>(&mut self, app: &A) {
        self.live.clear();
        for (handle, _) in std::mem::take(&mut self.held) {
            let _ = app.forget(handle, false);
        }
    }
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(super) fn service_call(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
        offsets: &mut Vec<u64>,
    ) -> Result<(), Refusal> {
        request
            .interface(ACTIVITY_MANAGER)
            .map_err(|_| denied("interface"))?;
        if !self.session_client(call)
            || !FixturePrincipal::matches_visual_context(call.security_context)
        {
            return Err(denied("service outside the admitted session"));
        }
        match call.code {
            START_SERVICE => {
                self.service_caller(call, request)?;
                let intent = self.service_intent(request)?;
                let _foreground = request.i32().map_err(malformed)?;
                self.own_name(request)?;
                let _feature = request.nullable_string().map_err(malformed)?;
                self.own_user(request)?;
                match self.start_own_service(intent)? {
                    Some(Ok(class)) => {
                        reply.i32(1).string(&self.start.bind.package_name);
                        reply.string(&class);
                    }
                    // What ContextImpl turns into its exception.
                    Some(Err(reason)) => {
                        reply.i32(1).string("!!").string(&reason);
                    }
                    None => {
                        reply.i32(0);
                    }
                }
            }
            STOP_SERVICE => {
                self.service_caller(call, request)?;
                let intent = self.service_intent(request)?;
                self.own_user(request)?;
                let class = self.service_info(&intent)?.map(|(class, _)| class);
                let found = self
                    .services
                    .live
                    .iter()
                    .position(|r| Some(&r.class) == class.as_ref());
                reply.i32(i32::from(found.is_some()));
                if let Some(at) = found {
                    self.services.live[at].started = false;
                    self.bring_down_if_unused(at)?;
                }
            }
            BIND_SERVICE | BIND_SERVICE_INSTANCE => {
                self.service_caller(call, request)?;
                if let Some(token) = request.nullable_local_binder().map_err(malformed)?
                    && token != self.handoff.node()
                    && !self.covered(token)
                {
                    return Err(denied("unknown activity"));
                }
                let intent = self.service_intent(request)?;
                let connection = request.handle().map_err(malformed)?;
                let flags = request.i64().map_err(malformed)?;
                if call.code == BIND_SERVICE_INSTANCE
                    && request.nullable_string().map_err(malformed)?.is_some()
                {
                    return Err(unanswered("isolated service instance"));
                }
                self.own_name(request)?;
                self.own_user(request)?;
                let own = &self.start.bind.package_name;
                reply.i32(if neighbors::other_package(&intent, own).is_some() {
                    self.bind_other(intent, connection, flags)?
                } else {
                    self.bind_own(intent, Holder::App(connection), flags)?
                        .into()
                });
            }
            UNBIND_SERVICE => {
                let connection = request.handle().map_err(malformed)?;
                finish(request)?;
                let other = self.unbind_other(connection);
                reply.i32(i32::from(
                    self.unbind_service(Holder::App(connection))? || other,
                ));
            }
            PUBLISH_SERVICE => {
                let token = self.service_token(request)?;
                let intent = Self::intent(request)?;
                let binder = request.nullable_handle().map_err(malformed)?;
                finish(request)?;
                self.publish_service(token, &intent, binder)?;
            }
            UNBIND_FINISHED => {
                let token = self.service_token(request)?;
                let intent = Self::intent(request)?;
                let rebind = request.i32().map_err(malformed)? != 0;
                finish(request)?;
                self.unbind_finished(token, &intent, rebind)?;
            }
            STOP_SERVICE_TOKEN => {
                let class = self.service_name(request)?;
                let token = self.service_token(request)?;
                let start = request.i32().map_err(malformed)?;
                finish(request)?;
                reply.i32(i32::from(self.stop_token(&class, token, start)?));
            }
            SET_SERVICE_FOREGROUND => {
                let class = self.service_name(request)?;
                let token = self.service_token(request)?;
                let id = request.i32().map_err(malformed)?;
                let notification = request.i32().map_err(malformed)? != 0;
                // The flags and the type are the last words, past a
                // notification that may be read only in part.
                let [flags, wanted] = (call.parcel.last_chunk::<8>())
                    .map(|bytes| {
                        let word = i64::from_le_bytes(*bytes);
                        [word as i32, (word >> 32) as i32]
                    })
                    .ok_or_else(|| malformed(io::ErrorKind::InvalidData.into()))?;
                if self.set_foreground(&class, token, id, notification, [flags, wanted])? {
                    self.post_service(token, id, request)?;
                }
            }
            GET_FOREGROUND_SERVICE_TYPE => {
                self.service_name(request)?;
                let token = self.service_token(request)?;
                finish(request)?;
                reply.i32(
                    self.services
                        .find(token)
                        .and_then(|r| r.foreground)
                        .unwrap_or(0),
                );
            }
            PEEK_SERVICE => {
                let intent = self.service_intent(request)?;
                self.own_name(request)?;
                finish(request)?;
                let class = self.service_info(&intent)?.map(|(class, _)| class);
                let binder = (self.services.live.iter())
                    .find(|record| Some(&record.class) == class.as_ref())
                    .and_then(|record| record.bindings.iter().find(|b| b.published.is_some()))
                    .and_then(|binding| binding.published.flatten());
                match binder {
                    Some(handle) => reply.handle(offsets, handle),
                    None => reply.null_binder(),
                }
            }
            code => return Err(unanswered(format!("service code {code}"))),
        }
        Ok(())
    }

    fn service_caller(&self, call: &Call<'_>, request: &mut Reader<'_>) -> Result<(), Refusal> {
        if Some(request.handle().map_err(malformed)?) == self.thread_of(call.pid) {
            Ok(())
        } else {
            Err(denied("unknown application thread"))
        }
    }

    fn own_name(&self, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let name = request.nullable_string().map_err(malformed)?;
        if name.as_ref() == Some(&self.start.bind.package_name) {
            Ok(())
        } else {
            Err(denied("another calling package"))
        }
    }

    fn own_user(&self, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let user = request.i32().map_err(malformed)?;
        finish(request)?;
        if matches!(user, 0 | -2) {
            Ok(())
        } else {
            Err(denied("another user"))
        }
    }

    fn service_token(&self, request: &mut Reader<'_>) -> Result<u64, Refusal> {
        (request.nullable_local_binder().map_err(malformed)?)
            .filter(|token| *token >= FIRST_SERVICE_NODE)
            .ok_or_else(|| denied("unknown service token"))
    }

    fn service_name(&self, request: &mut Reader<'_>) -> Result<String, Refusal> {
        if request.i32().map_err(malformed)? != 1
            || request.string().map_err(malformed)? != self.start.bind.package_name
        {
            return Err(denied("another package"));
        }
        request.string().map_err(malformed)
    }

    pub(super) fn intent(request: &mut Reader<'_>) -> Result<Intent, Refusal> {
        if request.i32().map_err(malformed)? != 1 {
            return Err(malformed(io::ErrorKind::InvalidData.into()));
        }
        let intent = Intent::read_activity(request).map_err(|error| match error.kind() {
            io::ErrorKind::Unsupported => unanswered("service Intent fields"),
            _ => malformed(error),
        })?;
        if intent.clip.is_some() {
            return Err(unanswered("service Intent with clip data"));
        }
        Ok(intent)
    }

    /// An Intent and the type its data resolves to.
    fn service_intent(&self, request: &mut Reader<'_>) -> Result<Intent, Refusal> {
        let intent = Self::intent(request)?;
        request.nullable_string().map_err(malformed)?;
        Ok(intent)
    }

    pub(super) fn service_info(
        &self,
        intent: &Intent,
    ) -> Result<Option<(String, ServiceInfo)>, Refusal> {
        let bind = &self.start.bind;
        let own = |package: &String| *package == bind.package_name;
        if !intent.component.as_ref().is_none_or(|(p, _)| own(p))
            || !intent.package.as_ref().is_none_or(own)
        {
            return Ok(None);
        }
        let packages = (self.start.packages.as_ref()).ok_or_else(|| unanswered("no packages"))?;
        let info = packages
            .own_service(&bind.info, intent)
            .map_err(|error| unanswered(error.to_string()))?;
        let Some(info) = info else {
            return Ok(None);
        };
        let class = info.component.item.name.clone();
        Ok(class.map(|class| (class, info)))
    }

    /// `ActiveServices.retrieveServiceLocked`.
    fn retrieve(&mut self, intent: &Intent) -> Result<Option<usize>, Refusal> {
        let Some((class, info)) = self.service_info(intent)? else {
            eprintln!("services: no service of the app matches the Intent");
            return Ok(None);
        };
        let services = &mut self.services;
        if let Some(at) = services.live.iter().position(|r| r.class == class) {
            return Ok(Some(at));
        }
        if services.live.len() >= MAX_SERVICES {
            return Err(unanswered("too many services"));
        }
        services.live.push(Record {
            token: FIRST_SERVICE_NODE + services.issued,
            class,
            info,
            running: false,
            started: false,
            last_start: 0,
            pending: VecDeque::new(),
            delivered: Vec::new(),
            sticky: false,
            crashes: 0,
            restart: None,
            restarted: None,
            delay: RESTART_DELAY,
            foreground: None,
            notice: 0,
            bindings: Vec::new(),
        });
        services.issued += 1;
        Ok(Some(services.live.len() - 1))
    }

    /// `startServiceLocked`: the class it started, or none that matches.
    pub(super) fn start_own_service(
        &mut self,
        intent: Intent,
    ) -> Result<Option<Result<String, String>>, Refusal> {
        let Some(at) = self.retrieve(&intent)? else {
            return Ok(None);
        };
        if let Err(reason) = self.reach_process(at) {
            return Ok(Some(Err(reason)));
        }
        self.start_service(at, intent).map(|class| Some(Ok(class)))
    }

    fn process_of(&self, at: usize) -> &str {
        let process = &self.services.live[at].info.component.process_name;
        process.as_deref().unwrap_or(&self.start.bind.process_name)
    }

    /// Have the process of a service, or forget a service nobody uses yet.
    fn reach_process(&mut self, at: usize) -> Result<(), String> {
        let process = self.process_of(at).to_owned();
        self.ensure_process(&process)
            .map_err(|Refusal::Exception(_, reason)| {
                let record = &self.services.live[at];
                let used = |binding: &Binding| !binding.connections.is_empty();
                if !record.started && !record.bindings.iter().any(used) {
                    self.services.live.remove(at);
                }
                reason
            })
    }

    fn start_service(&mut self, at: usize, intent: Intent) -> Result<String, Refusal> {
        let record = &mut self.services.live[at];
        record.started = true;
        record.last_start = record.last_start.checked_add(1).unwrap_or(1);
        record.pending.push_back(StartItem {
            id: record.last_start,
            intent: Some(intent),
            deliveries: 0,
        });
        let class = record.class.clone();
        self.bring_up(at)?;
        Ok(class)
    }

    /// `realStartServiceLocked`, or only the new arguments when it runs.
    fn bring_up(&mut self, at: usize) -> Result<(), Refusal> {
        let record = &self.services.live[at];
        // It waits for its restart, whoever asks meanwhile.
        if record.restart.is_some() {
            return Ok(());
        }
        if !record.running {
            let process = self.process_of(at).to_owned();
            let record = &mut self.services.live[at];
            record.running = true;
            let mut w = Writer::default();
            let mut objects = Vec::new();
            w.interface(bind::DESCRIPTOR);
            push_binder(&mut w, &mut objects, record.token);
            w.i32(1);
            record.info.write_to(&mut w);
            w.i32(1);
            self.start.bind.compat.write(&mut w);
            w.i32(PROCESS_STATE_TOP);
            #[cfg(feature = "counter-audit")]
            eprintln!("services: create {}", record.class);
            self.send_in(
                &process,
                SCHEDULE_CREATE_SERVICE,
                Parcel::new(w.bytes, objects),
            )?;
            for index in 0..self.services.live[at].bindings.len() {
                self.request_binding(at, index, false)?;
            }
        }
        self.send_arguments(at)
    }

    fn send_arguments(&mut self, at: usize) -> Result<(), Refusal> {
        if self.services.live[at].pending.is_empty() {
            return Ok(());
        }
        let process = self.process_of(at).to_owned();
        let record = &mut self.services.live[at];
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(bind::DESCRIPTOR);
        push_binder(&mut w, &mut objects, record.token);
        // ParceledListSlice<ServiceStartArgs>.
        w.i32(1).i32(record.pending.len() as i32).string(START_ARGS);
        for mut item in record.pending.drain(..) {
            // Service.START_FLAG_REDELIVERY.
            w.i32(1).i32(0).i32(item.id);
            w.i32(i32::from(item.deliveries > 0));
            match &item.intent {
                Some(intent) => put_intent_with_objects(&mut w, &mut objects, intent, |node| {
                    self.senders.issued(node)
                }),
                None => {
                    w.i32(0);
                }
            }
            item.deliveries += 1;
            record.delivered.push(item);
        }
        self.send_in(
            &process,
            SCHEDULE_SERVICE_ARGS,
            Parcel::new(w.bytes, objects),
        )
    }

    fn request_binding(&mut self, at: usize, index: usize, again: bool) -> Result<(), Refusal> {
        let binding = &self.services.live[at].bindings[index];
        if binding.connections.is_empty() || binding.requested && !again {
            return Ok(());
        }
        let process = self.process_of(at).to_owned();
        let record = &mut self.services.live[at];
        let binding = &mut record.bindings[index];
        binding.requested = true;
        binding.bound = true;
        binding.rebind = false;
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(bind::DESCRIPTOR);
        push_binder(&mut w, &mut objects, record.token);
        put_intent(&mut w, &binding.intent);
        w.i32(again.into()).i32(PROCESS_STATE_TOP).i64(0);
        self.send_in(
            &process,
            SCHEDULE_BIND_SERVICE,
            Parcel::new(w.bytes, objects),
        )
    }

    /// `IServiceConnection.connected`. A dead one is only reported.
    fn connected(&self, class: &str, holder: Holder, binder: Option<u32>, dead: bool) {
        let connection = match holder {
            Holder::App(connection) => connection,
            Holder::Account(id) => return self.accounts.tell(id, binder.filter(|_| !dead)),
            Holder::Job(id) => return self.jobs.tell(id, binder.filter(|_| !dead)),
        };
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(CONNECTION).i32(1);
        w.string(&self.start.bind.package_name).string(class);
        match binder {
            Some(handle) => w.handle(&mut objects, handle),
            None => w.null_binder(),
        }
        w.i32(dead.into());
        if let Err(error) = (self.app).send(connection, 1, Parcel::new(w.bytes, objects)) {
            eprintln!("services: connection: {error}");
        }
    }

    /// Bind a service of this app. Whether there is one.
    pub(super) fn bind_own(
        &mut self,
        intent: Intent,
        connection: Holder,
        flags: i64,
    ) -> Result<bool, Refusal> {
        let auto_create = flags & BIND_AUTO_CREATE != 0;
        let previous = self.services.live.len();
        let Some(at) = self.retrieve(&intent)? else {
            return Ok(false);
        };
        if auto_create && let Err(reason) = self.reach_process(at) {
            eprintln!("services: {reason}");
            return Ok(false);
        }
        if let Err(reason) = self.bind_service(at, intent, connection, auto_create) {
            if at == previous {
                self.discard_idle(at);
            }
            return Err(reason);
        }
        Ok(true)
    }

    fn bind_service(
        &mut self,
        at: usize,
        intent: Intent,
        connection: Holder,
        auto_create: bool,
    ) -> Result<(), Refusal> {
        let all = self.services.live.iter().flat_map(|r| &r.bindings);
        if all.map(|b| b.connections.len()).sum::<usize>() >= MAX_CONNECTIONS {
            return Err(unanswered("too many service connections"));
        }
        self.services.hold_connection(self.app, connection)?;
        let record = &mut self.services.live[at];
        let index = match (record.bindings.iter()).position(|b| same_filter(&b.intent, &intent)) {
            Some(index) => index,
            None => {
                record.bindings.push(Binding {
                    intent,
                    requested: false,
                    published: None,
                    bound: false,
                    rebind: false,
                    connections: Vec::new(),
                });
                record.bindings.len() - 1
            }
        };
        let binding = &mut record.bindings[index];
        binding.connections.push(Connection {
            holder: connection,
            auto_create,
        });
        let first = binding.connections.len() == 1;
        let (published, rebind) = (binding.published, binding.rebind);
        if auto_create {
            self.bring_up(at)?;
        }
        if !self.services.live[at].running {
            return Ok(());
        }
        match published {
            Some(binder) => {
                self.connected(&self.services.live[at].class, connection, binder, false);
                if first && rebind {
                    self.request_binding(at, index, true)?;
                }
                Ok(())
            }
            None => self.request_binding(at, index, false),
        }
    }

    fn publish_service(
        &mut self,
        token: u64,
        intent: &Intent,
        binder: Option<u32>,
    ) -> Result<(), Refusal> {
        let Some(at) = self
            .services
            .live
            .iter()
            .position(|record| record.token == token)
        else {
            return Ok(());
        };
        let Some(index) = self.services.live[at]
            .bindings
            .iter()
            .position(|b| same_filter(&b.intent, intent) && b.published.is_none())
        else {
            return Ok(());
        };
        if let Some(handle) = binder {
            self.services.hold(self.app, handle)?;
        }
        // Holding the publication changes held only. Notifications borrow live.
        let record = &mut self.services.live[at];
        let binding = &mut record.bindings[index];
        binding.requested = true;
        binding.published = Some(binder);
        let record = &self.services.live[at];
        for connection in &record.bindings[index].connections {
            self.connected(&record.class, connection.holder, binder, false);
        }
        Ok(())
    }

    pub(super) fn unbind_service(&mut self, connection: Holder) -> Result<bool, Refusal> {
        let mut found = false;
        // Each pass can drop a record, so the positions are read again.
        while let Some((at, index, place)) = self.locate(connection) {
            found = true;
            let binding = &mut self.services.live[at].bindings[index];
            let auto_create = binding.connections.remove(place).auto_create;
            self.services.release_connection(self.app, connection);
            let record = &mut self.services.live[at];
            let binding = &mut record.bindings[index];
            if record.running && binding.connections.is_empty() && binding.bound {
                self.unbind(at, index)?;
            }
            self.after_disconnect(at, auto_create)?;
        }
        Ok(found)
    }

    fn after_disconnect(&mut self, at: usize, auto_create: bool) -> Result<(), Refusal> {
        if auto_create {
            return self.bring_down_if_unused(at);
        }
        self.discard_idle(at);
        Ok(())
    }

    // A refused connection or the last passive client can leave a record
    // that never ran. Keeping it would pin an otherwise idle background app.
    fn discard_idle(&mut self, at: usize) {
        let record = &self.services.live[at];
        if !record.running
            && !record.started
            && record.restart.is_none()
            && record.pending.is_empty()
            && record.delivered.is_empty()
            && record.notice == 0
            && record.foreground.is_none()
            && record.bindings.iter().all(|b| {
                b.connections.is_empty()
                    && !b.bound
                    && !b.requested
                    && !b.rebind
                    && b.published.is_none()
            })
        {
            self.services.live.remove(at);
        }
    }

    fn locate(&self, connection: Holder) -> Option<(usize, usize, usize)> {
        for (at, record) in self.services.live.iter().enumerate() {
            for (index, binding) in record.bindings.iter().enumerate() {
                let mut handles = binding.connections.iter().map(|c| c.holder);
                if let Some(place) = handles.position(|handle| handle == connection) {
                    return Some((at, index, place));
                }
            }
        }
        None
    }

    fn unbind(&mut self, at: usize, index: usize) -> Result<(), Refusal> {
        let process = self.process_of(at).to_owned();
        let record = &mut self.services.live[at];
        let binding = &mut record.bindings[index];
        binding.bound = false;
        binding.rebind = false;
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(bind::DESCRIPTOR);
        push_binder(&mut w, &mut objects, record.token);
        put_intent(&mut w, &binding.intent);
        self.send_in(
            &process,
            SCHEDULE_UNBIND_SERVICE,
            Parcel::new(w.bytes, objects),
        )
    }

    fn unbind_finished(
        &mut self,
        token: u64,
        intent: &Intent,
        rebind: bool,
    ) -> Result<(), Refusal> {
        let services = &mut self.services.live;
        let Some(at) = services.iter().position(|r| r.token == token) else {
            return Ok(());
        };
        let bindings = &mut services[at].bindings;
        let Some(index) = (bindings.iter()).position(|b| same_filter(&b.intent, intent)) else {
            return Ok(());
        };
        if !rebind {
            return Ok(());
        }
        // Somebody bound again while the app was unbinding.
        if bindings[index].connections.is_empty() {
            bindings[index].rebind = true;
            Ok(())
        } else {
            self.request_binding(at, index, true)
        }
    }

    fn stop_token(&mut self, class: &str, token: u64, start: i32) -> Result<bool, Refusal> {
        let Some(at) = (self.services.live.iter())
            .position(|record| record.token == token && record.class == class)
        else {
            return Ok(false);
        };
        let record = &mut self.services.live[at];
        if start >= 0 {
            if let Some(until) = record.delivered.iter().position(|item| item.id == start) {
                record.delivered.drain(..=until);
            }
            if record.last_start != start {
                return Ok(false);
            }
        }
        record.started = false;
        self.bring_down_if_unused(at)?;
        Ok(true)
    }

    fn bring_down_if_unused(&mut self, at: usize) -> Result<(), Refusal> {
        let record = &self.services.live[at];
        let mut connections = record.bindings.iter().flat_map(|b| &b.connections);
        if record.started || connections.any(|connection| connection.auto_create) {
            return Ok(());
        }
        for index in 0..record.bindings.len() {
            if self.services.live[at].running && self.services.live[at].bindings[index].bound {
                self.unbind(at, index)?;
            }
        }
        self.end_service(at, true);
        let record = self.services.live.remove(at);
        for binding in &record.bindings {
            for connection in &binding.connections {
                self.connected(&record.class, connection.holder, None, true);
                self.services
                    .release_connection(self.app, connection.holder);
            }
            if let Some(Some(binder)) = binding.published {
                self.services.release(self.app, binder);
            }
        }
        if !record.running {
            return Ok(());
        }
        #[cfg(feature = "counter-audit")]
        eprintln!("services: stop {}", record.class);
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(bind::DESCRIPTOR);
        push_binder(&mut w, &mut objects, record.token);
        let process = record
            .info
            .component
            .process_name
            .unwrap_or_else(|| self.start.bind.process_name.clone());
        self.send_in(
            &process,
            SCHEDULE_STOP_SERVICE,
            Parcel::new(w.bytes, objects),
        )
    }

    /// `setServiceForegroundInnerLocked`. The Mac keeps the process alive
    /// by itself, so only what the caller can observe is applied.
    fn set_foreground(
        &mut self,
        class: &str,
        token: u64,
        id: i32,
        notification: bool,
        [flags, wanted]: [i32; 2],
    ) -> Result<bool, Refusal> {
        const PERMISSION: &str = "android.permission.FOREGROUND_SERVICE";
        let uid = self.start.uid;
        let target = self.start.bind.info.target_sdk_version;
        let permitted = (self.start.permissions)
            .check(Some(PERMISSION), uid, 0, uid)
            .is_ok_and(|result| result == 0);
        let Some(record) = (self.services.find(token)).filter(|record| record.class == class)
        else {
            return Ok(false);
        };
        if id == 0 {
            if record.foreground.take().is_some() {
                let at = (self.services.live.iter()).position(|r| r.token == token);
                let at = at.expect("found above");
                if flags & STOP_FOREGROUND_REMOVE != 0 {
                    self.end_service(at, true);
                } else {
                    // Without a flag the notification still leaves with the
                    // service, but no longer as the one of a running service.
                    let notice = self.services.live[at].notice;
                    self.end_service(at, false);
                    if flags & STOP_FOREGROUND_DETACH == 0 {
                        self.services.live[at].notice = notice;
                    }
                }
            }
            return Ok(false);
        }
        if !notification {
            return Err(Refusal::Exception(
                EX_ILLEGAL_ARGUMENT,
                "null notification".into(),
            ));
        }
        if !permitted {
            return Err(denied("startForeground requires FOREGROUND_SERVICE"));
        }
        let declared = record.info.foreground_service_type;
        if wanted != TYPE_MANIFEST && wanted & !declared != 0 {
            return Err(Refusal::Exception(
                EX_ILLEGAL_ARGUMENT,
                format!("foregroundServiceType {wanted:#x} is not a subset of {declared:#x}"),
            ));
        }
        let kind = if wanted == TYPE_MANIFEST {
            declared
        } else {
            wanted
        };
        if kind == 0 && target >= UPSIDE_DOWN_CAKE {
            return Err(Refusal::Exception(
                EX_ILLEGAL_STATE,
                "a foreground service without a type from target 34".into(),
            ));
        }
        record.foreground = Some(kind);
        Ok(true)
    }

    fn post_service(
        &mut self,
        token: u64,
        id: i32,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let Some(at) = (self.services.live.iter()).position(|r| r.token == token) else {
            return Ok(());
        };
        if self.services.live[at].notice != id {
            self.end_service(at, true);
            self.services.live[at].notice = id;
        }
        let allowed = self.notifications_allowed();
        let resumed = self.state == State::Resumed;
        let Some(facades) = &mut self.facades else {
            return Ok(());
        };
        facades.allow_notifications(allowed);
        facades
            .post_service(id, request, |action| {
                tell_mac(&mut self.start.actions, resumed, action)
            })
            .map_err(|(code, reason)| Refusal::Exception(code, reason))
    }

    /// `cancelForegroundNotificationLocked`, unless another service shows the
    /// same one.
    fn end_service(&mut self, at: usize, remove: bool) {
        let id = std::mem::take(&mut self.services.live[at].notice);
        let shared = |r: &Record| r.foreground.is_some() && r.notice == id;
        if id == 0 || self.services.live.iter().any(shared) {
            return;
        }
        let resumed = self.state == State::Resumed;
        if let Some(facades) = &mut self.facades {
            facades.end_service(id, remove, |action| {
                tell_mac(&mut self.start.actions, resumed, action)
            });
        }
    }

    /// `serviceDoneExecuting`, one-way.
    pub(super) fn service_done(&mut self, request: &mut Reader<'_>) -> bool {
        let Ok(token) = self.service_token(request) else {
            return false;
        };
        let (Ok(kind), Ok(start), Ok(result)) = (request.i32(), request.i32(), request.i32())
        else {
            return false;
        };
        const REDELIVER_INTENT: i32 = 3;
        const STICKY: [i32; 2] = [0, 1];
        if kind == DONE_START
            && let Some(record) = self.services.find(token)
        {
            if result != REDELIVER_INTENT {
                record.delivered.retain(|item| item.id != start);
            }
            if record.last_start == start || STICKY.contains(&result) {
                record.sticky = STICKY.contains(&result);
            }
        }
        token < FIRST_SERVICE_NODE + self.services.issued
    }

    /// A binder a process gave to a service, a connection or a receiver died.
    pub(super) fn service_binder_died(&mut self, handle: u32) {
        let Some(at) = self
            .services
            .held
            .iter()
            .position(|(held, _)| *held == handle)
        else {
            return;
        };
        self.services.held.swap_remove(at);
        self.broadcasts.died(handle);
        for record in &mut self.services.live {
            for binding in &mut record.bindings {
                if binding.published == Some(Some(handle)) {
                    binding.published = None;
                    binding.requested = false;
                }
            }
        }
        // `serviceDisconnected`: who held it is gone, and unbinds.
        while let Some((at, index, place)) = self.locate(Holder::App(handle)) {
            let record = &mut self.services.live[at];
            let binding = &mut record.bindings[index];
            let auto_create = binding.connections.remove(place).auto_create;
            let idle = record.running && binding.connections.is_empty() && binding.bound;
            let unbound = if idle { self.unbind(at, index) } else { Ok(()) };
            let ended = unbound.and_then(|()| self.after_disconnect(at, auto_create));
            if let Err(Refusal::Exception(_, reason)) = ended {
                eprintln!("services: {reason}");
            }
        }
        if let Err(error) = self.app.forget(handle, true) {
            eprintln!("services: release a dead binder: {error}");
        }
    }

    /// `killServicesLocked`: what ran in a process that ended is scheduled
    /// again while somebody needs it.
    pub(super) fn process_ended(&mut self, process: &str) {
        self.receivers_ended(process);
        let now = Instant::now();
        let mut at = 0;
        while at < self.services.live.len() {
            if !self.services.live[at].running || self.process_of(at) != process {
                at += 1;
                continue;
            }
            self.end_service(at, true);
            let mut stale = Vec::new();
            let record = &mut self.services.live[at];
            record.running = false;
            record.foreground = None;
            record.crashes += 1;
            for binding in &mut record.bindings {
                for connection in &binding.connections {
                    // `onServiceDisconnected`: the run ends with its process.
                    if let Holder::Job(id) = connection.holder {
                        self.jobs.tell(id, None);
                    }
                }
                binding.requested = false;
                binding.bound = false;
                binding.rebind = false;
                stale.extend(binding.published.take().flatten());
            }
            // The Intents it did not finish come first again.
            for item in record.delivered.drain(..).rev() {
                if item.intent.is_some() && item.deliveries < MAX_DELIVERIES {
                    record.pending.push_front(item);
                }
            }
            if !record.sticky && record.pending.is_empty() {
                record.started = false;
            }
            let bound = (record.bindings.iter())
                .flat_map(|binding| &binding.connections)
                .any(|connection| connection.auto_create);
            let returns = (record.started || bound) && record.crashes < MAX_CRASHES;
            if returns {
                if record.started && record.pending.is_empty() {
                    record.last_start = record.last_start.checked_add(1).unwrap_or(1);
                    record.pending.push_back(StartItem {
                        id: record.last_start,
                        intent: None,
                        deliveries: 0,
                    });
                }
                match record.restarted {
                    None => {}
                    Some(last) if now.duration_since(last) > RESTART_RESET => {
                        record.crashes = 1;
                        record.delay = RESTART_DELAY;
                    }
                    Some(_) => record.delay *= RESTART_FACTOR,
                }
                record.restart = Some(now + record.delay);
                record.restarted = record.restart;
                at += 1;
            }
            for handle in stale {
                self.services.release(self.app, handle);
            }
            if !returns {
                self.drop_service(at);
            }
        }
    }

    /// Nobody brings it back: who is connected hears that it is gone.
    fn drop_service(&mut self, at: usize) {
        let record = self.services.live.remove(at);
        for connection in record.bindings.iter().flat_map(|b| &b.connections) {
            self.connected(&record.class, connection.holder, None, true);
            self.services
                .release_connection(self.app, connection.holder);
        }
    }

    /// Run the services whose wait is over. Answers when the next one is due.
    pub(super) fn restart_services(&mut self) -> Option<Instant> {
        let now = Instant::now();
        let due = |record: &Record| record.restart.is_some_and(|at| at <= now);
        while let Some(at) = self.services.live.iter().position(due) {
            self.services.live[at].restart = None;
            let brought = match self.reach_process(at) {
                Ok(()) => (self.bring_up(at)).map_err(|Refusal::Exception(_, reason)| reason),
                Err(reason) => Err(reason),
            };
            if let Err(reason) = brought {
                eprintln!("services: no restart: {reason}");
                if at < self.services.live.len() {
                    self.drop_service(at);
                }
            }
        }
        (self.services.live.iter())
            .filter_map(|record| record.restart)
            .min()
    }
}
