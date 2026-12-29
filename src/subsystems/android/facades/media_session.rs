//! `MediaSessionService` for the players of one app: a session keeps what the
//! player tells about itself, and each controller reads it, follows it and
//! asks the player to play, pause or seek. The service of r1 does the same
//! and adds what other apps and hardware keys want from a session.
use super::*;
use crate::android::{binder::host_service::push_binder, intent::Intent};

pub(super) const DESCRIPTOR: &str = "android.media.session.ISessionManager";
const SESSION: &str = "android.media.session.ISession";
const CONTROLLER: &str = "android.media.session.ISessionController";
const SESSION_CALLBACK: &str = "android.media.session.ISessionCallback";
const CONTROLLER_CALLBACK: &str = "android.media.session.ISessionControllerCallback";

// ISessionManager.aidl, Android 15 r1.
const CREATE_SESSION: u32 = 1;
const GET_SESSIONS: u32 = 2;
const ADD_SESSIONS_LISTENER: u32 = 10;
const REMOVE_SESSIONS_LISTENER: u32 = 11;
const IS_GLOBAL_PRIORITY_ACTIVE: u32 = 16;
const IS_TRUSTED: u32 = 23;
// ISession.aidl.
const SEND_EVENT: u32 = 1;
const GET_CONTROLLER: u32 = 2;
const SET_FLAGS: u32 = 3;
const SET_ACTIVE: u32 = 4;
const SET_MEDIA_BUTTON_RECEIVER: u32 = 5;
const SET_MEDIA_BUTTON_BROADCAST_RECEIVER: u32 = 6;
const SET_LAUNCH_PENDING_INTENT: u32 = 7;
const DESTROY_SESSION: u32 = 8;
const SET_METADATA: u32 = 9;
const SET_PLAYBACK_STATE: u32 = 10;
const RESET_QUEUE: u32 = 11;
const GET_BINDER_FOR_SET_QUEUE: u32 = 12;
const SET_QUEUE_TITLE: u32 = 13;
const SET_EXTRAS: u32 = 14;
const SET_RATING_TYPE: u32 = 15;
const SET_PLAYBACK_TO_LOCAL: u32 = 16;
// ISessionController.aidl.
const SEND_COMMAND: u32 = 1;
const SEND_MEDIA_BUTTON: u32 = 2;
const REGISTER_CALLBACK: u32 = 3;
const UNREGISTER_CALLBACK: u32 = 4;
const GET_PACKAGE_NAME: u32 = 5;
const GET_TAG: u32 = 6;
const GET_SESSION_INFO: u32 = 7;
const GET_LAUNCH_PENDING_INTENT: u32 = 8;
const GET_FLAGS: u32 = 9;
const PREPARE: u32 = 13;
const SEND_CUSTOM_ACTION: u32 = 31;
const GET_METADATA: u32 = 32;
const GET_PLAYBACK_STATE: u32 = 33;
const GET_QUEUE: u32 = 34;
const GET_QUEUE_TITLE: u32 = 35;
const GET_EXTRAS: u32 = 36;
const GET_RATING_TYPE: u32 = 37;
// ISessionCallback.aidl.
const ON_COMMAND: u32 = 1;
const ON_MEDIA_BUTTON_FROM_CONTROLLER: u32 = 3;
/// `prepare` to `sendCustomAction` are in the order of the callbacks from
/// `onPrepare` on, with the same arguments after the caller.
const CONTROL_TO_CALLBACK: u32 = PREPARE - 4;
// ISessionControllerCallback.aidl.
const ON_EVENT: u32 = 1;
const ON_SESSION_DESTROYED: u32 = 2;
const ON_PLAYBACK_STATE_CHANGED: u32 = 3;
const ON_METADATA_CHANGED: u32 = 4;
const ON_QUEUE_CHANGED: u32 = 5;
const ON_QUEUE_TITLE_CHANGED: u32 = 6;
const ON_EXTRAS_CHANGED: u32 = 7;

/// `ParcelableListBinder`, which has no interface token.
const SEND_LIST: u32 = 1;
const QUEUE_ITEM: &str = "android.media.session.MediaSession$QueueItem";

const FLAG_EXCLUSIVE_GLOBAL_PRIORITY: i32 = 1 << 16;
/// `PlaybackState`: fast-forwarding, playing and rewinding move the position.
const PLAYING: [i32; 3] = [3, 4, 5];
const FLAG_RECEIVER_FOREGROUND: i32 = 0x1000_0000;

/// `SESSION_CREATION_LIMIT_PER_UID`.
const MAX_SESSIONS: usize = 100;
/// Sessions that ended and may still be asked about.
const MAX_ENDED: usize = 32;
const MAX_CONTROLLERS: usize = 64;
const MAX_QUEUE: i32 = 10_000;

/// The nodes of the sessions, never recycled: each one has its `ISession`,
/// its `ISessionController` and the binder that takes its queue.
const FIRST_NODE: u64 = ACCESSIBILITY_NODE + (1 << 20);
const PER_SESSION: u64 = 4;
const CONTROLLER_PART: u64 = 1;
const QUEUE_PART: u64 = 2;

#[derive(Default)]
struct Session {
    number: u64,
    ended: bool,
    callback: u32,
    tag: String,
    /// Typed objects as the player wrote them, with the word that says
    /// whether they are there.
    info: Vec<u8>,
    metadata: Vec<u8>,
    state: Vec<u8>,
    title: Vec<u8>,
    extras: Vec<u8>,
    duration: i64,
    /// The payloads of the queue, and the count while more of it comes.
    queue: Option<Vec<Vec<u8>>>,
    coming: Option<(usize, Vec<Vec<u8>>)>,
    flags: i32,
    rating: i32,
    launch: Option<u64>,
    controllers: Vec<u32>,
}

#[derive(Default)]
pub(super) struct Sessions {
    known: Vec<Session>,
    issued: u64,
}

fn invalid() -> Refusal {
    malformed(io::ErrorKind::InvalidData.into())
}

fn security(reason: &str) -> Refusal {
    Refusal::Exception(EX_SECURITY, reason.into())
}

/// The session of a node and which of its binders it is.
fn place(node: u64) -> Option<(u64, u64)> {
    let at = node.checked_sub(FIRST_NODE)?;
    Some((at / PER_SESSION, at % PER_SESSION))
}

pub(super) fn owns(node: u64) -> bool {
    (FIRST_NODE..super::super::activity::authority::FIRST_SENDER_NODE).contains(&node)
}

pub(super) fn descriptor(node: u64) -> Option<&'static str> {
    match place(node)?.1 {
        0 => Some(SESSION),
        CONTROLLER_PART => Some(CONTROLLER),
        // The binder that takes a queue has none.
        QUEUE_PART => Some(""),
        _ => None,
    }
}

pub(super) fn known(code: u32) -> bool {
    matches!(
        code,
        CREATE_SESSION
            | GET_SESSIONS
            | ADD_SESSIONS_LISTENER
            | REMOVE_SESSIONS_LISTENER
            | IS_GLOBAL_PRIORITY_ACTIVE
            | IS_TRUSTED
    )
}

/// Validate the final typed object in place. Only fields kept beyond this
/// call need an owned copy of the parcel bytes.
fn rest<'a>(call: &Call<'a>, request: &mut Reader<'_>) -> Result<&'a [u8], Refusal> {
    if !call.objects.is_empty() {
        return Err(unanswered("object inside what a media session tells"));
    }
    let start = request.position() as usize;
    let there = request.i32().map_err(malformed)?;
    let body = request.take(request.remaining()).map_err(malformed)?;
    match (there, body.is_empty()) {
        (0, true) | (1, false) => Ok(&call.parcel[start..]),
        _ => Err(invalid()),
    }
}

/// An absent object where the player never said anything.
fn told(value: &[u8]) -> &[u8] {
    if value.is_empty() { &[0; 4] } else { value }
}

/// Where a playing session is by now (`getStateWithUpdatedPosition`).
fn moved(state: &[u8], duration: i64, now: i64) -> Vec<u8> {
    // Present, state, position, speed and the time of that position.
    let mut fields = Reader::new(state);
    let read = (|| {
        fields.i32()?;
        let state = fields.i32()?;
        let position = fields.i64()?;
        let speed = f32::from_bits(fields.i32()? as u32);
        io::Result::Ok((state, position, speed, fields.i64()?))
    })();
    let mut moved = state.to_vec();
    if let Ok((state, position, speed, updated)) = read
        && PLAYING.contains(&state)
        && updated > 0
    {
        let mut position = ((speed * now.wrapping_sub(updated) as f32) as i64) + position;
        if duration >= 0 && position > duration {
            position = duration;
        } else if position < 0 {
            position = 0;
        }
        moved[8..16].copy_from_slice(&position.to_le_bytes());
        moved[20..28].copy_from_slice(&now.to_le_bytes());
    }
    moved
}

/// Items of a queue as `ParcelableListBinder.send` writes them. Each names its
/// class, which is where the one before it ends.
fn items(mut bytes: &[u8]) -> Option<Vec<Vec<u8>>> {
    let mut mark = Writer::default();
    mark.i32(1).string(QUEUE_ITEM);
    let mark = mark.bytes;
    let mut items = Vec::new();
    while !bytes.is_empty() && bytes != [0; 4] {
        bytes = bytes.strip_prefix(mark.as_slice())?;
        let end = (0..bytes.len())
            .step_by(4)
            .find(|&at| bytes[at..].starts_with(&mark));
        // Before more items comes a word that says so.
        let end = end.unwrap_or(bytes.len());
        items.push(bytes[..end].to_vec());
        bytes = &bytes[end..];
    }
    Some(items)
}

/// `ParceledListSlice`, all of it in one parcel.
fn write_queue(w: &mut Writer, queue: Option<&[Vec<u8>]>) {
    let Some(queue) = queue else {
        w.i32(0);
        return;
    };
    w.i32(1).i32(queue.len() as i32);
    if !queue.is_empty() {
        w.string(QUEUE_ITEM);
        for item in queue {
            w.i32(1).bytes.extend_from_slice(item);
        }
    }
}

impl Session {
    /// Serialize one body for all current subscribers, none for an idle queue.
    fn tell_queue<A: App>(&self, app: &A) {
        if !self.controllers.is_empty() {
            let mut w = Writer::default();
            write_queue(&mut w, self.queue.as_deref());
            self.tell(app, ON_QUEUE_CHANGED, &w.bytes);
        }
    }

    fn node(&self, part: u64) -> u64 {
        FIRST_NODE + self.number * PER_SESSION + part
    }

    fn tell<A: App>(&self, app: &A, code: u32, body: &[u8]) {
        for &handle in &self.controllers {
            let mut w = Writer::default();
            w.interface(CONTROLLER_CALLBACK)
                .bytes
                .extend_from_slice(body);
            if let Err(error) = app.send(handle, code, Parcel::new(w.bytes, Vec::new())) {
                eprintln!("media-session: controller not told: {error}");
            }
        }
    }

    /// Ask the player for something in the name of the caller.
    fn ask<A: App>(
        &self,
        app: &A,
        call: &Call<'_>,
        package: &str,
        code: u32,
        write: impl FnOnce(&mut Writer, &mut Vec<u64>),
    ) {
        if self.ended {
            return;
        }
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(SESSION_CALLBACK)
            .string(package)
            .i32(call.pid as i32)
            .i32(call.uid as i32);
        write(&mut w, &mut objects);
        if let Err(error) = app.send(self.callback, code, Parcel::new(w.bytes, objects)) {
            eprintln!("media-session: player not asked: {error}");
        }
    }

    fn end<A: App>(&mut self, app: &A, died: bool) -> io::Result<()> {
        if std::mem::replace(&mut self.ended, true) {
            return Ok(());
        }
        self.tell(app, ON_SESSION_DESTROYED, &[]);
        let mut result = app.forget(self.callback, died);
        for handle in self.controllers.drain(..) {
            result = result.and(app.forget(handle, false));
        }
        (self.state, self.metadata) = Default::default();
        (self.queue, self.coming) = Default::default();
        result
    }

    /// `ISession`: what the player tells.
    fn told<A: App>(
        &mut self,
        app: &A,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
        objects: &mut Vec<u64>,
    ) -> Result<(), Refusal> {
        let word = |request: &mut Reader<'_>| -> Result<i32, Refusal> {
            let value = request.i32().map_err(malformed)?;
            finish(request)?;
            Ok(value)
        };
        match call.code {
            GET_CONTROLLER => {
                finish(request)?;
                push_binder(reply, objects, self.node(CONTROLLER_PART));
            }
            GET_BINDER_FOR_SET_QUEUE => {
                finish(request)?;
                self.coming = None;
                push_binder(reply, objects, self.node(QUEUE_PART));
            }
            SEND_EVENT => {
                let start = request.position() as usize;
                request.nullable_string().map_err(malformed)?;
                rest(call, request)?;
                self.tell(app, ON_EVENT, &call.parcel[start..]);
            }
            SET_FLAGS => {
                let flags = word(request)?;
                if flags & FLAG_EXCLUSIVE_GLOBAL_PRIORITY != 0 {
                    return Err(security(
                        "Must hold the MODIFY_PHONE_STATE permission to use this flag",
                    ));
                }
                self.flags = flags;
            }
            // Which session hears a media key of the Mac is not decided yet:
            // no key gets here.
            SET_ACTIVE => {
                word(request)?;
            }
            SET_MEDIA_BUTTON_RECEIVER => {
                self.sender(call, request)?;
            }
            SET_LAUNCH_PENDING_INTENT => self.launch = self.sender(call, request)?,
            SET_MEDIA_BUTTON_BROADCAST_RECEIVER => {
                rest(call, request)?;
            }
            DESTROY_SESSION => {
                finish(request)?;
                if let Err(error) = self.end(app, false) {
                    eprintln!("media-session: session not released: {error}");
                }
            }
            SET_METADATA => {
                let start = request.position() as usize;
                let there = request.i32().map_err(malformed)?;
                if there == 1 {
                    bundle::envelope(request).map_err(malformed)?;
                    request.i32().map_err(malformed)?; // largest picture
                }
                let end = request.position() as usize;
                let duration = request.i64().map_err(malformed)?;
                request.nullable_string().map_err(malformed)?;
                finish(request)?;
                if !call.objects.is_empty() {
                    return Err(unanswered("object inside what a media session tells"));
                }
                // A refused update must not change the playback clamp either.
                let metadata = bundle::without_pictures(&call.parcel[start..end])
                    .map_err(|_| unanswered("metadata of an unknown type"))?;
                (self.metadata, self.duration) = (metadata, duration);
                self.tell(app, ON_METADATA_CHANGED, told(&self.metadata));
            }
            SET_PLAYBACK_STATE => {
                self.state = rest(call, request)?.to_vec();
                self.tell(app, ON_PLAYBACK_STATE_CHANGED, told(&self.state));
            }
            RESET_QUEUE => {
                finish(request)?;
                self.queue = None;
                self.tell_queue(app);
            }
            SET_QUEUE_TITLE => {
                self.title = rest(call, request)?.to_vec();
                self.tell(app, ON_QUEUE_TITLE_CHANGED, told(&self.title));
            }
            SET_EXTRAS => {
                self.extras = rest(call, request)?.to_vec();
                self.tell(app, ON_EXTRAS_CHANGED, told(&self.extras));
            }
            SET_RATING_TYPE => self.rating = word(request)?,
            // The volume stays with the app: the attributes choose the stream
            // of a volume key, and none gets here.
            SET_PLAYBACK_TO_LOCAL => {
                rest(call, request)?;
            }
            code => return Err(unanswered(format!("media session code {code}"))),
        }
        Ok(())
    }

    /// A `PendingIntent` of the session, or none.
    fn sender(&self, call: &Call<'_>, request: &mut Reader<'_>) -> Result<Option<u64>, Refusal> {
        let sender = match request.i32().map_err(malformed)? {
            0 => None,
            1 => {
                let at = request.position();
                let node = request.nullable_local_binder().map_err(malformed)?;
                if call.objects != [at] {
                    return Err(invalid());
                }
                Some(
                    node.filter(|&n| n >= super::super::activity::authority::FIRST_SENDER_NODE)
                        .ok_or_else(invalid)?,
                )
            }
            _ => return Err(invalid()),
        };
        finish(request)?;
        Ok(sender)
    }

    /// The next items of the queue, which the player sends in parts.
    fn enqueue<A: App>(&mut self, app: &A, call: &Call<'_>) -> Result<(), Refusal> {
        let mut request = Reader::new(call.parcel);
        if !call.objects.is_empty() {
            return Err(unanswered("object inside a queue"));
        }
        let (count, mut queue) = match self.coming.take() {
            Some(coming) => coming,
            None => {
                let count = request.i32().map_err(malformed)?;
                if !(0..=MAX_QUEUE).contains(&count) {
                    return Err(invalid());
                }
                (count as usize, Vec::new())
            }
        };
        let bytes = request.take(request.remaining()).map_err(malformed)?;
        let more = queue.len();
        queue.extend(items(bytes).ok_or_else(invalid)?);
        if queue.len() > count || (queue.len() == more && queue.len() < count) {
            return Err(invalid());
        }
        if queue.len() < count {
            // The word that ends a part belongs to no item.
            if let Some(last) = queue.last_mut() {
                last.truncate(last.len().saturating_sub(4));
            }
            self.coming = Some((count, queue));
            return Ok(());
        }
        self.queue = Some(queue);
        self.tell_queue(app);
        Ok(())
    }

    /// `ISessionController`: what a controller reads and asks.
    fn controlled<A: App>(
        &mut self,
        app: &A,
        call: &Call<'_>,
        package: &str,
        request: &mut Reader<'_>,
        reply: &mut Writer,
        objects: &mut Vec<u64>,
    ) -> Result<(), Refusal> {
        let caller = |request: &mut Reader<'_>| -> Result<(), Refusal> {
            match request.nullable_string().map_err(malformed)?.as_deref() {
                Some(name) if name == package => Ok(()),
                _ => Err(security("media controller outside session")),
            }
        };
        match call.code {
            SEND_COMMAND => {
                caller(request)?;
                let start = request.position() as usize;
                request.nullable_string().map_err(malformed)?;
                match request.i32().map_err(malformed)? {
                    0 => {}
                    1 => {
                        bundle::envelope(request).map_err(malformed)?;
                    }
                    _ => return Err(invalid()),
                }
                let end = request.position() as usize;
                let receiver = match request.i32().map_err(malformed)? {
                    0 => None,
                    1 => Some(request.handle().map_err(malformed)?),
                    _ => return Err(invalid()),
                };
                finish(request)?;
                if call.objects.len() != usize::from(receiver.is_some()) {
                    return Err(unanswered("object inside a media command"));
                }
                self.ask(app, call, package, ON_COMMAND, |w, objects| {
                    w.bytes.extend_from_slice(&call.parcel[start..end]);
                    w.i32(receiver.is_some().into());
                    if let Some(handle) = receiver {
                        w.handle(objects, handle);
                    }
                });
            }
            SEND_MEDIA_BUTTON => {
                caller(request)?;
                let key = rest(call, request)?;
                let intent = media_button(key.get(4..).ok_or_else(invalid)?);
                self.ask(
                    app,
                    call,
                    package,
                    ON_MEDIA_BUTTON_FROM_CONTROLLER,
                    |w, _| {
                        w.i32(1);
                        intent.write(w);
                    },
                );
                reply.i32((!self.ended).into());
            }
            REGISTER_CALLBACK | UNREGISTER_CALLBACK => {
                if call.code == REGISTER_CALLBACK {
                    caller(request)?;
                }
                let at = request.position();
                let handle = request.nullable_handle().map_err(malformed)?;
                finish(request)?;
                let handle = handle.filter(|h| *h != 0).ok_or_else(invalid)?;
                if call.objects != [at] {
                    return Err(invalid());
                }
                self.follow(app, handle, call.code == REGISTER_CALLBACK)?;
            }
            GET_PACKAGE_NAME => {
                reply.string(package);
            }
            GET_TAG => {
                reply.string(&self.tag);
            }
            GET_SESSION_INFO => reply.bytes.extend_from_slice(told(&self.info)),
            GET_LAUNCH_PENDING_INTENT => {
                reply.i32(self.launch.is_some().into());
                if let Some(node) = self.launch {
                    push_binder(reply, objects, node);
                }
            }
            GET_FLAGS => {
                reply.i64(self.flags.into());
            }
            GET_METADATA => reply.bytes.extend_from_slice(told(&self.metadata)),
            GET_PLAYBACK_STATE => {
                let now = alarm::Now::read().map_err(malformed)?.elapsed;
                let state = moved(told(&self.state), self.duration, now);
                reply.bytes.extend_from_slice(&state);
            }
            GET_QUEUE => write_queue(reply, self.queue.as_deref()),
            GET_QUEUE_TITLE => reply.bytes.extend_from_slice(told(&self.title)),
            GET_EXTRAS => reply.bytes.extend_from_slice(told(&self.extras)),
            GET_RATING_TYPE => {
                reply.i32(self.rating);
            }
            PREPARE..=SEND_CUSTOM_ACTION => {
                caller(request)?;
                let arguments = request.take(request.remaining()).map_err(malformed)?;
                if !call.objects.is_empty() {
                    return Err(unanswered("object inside a media control"));
                }
                self.ask(
                    app,
                    call,
                    package,
                    call.code - CONTROL_TO_CALLBACK,
                    |w, _| w.bytes.extend_from_slice(arguments),
                );
            }
            code => return Err(unanswered(format!("media controller code {code}"))),
        }
        Ok(())
    }

    fn follow<A: App>(&mut self, app: &A, handle: u32, on: bool) -> Result<(), Refusal> {
        let at = self.controllers.iter().position(|known| *known == handle);
        match (on, at) {
            (true, None) if self.ended => {
                let mut w = Writer::default();
                w.interface(CONTROLLER_CALLBACK);
                let gone = Parcel::new(w.bytes, Vec::new());
                if let Err(error) = app.send(handle, ON_SESSION_DESTROYED, gone) {
                    eprintln!("media-session: controller not told: {error}");
                }
            }
            (true, None) => {
                if self.controllers.len() == MAX_CONTROLLERS {
                    return Err(unanswered("too many media controllers"));
                }
                app.watch(handle)
                    .map_err(|_| unanswered("media controller not watched"))?;
                self.controllers.push(handle);
            }
            (false, Some(at)) => {
                self.controllers.remove(at);
                app.forget(handle, false)
                    .map_err(|_| unanswered("media controller release failed"))?;
            }
            _ => {}
        }
        Ok(())
    }
}

/// `ACTION_MEDIA_BUTTON` with its key, as `createMediaButtonIntent` makes it.
fn media_button(key: &[u8]) -> Intent {
    let mut body = Writer::default();
    body.i32(1)
        .string("android.intent.extra.KEY_EVENT")
        .i32(bundle::VAL_PARCELABLE);
    let mut event = Writer::default();
    event.string("android.view.KeyEvent");
    body.i32((event.bytes.len() + key.len()) as i32);
    body.bytes.extend(event.bytes);
    body.bytes.extend_from_slice(key);
    Intent {
        action: Some("android.intent.action.MEDIA_BUTTON".into()),
        flags: FLAG_RECEIVER_FOREGROUND,
        content_user_hint: -2,
        extras: Some(bundle::PrivateExtras::of(body.bytes)),
        ..Default::default()
    }
}

impl Sessions {
    pub(super) fn serves(&self, node: u64, code: u32) -> bool {
        let Some((number, part)) = place(node) else {
            return false;
        };
        self.known.iter().any(|session| session.number == number)
            && match part {
                0 => matches!(code, SEND_EVENT..=SET_PLAYBACK_TO_LOCAL),
                CONTROLLER_PART => {
                    matches!(code, SEND_COMMAND..=GET_FLAGS | PREPARE..=GET_RATING_TYPE)
                }
                QUEUE_PART => code == SEND_LIST,
                _ => false,
            }
    }

    /// A call to a binder of a session. The one that takes a queue has no
    /// interface token, so the caller did not check it.
    pub(super) fn answer_session<A: App>(
        &mut self,
        app: &A,
        call: &Call<'_>,
        package: &str,
    ) -> Result<Parcel, Refusal> {
        let (number, part) = place(call.node).ok_or_else(invalid)?;
        let session = (self.known.iter_mut())
            .find(|session| session.number == number)
            .ok_or_else(invalid)?;
        if part == QUEUE_PART {
            session.enqueue(app, call)?;
            return Ok(Parcel::new(Vec::new(), Vec::new()));
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request
            .interface(descriptor(call.node).unwrap_or_default())
            .map_err(|_| security("interface"))?;
        let (mut reply, mut objects) = (Writer::default(), Vec::new());
        reply.i32(0);
        if part == CONTROLLER_PART {
            session.controlled(app, call, package, &mut request, &mut reply, &mut objects)?;
        } else if !session.ended {
            session.told(app, call, &mut request, &mut reply, &mut objects)?;
        } else if matches!(call.code, GET_CONTROLLER | GET_BINDER_FOR_SET_QUEUE) {
            let part = if call.code == GET_CONTROLLER {
                CONTROLLER_PART
            } else {
                QUEUE_PART
            };
            push_binder(&mut reply, &mut objects, session.node(part));
        }
        Ok(Parcel::new(reply.bytes, objects))
    }

    /// `ISessionManager`.
    pub(super) fn answer<A: App>(
        &mut self,
        app: &A,
        call: &Call<'_>,
        package: &str,
        request: &mut Reader<'_>,
    ) -> Result<Parcel, Refusal> {
        let (mut reply, mut objects) = (Writer::default(), Vec::new());
        reply.i32(0);
        match call.code {
            CREATE_SESSION => {
                if request.nullable_string().map_err(malformed)?.as_deref() != Some(package) {
                    return Err(security("packageName is not owned by the calling process"));
                }
                let handle = request.handle().map_err(malformed)?;
                let tag = request.nullable_string().map_err(malformed)?;
                let start = request.position() as usize;
                match request.i32().map_err(malformed)? {
                    0 => {}
                    1 => {
                        bundle::envelope(request).map_err(malformed)?;
                    }
                    _ => return Err(invalid()),
                }
                let info = call.parcel[start..request.position() as usize].to_vec();
                let user = request.i32().map_err(malformed)?;
                finish(request)?;
                if handle == 0 || call.objects.len() != 1 {
                    return Err(unanswered("object inside the information of a session"));
                }
                if !matches!(user, 0 | USER_CURRENT) {
                    return Err(security("media session of another user"));
                }
                if self.known.iter().filter(|session| !session.ended).count() == MAX_SESSIONS {
                    let reason = "Created too many sessions. count=100";
                    return Err(Refusal::Exception(EX_ILLEGAL_STATE, reason.into()));
                }
                app.watch(handle)
                    .map_err(|_| unanswered("media session not watched"))?;
                let session = Session {
                    number: self.issued,
                    callback: handle,
                    tag: tag.unwrap_or_default(),
                    info,
                    duration: -1,
                    ..Default::default()
                };
                self.issued += 1;
                push_binder(&mut reply, &mut objects, session.node(0));
                self.known.push(session);
                if self.known.iter().filter(|session| session.ended).count() > MAX_ENDED
                    && let Some(at) = self.known.iter().position(|session| session.ended)
                {
                    self.known.remove(at);
                }
            }
            // Only who controls media, or hears of notifications, sees the
            // sessions of others. No app here does.
            GET_SESSIONS | ADD_SESSIONS_LISTENER => {
                return Err(security("Missing permission to control media."));
            }
            REMOVE_SESSIONS_LISTENER => {}
            IS_GLOBAL_PRIORITY_ACTIVE | IS_TRUSTED => {
                reply.i32(0);
            }
            code => return Err(unanswered(format!("media sessions code {code}"))),
        }
        Ok(Parcel::new(reply.bytes, objects))
    }

    /// Whether the dead binder was a player or a controller. It is released.
    pub(super) fn died<A: App>(&mut self, app: &A, cookie: u64) -> bool {
        let mut found = false;
        for session in &mut self.known {
            if !session.ended && u64::from(session.callback) == cookie {
                found = true;
                if let Err(error) = session.end(app, true) {
                    eprintln!("media-session: dead session not released: {error}");
                }
            } else if let Some(at) =
                (session.controllers.iter()).position(|handle| u64::from(*handle) == cookie)
            {
                found = true;
                if let Err(error) = app.forget(session.controllers.remove(at), true) {
                    eprintln!("media-session: dead controller not released: {error}");
                }
            }
        }
        found
    }

    pub(super) fn release<A: App>(&mut self, app: &A) -> io::Result<()> {
        let mut result = Ok(());
        for mut session in self.known.drain(..) {
            result = result.and(session.end(app, false));
        }
        result
    }
}

#[cfg(test)]
mod tests;
