//! `PendingIntentController` for the single process of the session: equal
//! requests get the same `IIntentSender`. Sending one reaches no component,
//! and it is reported.
use super::*;

/// The nodes of `IIntentSender`, never recycled.
pub(crate) const FIRST_SENDER_NODE: u64 = 1 << 33;
const EX_ILLEGAL_ARGUMENT: i32 = -3;
const MAX_SENDERS: usize = 512;

const ACTIVITY_RESULT: i32 = 3;
const FOREGROUND_SERVICE: i32 = 5;
const FLAG_ALLOW_UNSAFE_IMPLICIT_INTENT: i32 = 1 << 24;
const FLAG_MUTABLE: i32 = 1 << 25;
const FLAG_UPDATE_CURRENT: i32 = 1 << 27;
const FLAG_CANCEL_CURRENT: i32 = 1 << 28;
const FLAG_NO_CREATE: i32 = 1 << 29;
const UPSIDE_DOWN_CAKE: i32 = 34;

/// `PendingIntentRecord.Key`, with the Intent as `filterEquals` sees it.
#[derive(PartialEq)]
struct Key {
    kind: i32,
    feature: Option<String>,
    who: Option<String>,
    request: i32,
    intent: Option<(Intent, Option<String>)>,
    resolved: Option<String>,
    flags: i32,
}

#[derive(Default)]
pub(super) struct Senders {
    live: Vec<(Key, u64)>,
    issued: u64,
}

fn illegal(reason: &str) -> Refusal {
    Refusal::Exception(EX_ILLEGAL_ARGUMENT, reason.into())
}

impl Senders {
    /// `getIntentSenderWithFeature`: the node, or none for FLAG_NO_CREATE.
    pub(super) fn get(
        &mut self,
        package: &str,
        target_sdk: i32,
        request: &mut Reader<'_>,
    ) -> Result<Option<u64>, Refusal> {
        let kind = request.i32().map_err(malformed)?;
        let name = request.nullable_string().map_err(malformed)?;
        let feature = request.nullable_string().map_err(malformed)?;
        if kind == ACTIVITY_RESULT {
            return Err(unanswered("PendingIntent for an Activity result"));
        }
        if !(1..=FOREGROUND_SERVICE).contains(&kind) {
            return Err(unanswered("PendingIntent type"));
        }
        if request
            .nullable_local_binder()
            .map_err(malformed)?
            .is_some()
        {
            return Err(unanswered("PendingIntent bound to an Activity"));
        }
        let who = request.nullable_string().map_err(malformed)?;
        let code = request.i32().map_err(malformed)?;
        let count = request.i32().map_err(malformed)?;
        if count == 0 {
            return Err(illegal("Intents array length must be >= 1"));
        }
        if !(-1..=64).contains(&count) {
            return Err(malformed(io::ErrorKind::InvalidData.into()));
        }
        let mut intents = Vec::new();
        for _ in 0..count {
            intents.push(match request.i32().map_err(malformed)? {
                0 => None,
                1 => Some(Intent::read_pending(request).map_err(malformed)?),
                _ => return Err(malformed(io::ErrorKind::InvalidData.into())),
            });
        }
        let types = request.i32().map_err(malformed)?;
        if types >= 0 && types != count {
            return Err(illegal(
                "Intent array length does not match resolvedTypes length",
            ));
        }
        let mut resolved = None;
        for _ in 0..types {
            resolved = request.nullable_string().map_err(malformed)?;
        }
        let flags = request.i32().map_err(malformed)?;
        match request.i32().map_err(malformed)? {
            0 => {}
            // ActivityOptions only matter when the sender is used.
            1 => {
                crate::android::binder::bundle::envelope(request).map_err(malformed)?;
            }
            _ => return Err(malformed(io::ErrorKind::InvalidData.into())),
        }
        let user = request.i32().map_err(malformed)?;
        finish(request)?;
        if name.as_deref() != Some(package) || !matches!(user, 0 | -2) {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "PendingIntent outside the admitted session".into(),
            ));
        }
        let implicit = intents
            .iter()
            .flatten()
            .any(|(intent, _)| intent.component.is_none() && intent.package.is_none());
        if implicit
            && target_sdk >= UPSIDE_DOWN_CAKE
            && flags & (FLAG_MUTABLE | FLAG_NO_CREATE | FLAG_ALLOW_UNSAFE_IMPLICIT_INTENT)
                == FLAG_MUTABLE
        {
            return Err(illegal(
                "a mutable PendingIntent needs an explicit Intent from target 34",
            ));
        }
        let mut intent = intents.pop().flatten();
        if let Some((intent, _)) = &mut intent {
            // filterEquals ignores flags and extras, and a package that only
            // repeats the one of the component.
            (
                intent.flags,
                intent.extended_flags,
                intent.content_user_hint,
            ) = (0, 0, 0);
            intent.extras = None;
            if intent.component.as_ref().map(|(package, _)| package) == intent.package.as_ref() {
                intent.package = None;
            }
        }
        let key = Key {
            kind,
            feature,
            who,
            request: code,
            intent,
            resolved,
            flags: flags & !(FLAG_NO_CREATE | FLAG_CANCEL_CURRENT | FLAG_UPDATE_CURRENT),
        };
        if let Some(index) = self.live.iter().position(|(live, _)| *live == key) {
            if flags & FLAG_CANCEL_CURRENT == 0 {
                return Ok(Some(self.live[index].1));
            }
            let (_, canceled) = self.live.swap_remove(index);
            if flags & FLAG_NO_CREATE != 0 {
                return Ok(Some(canceled));
            }
        }
        if flags & FLAG_NO_CREATE != 0 {
            return Ok(None);
        }
        if self.live.len() == MAX_SENDERS {
            return Err(unanswered("too many PendingIntents"));
        }
        let node = FIRST_SENDER_NODE + self.issued;
        self.issued += 1;
        self.live.push((key, node));
        Ok(Some(node))
    }

    /// `cancelIntentSender`. A sender of someone else is ignored, as in r1.
    pub(super) fn cancel(&mut self, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let node = request.nullable_local_binder().map_err(malformed)?;
        finish(request)?;
        self.live.retain(|(_, live)| Some(*live) != node);
        Ok(())
    }

    /// `getInfoForIntentSender`, a `PendingIntentInfo`. Null for a sender
    /// that was canceled or never issued.
    pub(super) fn describe(
        &self,
        package: &str,
        uid: u32,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        const FLAG_IMMUTABLE: i32 = 1 << 26;
        let node = request.nullable_local_binder().map_err(malformed)?;
        finish(request)?;
        match self.live.iter().find(|(_, live)| Some(*live) == node) {
            Some((key, _)) => {
                reply.i32(1).string(package).i32(uid as i32);
                reply.i32(i32::from(key.flags & FLAG_IMMUTABLE != 0));
                reply.i32(key.kind);
            }
            None => {
                reply.i32(0);
            }
        }
        Ok(())
    }

    pub(super) fn issued(&self, node: u64) -> bool {
        (FIRST_SENDER_NODE..FIRST_SENDER_NODE + self.issued).contains(&node)
    }
}
