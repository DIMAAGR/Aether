//! Check Binder identity and complete parcel shape before changing session policy.
use super::*;
use crate::core::constants::android::{
    identity::{APPLICATION_UIDS, SHELL_UID, SYSTEM_SERVER_CONTEXT, SYSTEM_UID},
    selinux::SHELL_CONTEXT,
};

pub(super) fn system_server(call: &Call<'_>) -> bool {
    call.pid != 0 && call.uid == SYSTEM_UID && call.security_context == SYSTEM_SERVER_CONTEXT
}

/// An ordinary app. r1 lets it register for notices and allocate session ids.
pub(super) fn app(call: &Call<'_>) -> bool {
    call.pid != 0
        && APPLICATION_UIDS.contains(&call.uid)
        && FixturePrincipal::matches_visual_context(call.security_context)
}

pub(super) fn request(call: &Call<'_>) -> Result<Request, i32> {
    let system = system_server(call);
    let shell = call.uid == SHELL_UID && call.security_context == SHELL_CONTEXT;
    // The same registration has another number on each service. What the
    // policy has as ports, and the notices about them, are for any app.
    let own = if call.node == parameters::NODE {
        call.code == parameters::REGISTER
    } else {
        matches!(
            call.code,
            REGISTER | LIST_AUDIO_PORTS | LIST_AUDIO_PATCHES | PORT_CALLBACKS | VOLUME_CALLBACKS
        )
    };
    if call.pid == 0 || !(system || shell && call.code == STRATEGY_LIST || app(call) && own) {
        return Err(EX_SECURITY);
    }
    let mut reader = Reader::with_objects(call.parcel, call.objects);
    let flinger = call.node == parameters::NODE;
    reader
        .interface(if flinger {
            parameters::DESCRIPTOR
        } else {
            DESCRIPTOR
        })
        .map_err(|_| EX_SECURITY)?;
    if flinger && system && call.code == parameters::GET_MIC_MUTE {
        return if reader.is_empty() && call.objects.is_empty() {
            Ok(Request::GetMicMute)
        } else {
            Err(EX_BAD_PARCELABLE)
        };
    }
    if flinger && call.code != parameters::REGISTER {
        return Err(EX_UNSUPPORTED_OPERATION);
    }
    let code = if flinger { REGISTER } else { call.code };
    if call.objects.len() != usize::from(matches!(code, REGISTER | REGISTER_CAPTURE_STATE)) {
        return Err(EX_BAD_PARCELABLE);
    }
    let result = match code {
        REGISTER | REGISTER_CAPTURE_STATE => {
            let handle = reader.handle().map_err(|_| EX_BAD_PARCELABLE)?;
            if handle == 0 {
                return Err(EX_BAD_PARCELABLE);
            }
            if code == REGISTER_CAPTURE_STATE {
                Request::CaptureState(handle)
            } else {
                Request::Register(handle)
            }
        }
        LIST_AUDIO_PORTS | LIST_AUDIO_PATCHES => {
            // AudioSystem JNI asks for counts first, with no role/type filter.
            if code == LIST_AUDIO_PORTS {
                let role = reader.i32().map_err(|_| EX_BAD_PARCELABLE)?;
                let kind = reader.i32().map_err(|_| EX_BAD_PARCELABLE)?;
                if (role, kind) != (0, 0) {
                    return Err(EX_UNSUPPORTED_OPERATION);
                }
            }
            let count = reader
                .parcelable(|r| r.i32())
                .map_err(|_| EX_BAD_PARCELABLE)?;
            let capacity = reader.i32().map_err(|_| EX_BAD_PARCELABLE)?;
            if count < 0 || capacity < 0 {
                return Err(EX_BAD_PARCELABLE);
            }
            if (count, capacity) != (0, 0) {
                return Err(EX_UNSUPPORTED_OPERATION);
            }
            Request::InspectTopology
        }
        GET_STREAM_DB | SET_STREAM_INDEX | SET_ATTRIBUTE_INDEX => {
            let stream = if code == SET_ATTRIBUTE_INDEX {
                playback_stream(&mut reader, code)?.stream
            } else {
                reader.i32().map_err(|_| EX_BAD_PARCELABLE)?
            };
            let index = if code == GET_STREAM_DB {
                Some(reader.i32().map_err(|_| EX_BAD_PARCELABLE)?)
            } else {
                None
            };
            let (device, connection) = reader
                .parcelable(|r| {
                    let fields = (r.i32()?, r.string()?);
                    if !r.is_empty() {
                        return Err(io::ErrorKind::InvalidData.into());
                    }
                    Ok(fields)
                })
                .map_err(|_| EX_BAD_PARCELABLE)?;
            if code != SET_ATTRIBUTE_INDEX && !(0..12).contains(&stream) {
                return Err(EX_BAD_PARCELABLE);
            }
            let value = match index {
                Some(value) => value,
                None => reader.i32().map_err(|_| EX_BAD_PARCELABLE)?,
            };
            if !reader.is_empty() {
                return Err(EX_BAD_PARCELABLE);
            }
            if device == 0 && connection.is_empty() {
                note(format_args!(
                    "audio: no output code={code} stream={stream} index={value}"
                ));
            }
            let output = Output::parse(device, connection)?;
            if code == GET_STREAM_DB {
                Request::StreamDb(stream, value, output)
            } else {
                Request::StreamIndex(stream, value, output)
            }
        }
        INIT_STREAM_VOLUME => {
            let stream = reader.i32().map_err(|_| EX_BAD_PARCELABLE)?;
            let low = reader.i32().map_err(|_| EX_BAD_PARCELABLE)?;
            let high = reader.i32().map_err(|_| EX_BAD_PARCELABLE)?;
            if !(0..12).contains(&stream) {
                return Err(EX_BAD_PARCELABLE);
            }
            Request::InitVolume(stream, low, high)
        }
        SET_FORCE_USE | GET_FORCE_USE => {
            let usage = reader.i32().map_err(|_| EX_BAD_PARCELABLE)?;
            // Engine::setForceUse validates the configuration per usage.
            if !(0..8).contains(&usage) {
                return Err(EX_BAD_PARCELABLE);
            }
            let config = if code == SET_FORCE_USE {
                let c = reader.i32().map_err(|_| EX_BAD_PARCELABLE)?;
                if !matches!(
                    (usage, c),
                    (_, 0)
                        | (0, 1 | 3)
                        | (1, 1 | 2 | 4 | 5 | 8..=10)
                        | (2, 3 | 5)
                        | (3, 5..=9)
                        | (4, 11)
                        | (5, 12)
                        | (6, 13..=15)
                        | (7, 3)
                ) {
                    return Err(EX_BAD_PARCELABLE);
                }
                Some(c)
            } else {
                None
            };
            Request::ForceUse(usage as usize, config)
        }
        SET_ACTIVE_ASSISTANTS | SET_ACCESSIBILITY_UIDS | SET_SYSTEM_USAGES => {
            let n = reader.i32().map_err(|_| EX_BAD_PARCELABLE)?;
            if !(0..=1024).contains(&n) {
                return Err(EX_BAD_PARCELABLE);
            }
            let mut values = Vec::with_capacity(n as usize);
            for _ in 0..n {
                let value = reader.i32().map_err(|_| EX_BAD_PARCELABLE)?;
                if code == SET_SYSTEM_USAGES {
                    // AudioAttributes.isSystemUsage in Android 15 r1.
                    if !matches!(value, 17 | 1000..=1003) {
                        return Err(EX_ILLEGAL_ARGUMENT);
                    }
                } else if value < 0 {
                    return Err(EX_BAD_PARCELABLE);
                }
                values.push(value);
            }
            match code {
                SET_SYSTEM_USAGES => Request::SystemUsages(values),
                SET_ACCESSIBILITY_UIDS => Request::AccessibilityUids(values),
                _ => Request::ActiveAssistants(values),
            }
        }
        GET_MONO => Request::GetMono,
        PORT_CALLBACKS | VOLUME_CALLBACKS | SET_RTT | SET_MONO => {
            let enabled = match reader.i32() {
                Ok(0) => false,
                Ok(1) => true,
                _ => return Err(EX_BAD_PARCELABLE),
            };
            match code {
                SET_RTT => Request::Rtt(enabled),
                SET_MONO => Request::Mono(enabled),
                PORT_CALLBACKS => Request::Ports(enabled),
                _ => Request::Volumes(enabled),
            }
        }
        STRATEGY_LIST => Request::Strategies,
        VOLUME_GROUP_LIST => Request::VolumeGroups,
        CALL_SCREEN_QUERY => Request::CallScreenSupported,
        MAX_VOLUME | MIN_VOLUME | DEVICES => query(&mut reader, code)?,
        _ => return Err(EX_UNSUPPORTED_OPERATION),
    };
    if !reader.is_empty() {
        return Err(EX_BAD_PARCELABLE);
    }
    Ok(result)
}

impl Policy<'_> {
    pub(super) fn child(&mut self, call: &Call<'_>, offsets: &mut Vec<u64>) -> Result<Writer, i32> {
        if !self.flinger {
            return Err(EX_ILLEGAL_STATE);
        }
        if call.node > parameters::NODE {
            return self.dose.transact(call);
        }
        let handle = dose::callback(call)?;
        if !self.clients.contains_key(&(call.node, call.uid, call.pid)) {
            return Err(EX_SECURITY);
        }
        if self.dose.owner.is_none() {
            if self.capture_listener == Some(handle)
                || self.clients.values().any(|c| c.handle == handle)
            {
                return Err(EX_BAD_PARCELABLE);
            }
            self.service
                .watch(handle, handle.into())
                .map_err(|_| EX_ILLEGAL_STATE)?;
        }
        let node = self.dose.attach(call.pid, handle)?;
        let mut out = Writer::default();
        out.i32(0);
        push_binder(&mut out, offsets, node);
        note(format_args!(
            "audio: dose pid={} handle={handle} node={node}",
            call.pid
        ));
        Ok(out)
    }

    pub(super) fn transact(&mut self, call: &Call<'_>) -> Result<Writer, i32> {
        let key = (call.node, call.uid, call.pid);
        let mut out = Writer::default();
        out.i32(0);
        match request(call)? {
            Request::CaptureState(handle) => {
                if self.capture_listener.is_some() {
                    return Err(EX_ILLEGAL_STATE);
                }
                if self.clients.values().any(|c| c.handle == handle)
                    || self.dose.owner.is_some_and(|(_, h)| h == handle)
                {
                    return Err(EX_BAD_PARCELABLE);
                }
                self.service
                    .watch(handle, handle.into())
                    .map_err(|_| EX_ILLEGAL_STATE)?;
                self.capture_listener = Some(handle);
                // AudioPolicyService r1 initializes CaptureStateNotifier(false).
                // No admitted capture path can transition it in this profile.
                out.i32(0);
                note(format_args!(
                    "audio: capture listener pid={} handle={handle} active=false",
                    call.pid
                ));
            }
            Request::Register(handle) => {
                if self.capture_listener == Some(handle)
                    || self.dose.owner.is_some_and(|(_, h)| h == handle)
                {
                    return Err(EX_BAD_PARCELABLE);
                }
                // Like AudioPolicyService::registerClient, retain the first binder per caller.
                // A shared handle only needs one strong reference and one death recipient.
                if !self.clients.contains_key(&key) {
                    if !self.clients.values().any(|c| c.handle == handle) {
                        self.service
                            .watch(handle, handle.into())
                            .map_err(|_| EX_ILLEGAL_STATE)?;
                    }
                    self.clients.insert(
                        key,
                        Client {
                            handle,
                            ports: false,
                            volumes: false,
                            sessions: identity::Sessions::default(),
                        },
                    );
                    note(format_args!(
                        "audio: client uid={} pid={} handle={handle} node={}",
                        key.1, key.2, key.0
                    ));
                }
            }
            Request::Ports(enabled) => {
                self.clients.get_mut(&key).ok_or(EX_ILLEGAL_STATE)?.ports = enabled;
                note(format_args!("audio: ports={enabled}"));
            }
            Request::Volumes(enabled) => {
                self.clients.get_mut(&key).ok_or(EX_ILLEGAL_STATE)?.volumes = enabled;
                note(format_args!("audio: volumes={enabled}"));
            }
            Request::VolumeOutputs(group) => {
                // No policy mixes, active clients or output devices. The
                // SPEAKER_SAFE alias leaves the empty device set unchanged.
                out.i32(0);
                note(format_args!(
                    "audio: volume group={group} has no admitted output"
                ));
            }
            Request::CommunicationOutputs => {
                // This host endpoint is constituted without any device grants.
                // No preferred client, policy mix or default can name an output.
                // Engine::getDevicesForProductStrategy then returns an empty vector.
                out.i32(0);
                note(format_args!("audio: voice route has no admitted output"));
            }
            Request::StreamDb(stream, index, output) => {
                let group = stream_group(stream)?;
                let &(_, low, high) = self
                    .ranges
                    .iter()
                    .find(|v| v.0 == group)
                    .ok_or(EX_ILLEGAL_STATE)?;
                // A driver changes attenuation semantics. Fail closed outside
                // the profile with no active absolute volume controller.
                if self.absolute_drivers.contains_key(&output) {
                    return Err(EX_UNSUPPORTED_OPERATION);
                }
                let db = stream_db(stream, index, &output, low, high);
                note(format_args!(
                    "audio: attenuation stream={stream} index={index} kind={} supported={}",
                    output.0,
                    db.is_ok()
                ));
                out.i32(db?.to_bits() as i32);
            }
            Request::StreamIndex(stream, index, output) => {
                let group = stream_group(stream)?;
                let &(_, low, high) = self
                    .ranges
                    .iter()
                    .find(|v| v.0 == group)
                    .ok_or(EX_ILLEGAL_STATE)?;
                if index > high || (index < low && !(index == 0 && matches!(stream, 0 | 6))) {
                    note(format_args!(
                        "audio: outside range stream={stream} index={index} min={low} max={high}"
                    ));
                    return Err(EX_ILLEGAL_ARGUMENT);
                }
                // VolumeCurves::addCurrentVolumeIndex replaces only this pair.
                if output.0 == OUT_DEFAULT {
                    note(format_args!("audio: default group={group} index={index}"));
                }
                set_index(&mut self.indices, group, output, index);
            }
            Request::InitVolume(stream, low, high) => {
                let group = init_volume(self.ranges.to_mut(), stream, low, high)?;
                note(format_args!(
                    "audio: init stream={stream} group={group} min={low} max={high}"
                ));
            }
            Request::Index { group, maximum } => {
                let (_, low, high) = self
                    .ranges
                    .iter()
                    .find(|v| v.0 == group)
                    .ok_or(EX_ILLEGAL_STATE)?;
                let value = if maximum { *high } else { *low };
                out.i32(value);
                note(format_args!(
                    "audio: group={group} maximum={maximum} index={value}"
                ));
            }
            Request::ForceUse(usage, config) => {
                if let Some(config) = config {
                    self.force_use[usage] = config;
                    note(format_args!("audio: force use={usage} config={config}"));
                } else {
                    out.i32(self.force_use[usage]);
                }
            }
            Request::InspectTopology => {
                // AudioPolicyManager starts at generation 1. This domain has
                // no attached HAL, active mixes or patches and cannot connect
                // devices. Volume policy keys are not ports. Both inventories
                // share the generation until a topology change is supported.
                out.i32(1)
                    .parcelable(|count| {
                        count.i32(0);
                    })
                    .i32(0);
                note(format_args!(
                    "audio: topology code={} generation=1 count=0",
                    call.code
                ));
            }
            Request::ActiveAssistants(uids) => {
                self.active_assistants = uids;
                note(format_args!(
                    "audio: active assistants={}",
                    self.active_assistants.len()
                ));
            }
            Request::AccessibilityUids(uids) => {
                self.accessibility_uids = uids;
                note(format_args!(
                    "audio: accessibility uids={}",
                    self.accessibility_uids.len()
                ));
            }
            Request::SystemUsages(usages) => {
                self.system_usages = usages;
                note(format_args!(
                    "audio: system usages={}",
                    self.system_usages.len()
                ));
            }
            Request::Rtt(enabled) => {
                self.rtt = enabled;
                note(format_args!("audio: rtt={}", self.rtt));
            }
            Request::Mono(enabled) => {
                // No offloaded or active outputs to close or reconfigure.
                self.mono = enabled;
                note(format_args!("audio: master mono={}", self.mono));
            }
            Request::GetMono => {
                out.i32(i32::from(self.mono));
            }
            Request::GetMicMute => {
                // AudioFlinger::getMicMute returns false if initCheck fails.
                // This does not grant access to or query the host microphone.
                out.i32(0);
                note(format_args!(
                    "audio: microphone mute unavailable without primary HAL"
                ));
            }
            Request::CallScreenSupported => {
                // AudioPolicyConfig.h defaults to false. The r1 globalConfiguration
                // only enables speaker DRC. This profile admits no telephony route.
                out.i32(i32::from(strategies::CALL_SCREEN_SUPPORTED));
                note(format_args!(
                    "audio: call screening supported={}",
                    strategies::CALL_SCREEN_SUPPORTED
                ));
            }
            Request::VolumeGroups => {
                write_volume_groups(&mut out);
                note(format_args!(
                    "audio: volume groups={}",
                    strategies::VOLUME_GROUPS.len()
                ));
            }
            Request::Strategies => {
                write_strategies(&mut out);
                note(format_args!(
                    "audio: strategies={} uid={}",
                    STRATEGIES.len(),
                    call.uid
                ));
            }
        }
        Ok(out)
    }
}
