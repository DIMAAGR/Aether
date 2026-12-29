//! Check package and user before passing a decoded notification to the publisher.
use super::*;

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

pub(super) fn illegal(reason: &str) -> Refusal {
    Refusal::Exception(EX_ILLEGAL_ARGUMENT, reason.into())
}

/// A string after the byte that tells whether it is there.
fn marked(request: &mut Reader<'_>) -> io::Result<Option<String>> {
    match request.i32()? {
        0 => Ok(None),
        1 => request.string().map(Some),
        _ => Err(invalid()),
    }
}

pub(super) fn write_marked(writer: &mut Writer, value: Option<&str>) {
    writer.i32(i32::from(value.is_some()));
    if let Some(value) = value {
        writer.string(value);
    }
}

fn write_nullable(writer: &mut Writer, value: Option<&str>) {
    match value {
        Some(value) => writer.string(value),
        None => writer.i32(-1),
    };
}

fn size(request: &mut Reader<'_>) -> io::Result<usize> {
    usize::try_from(request.i32()?).map_err(|_| invalid())
}

pub(in super::super) fn skip_sound(request: &mut Reader<'_>) -> io::Result<()> {
    match request.i32()? {
        0 => Ok(()),
        // A string, opaque or hierarchical Uri. r1 writes each as its kind
        // and its text.
        1 if (1..=3).contains(&request.i32()?) => request.string8()?.ok_or_else(invalid).map(drop),
        _ => Err(io::ErrorKind::Unsupported.into()),
    }
}

fn skip_alerts(request: &mut Reader<'_>) -> io::Result<()> {
    skip_sound(request)?;
    request.i32()?; // lights
    let pattern = request.i32()?;
    if pattern != -1 {
        let bytes = usize::try_from(pattern)
            .ok()
            .and_then(|count| count.checked_mul(8))
            .ok_or_else(invalid)?;
        request.take(bytes)?;
    }
    if request.i32()? != 0 {
        // VibrationEffect.Composed: a list of length-prefixed Parcelables
        // and the repeat index.
        request.list(|segment| {
            const VAL_PARCELABLE: i32 = 4;
            if segment.i32()? != VAL_PARCELABLE {
                return Err(invalid());
            }
            let length = size(segment)?;
            segment.take(length).map(drop)
        })?;
        request.i32()?;
    }
    Ok(())
}

pub(in super::super) fn skip_attributes(request: &mut Reader<'_>) -> io::Result<()> {
    if request.i32()? != 0 {
        // Usage, content type, source, flags and how the tags are written.
        for _ in 0..4 {
            request.i32()?;
        }
        if request.i32()? & 1 == 0 {
            request.list(Reader::nullable_string)?;
        } else {
            request.nullable_string()?;
        }
        const NO_BUNDLE: i32 = -1977;
        if request.i32()? != NO_BUNDLE {
            return Err(io::ErrorKind::Unsupported.into());
        }
    }
    Ok(())
}

fn skip_audio(request: &mut Reader<'_>) -> io::Result<()> {
    skip_attributes(request)?;
    request.i32().map(drop) // light color
}

impl Channel {
    fn read(call: &Call<'_>, request: &mut Reader<'_>) -> io::Result<Self> {
        let raw = |request: &mut Reader<'_>,
                   skip: fn(&mut Reader<'_>) -> io::Result<()>|
         -> io::Result<Vec<u8>> {
            let start = request.position() as usize;
            skip(request)?;
            Ok(call.parcel[start..request.position() as usize].to_vec())
        };
        Ok(Self {
            id: marked(request)?.ok_or_else(invalid)?,
            name: marked(request)?,
            description: marked(request)?,
            importance: request.i32()?,
            bypass_dnd: request.i32()?,
            lockscreen: request.i32()?,
            alerts: raw(request, skip_alerts)?,
            locked_fields: request.i32()?,
            task_shown: request.i32()?,
            vibration: request.i32()?,
            badge: request.i32()?,
            deleted: request.i32()?,
            group: marked(request)?,
            audio: raw(request, skip_audio)?,
            blockable: request.i32()?,
            bubbles: request.i32()?,
            original_importance: request.i32()?,
            parent: request.nullable_string()?,
            conversation: request.nullable_string()?,
            demoted: request.i32()?,
            important_conversation: request.i32()?,
            deleted_time: request.i64()?,
            locked_default_app: request.i32()?,
        })
    }

    pub(super) fn write(&self, writer: &mut Writer) {
        write_marked(writer, Some(&self.id));
        write_marked(writer, self.name.as_deref());
        write_marked(writer, self.description.as_deref());
        writer
            .i32(self.importance)
            .i32(self.bypass_dnd)
            .i32(self.lockscreen);
        writer.bytes.extend_from_slice(&self.alerts);
        writer
            .i32(self.locked_fields)
            .i32(self.task_shown)
            .i32(self.vibration)
            .i32(self.badge)
            .i32(self.deleted);
        write_marked(writer, self.group.as_deref());
        writer.bytes.extend_from_slice(&self.audio);
        writer
            .i32(self.blockable)
            .i32(self.bubbles)
            .i32(self.original_importance);
        write_nullable(writer, self.parent.as_deref());
        write_nullable(writer, self.conversation.as_deref());
        writer
            .i32(self.demoted)
            .i32(self.important_conversation)
            .i64(self.deleted_time)
            .i32(self.locked_default_app);
    }
}

/// `BaseParceledListSlice`: the count, the class and each present element.
pub(super) fn write_slice<'a, T: 'a>(
    writer: &mut Writer,
    class: &str,
    items: impl Iterator<Item = &'a T>,
    write: impl Fn(&T, &mut Writer),
) {
    // Filtered channel lists have no count until the last live member.
    let at = writer.bytes.len();
    writer.i32(0);
    let mut count = 0_i32;
    for item in items {
        if count == 0 {
            writer.string(class);
        }
        writer.i32(1);
        write(item, writer);
        count += 1;
    }
    writer.bytes[at..at + 4].copy_from_slice(&count.to_le_bytes());
}

fn read_slice<T>(
    request: &mut Reader<'_>,
    class: &str,
    mut item: impl FnMut(&mut Reader<'_>) -> io::Result<T>,
) -> io::Result<Vec<T>> {
    let count = size(request)?;
    if count == 0 {
        return Ok(Vec::new());
    }
    if count > request.remaining() / 4 || request.string()? != class {
        return Err(invalid());
    }
    (0..count)
        .map(|_| match request.i32()? {
            1 => item(request),
            // The rest is behind a binder.
            _ => Err(io::ErrorKind::Unsupported.into()),
        })
        .collect()
}

pub(in super::super) fn known(code: u32) -> bool {
    matches!(
        code,
        CANCEL_ALL
            | ENQUEUE
            | CANCEL_WITH_TAG
            | ENABLED_FOR_PACKAGE
            | ENABLED
            | CREATE_GROUPS
            | CREATE
            | GET
            | DELETE
            | LIST
            | DELETE_GROUP
            | GET_GROUP
            | LIST_GROUPS
            | ACTIVE
            | APP_ACTIVE
            | SET_DELEGATE
            | GET_DELEGATE
            | FULL_SCREEN
    )
}

impl Channels {
    pub(in super::super) fn answer(
        &mut self,
        call: &Call<'_>,
        package: &str,
        request: &mut Reader<'_>,
        reply: &mut Writer,
        mut present: impl FnMut(ToastAction<'_>) -> io::Result<bool>,
    ) -> Result<(), Refusal> {
        let outside = || Refusal::Exception(EX_SECURITY, "notification outside session".into());
        if call.code == FULL_SCREEN {
            // An `AttributionSource`: size, pid, uid, device, package. The
            // rest names no other caller.
            let present = request.i32().map_err(malformed)?;
            let size = request.i32().map_err(malformed)?;
            if present != 1 || size < 20 {
                return Err(malformed(invalid()));
            }
            request.i32().map_err(malformed)?;
            let uid = request.i32().map_err(malformed)?;
            request.i32().map_err(malformed)?;
            let name = request.nullable_string().map_err(malformed)?;
            if u32::try_from(uid).ok() != Some(call.uid) || name.as_deref() != Some(package) {
                return Err(outside());
            }
            reply.i32(i32::from(self.full_screen));
            return Ok(());
        }
        if request.string().map_err(malformed)? != package {
            return Err(outside());
        }
        if call.code == ENQUEUE {
            return self.enqueue(call, package, request, present);
        }
        if !call.objects.is_empty() {
            return Err(malformed(invalid()));
        }
        let other = |request: &mut Reader<'_>| match request.nullable_string() {
            Ok(name) if name.as_deref() == Some(package) => Ok(()),
            Ok(_) => Err(outside()),
            Err(error) => Err(malformed(error)),
        };
        let user = |request: &mut Reader<'_>| match request.i32() {
            Ok(0) => Ok(()),
            Ok(_) => Err(outside()),
            Err(error) => Err(malformed(error)),
        };
        // Cancellation and deletion must consume the entire request before a
        // withdrawal can reach the host or a channel can become a tombstone.
        match call.code {
            CANCEL_ALL => {
                user(request)?;
                finish(request)?;
                self.active.retain(|_, (number, notice)| {
                    let kept = notice.of_service();
                    if !kept {
                        withdraw(&mut present, *number);
                    }
                    kept
                });
                return check_reply(reply);
            }
            CANCEL_WITH_TAG => {
                other(request)?;
                let tag = request.nullable_string().map_err(malformed)?;
                let id = request.i32().map_err(malformed)?;
                user(request)?;
                finish(request)?;
                let key = (tag, id);
                // The one of a running service leaves with the service.
                if let std::collections::btree_map::Entry::Occupied(entry) = self.active.entry(key)
                    && !entry.get().1.of_service()
                {
                    let (number, _) = entry.remove();
                    withdraw(&mut present, number);
                }
                return check_reply(reply);
            }
            ENABLED_FOR_PACKAGE => {
                if u32::try_from(request.i32().map_err(malformed)?).ok() != Some(call.uid) {
                    return Err(outside());
                }
                reply.i32(i32::from(self.allowed));
            }
            ENABLED => {
                reply.i32(i32::from(self.allowed));
            }
            // An empty array.
            ACTIVE => {
                reply.i32(0);
            }
            // Empty ParceledListSlice, matching ACTIVE until full Notifications round-trip.
            APP_ACTIVE => {
                user(request)?;
                reply.i32(1);
                write_slice(
                    reply,
                    "android.service.notification.StatusBarNotification",
                    std::iter::empty::<&()>(),
                    |_, _| {},
                );
            }
            // Cross-package notification delegation is not supported; clearing to null is valid.
            SET_DELEGATE => {
                if request.nullable_string().map_err(malformed)?.is_some() {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "notification delegation unsupported".into(),
                    ));
                }
            }
            GET_DELEGATE => {
                write_nullable(reply, None);
            }
            CREATE | CREATE_GROUPS => {
                if request.i32().map_err(malformed)? != 1 {
                    return Err(malformed(invalid()));
                }
                let unreadable = |error: io::Error| match error.kind() {
                    io::ErrorKind::Unsupported => unanswered("notification channel form"),
                    _ => malformed(error),
                };
                if call.code == CREATE {
                    let list = read_slice(request, CHANNEL, |r| Channel::read(call, r))
                        .map_err(unreadable)?;
                    finish(request)?;
                    // One at a time, as r1: the ones before a refusal stay.
                    list.into_iter().try_for_each(|c| self.create(c))?;
                } else {
                    let list = read_slice(request, GROUP, read_group).map_err(unreadable)?;
                    finish(request)?;
                    list.into_iter().try_for_each(|g| self.create_group(g))?;
                }
                return Ok(());
            }
            GET => {
                user(request)?;
                other(request)?;
                let id = request.nullable_string().map_err(malformed)?;
                let found = id
                    .and_then(|id| self.channels.get(&id))
                    .filter(|channel| channel.deleted == 0);
                reply.i32(i32::from(found.is_some()));
                if let Some(channel) = found {
                    channel.write(reply);
                }
            }
            LIST => {
                other(request)?;
                user(request)?;
                reply.i32(1);
                write_slice(reply, CHANNEL, self.live(), Channel::write);
            }
            DELETE => {
                let id = request.string().map_err(malformed)?;
                if id == DEFAULT_CHANNEL {
                    return Err(illegal("Cannot delete default channel"));
                }
                finish(request)?;
                if let Some(channel) = self.channels.get_mut(&id) {
                    channel.delete();
                }
                return check_reply(reply);
            }
            DELETE_GROUP => {
                let id = request.string().map_err(malformed)?;
                finish(request)?;
                if self.groups.remove(&id).is_some() {
                    self.channels
                        .values_mut()
                        .filter(|channel| channel.group.as_ref() == Some(&id))
                        .for_each(Channel::delete);
                }
                return check_reply(reply);
            }
            GET_GROUP => {
                let id = request.nullable_string().map_err(malformed)?;
                let found = id.and_then(|id| self.groups.get(&id));
                reply.i32(i32::from(found.is_some()));
                if let Some(group) = found {
                    self.write_group(group, reply);
                }
            }
            LIST_GROUPS => {
                reply.i32(1);
                write_slice(reply, GROUP, self.groups.values(), |group, w| {
                    self.write_group(group, w)
                });
            }
            code => return Err(unanswered(format!("notification code {code}"))),
        }
        finish(request)?;
        check_reply(reply)
    }
}

fn check_reply(reply: &Writer) -> Result<(), Refusal> {
    if reply.bytes.len() > MAX_REPLY {
        return Err(unanswered("notification channel list too long"));
    }
    Ok(())
}

fn read_group(request: &mut Reader<'_>) -> io::Result<Group> {
    let id = marked(request)?.ok_or_else(invalid)?;
    let name = marked(request)?.unwrap_or_default();
    let description = marked(request)?;
    match request.i32()? {
        0 => {}
        // The app cannot put channels in a group this way: r1 ignores them.
        1 if request.string()? == SLICE && request.i32()? == 0 => {}
        _ => return Err(io::ErrorKind::Unsupported.into()),
    }
    Ok(Group {
        id,
        name,
        description,
        blocked: request.i32()?,
        locked_fields: request.i32()?,
    })
}
