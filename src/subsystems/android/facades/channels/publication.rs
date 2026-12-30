//! Keep app cancellation distinct from service withdrawal in the active registry.
use super::*;

impl Channels {
    /// `NotificationManagerService.enqueueNotificationInternal`. As in r1, a
    /// notification that is not shown is no error for the app.
    pub(super) fn enqueue(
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
    pub(in super::super) fn post_service(
        &mut self,
        id: i32,
        request: &mut Reader<'_>,
        present: impl FnMut(ToastAction<'_>) -> io::Result<bool>,
    ) -> Result<(), Refusal> {
        self.post((None, id), true, request, present)
    }

    /// The service no longer holds its notification. It leaves the Mac, or
    /// stays as one that the app and the user can take away.
    pub(in super::super) fn end_service(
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
            note(format_args!(
                "notification: not posted, notifications are off"
            ));
            return Ok(());
        }
        let mut notice = match notification::read(request) {
            Ok((notice, rest)) => {
                if let Some(reason) = rest {
                    note(format_args!("notification: id={id} read in part: {reason}"));
                }
                notice
            }
            Err(reason) => {
                note(format_args!(
                    "notification: id={id} not shown, unknown form: {reason}"
                ));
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
                note(format_args!(
                    "notification: id={id} not posted, no such channel"
                ));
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
            note(format_args!(
                "notification: id={id} not posted, {MAX_ACTIVE} are active"
            ));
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
                Ok(true) => note(format_args!(
                    "notification: posted id={id} number={number} alert={alert}"
                )),
                Ok(false) => note(format_args!(
                    "notification: id={id} not shown, no launcher of the app"
                )),
                Err(error) => note(format_args!("notification: id={id} not shown: {error}")),
            }
        }
        self.active.insert(key, (number, notice));
        Ok(())
    }

    /// `NotificationManagerService.onNotificationClick`, `onNotificationClear`
    /// and `onNotificationActionClick`. The Mac has already taken away the
    /// one that was tapped or dismissed.
    pub(in super::super) fn answered(&mut self, reply: Reply) -> Option<u64> {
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

    pub(super) fn live(&self) -> impl Iterator<Item = &Channel> {
        self.channels
            .values()
            .filter(|channel| channel.deleted == 0)
    }

    /// `PreferencesHelper.createNotificationChannel` from the target app.
    pub(super) fn create(&mut self, mut new: Channel) -> Result<(), Refusal> {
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

    pub(super) fn create_group(&mut self, mut new: Group) -> Result<(), Refusal> {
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

    pub(super) fn write_group(&self, group: &Group, writer: &mut Writer) {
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

pub(super) fn withdraw(present: &mut impl FnMut(ToastAction<'_>) -> io::Result<bool>, number: u64) {
    if let Err(error) = present(ToastAction::Withdraw(number)) {
        note(format_args!(
            "notification: number={number} not withdrawn: {error}"
        ));
    }
}

impl Channel {
    pub(super) fn delete(&mut self) {
        if self.deleted == 0 {
            self.deleted = 1;
            self.deleted_time = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |time| time.as_millis() as i64);
        }
    }
}
