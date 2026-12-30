//! Focus holders share death watches until the last reference leaves the stack.
use super::*;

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
            note(format_args!("facades: audio focus change failed: {error}"));
        }
        true
    }

    /// A dispatcher may be the callback itself. Watch that binder only once.
    fn handles(&self) -> impl Iterator<Item = u32> {
        std::iter::once(self.callback).chain(self.dispatcher.filter(|h| *h != self.callback))
    }

    pub(super) fn holds(&self, handle: u32) -> bool {
        self.callback == handle || self.dispatcher == Some(handle)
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
    pub(super) fn index(&self, stream: usize) -> i32 {
        let alias = ALIAS[stream];
        if self.muted[alias] {
            return 0;
        }
        rescale(self.volume[alias], alias, stream)
    }

    pub(super) fn set(&mut self, stream: usize, index: i32) {
        let alias = ALIAS[stream];
        let index = index.clamp(MIN[stream], MAX[stream]);
        self.volume[alias] = rescale(index, stream, alias);
        self.muted[alias] = false;
    }

    pub(super) fn adjust(&mut self, stream: usize, direction: i32) -> Result<(), Refusal> {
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
    pub(super) fn drop_unused<A: App>(
        &self,
        app: &A,
        holder: &Holder,
        dead: Option<u32>,
    ) -> io::Result<()> {
        let mut result = Ok(());
        for handle in self.unused(holder) {
            result = result.and(app.forget(handle, dead == Some(handle)));
        }
        result
    }

    pub(super) fn remove<A: App>(&mut self, app: &A, at: usize, signal: bool, dead: Option<u32>) {
        let top = at + 1 == self.stack.len();
        let holder = self.stack.remove(at);
        if let Err(error) = self.drop_unused(app, &holder, dead) {
            note(format_args!("facades: audio focus release failed: {error}"));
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

    pub(super) fn position(&self, client: &str) -> Option<usize> {
        self.stack.iter().position(|holder| holder.client == client)
    }

    pub(super) fn request_focus<A: App>(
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
                    note(format_args!(
                        "facades: audio focus rollback failed: {error}"
                    ));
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
}
