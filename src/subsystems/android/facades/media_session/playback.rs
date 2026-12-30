//! Playback state and controller operations share a single session timeline.
use crate::core::constants::android::intent as intent_keys;
use super::*;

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
pub(super) fn write_queue(w: &mut Writer, queue: Option<&[Vec<u8>]>) {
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
    /// `ISession`: what the player tells.
    pub(super) fn told<A: App>(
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
                    note(format_args!("media-session: session not released: {error}"));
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
                    node.filter(|&n| {
                        n >= super::super::super::activity::authority::FIRST_SENDER_NODE
                    })
                    .ok_or_else(invalid)?,
                )
            }
            _ => return Err(invalid()),
        };
        finish(request)?;
        Ok(sender)
    }

    /// The next items of the queue, which the player sends in parts.
    pub(super) fn enqueue<A: App>(&mut self, app: &A, call: &Call<'_>) -> Result<(), Refusal> {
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
        // The queue node outlives the player. Validate late deliveries for
        // the normal Binder reply, but keep end()'s empty state terminal.
        if self.ended {
            return Ok(());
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
    pub(super) fn controlled<A: App>(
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
                    note(format_args!("media-session: controller not told: {error}"));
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
        .string(intent_keys::EXTRA_KEY_EVENT)
        .i32(bundle::VAL_PARCELABLE);
    let mut event = Writer::default();
    event.string("android.view.KeyEvent");
    body.i32((event.bytes.len() + key.len()) as i32);
    body.bytes.extend(event.bytes);
    body.bytes.extend_from_slice(key);
    Intent {
        action: Some(intent_keys::ACTION_MEDIA_BUTTON.into()),
        flags: FLAG_RECEIVER_FOREGROUND,
        content_user_hint: -2,
        extras: Some(bundle::PrivateExtras::of(body.bytes)),
        ..Default::default()
    }
}
