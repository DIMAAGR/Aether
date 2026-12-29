//! The notification channels of the app, kept for the session, with the
//! rules of r1 `PreferencesHelper`. The user decides whether the app may post
//! (`POST_NOTIFICATIONS`). What it posts goes to the Notification Center of
//! the Mac through the launcher of the app. The app is not told what is
//! active: that needs the whole `Notification` back.
use super::{notification::Notice, *};
use crate::platforms::window_actions::Reply;
use std::{
    collections::BTreeMap,
    time::{SystemTime, UNIX_EPOCH},
};

const CANCEL_ALL: u32 = 1;
pub(crate) const ENQUEUE: u32 = 7;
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
pub(super) const APP_ACTIVE: u32 = 143;
pub(super) const SET_DELEGATE: u32 = 144;
pub(super) const GET_DELEGATE: u32 = 145;
pub(super) const FULL_SCREEN: u32 = 147;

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
/// `NotificationManagerService.MAX_PACKAGE_NOTIFICATIONS`.
const MAX_ACTIVE: usize = 50;
/// `IMPORTANCE_DEFAULT`: from here on a notification makes itself noticed.
const NOTICEABLE: i32 = 3;

#[derive(Default)]
pub(super) struct Channels {
    pub(super) allowed: bool,
    /// `USE_FULL_SCREEN_INTENT`, which r1 grants when the app is installed.
    /// The alert of the Mac stays the same: r1 only opens the screen by
    /// itself while the device is locked or off.
    pub(super) full_screen: bool,
    channels: BTreeMap<String, Channel>,
    groups: BTreeMap<String, Group>,
    /// By tag and id. The number names it to the Mac and is never reused.
    active: BTreeMap<(Option<String>, i32), (u64, Notice)>,
    numbered: u64,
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

pub(super) fn skip_sound(request: &mut Reader<'_>) -> io::Result<()> {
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

pub(super) fn skip_attributes(request: &mut Reader<'_>) -> io::Result<()> {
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
fn write_slice<'a, T: 'a>(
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
            | APP_ACTIVE
            | SET_DELEGATE
            | GET_DELEGATE
            | FULL_SCREEN
    )
}

impl Channels {
    pub(super) fn answer(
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
                if !(self.active.get(&key)).is_some_and(|(_, notice)| notice.of_service())
                    && let Some((number, _)) = self.active.remove(&key)
                {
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

    /// `NotificationManagerService.enqueueNotificationInternal`. As in r1, a
    /// notification that is not shown is no error for the app.
    fn enqueue(
        &mut self,
        call: &Call<'_>,
        package: &str,
        request: &mut Reader<'_>,
        present: impl FnMut(ToastAction<'_>) -> io::Result<bool>,
    ) -> Result<(), Refusal> {
        let outside = || Refusal::Exception(EX_SECURITY, "notification outside session".into());
        // The calling package may differ from the one it posts for.
        let caller = request.nullable_string().map_err(malformed)?;
        let user = call
            .parcel
            .last_chunk()
            .map(|word| i32::from_le_bytes(*word));
        if caller.as_deref() != Some(package) || !matches!(user, Some(0 | -2)) {
            return Err(outside());
        }
        let tag = request.nullable_string().map_err(malformed)?;
        let id = request.i32().map_err(malformed)?;
        if request.i32().map_err(malformed)? != 1 {
            return Err(illegal("null notification"));
        }
        self.post((tag, id), false, request, present)
    }

    /// `ServiceRecord.postNotification`: what a service shows while it runs in
    /// the foreground, without a tag. r1 ends the app over a channel that does
    /// not exist, and here it is only not shown.
    pub(super) fn post_service(
        &mut self,
        id: i32,
        request: &mut Reader<'_>,
        present: impl FnMut(ToastAction<'_>) -> io::Result<bool>,
    ) -> Result<(), Refusal> {
        self.post((None, id), true, request, present)
    }

    /// The service no longer holds its notification. It leaves the Mac, or
    /// stays as one that the app and the user can take away.
    pub(super) fn end_service(
        &mut self,
        id: i32,
        remove: bool,
        mut present: impl FnMut(ToastAction<'_>) -> io::Result<bool>,
    ) {
        let key = (None, id);
        if remove {
            if let Some((number, _)) = self.active.remove(&key) {
                withdraw(&mut present, number);
            }
        } else if let Some((_, notice)) = self.active.get_mut(&key) {
            notice.flags &= !notification::FOREGROUND_SERVICE;
        }
    }

    fn post(
        &mut self,
        key: (Option<String>, i32),
        service: bool,
        request: &mut Reader<'_>,
        mut present: impl FnMut(ToastAction<'_>) -> io::Result<bool>,
    ) -> Result<(), Refusal> {
        let id = key.1;
        if !self.allowed {
            eprintln!("notification: not posted, notifications are off");
            return Ok(());
        }
        let mut notice = match notification::read(request) {
            Ok((notice, rest)) => {
                if let Some(reason) = rest {
                    eprintln!("notification: id={id} read in part: {reason}");
                }
                notice
            }
            Err(reason) => {
                eprintln!("notification: id={id} not shown, unknown form: {reason}");
                return Ok(());
            }
        };
        let channel = notice.channel.as_ref().map(|id| {
            self.channels
                .get(id)
                .filter(|channel| channel.deleted == 0)
                .map(|channel| channel.importance)
        });
        let importance = match channel {
            Some(Some(importance)) => importance,
            // The app named a channel it never created.
            Some(None) => {
                eprintln!("notification: id={id} not posted, no such channel");
                return Ok(());
            }
            None => NOTICEABLE - 1,
        };
        if importance <= 0 {
            return Ok(());
        }
        let old = self.active.get(&key);
        // Only a service gives the flag, and an update keeps it.
        if service || old.is_some_and(|(_, old)| old.of_service()) {
            notice.flags |= notification::FOREGROUND_SERVICE;
        } else {
            notice.flags &= !notification::FOREGROUND_SERVICE;
        }
        if old.is_none() && self.active.len() >= MAX_ACTIVE {
            eprintln!("notification: id={id} not posted, {MAX_ACTIVE} are active");
            return Ok(());
        }
        let alert = importance >= NOTICEABLE && (old.is_none() || !notice.alerts_once());
        let same = old.is_some_and(|(_, old)| *old == notice);
        let number = old.map(|(number, _)| *number).unwrap_or_else(|| {
            self.numbered += 1;
            self.numbered
        });
        // A notification without a text has nothing to say on the Mac.
        if (alert || !same) && !(notice.title.is_empty() && notice.text.is_empty()) {
            match present(ToastAction::Notify(number, &notice, alert)) {
                Ok(true) => eprintln!("notification: posted id={id} number={number} alert={alert}"),
                Ok(false) => eprintln!("notification: id={id} not shown, no launcher of the app"),
                Err(error) => eprintln!("notification: id={id} not shown: {error}"),
            }
        }
        self.active.insert(key, (number, notice));
        Ok(())
    }

    /// `NotificationManagerService.onNotificationClick`, `onNotificationClear`
    /// and `onNotificationActionClick`. The Mac has already taken away the
    /// one that was tapped or dismissed.
    pub(super) fn answered(&mut self, reply: Reply) -> Option<u64> {
        let (Reply::Tapped(number) | Reply::Dismissed(number) | Reply::Button(number, _)) = reply;
        let (key, (_, notice)) = self.active.iter().find(|(_, (live, _))| *live == number)?;
        let (node, gone) = match reply {
            Reply::Tapped(_) => (
                notice.content,
                notice.flags & notification::AUTO_CANCEL != 0,
            ),
            Reply::Dismissed(_) => (notice.delete, true),
            Reply::Button(_, at) => (
                notice.actions.get(usize::from(at)).map(|(_, node)| *node),
                false,
            ),
        };
        if gone {
            let key = key.clone();
            self.active.remove(&key);
        }
        node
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
        let members = self
            .live()
            .filter(|channel| channel.group.as_ref() == Some(&group.id));
        writer.i32(1).string(SLICE);
        write_slice(writer, CHANNEL, members, Channel::write);
        writer.i32(group.blocked).i32(group.locked_fields);
    }
}

fn check_reply(reply: &Writer) -> Result<(), Refusal> {
    if reply.bytes.len() > MAX_REPLY {
        return Err(unanswered("notification channel list too long"));
    }
    Ok(())
}

fn withdraw(present: &mut impl FnMut(ToastAction<'_>) -> io::Result<bool>, number: u64) {
    if let Err(error) = present(ToastAction::Withdraw(number)) {
        eprintln!("notification: number={number} not withdrawn: {error}");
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
