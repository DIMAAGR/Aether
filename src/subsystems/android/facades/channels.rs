//! The notification channels of the app, kept for the session, with the
//! rules of r1 `PreferencesHelper`. The user decides whether the app may post
//! (`POST_NOTIFICATIONS`). The Mac has no place to show one yet, so none is
//! posted or active either way, and the log says which.
use super::*;
use std::{
    collections::BTreeMap,
    time::{SystemTime, UNIX_EPOCH},
};

const CANCEL_ALL: u32 = 1;
const ENQUEUE: u32 = 7;
const CANCEL_WITH_TAG: u32 = 8;
const ENABLED_FOR_PACKAGE: u32 = 19;
pub(super) const ENABLED: u32 = 20;
const CREATE_GROUPS: u32 = 30;
pub(super) const CREATE: u32 = 31;
pub(super) const GET: u32 = 43;
pub(super) const DELETE: u32 = 47;
pub(super) const LIST: u32 = 48;
const DELETE_GROUP: u32 = 53;
const GET_GROUP: u32 = 54;
pub(super) const LIST_GROUPS: u32 = 55;
const ACTIVE: u32 = 64;

const CHANNEL: &str = "android.app.NotificationChannel";
const GROUP: &str = "android.app.NotificationChannelGroup";
const SLICE: &str = "android.content.pm.ParceledListSlice";
/// `NotificationChannel.DEFAULT_CHANNEL_ID`.
const DEFAULT_CHANNEL: &str = "miscellaneous";
const UNSPECIFIED: i32 = -1000;
/// `PreferencesHelper.NOTIFICATION_CHANNEL_COUNT_LIMIT` and its groups.
const MAX_CHANNELS: usize = 5000;
const MAX_GROUPS: usize = 6000;
/// r1 hands a longer list over through a binder, which is not modelled.
const MAX_REPLY: usize = 128 * 1024;

#[derive(Default)]
pub(super) struct Channels {
    pub(super) allowed: bool,
    channels: BTreeMap<String, Channel>,
    groups: BTreeMap<String, Group>,
}

/// `NotificationChannel.writeToParcel`, in its order. The session neither
/// plays nor shows what `alerts` and `audio` hold, so they stay as sent.
#[derive(Clone, Debug, PartialEq)]
struct Channel {
    id: String,
    name: Option<String>,
    description: Option<String>,
    importance: i32,
    bypass_dnd: i32,
    lockscreen: i32,
    /// Sound, lights, vibration pattern and effect.
    alerts: Vec<u8>,
    locked_fields: i32,
    task_shown: i32,
    vibration: i32,
    badge: i32,
    deleted: i32,
    group: Option<String>,
    /// Audio attributes and light color.
    audio: Vec<u8>,
    blockable: i32,
    bubbles: i32,
    original_importance: i32,
    parent: Option<String>,
    conversation: Option<String>,
    demoted: i32,
    important_conversation: i32,
    deleted_time: i64,
    locked_default_app: i32,
}

#[derive(Clone, Debug, PartialEq)]
struct Group {
    id: String,
    name: String,
    description: Option<String>,
    blocked: i32,
    locked_fields: i32,
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn illegal(reason: &str) -> Refusal {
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

fn write_marked(writer: &mut Writer, value: Option<&str>) {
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

fn skip_alerts(request: &mut Reader<'_>) -> io::Result<()> {
    match request.i32()? {
        0 => {}
        // A string, opaque or hierarchical Uri. r1 writes each as its kind
        // and its text.
        1 if (1..=3).contains(&request.i32()?) => {
            request.string8()?.ok_or_else(invalid)?;
        }
        _ => return Err(io::ErrorKind::Unsupported.into()),
    }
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

fn skip_audio(request: &mut Reader<'_>) -> io::Result<()> {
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

    fn write(&self, writer: &mut Writer) {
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
fn write_slice<T>(writer: &mut Writer, class: &str, items: &[T], write: impl Fn(&T, &mut Writer)) {
    writer.i32(items.len() as i32);
    if items.is_empty() {
        return;
    }
    writer.string(class);
    for item in items {
        writer.i32(1);
        write(item, writer);
    }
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

pub(super) fn known(code: u32) -> bool {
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
    )
}

impl Channels {
    pub(super) fn answer(
        &mut self,
        call: &Call<'_>,
        package: &str,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        let outside = || Refusal::Exception(EX_SECURITY, "notification outside session".into());
        if request.string().map_err(malformed)? != package {
            return Err(outside());
        }
        if call.code == ENQUEUE {
            // The Notification is not read. r1 drops it too, without telling
            // the app, when the user has not granted its notifications.
            eprintln!(
                "notification: not posted, {} uid={}",
                if self.allowed {
                    "Aether shows none yet"
                } else {
                    "notifications are off"
                },
                call.uid
            );
            return Ok(());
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
        match call.code {
            CANCEL_ALL => user(request)?,
            CANCEL_WITH_TAG => {
                other(request)?;
                request.nullable_string().map_err(malformed)?; // tag
                request.i32().map_err(malformed)?; // id
                user(request)?;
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
                let live: Vec<_> = self.live().collect();
                reply.i32(1);
                write_slice(reply, CHANNEL, &live, |channel, w| channel.write(w));
            }
            DELETE => {
                let id = request.string().map_err(malformed)?;
                if id == DEFAULT_CHANNEL {
                    return Err(illegal("Cannot delete default channel"));
                }
                if let Some(channel) = self.channels.get_mut(&id) {
                    channel.delete();
                }
            }
            DELETE_GROUP => {
                let id = request.string().map_err(malformed)?;
                if self.groups.remove(&id).is_some() {
                    self.channels
                        .values_mut()
                        .filter(|channel| channel.group.as_ref() == Some(&id))
                        .for_each(Channel::delete);
                }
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
                let groups: Vec<_> = self.groups.values().collect();
                reply.i32(1);
                write_slice(reply, GROUP, &groups, |group, w| self.write_group(group, w));
            }
            code => return Err(unanswered(format!("notification code {code}"))),
        }
        finish(request)?;
        if reply.bytes.len() > MAX_REPLY {
            return Err(unanswered("notification channel list too long"));
        }
        Ok(())
    }

    fn live(&self) -> impl Iterator<Item = &Channel> {
        self.channels
            .values()
            .filter(|channel| channel.deleted == 0)
    }

    /// `PreferencesHelper.createNotificationChannel` from the target app.
    fn create(&mut self, mut new: Channel) -> Result<(), Refusal> {
        if new.name.as_ref().is_none_or(String::is_empty) {
            return Err(illegal("null"));
        }
        if !(0..=5).contains(&new.importance) {
            return Err(illegal("Invalid importance level"));
        }
        if new
            .group
            .as_ref()
            .is_some_and(|id| !self.groups.contains_key(id))
        {
            return Err(illegal("NotificationChannelGroup doesn't exist"));
        }
        if new.id == DEFAULT_CHANNEL {
            return Err(illegal("Reserved id"));
        }
        if let Some(old) = self.channels.get_mut(&new.id) {
            // Everything else belongs to the user once the channel exists.
            if old.deleted != 0 {
                (old.deleted, old.deleted_time) = (0, -1);
            }
            old.name = new.name;
            old.description = new.description;
            old.blockable = new.blockable;
            if old.group.is_none() {
                old.group = new.group;
            }
            if old.locked_fields == 0 {
                old.importance = old.importance.min(new.importance);
            }
            if old.original_importance == UNSPECIFIED {
                old.original_importance = new.importance;
            }
            return Ok(());
        }
        if self.channels.len() >= MAX_CHANNELS {
            return Err(Refusal::Exception(
                EX_ILLEGAL_STATE,
                "Limit exceed; cannot create more channels".into(),
            ));
        }
        if new
            .parent
            .as_ref()
            .is_some_and(|id| !self.channels.contains_key(id))
        {
            return Err(illegal(
                "Tried to create a conversation channel without a preexisting parent",
            ));
        }
        // The defaults of a package the user has not configured.
        new.bypass_dnd = 0;
        new.lockscreen = UNSPECIFIED;
        new.bubbles = -1;
        new.important_conversation = 0;
        new.locked_fields = 0;
        new.locked_default_app = 0;
        new.original_importance = new.importance;
        self.channels.insert(new.id.clone(), new);
        Ok(())
    }

    fn create_group(&mut self, mut new: Group) -> Result<(), Refusal> {
        if new.name.is_empty() {
            return Err(illegal("group.getName() can't be empty"));
        }
        match self.groups.get(&new.id) {
            Some(old) => (new.blocked, new.locked_fields) = (old.blocked, old.locked_fields),
            None if self.groups.len() >= MAX_GROUPS => {
                return Err(Refusal::Exception(
                    EX_ILLEGAL_STATE,
                    "Limit exceed; cannot create more groups".into(),
                ));
            }
            None => (new.blocked, new.locked_fields) = (0, 0),
        }
        self.groups.insert(new.id.clone(), new);
        Ok(())
    }

    fn write_group(&self, group: &Group, writer: &mut Writer) {
        write_marked(writer, Some(&group.id));
        write_marked(writer, Some(&group.name));
        write_marked(writer, group.description.as_deref());
        let members: Vec<_> = self
            .live()
            .filter(|channel| channel.group.as_ref() == Some(&group.id))
            .collect();
        writer.i32(1).string(SLICE);
        write_slice(writer, CHANNEL, &members, |channel, w| channel.write(w));
        writer.i32(group.blocked).i32(group.locked_fields);
    }
}

impl Channel {
    fn delete(&mut self) {
        if self.deleted == 0 {
            self.deleted = 1;
            self.deleted_time = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |time| time.as_millis() as i64);
        }
    }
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
