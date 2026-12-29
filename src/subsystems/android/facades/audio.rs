//! The audio service of one session (r1 `AudioService`): the volume each
//! stream asks for and who holds the focus among the players of the app. No
//! output exists yet, so nothing plays, no route is connected and no player is
//! listed as active.
use super::*;

pub(super) const DESCRIPTOR: &str = "android.media.IAudioService";
const DISPATCHER: &str = "android.media.IAudioFocusDispatcher";
// IAudioService.aidl, Android 15 r1. The setter of the navigation repeat is
// not granted.
const TRACK_PLAYER: u32 = 1;
const PLAYER_ATTRIBUTES: u32 = 2;
const PLAYER_EVENT: u32 = 3;
const RELEASE_PLAYER: u32 = 4;
const PLAYER_SESSION_ID: u32 = 8;
const PORT_EVENT: u32 = 9;
const ADJUST_VOLUME: u32 = 10;
const ADJUST_VOLUME_WITH_ATTRIBUTION: u32 = 11;
const SET_VOLUME: u32 = 12;
const SET_VOLUME_WITH_ATTRIBUTION: u32 = 13;
const IS_STREAM_MUTE: u32 = 17;
const IS_MASTER_MUTE: u32 = 19;
const GET_VOLUME: u32 = 21;
const GET_MIN_VOLUME: u32 = 22;
const GET_MAX_VOLUME: u32 = 23;
const IS_MICROPHONE_MUTED: u32 = 36;
const GET_RINGER_MODE: u32 = 43;
const GET_MODE: u32 = 50;
pub(super) const PLAY_SOUND_EFFECT: u32 = 51;
const IS_SPEAKERPHONE_ON: u32 = 63;
const IS_BLUETOOTH_SCO_ON: u32 = 67;
const IS_BLUETOOTH_A2DP_ON: u32 = 69;
const REQUEST_FOCUS: u32 = 70;
const ABANDON_FOCUS: u32 = 71;
const UNREGISTER_FOCUS_CLIENT: u32 = 72;
const GET_CURRENT_FOCUS: u32 = 73;
const START_WATCHING_ROUTES: u32 = 87;
const REGISTER_PLAYBACK_CALLBACK: u32 = 127;
const UNREGISTER_PLAYBACK_CALLBACK: u32 = 128;
const GET_ACTIVE_PLAYBACK: u32 = 129;
const IS_MUSIC_ACTIVE: u32 = 175;
pub(super) const NAVIGATION_REPEAT_ENABLED: u32 = 182;
const IS_VOLUME_FIXED: u32 = 230;
const DISPATCH_FOCUS_CHANGE: u32 = 1;

const STREAM_RING: usize = 2;
const STREAM_MUSIC: usize = 3;
/// `STREAM_VOLUME_ALIAS_DEFAULT`, with the notifications apart from the ring.
const ALIAS: [usize; 12] = [0, 2, 2, 3, 4, 5, 6, 2, 2, 3, 3, 3];
const MIN: [i32; 12] = [1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0];
const MAX: [i32; 12] = [5, 7, 7, 15, 7, 7, 15, 7, 15, 15, 15, 15];
const DEFAULT: [i32; 12] = [4, 7, 5, 5, 6, 5, 7, 7, 5, 5, 5, 5];

// AudioManager.
const GAIN: i32 = 1;
const GAIN_TRANSIENT_MAY_DUCK: i32 = 3;
const GAIN_TRANSIENT_EXCLUSIVE: i32 = 4;
const LOSS: i32 = -1;
const LOSS_TRANSIENT: i32 = -2;
const LOSS_TRANSIENT_CAN_DUCK: i32 = -3;
const REQUEST_GRANTED: i32 = 1;
const REQUEST_FAILED: i32 = 0;
/// `AUDIOFOCUS_FLAG_LOCK` and `AUDIOFOCUS_FLAG_TEST` need a permission.
const APP_FOCUS_FLAGS: i32 = 0b11;
const RINGER_MODE_NORMAL: i32 = 2;
/// `MediaFocusControl.MAX_STACK_SIZE`.
const MAX_FOCUS: usize = 100;
/// `AudioAttributes.FLATTEN_TAGS` and the two marks before its Bundle.
const FLATTEN_TAGS: i32 = 1;
const NULL_BUNDLE: i32 = -1977;
const VALID_BUNDLE: i32 = 1980;

pub(super) fn known(code: u32) -> bool {
    matches!(
        code,
        TRACK_PLAYER
            | ADJUST_VOLUME..=SET_VOLUME_WITH_ATTRIBUTION
            | IS_STREAM_MUTE
            | IS_MASTER_MUTE
            | GET_VOLUME..=GET_MAX_VOLUME
            | IS_MICROPHONE_MUTED
            | GET_RINGER_MODE
            | GET_MODE
            | IS_SPEAKERPHONE_ON
            | IS_BLUETOOTH_SCO_ON
            | IS_BLUETOOTH_A2DP_ON
            | REQUEST_FOCUS..=GET_CURRENT_FOCUS
            | START_WATCHING_ROUTES
            | REGISTER_PLAYBACK_CALLBACK
            | GET_ACTIVE_PLAYBACK
            | IS_MUSIC_ACTIVE
            | NAVIGATION_REPEAT_ENABLED
            | IS_VOLUME_FIXED
    )
}

/// What a player tells about itself. Without an output none of it changes
/// anything another part of the session can see.
pub(super) fn told(code: u32) -> bool {
    matches!(
        code,
        PLAYER_ATTRIBUTES
            | PLAYER_EVENT
            | RELEASE_PLAYER
            | PLAYER_SESSION_ID
            | PORT_EVENT
            | UNREGISTER_PLAYBACK_CALLBACK
    )
}

/// `FocusRequester`.
struct Holder {
    client: String,
    gain: i32,
    flags: i32,
    callback: u32,
    dispatcher: Option<u32>,
    /// The loss it is under, or 0.
    lost: i32,
    notified: bool,
}

impl Holder {
    /// `focusLossForGainRequest`: a loss never gets lighter.
    fn loss(&self, gain: i32) -> i32 {
        match (gain, self.lost) {
            (GAIN, _) | (_, LOSS) => LOSS,
            (GAIN_TRANSIENT_MAY_DUCK, 0 | LOSS_TRANSIENT_CAN_DUCK) => LOSS_TRANSIENT_CAN_DUCK,
            _ => LOSS_TRANSIENT,
        }
    }

    fn dispatch<A: App>(&self, app: &A, change: i32) -> bool {
        let Some(handle) = self.dispatcher else {
            return false;
        };
        let mut request = Writer::default();
        request.interface(DISPATCHER);
        request.i32(change).string(&self.client);
        let parcel = Parcel::new(request.bytes, Vec::new());
        if let Err(error) = app.send(handle, DISPATCH_FOCUS_CHANGE, parcel) {
            eprintln!("facades: audio focus change failed: {error}");
        }
        true
    }

    /// A dispatcher may be the callback itself. Watch that binder only once.
    fn handles(&self) -> impl Iterator<Item = u32> {
        std::iter::once(self.callback).chain(self.dispatcher.filter(|h| *h != self.callback))
    }

    fn holds(&self, handle: u32) -> bool {
        self.callback == handle || self.dispatcher == Some(handle)
    }
}

pub(super) struct Audio {
    volume: [i32; 12],
    muted: [bool; 12],
    /// The last one has the focus.
    stack: Vec<Holder>,
    players: i32,
}

impl Default for Audio {
    fn default() -> Self {
        Self {
            volume: DEFAULT,
            muted: [false; 12],
            stack: Vec::new(),
            players: 0,
        }
    }
}

/// `AudioService.rescaleIndex`, rounded to the nearest index.
fn rescale(index: i32, from: usize, to: usize) -> i32 {
    if from == to || MAX[from] == MAX[to] {
        return index.clamp(MIN[to], MAX[to]);
    }
    ((index * MAX[to] + MAX[from] / 2) / MAX[from]).clamp(MIN[to], MAX[to])
}

/// An `AudioAttributes` that is present. Only the focus policy of a car reads
/// what it says.
fn attributes(request: &mut Reader<'_>) -> io::Result<()> {
    if request.i32()? != 1 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    for _ in 0..4 {
        request.i32()?;
    }
    if request.i32()? & FLATTEN_TAGS != 0 {
        request.nullable_string()?;
    } else {
        for _ in 0..request.i32()? {
            request.nullable_string()?;
        }
    }
    match request.i32()? {
        NULL_BUNDLE => Ok(()),
        VALID_BUNDLE => bundle::envelope(request).map(drop),
        _ => Err(io::ErrorKind::InvalidData.into()),
    }
}

impl Audio {
    /// The index of a stream, read through the one that controls it.
    fn index(&self, stream: usize) -> i32 {
        let alias = ALIAS[stream];
        if self.muted[alias] {
            return 0;
        }
        rescale(self.volume[alias], alias, stream)
    }

    fn set(&mut self, stream: usize, index: i32) {
        let alias = ALIAS[stream];
        let index = index.clamp(MIN[stream], MAX[stream]);
        self.volume[alias] = rescale(index, stream, alias);
        self.muted[alias] = false;
    }

    fn adjust(&mut self, stream: usize, direction: i32) -> Result<(), Refusal> {
        let alias = ALIAS[stream];
        // Calls and alarms are never muted, as `isStreamAffectedByMute` says.
        let mutable = matches!(alias, STREAM_RING | STREAM_MUSIC | 5 | 6);
        match direction {
            0 => {}
            1 if self.muted[alias] => self.muted[alias] = false,
            1 | -1 if !self.muted[alias] => {
                self.volume[alias] = (self.volume[alias] + direction).clamp(MIN[alias], MAX[alias]);
            }
            -1 => {}
            -100 => self.muted[alias] = mutable,
            100 => self.muted[alias] = false,
            101 => self.muted[alias] = mutable && !self.muted[alias],
            _ => {
                let reason = format!("Bad direction {direction}");
                return Err(Refusal::Exception(EX_ILLEGAL_ARGUMENT, reason));
            }
        }
        Ok(())
    }

    fn unused(&self, holder: &Holder) -> impl Iterator<Item = u32> {
        holder
            .handles()
            .filter(|&handle| !self.stack.iter().any(|other| other.holds(handle)))
    }

    /// Releases what no holder names anymore.
    fn drop_unused<A: App>(&self, app: &A, holder: &Holder, dead: Option<u32>) -> io::Result<()> {
        let mut result = Ok(());
        for handle in self.unused(holder) {
            result = result.and(app.forget(handle, dead == Some(handle)));
        }
        result
    }

    fn remove<A: App>(&mut self, app: &A, at: usize, signal: bool, dead: Option<u32>) {
        let top = at + 1 == self.stack.len();
        let holder = self.stack.remove(at);
        if let Err(error) = self.drop_unused(app, &holder, dead) {
            eprintln!("facades: audio focus release failed: {error}");
        }
        if top
            && signal
            && let Some(next) = self.stack.last_mut()
        {
            next.lost = 0;
            if next.notified {
                next.dispatch(app, GAIN);
            }
        }
    }

    fn position(&self, client: &str) -> Option<usize> {
        self.stack.iter().position(|holder| holder.client == client)
    }

    fn request_focus<A: App>(
        &mut self,
        app: &A,
        call: &Call<'_>,
        package: &str,
        request: &mut Reader<'_>,
    ) -> Result<i32, Refusal> {
        attributes(request).map_err(malformed)?;
        let gain = request.i32().map_err(malformed)?;
        let callback = request.nullable_handle().map_err(malformed)?;
        let dispatcher = request.nullable_handle().map_err(malformed)?;
        let client = request.nullable_string().map_err(malformed)?;
        let caller = request.nullable_string().map_err(malformed)?;
        request.nullable_string().map_err(malformed)?; // attribution
        let flags = request.i32().map_err(malformed)?;
        let policy = request.nullable_handle().map_err(malformed)?;
        request.i32().map_err(malformed)?; // target SDK
        finish(request)?;
        // `AudioService.requestAudioFocus`.
        if !(GAIN..=GAIN_TRANSIENT_EXCLUSIVE).contains(&gain) || flags & !APP_FOCUS_FLAGS != 0 {
            return Ok(REQUEST_FAILED);
        }
        if policy.is_some() || caller.as_deref() != Some(package) {
            return Err(Refusal::Exception(EX_SECURITY, "audio focus".into()));
        }
        let (Some(callback), Some(client)) = (callback.filter(|h| *h != 0), client) else {
            return Err(unanswered("audio focus without a client"));
        };
        let named = 1 + usize::from(dispatcher.is_some());
        if call.objects.len() != named || self.stack.len() == MAX_FOCUS {
            return Ok(REQUEST_FAILED);
        }
        if let Some(top) = self.stack.last()
            && top.client == client
            && (top.gain, top.flags) == (gain, flags)
        {
            return Ok(REQUEST_GRANTED);
        }
        let holder = Holder {
            client,
            gain,
            flags,
            callback,
            dispatcher,
            lost: 0,
            notified: false,
        };
        // There are at most two distinct binders. On the second failure only
        // the first new watch belongs to this request, never a shared one.
        let mut acquired = None;
        for handle in self.unused(&holder) {
            if app.watch(handle).is_err() {
                if let Some(first) = acquired
                    && let Err(error) = app.forget(first, false)
                {
                    eprintln!("facades: audio focus rollback failed: {error}");
                }
                return Err(unanswered("audio focus client not watched"));
            }
            acquired = Some(handle);
        }
        // The new one goes first, so removing its older entry keeps the
        // references the two share.
        let old = self.position(&holder.client);
        self.stack.push(holder);
        if let Some(old) = old {
            self.remove(app, old, false, None);
        }
        let last = self.stack.len() - 1;
        for holder in &mut self.stack[..last] {
            let loss = holder.loss(gain);
            if loss != holder.lost {
                holder.lost = loss;
                holder.notified = holder.dispatch(app, loss);
            }
        }
        while let Some(at) = self.stack.iter().position(|holder| holder.lost == LOSS) {
            self.remove(app, at, false, None);
        }
        Ok(REQUEST_GRANTED)
    }

    pub(super) fn answer<A: App>(
        &mut self,
        app: &A,
        call: &Call<'_>,
        package: &str,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        let stream = |request: &mut Reader<'_>| {
            let stream = request.i32().map_err(malformed)?;
            usize::try_from(stream)
                .ok()
                .filter(|stream| *stream < ALIAS.len())
                .ok_or_else(|| {
                    Refusal::Exception(EX_ILLEGAL_ARGUMENT, format!("Bad stream type {stream}"))
                })
        };
        match call.code {
            TRACK_PLAYER => {
                // The card names an IPlayer. Only what mutes or fades a
                // player calls it, and nothing here does.
                self.players += 1;
                reply.i32(self.players);
            }
            SET_VOLUME
            | SET_VOLUME_WITH_ATTRIBUTION
            | ADJUST_VOLUME
            | ADJUST_VOLUME_WITH_ATTRIBUTION => {
                let stream = stream(request)?;
                let value = request.i32().map_err(malformed)?;
                request.i32().map_err(malformed)?; // flags of the slider
                let caller = request.nullable_string().map_err(malformed)?;
                if matches!(
                    call.code,
                    SET_VOLUME_WITH_ATTRIBUTION | ADJUST_VOLUME_WITH_ATTRIBUTION
                ) {
                    request.nullable_string().map_err(malformed)?;
                }
                finish(request)?;
                if caller.as_deref() != Some(package) {
                    return Err(Refusal::Exception(EX_SECURITY, "volume".into()));
                }
                if matches!(call.code, SET_VOLUME | SET_VOLUME_WITH_ATTRIBUTION) {
                    self.set(stream, value);
                } else {
                    self.adjust(stream, value)?;
                }
            }
            GET_VOLUME | GET_MIN_VOLUME | GET_MAX_VOLUME | IS_STREAM_MUTE => {
                let stream = stream(request)?;
                finish(request)?;
                reply.i32(match call.code {
                    GET_VOLUME => self.index(stream),
                    GET_MIN_VOLUME => MIN[stream],
                    GET_MAX_VOLUME => MAX[stream],
                    _ => i32::from(self.muted[ALIAS[stream]]),
                });
            }
            REQUEST_FOCUS => {
                let result = self.request_focus(app, call, package, request)?;
                reply.i32(result);
            }
            ABANDON_FOCUS => {
                request.nullable_handle().map_err(malformed)?;
                let client = request.nullable_string().map_err(malformed)?;
                if let Some(at) = client.and_then(|client| self.position(&client)) {
                    self.remove(app, at, true, None);
                }
                reply.i32(REQUEST_GRANTED);
            }
            UNREGISTER_FOCUS_CLIENT => {
                let client = request.nullable_string().map_err(malformed)?;
                if let Some(at) = client.and_then(|client| self.position(&client)) {
                    self.remove(app, at, false, None);
                }
            }
            GET_CURRENT_FOCUS => {
                reply.i32(self.stack.last().map_or(0, |holder| holder.gain));
            }
            GET_RINGER_MODE => {
                reply.i32(RINGER_MODE_NORMAL);
            }
            // The speaker, and no Bluetooth device.
            START_WATCHING_ROUTES => {
                reply.i32(1).i32(1).string8(None).i32(0);
            }
            REGISTER_PLAYBACK_CALLBACK => {}
            // No player, normal mode and nothing on, muted or fixed.
            GET_ACTIVE_PLAYBACK | GET_MODE | IS_MASTER_MUTE | IS_MICROPHONE_MUTED
            | IS_SPEAKERPHONE_ON | IS_BLUETOOTH_SCO_ON | IS_BLUETOOTH_A2DP_ON | IS_MUSIC_ACTIVE
            | IS_VOLUME_FIXED => {
                reply.i32(0);
            }
            NAVIGATION_REPEAT_ENABLED => {
                finish(request)?;
                if !call.objects.is_empty() {
                    return Err(malformed(io::ErrorKind::InvalidData.into()));
                }
                reply.i32(0);
            }
            code => return Err(unanswered(format!("audio code {code}"))),
        }
        Ok(())
    }

    /// Whether the dead binder was a client of the focus. It is released, and
    /// the next one gets the focus back.
    pub(super) fn died<A: App>(&mut self, app: &A, cookie: u64) -> bool {
        let Ok(handle) = u32::try_from(cookie) else {
            return false;
        };
        let mut found = false;
        while let Some(at) = self.stack.iter().position(|holder| holder.holds(handle)) {
            self.remove(app, at, true, Some(handle));
            found = true;
        }
        found
    }

    pub(super) fn release<A: App>(&mut self, app: &A) -> io::Result<()> {
        let mut result = Ok(());
        while let Some(holder) = self.stack.pop() {
            result = result.and(self.drop_unused(app, &holder, None));
        }
        result
    }
}

#[cfg(test)]
mod tests;
