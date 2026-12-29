//! Validate the Binder caller before changing volume or focus.
use super::*;

pub(in super::super) fn known(code: u32) -> bool {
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
pub(in super::super) fn told(code: u32) -> bool {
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

impl Audio {
    pub(in super::super) fn answer<A: App>(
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
    pub(in super::super) fn died<A: App>(&mut self, app: &A, cookie: u64) -> bool {
        let Ok(handle) = u32::try_from(cookie) else {
            return false;
        };
        let mut found = false;
        // Removal may notify the new top, but cannot change its handles.
        // The surviving prefix need not be searched again.
        let mut at = 0;
        while let Some(skip) = self.stack[at..].iter().position(|holder| holder.holds(handle)) {
            at += skip;
            self.remove(app, at, true, Some(handle));
            found = true;
        }
        found
    }

    pub(in super::super) fn release<A: App>(&mut self, app: &A) -> io::Result<()> {
        let mut result = Ok(());
        while let Some(holder) = self.stack.pop() {
            result = result.and(self.drop_unused(app, &holder, None));
        }
        result
    }
}
