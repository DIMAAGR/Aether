//! `PendingIntentController` for the single process of the session: equal
//! requests get the same `IIntentSender`. Sending one starts a service of the
//! app, reaches its receivers or opens an Activity in its task.

use crate::core::constants::android::version::UPSIDE_DOWN_CAKE;

use super::*;

/// The nodes of `IIntentSender`, never recycled.
pub(crate) const FIRST_SENDER_NODE: u64 = 1 << 33;
const MAX_SENDERS: usize = 512;

const ACTIVITY_RESULT: i32 = 3;
const FOREGROUND_SERVICE: i32 = 5;
const BROADCAST: i32 = 1;
const ACTIVITY: i32 = 2;
const START_SUCCESS: i32 = 0;
const START_CANCELED: i32 = -96;
const FLAG_ALLOW_UNSAFE_IMPLICIT_INTENT: i32 = 1 << 24;
const FLAG_MUTABLE: i32 = 1 << 25;
const FLAG_IMMUTABLE: i32 = 1 << 26;
const FLAG_UPDATE_CURRENT: i32 = 1 << 27;
const FLAG_CANCEL_CURRENT: i32 = 1 << 28;
const FLAG_NO_CREATE: i32 = 1 << 29;
const FLAG_ONE_SHOT: i32 = 1 << 30;

/// `PendingIntentRecord.Key`, with the Intent as `filterEquals` sees it.
#[derive(PartialEq)]
struct Key {
    kind: i32,
    feature: Option<String>,
    who: Option<String>,
    request: i32,
    intent: Option<Intent>,
    resolved: Option<String>,
    flags: i32,
}

struct Sender {
    key: Key,
    node: u64,
    /// What it sends: extras and flags are not part of the key.
    intent: Intent,
}

#[derive(Default)]
pub(super) struct Senders {
    live: Vec<Sender>,
    issued: u64,
}

fn illegal(reason: &str) -> Refusal {
    Refusal::Exception(EX_ILLEGAL_ARGUMENT, reason.into())
}

impl Senders {
    pub(super) fn owns(&self, node: Option<u64>) -> bool {
        self.live.iter().any(|live| Some(live.node) == node)
    }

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
        // Only the final position enters the key, even if null. Mutability
        // checks cover every position and still follow full request validation.
        let mut intent = None;
        let mut implicit = false;
        for _ in 0..count {
            intent = match request.i32().map_err(malformed)? {
                0 => None,
                1 => Some(Intent::read_pending(request).map_err(malformed)?),
                _ => return Err(malformed(io::ErrorKind::InvalidData.into())),
            };
            implicit |= intent
                .as_ref()
                .is_some_and(|item| item.component.is_none() && item.package.is_none());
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
        if implicit
            && target_sdk >= UPSIDE_DOWN_CAKE
            && flags & (FLAG_MUTABLE | FLAG_NO_CREATE | FLAG_ALLOW_UNSAFE_IMPLICIT_INTENT)
                == FLAG_MUTABLE
        {
            return Err(illegal(
                "a mutable PendingIntent needs an explicit Intent from target 34",
            ));
        }
        // The key never has the extras, so they move to what is sent.
        let extras = intent.as_mut().and_then(|intent| intent.extras.take());
        let mut sent = intent.clone().unwrap_or_default();
        sent.extras = extras;
        if let Some(intent) = &mut intent {
            // The parcelled form of the same URI may differ. filterEquals ignores flags and extras, and a package that only
            // repeats the one of the component.
            (
                intent.flags,
                intent.extended_flags,
                intent.content_user_hint,
            ) = (0, 0, 0);
            if let Some((tag, _)) = &mut intent.uri {
                *tag = 0;
            }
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
        if let Some(index) = self.live.iter().position(|live| live.key == key) {
            if flags & FLAG_CANCEL_CURRENT == 0 {
                let live = &mut self.live[index];
                if flags & FLAG_UPDATE_CURRENT != 0 {
                    live.intent = sent;
                }
                return Ok(Some(live.node));
            }
            let canceled = self.live.swap_remove(index).node;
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
        self.live.push(Sender {
            key,
            node,
            intent: sent,
        });
        Ok(Some(node))
    }

    /// `cancelIntentSender`. A sender of someone else is ignored, as in r1.
    pub(super) fn cancel(&mut self, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let node = request.nullable_local_binder().map_err(malformed)?;
        finish(request)?;
        self.live.retain(|live| Some(live.node) != node);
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
        let node = request.nullable_local_binder().map_err(malformed)?;
        finish(request)?;
        match self.live.iter().find(|live| Some(live.node) == node) {
            Some(Sender { key, .. }) => {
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

impl<A: App> ActivityAuthority<'_, A> {
    /// `sendIntentSender`, from the app itself.
    pub(super) fn send_sender(&mut self, request: &mut Reader<'_>) -> Result<i32, Refusal> {
        if Some(request.handle().map_err(malformed)?) != self.thread {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "unknown application thread".into(),
            ));
        }
        let node = request.nullable_local_binder().map_err(malformed)?;
        let _allowlist = request.nullable_local_binder().map_err(malformed)?;
        let _code = request.i32().map_err(malformed)?;
        let fill = match request.i32().map_err(malformed)? {
            0 => None,
            1 => Some(Intent::read_pending(request).map_err(malformed)?),
            _ => return Err(malformed(io::ErrorKind::InvalidData.into())),
        };
        let _type = request.nullable_string().map_err(malformed)?;
        let finished = request.nullable_handle().map_err(malformed)?;
        let required = request.nullable_string().map_err(malformed)?;
        if request.i32().map_err(malformed)? != 0 {
            crate::android::binder::bundle::envelope(request).map_err(malformed)?;
        }
        finish(request)?;
        if finished.is_some() {
            return Err(unanswered("PendingIntent with a completion callback"));
        }
        self.send_pending(node, fill, required)
    }

    /// The user tapped, dismissed or answered a notification on the Mac. The
    /// launcher has already brought the window forward for a tap. A late
    /// answer finds nothing.
    pub(super) fn notice_answered(&mut self, reply: crate::platforms::window_actions::Reply) {
        if self.closing() || !self.active() {
            return;
        }
        let node = (self.facades.as_mut()).and_then(|facades| facades.notice_answered(reply));
        if !self.senders.live.iter().any(|live| Some(live.node) == node) {
            return;
        }
        match self.send_pending(node, None, None) {
            Ok(result) => eprintln!("notification: answered, sent={result}"),
            Err(Refusal::Exception(_, reason)) => {
                eprintln!("notification: answer not delivered: {reason}");
            }
        }
    }

    /// `PendingIntentRecord.sendInner`.
    pub(super) fn send_pending(
        &mut self,
        node: Option<u64>,
        fill: Option<Intent>,
        required: Option<String>,
    ) -> Result<i32, Refusal> {
        let live = &mut self.senders.live;
        let Some(at) = live.iter().position(|live| Some(live.node) == node) else {
            return Ok(START_CANCELED);
        };
        let (kind, flags) = (live[at].key.kind, live[at].key.flags);
        let mut intent = live[at].intent.clone();
        if let Some(fill) = fill
            && flags & FLAG_IMMUTABLE == 0
        {
            intent = (intent.filled(fill))
                .ok_or_else(|| unanswered("the extras for a PendingIntent do not go together"))?;
        }
        if kind == ACTIVITY {
            let result = self.open_pending(intent)?;
            if flags & FLAG_ONE_SHOT != 0 {
                self.senders.live.swap_remove(at);
            }
            return Ok(result);
        }
        if flags & FLAG_ONE_SHOT != 0 {
            live.swap_remove(at);
        }
        if kind == BROADCAST {
            self.deliver_broadcast(&intent, &Vec::from_iter(required), &[])?;
        } else {
            self.start_own_service(intent)?;
        }
        Ok(START_SUCCESS)
    }
}
