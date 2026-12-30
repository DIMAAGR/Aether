//! Route only session nodes owned by this service and keep ended sessions bounded.
use super::*;

pub(super) fn invalid() -> Refusal {
    malformed(io::ErrorKind::InvalidData.into())
}

pub(super) fn security(reason: &str) -> Refusal {
    Refusal::Exception(EX_SECURITY, reason.into())
}

/// The session of a node and which of its binders it is.
fn place(node: u64) -> Option<(u64, u64)> {
    let at = node.checked_sub(FIRST_NODE)?;
    Some((at / PER_SESSION, at % PER_SESSION))
}

pub(in super::super) fn owns(node: u64) -> bool {
    (FIRST_NODE..super::super::super::activity::authority::FIRST_SENDER_NODE).contains(&node)
}

pub(in super::super) fn descriptor(node: u64) -> Option<&'static str> {
    match place(node)?.1 {
        0 => Some(SESSION),
        CONTROLLER_PART => Some(CONTROLLER),
        // The binder that takes a queue has none.
        QUEUE_PART => Some(""),
        _ => None,
    }
}

pub(in super::super) fn known(code: u32) -> bool {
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
pub(super) fn rest<'a>(call: &Call<'a>, request: &mut Reader<'_>) -> Result<&'a [u8], Refusal> {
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
pub(super) fn told(value: &[u8]) -> &[u8] {
    if value.is_empty() { &[0; 4] } else { value }
}

impl Sessions {
    pub(in super::super) fn serves(&self, node: u64, code: u32) -> bool {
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
    pub(in super::super) fn answer_session<A: App>(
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
    pub(in super::super) fn answer<A: App>(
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
                // A new session is live. Count the existing ones and find
                // the oldest tombstone before watch, but evict only on success.
                let mut first_ended = None;
                let mut ended = 0;
                for (at, session) in self.known.iter().enumerate() {
                    if session.ended {
                        first_ended.get_or_insert(at);
                        ended += 1;
                    }
                }
                if self.known.len() - ended == MAX_SESSIONS {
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
                if ended > MAX_ENDED
                    && let Some(at) = first_ended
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
    pub(in super::super) fn died<A: App>(&mut self, app: &A, cookie: u64) -> bool {
        let mut found = false;
        for session in &mut self.known {
            if !session.ended && u64::from(session.callback) == cookie {
                found = true;
                if let Err(error) = session.end(app, true) {
                    note(format_args!(
                        "media-session: dead session not released: {error}"
                    ));
                }
            } else if let Some(at) =
                (session.controllers.iter()).position(|handle| u64::from(*handle) == cookie)
            {
                found = true;
                if let Err(error) = app.forget(session.controllers.remove(at), true) {
                    note(format_args!(
                        "media-session: dead controller not released: {error}"
                    ));
                }
            }
        }
        found
    }

    pub(in super::super) fn release<A: App>(&mut self, app: &A) -> io::Result<()> {
        let mut result = Ok(());
        for mut session in self.known.drain(..) {
            result = result.and(session.end(app, false));
        }
        result
    }
}
