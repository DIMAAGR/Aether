//! Android 15 r1 IAudioPolicyService control plane, scoped to one Binder domain.
//! No hardware, stream or capture authority. See frameworks/av/services/audiopolicy.
mod dose;
mod identity;
mod parameters;
#[cfg(feature = "keystore")]
mod player;
mod strategies;

use super::binder::{
    Domain, FixturePrincipal, Parcel, STATUS_CODE,
    host_service::{Call, HeldHandle, HostClient, HostService, Service, Stability, push_binder},
    wire::{Reader, Writer},
};
use std::{borrow::Cow, collections::BTreeMap, io, os::unix::net::UnixStream};
use strategies::STRATEGIES;

const NAME: &str = "media.audio_policy";
const DESCRIPTOR: &str = "android.media.IAudioPolicyService";
const REGISTER: u32 = 51;
const REGISTER_CAPTURE_STATE: u32 = 95;
const PORT_CALLBACKS: u32 = 52;
const VOLUME_CALLBACKS: u32 = 53;
const STRATEGY_LIST: u32 = 80;
const VOLUME_GROUP_LIST: u32 = 82;
const SET_FORCE_USE: u32 = 6;
const GET_FORCE_USE: u32 = 7;
const GET_STREAM_DB: u32 = 68;
const LIST_AUDIO_PORTS: u32 = 44;
const LIST_AUDIO_PATCHES: u32 = 49;
const SET_SYSTEM_USAGES: u32 = 40;
const SET_ACTIVE_ASSISTANTS: u32 = 74;
const SET_ACCESSIBILITY_UIDS: u32 = 75;
const SET_RTT: u32 = 84;
const SET_MONO: u32 = 66;
const GET_MONO: u32 = 67;
const CALL_SCREEN_QUERY: u32 = 85;
const EX_SECURITY: i32 = -1;
const EX_BAD_PARCELABLE: i32 = -2;
const EX_ILLEGAL_ARGUMENT: i32 = -3;
const EX_ILLEGAL_STATE: i32 = -5;
const EX_UNSUPPORTED_OPERATION: i32 = -7;

struct Strategy {
    id: i32,
    name: &'static str,
    attributes: &'static [Attribute],
}

struct Attribute {
    stream: i32,
    group: i32,
    content: i32,
    usage: i32,
    flags: i32,
    tag: &'static str,
}

fn write_attributes(out: &mut Writer, a: &Attribute) {
    out.parcelable(|attr| {
        // VolumeGroup::getSupportedAttributes also marks playback sources invalid.
        attr.i32(a.content).i32(a.usage).i32(-1).i32(a.flags);
        attr.i32(i32::from(!a.tag.is_empty()));
        if !a.tag.is_empty() {
            attr.string(a.tag);
        }
    });
}

fn write_volume_groups(out: &mut Writer) {
    // One legacy stream per configured group. Preserve strategy order inside
    // each group, including repeated usages with different flags or tags.
    out.i32(strategies::VOLUME_GROUPS.len() as i32);
    for &(group, name, stream) in strategies::VOLUME_GROUPS {
        let attributes = STRATEGIES
            .iter()
            .flat_map(|s| s.attributes)
            .filter(|a| a.group == group);
        out.parcelable(|item| {
            item.i32(group).string(name);
            // The parcel puts the count before the attributes. Backfill it
            // from the entries actually emitted, without a second scan.
            let offset = item.bytes.len();
            item.i32(0);
            let mut count = 0i32;
            for a in attributes {
                write_attributes(item, a);
                count += 1;
            }
            item.bytes[offset..offset + 4].copy_from_slice(&count.to_le_bytes());
            item.i32(1).i32(stream);
        });
    }
}

fn write_strategies(out: &mut Writer) {
    out.i32(STRATEGIES.len() as i32);
    for strategy in STRATEGIES {
        out.parcelable(|item| {
            item.i32(strategy.id)
                .string(strategy.name)
                .i32(strategy.attributes.len() as i32);
            for a in strategy.attributes {
                item.parcelable(|ex| {
                    write_attributes(ex, a);
                    ex.i32(a.stream).i32(a.group);
                });
            }
        });
    }
}

#[derive(Debug, PartialEq)]
enum Request {
    Register(u32),
    CaptureState(u32),
    Ports(bool),
    InspectTopology,
    StreamDb(i32, i32, Output),
    Volumes(bool),
    Strategies,
    VolumeGroups,
    CallScreenSupported,
    ActiveAssistants(Vec<i32>),
    AccessibilityUids(Vec<i32>),
    SystemUsages(Vec<i32>),
    ForceUse(usize, Option<i32>),
    InitVolume(i32, i32, i32),
    StreamIndex(i32, i32, Output),
    Rtt(bool),
    Mono(bool),
    GetMono,
    GetMicMute,
    CommunicationOutputs,
    VolumeOutputs(i32),
    Index { group: i32, maximum: bool },
}

// Exact attributes produced by the configured AudioProductStrategy Java objects.
// No general strategy fallback for unrelated or future capture requests.
const SET_STREAM_INDEX: u32 = 19;
const OUT_DEFAULT: i32 = 129;
// Android 15 r1 AidlConversionCppNdk.cpp getAudioDevicePairs. A
// description is a policy key, never an attached device or a route.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Output(i32, String);

impl Output {
    fn parse(kind: i32, connection: String) -> Result<Self, i32> {
        match (kind, connection.as_str()) {
            (OUT_DEFAULT | 133..=135 | 139..=142 | 144, "")
            | (130 | 133 | 137 | 145, "usb")
            | (131 | 143, "virtual")
            | (132 | 133 | 137, "bt-sco")
            | (133, "hdmi" | "hdmi-arc" | "hdmi-earc" | "spdif" | "ip-v4")
            | (133 | 136 | 137 | 145, "analog")
            | (133 | 136 | 140, "bt-a2dp")
            | (137 | 140 | 146, "bt-le")
            | (138, "wireless") => Ok(Self(kind, connection)),
            // DEVICE_NONE converts successfully but fails the output-device
            // check in setVolumeCurveIndex. BAD_VALUE maps to IllegalArgument.
            (0, "") => Err(EX_ILLEGAL_ARGUMENT),
            _ => Err(EX_UNSUPPORTED_OPERATION),
        }
    }
}
const INIT_STREAM_VOLUME: u32 = 18;
const SET_ATTRIBUTE_INDEX: u32 = 21;
const MAX_VOLUME: u32 = 23;
const MIN_VOLUME: u32 = 24;
const DEVICES: u32 = 26;
fn playback_stream(reader: &mut Reader<'_>, code: u32) -> Result<&'static Attribute, i32> {
    let (content, usage, source, flags, tag) = reader
        .parcelable(|fields| {
            let data = (fields.i32()?, fields.i32()?, fields.i32()?, fields.i32()?);
            let tag = match fields.i32()? {
                0 => String::new(),
                1 => fields.string()?,
                _ => return Err(io::ErrorKind::InvalidData.into()),
            };
            if !fields.is_empty() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            Ok((data.0, data.1, data.2, data.3, tag))
        })
        .map_err(|_| EX_BAD_PARCELABLE)?;
    // AudioAttributes.Builder.build() mutes haptics by default (r1, line 848).
    // It does not affect strategy selection. Keep all routing flags intact.
    const FLAG_MUTE_HAPTIC: i32 = 1 << 11;
    let flags = flags & !FLAG_MUTE_HAPTIC;
    if source != -1 {
        return Err(EX_UNSUPPORTED_OPERATION);
    }
    // AudioService::checkVolumeRangeInitialization builds legacy
    // attributes. These strategies specify usage with wildcard content.
    // Only match the four explicit content overrides in that check.
    let content = match (code, content, usage) {
        (MAX_VOLUME | MIN_VOLUME, 4, 4 | 6) | (MAX_VOLUME | MIN_VOLUME, 1, 2 | 11)
            if flags == 0 && tag.is_empty() =>
        {
            0
        }
        _ => content,
    };
    STRATEGIES
        .iter()
        .flat_map(|s| s.attributes)
        .find(|a| (a.content, a.usage, a.flags, a.tag) == (content, usage, flags, tag.as_str()))
        .ok_or(EX_UNSUPPORTED_OPERATION)
}

fn query(reader: &mut Reader<'_>, code: u32) -> Result<Request, i32> {
    let attr = playback_stream(reader, code)?;
    if code == DEVICES {
        return match reader.i32().map_err(|_| EX_BAD_PARCELABLE)? {
            0 if attr.stream == 0 => Ok(Request::CommunicationOutputs),
            0 => Err(EX_UNSUPPORTED_OPERATION),
            1 => Ok(Request::VolumeOutputs(attr.group)),
            _ => Err(EX_BAD_PARCELABLE),
        };
    }
    Ok(Request::Index {
        group: attr.group,
        maximum: code == MAX_VOLUME,
    })
}

fn system_server(call: &Call<'_>) -> bool {
    call.pid != 0 && call.uid == 1000 && call.security_context == b"u:r:system_server:s0\0"
}

/// An ordinary app. r1 lets it register for notices and allocate session ids.
fn app(call: &Call<'_>) -> bool {
    call.pid != 0
        && (10_000..20_000).contains(&call.uid)
        && FixturePrincipal::matches_visual_context(call.security_context)
}

fn request(call: &Call<'_>) -> Result<Request, i32> {
    let system = system_server(call);
    let shell = call.uid == 2000 && call.security_context == b"u:r:shell:s0\0";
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
                eprintln!("audio: no output code={code} stream={stream} index={value}");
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

struct Client {
    handle: u32,
    ports: bool,
    volumes: bool,
    sessions: identity::Sessions,
}

type Clients = BTreeMap<(u64, u32, u32), Client>;

fn remove_clients_by_handle(clients: &mut Clients, cookie: u64) -> bool {
    let before = clients.len();
    clients.retain(|_, client| u64::from(client.handle) != cookie);
    clients.len() != before
}

struct Policy<'a> {
    service: &'a HostService,
    clients: Clients,
    flinger: bool,
    capture_listener: Option<u32>,
    audio_manager: Option<HeldHandle<'a>>,
    absolute_drivers: BTreeMap<Output, i32>,
    failed: bool,
    dose: dose::Dose,
    force_use: [i32; 8],
    ranges: Cow<'static, [(i32, i32, i32)]>,
    indices: BTreeMap<(i32, Output), i32>,
    mono: bool,
    rtt: bool,
    // Session policy only. No stream, capture permission or identity is
    // acquired by appearing in any of these independent lists.
    active_assistants: Vec<i32>,
    accessibility_uids: Vec<i32>,
    system_usages: Vec<i32>,
    screen_state: u32,
    status_error: bool,
    memory: Option<parameters::Memory>,
    unique_ids: Option<identity::UniqueIds>,
}

// Each known group starts at zero for OUT_DEFAULT. Represent this implicit
// default by absence. An explicit zero on another route overrides fallback.
fn set_index(indices: &mut BTreeMap<(i32, Output), i32>, group: i32, output: Output, index: i32) {
    if output.0 == OUT_DEFAULT && index == 0 {
        indices.remove(&(group, output));
    } else {
        indices.insert((group, output), index);
    }
}

fn stream_group(stream: i32) -> Result<i32, i32> {
    let group = STRATEGIES
        .iter()
        .flat_map(|s| s.attributes)
        .find(|a| a.stream == stream)
        .ok_or(EX_ILLEGAL_STATE)?
        .group;
    Ok(group)
}

// The default r1 engine matches only the stream itself. Its attributes
// share one volume group. No device index or host volume is changed here.
fn init_volume(
    ranges: &mut [(i32, i32, i32)],
    stream: i32,
    low: i32,
    high: i32,
) -> Result<i32, i32> {
    let group = stream_group(stream)?;
    let entry = ranges
        .iter_mut()
        .find(|r| r.0 == group)
        .ok_or(EX_ILLEGAL_STATE)?;
    // AudioPolicyManager ignores negative bounds without changing the curve.
    if low >= 0 && high >= 0 {
        *entry = (group, low, high);
    }
    Ok(group)
}

// Android 15 r1 VolumeCurve::volIndexToDb, audio_policy_volumes.xml and
// default_volume_tables.xml (Apache-2.0). No active streams or absolute
// volume drivers in this domain. This calculation never opens a route.
fn stream_db(stream: i32, index: i32, device: &Output, low: i32, high: i32) -> Result<f32, i32> {
    let points: [(i64, f32); 4] = match stream {
        // Headset, speaker, earpiece and external media share these points.
        3 if device.0 != 138 => [(1, -58.0), (20, -40.0), (60, -17.0), (100, 0.0)],
        4 if matches!(device.0, 140 | 142) && device.1.is_empty() => {
            [(0, -29.7), (33, -20.1), (66, -10.2), (100, 0.0)]
        }
        _ => return Err(EX_UNSUPPORTED_OPERATION),
    };
    if low < 0 || high < 0 {
        return Ok(f32::NAN);
    }
    if high < low {
        return Err(EX_ILLEGAL_STATE);
    }
    const MIN_DB: f32 = -758.0;
    if index == 0 && low > 0 {
        return Ok(MIN_DB);
    }
    let value = index.clamp(low, high);
    let step = if low == high {
        i64::from(low)
    } else {
        (1 + points[3].0 - points[0].0) * i64::from(value - low) / i64::from(high - low)
    };
    if step < points[0].0 {
        return Ok(MIN_DB);
    }
    for ((a, x), (b, y)) in points.into_iter().zip(points.into_iter().skip(1)) {
        if step < b {
            return Ok(x + (step - a) as f32 * ((y - x) / (b - a) as f32));
        }
    }
    Ok(points[3].1)
}

impl Policy<'_> {
    fn child(&mut self, call: &Call<'_>, offsets: &mut Vec<u64>) -> Result<Writer, i32> {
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
        eprintln!("audio: dose pid={} handle={handle} node={node}", call.pid);
        Ok(out)
    }

    fn transact(&mut self, call: &Call<'_>) -> Result<Writer, i32> {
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
                eprintln!(
                    "audio: capture listener pid={} handle={handle} active=false",
                    call.pid
                );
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
                    eprintln!(
                        "audio: client uid={} pid={} handle={handle} node={}",
                        key.1, key.2, key.0
                    );
                }
            }
            Request::Ports(enabled) => {
                self.clients.get_mut(&key).ok_or(EX_ILLEGAL_STATE)?.ports = enabled;
                eprintln!("audio: ports={enabled}");
            }
            Request::Volumes(enabled) => {
                self.clients.get_mut(&key).ok_or(EX_ILLEGAL_STATE)?.volumes = enabled;
                eprintln!("audio: volumes={enabled}");
            }
            Request::VolumeOutputs(group) => {
                // No policy mixes, active clients or output devices. The
                // SPEAKER_SAFE alias leaves the empty device set unchanged.
                out.i32(0);
                eprintln!("audio: volume group={group} has no admitted output");
            }
            Request::CommunicationOutputs => {
                // This host endpoint is constituted without any device grants.
                // No preferred client, policy mix or default can name an output.
                // Engine::getDevicesForProductStrategy then returns an empty vector.
                out.i32(0);
                eprintln!("audio: voice route has no admitted output");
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
                eprintln!(
                    "audio: attenuation stream={stream} index={index} kind={} supported={}",
                    output.0,
                    db.is_ok()
                );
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
                    eprintln!(
                        "audio: outside range stream={stream} index={index} min={low} max={high}"
                    );
                    return Err(EX_ILLEGAL_ARGUMENT);
                }
                // VolumeCurves::addCurrentVolumeIndex replaces only this pair.
                if output.0 == OUT_DEFAULT {
                    eprintln!("audio: default group={group} index={index}");
                }
                set_index(&mut self.indices, group, output, index);
            }
            Request::InitVolume(stream, low, high) => {
                let group = init_volume(self.ranges.to_mut(), stream, low, high)?;
                eprintln!("audio: init stream={stream} group={group} min={low} max={high}");
            }
            Request::Index { group, maximum } => {
                let (_, low, high) = self
                    .ranges
                    .iter()
                    .find(|v| v.0 == group)
                    .ok_or(EX_ILLEGAL_STATE)?;
                let value = if maximum { *high } else { *low };
                out.i32(value);
                eprintln!("audio: group={group} maximum={maximum} index={value}");
            }
            Request::ForceUse(usage, config) => {
                if let Some(config) = config {
                    self.force_use[usage] = config;
                    eprintln!("audio: force use={usage} config={config}");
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
                eprintln!("audio: topology code={} generation=1 count=0", call.code);
            }
            Request::ActiveAssistants(uids) => {
                self.active_assistants = uids;
                eprintln!("audio: active assistants={}", self.active_assistants.len());
            }
            Request::AccessibilityUids(uids) => {
                self.accessibility_uids = uids;
                eprintln!(
                    "audio: accessibility uids={}",
                    self.accessibility_uids.len()
                );
            }
            Request::SystemUsages(usages) => {
                self.system_usages = usages;
                eprintln!("audio: system usages={}", self.system_usages.len());
            }
            Request::Rtt(enabled) => {
                self.rtt = enabled;
                eprintln!("audio: rtt={}", self.rtt);
            }
            Request::Mono(enabled) => {
                // No offloaded or active outputs to close or reconfigure.
                self.mono = enabled;
                eprintln!("audio: master mono={}", self.mono);
            }
            Request::GetMono => {
                out.i32(i32::from(self.mono));
            }
            Request::GetMicMute => {
                // AudioFlinger::getMicMute returns false if initCheck fails.
                // This does not grant access to or query the host microphone.
                out.i32(0);
                eprintln!("audio: microphone mute unavailable without primary HAL");
            }
            Request::CallScreenSupported => {
                // AudioPolicyConfig.h defaults to false. The r1 globalConfiguration
                // only enables speaker DRC. This profile admits no telephony route.
                out.i32(i32::from(strategies::CALL_SCREEN_SUPPORTED));
                eprintln!(
                    "audio: call screening supported={}",
                    strategies::CALL_SCREEN_SUPPORTED
                );
            }
            Request::VolumeGroups => {
                write_volume_groups(&mut out);
                eprintln!("audio: volume groups={}", strategies::VOLUME_GROUPS.len());
            }
            Request::Strategies => {
                write_strategies(&mut out);
                eprintln!("audio: strategies={} uid={}", STRATEGIES.len(), call.uid);
            }
        }
        Ok(out)
    }
}

#[derive(Debug, PartialEq)]
enum Notice {
    SystemReady,
    Absolute(Output, bool, i32),
}

fn notice(call: &Call<'_>) -> Result<Notice, i32> {
    if call.pid != 0 || call.uid != 1000 || call.security_context != b"u:r:system_server:s0\0" {
        return Err(EX_SECURITY);
    }
    if !call.objects.is_empty() {
        return Err(EX_BAD_PARCELABLE);
    }
    let mut r = Reader::new(call.parcel);
    let result = match (call.node, call.code) {
        (parameters::NODE, 54) => {
            r.interface(parameters::DESCRIPTOR)
                .map_err(|_| EX_SECURITY)?;
            Notice::SystemReady
        }
        (1, 17) => {
            r.interface(DESCRIPTOR).map_err(|_| EX_SECURITY)?;
            // AidlConversionCppNdk uses the empty id union for a device type
            // with no address. Never accept an address as a new route.
            let (kind, connection) = r
                .parcelable(|d| {
                    let pair = d.parcelable(|ty| {
                        let pair = (ty.i32()?, ty.string()?);
                        if !ty.is_empty() {
                            return Err(io::ErrorKind::InvalidData.into());
                        }
                        Ok(pair)
                    })?;
                    if d.i32()? != 1 || d.i32()? != 0 || !d.string()?.is_empty() || !d.is_empty() {
                        return Err(io::ErrorKind::InvalidData.into());
                    }
                    Ok(pair)
                })
                .map_err(|_| EX_BAD_PARCELABLE)?;
            let enabled = match r.i32() {
                Ok(0) => false,
                Ok(1) => true,
                _ => return Err(EX_BAD_PARCELABLE),
            };
            let stream = r.i32().map_err(|_| EX_BAD_PARCELABLE)?;
            if !(0..12).contains(&stream) {
                return Err(EX_ILLEGAL_ARGUMENT);
            }
            Notice::Absolute(
                Output::parse(kind, connection)?,
                enabled,
                stream_group(stream)?,
            )
        }
        _ => return Err(EX_UNSUPPORTED_OPERATION),
    };
    if !r.is_empty() {
        return Err(EX_BAD_PARCELABLE);
    }
    Ok(result)
}

impl Service for Policy<'_> {
    fn oneway(&mut self, call: &Call<'_>) {
        // Child capabilities keep their own generation and callback checks.
        if call.node > parameters::NODE {
            drop(self.answer(call));
            return;
        }
        let result = notice(call).and_then(|message| {
            match message {
                Notice::SystemReady => {
                    if !self.flinger || !self.clients.keys().any(|key| key.0 == parameters::NODE) {
                        return Err(EX_ILLEGAL_STATE);
                    }
                    // No playback, record or mmap threads in this domain.
                    // Resolve the Java manager through the original Service
                    // Manager only on its authenticated systemReady notice.
                    if self.audio_manager.is_none() {
                        let held = self.service.lookup("audio").map_err(|e| {
                            eprintln!("audio: AudioManager lookup failed: {e}");
                            EX_ILLEGAL_STATE
                        })?;
                        self.audio_manager = Some(held);
                        eprintln!("audio: AudioManager held");
                    }
                }
                Notice::Absolute(device, enabled, group) => {
                    eprintln!(
                        "audio: absolute kind={} enabled={enabled} group={group}",
                        device.0
                    );
                    if enabled {
                        self.absolute_drivers.insert(device, group);
                    } else {
                        self.absolute_drivers.remove(&device);
                    }
                }
            }
            Ok(())
        });
        if let Err(code) = result {
            eprintln!(
                "audio: rejected node={} code={} exception={code}",
                call.node, call.code
            );
        }
    }

    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        self.status_error = false;
        let mut reply = Writer::default();
        let mut offsets = Vec::new();
        let descriptor = if call.node > parameters::NODE {
            dose::DESCRIPTOR
        } else if call.node == parameters::NODE {
            parameters::DESCRIPTOR
        } else {
            DESCRIPTOR
        };
        if call.node == parameters::NODE && identity::handles(call.code) {
            match identity::answer(call, self.unique_ids.as_mut(), &mut self.clients) {
                Ok(result) => reply = result,
                Err(status) => {
                    eprintln!(
                        "audio: rejected identity code={} status={status}",
                        call.code
                    );
                    self.status_error = true;
                    return Parcel::new(status.to_le_bytes().to_vec(), Vec::new());
                }
            }
        } else if call.node == parameters::NODE && !self.flinger {
            reply.i32(EX_ILLEGAL_STATE).string(descriptor).i32(0);
        } else if call.node > parameters::NODE
            || (call.node == parameters::NODE && call.code == dose::GET)
        {
            match self.child(call, &mut offsets) {
                Ok(result) => reply = result,
                Err(code) => {
                    eprintln!(
                        "audio: rejected node={} code={} exception={code}",
                        call.node, call.code
                    );
                    reply.i32(code).string(descriptor).i32(0);
                }
            }
        } else if call.node == parameters::NODE && call.code == parameters::SET_MEMORY {
            match parameters::configure_memory(call, &mut self.memory) {
                Ok(()) => {
                    reply.i32(0);
                }
                Err(status) => {
                    eprintln!("audio: rejected code={} status={status}", call.code);
                    self.status_error = true;
                    return Parcel::new(status.to_le_bytes().to_vec(), Vec::new());
                }
            }
        } else if self.reply_flags(call.node, call.code) == STATUS_CODE {
            reply.i32(parameters::without_hal(call, &mut self.screen_state));
        } else {
            match call.code {
                0x5f50_4e47 => {}
                0x5f4e_5446 => {
                    reply.string(descriptor);
                }
                _ => match self.transact(call) {
                    Ok(result) => reply = result,
                    Err(code) => {
                        eprintln!(
                            "audio: rejected node={} code={} exception={code}",
                            call.node, call.code
                        );
                        let message = if code == EX_ILLEGAL_ARGUMENT {
                            ""
                        } else {
                            descriptor
                        };
                        reply.i32(code).string(message).i32(0);
                    }
                },
            }
        }
        Parcel::new(reply.bytes, offsets)
    }

    fn reply_flags(&self, node: u64, code: u32) -> u32 {
        if node == parameters::NODE
            && ((self.flinger
                && matches!(
                    code,
                    parameters::SET_PARAMETERS | parameters::SET_BALANCE | parameters::SET_MIC_MUTE
                ))
                || (self.status_error
                    && (code == parameters::SET_MEMORY || identity::handles(code))))
        {
            STATUS_CODE
        } else {
            0
        }
    }

    fn released(&mut self, node: u64) {
        if node == parameters::NODE {
            self.flinger = false;
            self.audio_manager = None;
            self.unique_ids = None;
            identity::revoke_node(&mut self.clients);
        }
    }

    fn active(&self) -> bool {
        !self.failed
    }

    fn died(&mut self, cookie: u64) {
        if self.capture_listener.map(u64::from) == Some(cookie) {
            self.capture_listener = None;
            self.failed |= self.service.forget(cookie as u32, cookie, true).is_err();
            eprintln!("audio: capture listener released handle={cookie}");
            return;
        }
        if self.dose.owner.is_some_and(|(_, h)| u64::from(h) == cookie) {
            self.dose.died(cookie as u32);
            self.failed |= self.service.forget(cookie as u32, cookie, true).is_err();
            eprintln!("audio: dose released handle={cookie}");
            return;
        }
        if remove_clients_by_handle(&mut self.clients, cookie) {
            if !self.clients.keys().any(|key| key.0 == parameters::NODE)
                && self.audio_manager.take().is_some()
            {
                eprintln!("audio: AudioManager released");
            }
            self.failed |= self.service.forget(cookie as u32, cookie, true).is_err();
            eprintln!(
                "audio: released handle={cookie} remaining={}",
                self.clients.len()
            );
        }
    }
}

/// The native audio names of a session without SystemServer, one channel per
/// Android process. There is no output: nothing here reaches a host device.
#[cfg(feature = "keystore")]
pub(crate) fn serve_silent(audio: UnixStream, media: UnixStream) -> io::Result<()> {
    std::thread::scope(|scope| {
        let player = scope.spawn(|| player::serve(media));
        serve_policy(audio, true, || ()).and(
            player
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("media player service"))),
        )
    })
}

#[doc(hidden)]
pub fn serve(channel: UnixStream, parameters: bool) -> io::Result<()> {
    serve_policy(channel, parameters, || println!("audio: registered"))
}

fn serve_policy(
    channel: UnixStream,
    parameters: bool,
    registered: impl FnOnce(),
) -> io::Result<()> {
    let unique_ids = if parameters {
        use crate::platforms::process::{self, Clock};
        let (seconds, _) = process::clock_time(Clock::Monotonic)?;
        Some(identity::UniqueIds::new(seconds))
    } else {
        None
    };
    let domain = Domain::remote(channel, FixturePrincipal::AudioServer)?;
    let service = HostService::register_with_security_context(domain, NAME, Stability::System)?;
    if parameters {
        service.add_service(
            parameters::NAME,
            parameters::NODE,
            Stability::System,
            0x1000,
        )?;
    }
    let mut policy = Policy {
        flinger: parameters,
        capture_listener: None,
        audio_manager: None,
        absolute_drivers: BTreeMap::new(),
        service: &service,
        clients: BTreeMap::new(),
        failed: false,
        dose: dose::Dose::default(),
        force_use: [0; 8],
        ranges: Cow::Borrowed(strategies::INITIAL_RANGES),
        indices: BTreeMap::new(),
        mono: false,
        rtt: false,
        active_assistants: Vec::new(),
        accessibility_uids: Vec::new(),
        system_usages: Vec::new(),
        screen_state: 0,
        status_error: false,
        memory: None,
        unique_ids,
    };
    registered();
    service.run(&mut policy)?;
    if policy.failed {
        return Err(io::Error::other("audio listener release failed"));
    }
    Ok(())
}

#[doc(hidden)]
pub fn observe(channel: UnixStream, role: FixturePrincipal) -> io::Result<()> {
    let client = HostClient::new(Domain::remote(channel, role)?);
    if let Some(info) =
        client.call_by_name(parameters::NAME, parameters::DESCRIPTOR, 0x5f4e_5446)?
    {
        let mut descriptor = Reader::new(&info);
        if descriptor.string()? != parameters::DESCRIPTOR || !descriptor.is_empty() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        eprintln!("audio: flinger visible");
    }
    if let Some(bytes) = client.call_by_name(NAME, DESCRIPTOR, STRATEGY_LIST)? {
        let mut reader = Reader::new(&bytes);
        if reader.i32()? != 0 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        use std::io::Write;
        io::stdout().write_all(&bytes)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call<'a>(code: u32, writer: &'a Writer) -> Call<'a> {
        Call {
            node: 1,
            pid: 7,
            uid: 1000,
            security_context: b"u:r:system_server:s0\0",
            code,
            parcel: &writer.bytes,
            objects: &[],
        }
    }

    #[test]
    fn logical_volume_allocates_only_overrides_in_its_session() {
        let mut indices = BTreeMap::new();
        let default = || Output(OUT_DEFAULT, String::new());
        let speaker = || Output(140, String::new());
        for &(group, _, _) in strategies::INITIAL_RANGES {
            set_index(&mut indices, group, default(), 0);
        }
        assert!(indices.is_empty());
        let group = stream_group(3).unwrap();
        set_index(&mut indices, group, default(), 5);
        set_index(&mut indices, group, speaker(), 0);
        assert_eq!(indices[&(group, default())], 5);
        set_index(&mut indices, group, default(), 0);
        assert_eq!(indices.len(), 1);
        assert_eq!(indices[&(group, speaker())], 0);
    }

    #[test]
    fn stream_index_requires_a_valid_output_description() {
        let parse = |kind, connection: &str, extra| {
            let mut w = Writer::default();
            w.interface(DESCRIPTOR).i32(3);
            w.parcelable(|p| {
                p.i32(kind).string(connection);
                if extra {
                    p.i32(1);
                }
            });
            w.i32(5);
            request(&call(SET_STREAM_INDEX, &w))
        };
        for (k, c) in [
            (129, ""),
            (140, ""),
            (140, "bt-le"),
            (137, "usb"),
            (133, "hdmi-arc"),
        ] {
            assert_eq!(
                parse(k, c, false),
                Ok(Request::StreamIndex(3, 5, Output(k, c.into())))
            );
        }
        for (k, c) in [(1, ""), (140, "usb"), (129, "bt-le"), (147, ""), (137, "")] {
            assert_eq!(parse(k, c, false), Err(EX_UNSUPPORTED_OPERATION));
        }
        assert_eq!(parse(0, "", false), Err(EX_ILLEGAL_ARGUMENT));
        assert_eq!(parse(140, "", true), Err(EX_BAD_PARCELABLE));
    }

    #[test]
    fn volume_bounds_are_per_group_and_environment() {
        let mut ranges = strategies::INITIAL_RANGES.to_vec();
        let mut seen = std::collections::BTreeSet::new();
        for stream in 0..12 {
            let group = init_volume(&mut ranges, stream, 1, 9).unwrap();
            assert!(seen.insert(group));
            assert!(
                STRATEGIES
                    .iter()
                    .flat_map(|s| s.attributes)
                    .filter(|a| a.stream == stream)
                    .all(|a| a.group == group)
            );
            init_volume(&mut ranges, stream, -1, 12).unwrap();
            assert!(ranges.contains(&(group, 1, 9)));
            assert!(strategies::INITIAL_RANGES.contains(&(group, -1, -1)));
        }
        let mut w = Writer::default();
        w.interface(DESCRIPTOR).i32(12).i32(1).i32(4);
        assert_eq!(
            request(&call(INIT_STREAM_VOLUME, &w)),
            Err(EX_BAD_PARCELABLE)
        );
        let mut other = call(INIT_STREAM_VOLUME, &w);
        other.uid = 2000;
        other.security_context = b"u:r:shell:s0\0";
        assert_eq!(request(&other), Err(EX_SECURITY));
    }

    #[test]
    fn playback_range_check_uses_legacy_stream_content() {
        for (content, usage, group) in [(4, 4, 2), (4, 6, 11), (0, 1, 7), (1, 2, 14), (1, 11, 1)] {
            let mut w = Writer::default();
            w.interface(DESCRIPTOR).parcelable(|a| {
                a.i32(content).i32(usage).i32(-1).i32(2048).i32(0);
            });
            for code in [MAX_VOLUME, MIN_VOLUME] {
                assert_eq!(
                    request(&call(code, &w)),
                    Ok(Request::Index {
                        group,
                        maximum: code == MAX_VOLUME
                    })
                );
            }
        }
    }

    #[test]
    fn phone_route_and_limits_require_matching_playback_attributes() {
        fn attributes(source: i32, usage: i32) -> Writer {
            with_flags(source, usage, 0)
        }
        fn with_flags(source: i32, usage: i32, flags: i32) -> Writer {
            let mut w = Writer::default();
            w.interface(DESCRIPTOR).parcelable(|a| {
                a.i32(0).i32(usage).i32(source).i32(flags).i32(0);
            });
            w
        }
        assert_eq!(
            request(&call(DEVICES, with_flags(-1, 2, 2048).i32(0))),
            Ok(Request::CommunicationOutputs)
        );
        assert_eq!(
            request(&call(MAX_VOLUME, &with_flags(-1, 0, 2052))),
            Ok(Request::Index {
                group: 4,
                maximum: true
            })
        );
        assert_eq!(
            request(&call(DEVICES, with_flags(-1, 2, 2052).i32(0))),
            Err(EX_UNSUPPORTED_OPERATION)
        );
        let mut voice = attributes(-1, 2);
        assert_eq!(
            request(&call(MIN_VOLUME, &voice)),
            Ok(Request::Index {
                group: 14,
                maximum: false
            })
        );
        assert_eq!(
            request(&call(MAX_VOLUME, &voice)),
            Ok(Request::Index {
                group: 14,
                maximum: true
            })
        );
        assert_eq!(request(&call(DEVICES, &voice)), Err(EX_BAD_PARCELABLE));
        voice.i32(0);
        assert_eq!(
            request(&call(DEVICES, &voice)),
            Ok(Request::CommunicationOutputs)
        );
        assert_eq!(
            request(&call(DEVICES, attributes(1, 2).i32(0))),
            Err(EX_UNSUPPORTED_OPERATION)
        );
        assert_eq!(
            request(&call(DEVICES, attributes(-1, 1).i32(0))),
            Err(EX_UNSUPPORTED_OPERATION)
        );
        assert_eq!(
            request(&call(DEVICES, attributes(-1, 2).i32(1))),
            Ok(Request::VolumeOutputs(14))
        );
        assert_eq!(
            request(&call(DEVICES, attributes(-1, 1).i32(1))),
            Ok(Request::VolumeOutputs(7))
        );
        assert_eq!(
            request(&call(DEVICES, attributes(-1, 2).i32(2))),
            Err(EX_BAD_PARCELABLE)
        );
        assert_eq!(
            request(&call(DEVICES, attributes(1, 2).i32(1))),
            Err(EX_UNSUPPORTED_OPERATION)
        );
        assert_eq!(
            request(&call(MAX_VOLUME, &attributes(-1, 9876))),
            Err(EX_UNSUPPORTED_OPERATION)
        );
    }

    #[test]
    fn asynchronous_audio_notices_require_system_identity_and_exact_node() {
        let mut w = Writer::default();
        w.interface(parameters::DESCRIPTOR);
        let mut c = call(54, &w);
        c.node = parameters::NODE;
        assert_eq!(notice(&c), Err(EX_SECURITY));
        c.pid = 0;
        assert_eq!(notice(&c), Ok(Notice::SystemReady));
        assert_eq!(request(&c), Err(EX_SECURITY));
        c.node = 1;
        assert_eq!(notice(&c), Err(EX_UNSUPPORTED_OPERATION));
        c.node = parameters::NODE;
        c.uid = 2000;
        assert_eq!(notice(&c), Err(EX_SECURITY));
        c.uid = 1000;
        c.security_context = b"u:r:shell:s0\0";
        assert_eq!(notice(&c), Err(EX_SECURITY));
        let mut a = Writer::default();
        a.interface(DESCRIPTOR)
            .parcelable(|d| {
                d.parcelable(|ty| {
                    ty.i32(136).string("bt-a2dp");
                })
                .i32(1)
                .i32(0)
                .string("");
            })
            .i32(0)
            .i32(3);
        let mut c = call(17, &a);
        c.pid = 0;
        assert_eq!(
            notice(&c),
            Ok(Notice::Absolute(Output(136, "bt-a2dp".into()), false, 7))
        );
        c.objects = &[0];
        assert_eq!(notice(&c), Err(EX_BAD_PARCELABLE));
    }

    #[test]
    fn attribute_indices_use_the_same_policy_keys_as_stream_indices() {
        let mut w = Writer::default();
        w.interface(DESCRIPTOR)
            .parcelable(|a| {
                a.i32(0).i32(1).i32(-1).i32(2048).i32(0);
            })
            .parcelable(|device| {
                device.i32(OUT_DEFAULT).string("");
            })
            .i32(4);
        assert_eq!(
            request(&call(SET_ATTRIBUTE_INDEX, &w)),
            Ok(Request::StreamIndex(
                3,
                4,
                Output(OUT_DEFAULT, String::new())
            ))
        );
        assert_eq!(
            request(&call(SET_ATTRIBUTE_INDEX, w.i32(1))),
            Err(EX_BAD_PARCELABLE)
        );
    }

    #[test]
    fn volume_groups_reference_existing_strategies_once_in_group_order() {
        let mut w = Writer::default();
        write_volume_groups(&mut w);
        let mut r = Reader::new(&w.bytes);
        assert_eq!(r.i32().unwrap(), 15);
        let mut total = 0;
        for (&(id, name, stream), &(range, _, _)) in strategies::VOLUME_GROUPS
            .iter()
            .zip(strategies::INITIAL_RANGES)
        {
            assert_eq!(id, range);
            assert_eq!(stream_group(stream), Ok(id));
            r.parcelable(|group| {
                assert_eq!(group.i32()?, id);
                assert_eq!(group.string()?, name);
                let n = group.i32()?;
                assert!(n > 0);
                total += n;
                for _ in 0..n {
                    group.parcelable(|a| {
                        a.i32()?;
                        a.i32()?;
                        assert_eq!(a.i32()?, -1);
                        a.i32()?;
                        a.list(|tag| tag.string())?;
                        assert!(a.is_empty());
                        Ok(())
                    })?;
                }
                assert_eq!(group.list(|s| s.i32())?, [stream]);
                assert!(group.is_empty());
                Ok(())
            })
            .unwrap();
        }
        assert!(r.is_empty());
        assert_eq!(
            total as usize,
            STRATEGIES.iter().map(|s| s.attributes.len()).sum::<usize>()
        );
        let mut w = Writer::default();
        w.interface(DESCRIPTOR);
        let mut shell = call(VOLUME_GROUP_LIST, &w);
        shell.uid = 2000;
        assert_eq!(request(&shell), Err(EX_SECURITY));
        assert_eq!(
            request(&call(VOLUME_GROUP_LIST, w.i32(0))),
            Err(EX_BAD_PARCELABLE)
        );
    }

    #[test]
    fn attenuation_uses_the_initialized_range_and_does_not_create_an_output() {
        let speaker = Output(140, String::new());
        let db = |index| stream_db(3, index, &speaker, 0, 15).unwrap();
        assert_eq!(db(0), -758.0);
        assert_eq!(db(3), -40.0);
        assert_eq!(db(6), -28.5);
        assert_eq!(db(9), -17.0);
        assert_eq!(db(i32::MAX), 0.0);
        assert!(stream_db(3, 1, &speaker, -1, -1).unwrap().is_nan());
        assert_eq!(stream_db(4, 3, &speaker, 1, 7), Ok(-20.1));
        assert_eq!(
            stream_db(4, 1, &Output(142, String::new()), 1, 7),
            Ok(-29.7)
        );
        assert_eq!(
            stream_db(3, 1, &Output(138, "wireless".into()), 0, 15),
            Err(EX_UNSUPPORTED_OPERATION)
        );
        let mut w = Writer::default();
        w.interface(DESCRIPTOR).i32(3).i32(9).parcelable(|r| {
            r.i32(140).string("");
        });
        assert_eq!(
            request(&call(GET_STREAM_DB, &w)),
            Ok(Request::StreamDb(3, 9, speaker))
        );
        assert_eq!(
            request(&call(GET_STREAM_DB, w.i32(0))),
            Err(EX_BAD_PARCELABLE)
        );
    }

    #[test]
    fn topology_inspection_only_admits_the_authenticated_count_query() {
        for code in [LIST_AUDIO_PORTS, LIST_AUDIO_PATCHES] {
            let mut list = Writer::default();
            list.interface(DESCRIPTOR);
            if code == LIST_AUDIO_PORTS {
                list.i32(0).i32(0);
            }
            list.parcelable(|v| {
                v.i32(0);
            });
            assert_eq!(request(&call(code, &list)), Err(EX_BAD_PARCELABLE));
            list.i32(0);
            assert_eq!(request(&call(code, &list)), Ok(Request::InspectTopology));
            let mut shell = call(code, &list);
            shell.uid = 2000;
            assert_eq!(request(&shell), Err(EX_SECURITY));
            assert_eq!(request(&call(code, list.i32(0))), Err(EX_BAD_PARCELABLE));
        }
    }

    #[test]
    fn system_usage_and_accessibility_are_distinct_privileged_replacements() {
        let mut list = Writer::default();
        list.interface(DESCRIPTOR).i32(2).i32(17).i32(1003);
        assert_eq!(
            request(&call(SET_SYSTEM_USAGES, &list)),
            Ok(Request::SystemUsages(vec![17, 1003]))
        );
        assert_eq!(
            request(&call(SET_ACCESSIBILITY_UIDS, &list)),
            Ok(Request::AccessibilityUids(vec![17, 1003]))
        );
        for code in [SET_SYSTEM_USAGES, SET_ACCESSIBILITY_UIDS] {
            let mut forged = call(code, &list);
            forged.security_context = b"u:r:shell:s0\0";
            assert_eq!(request(&forged), Err(EX_SECURITY));
            let mut empty = Writer::default();
            empty.interface(DESCRIPTOR).i32(0);
            assert!(request(&call(code, &empty)).is_ok());
            assert_eq!(request(&call(code, empty.i32(17))), Err(EX_BAD_PARCELABLE));
        }
        let mut invalid = Writer::default();
        invalid.interface(DESCRIPTOR).i32(2).i32(1000).i32(1);
        assert_eq!(
            request(&call(SET_SYSTEM_USAGES, &invalid)),
            Err(EX_ILLEGAL_ARGUMENT)
        );
        let mut invalid = Writer::default();
        invalid.interface(DESCRIPTOR).i32(1).i32(-1);
        assert_eq!(
            request(&call(SET_ACCESSIBILITY_UIDS, &invalid)),
            Err(EX_BAD_PARCELABLE)
        );
    }

    #[test]
    fn audio_policy_configuration_cannot_authorize_capture() {
        let mut w = Writer::default();
        w.interface(DESCRIPTOR).i32(1).i32(10007);
        assert_eq!(
            request(&call(SET_ACTIVE_ASSISTANTS, &w)),
            Ok(Request::ActiveAssistants(vec![10007]))
        );
        let mut shell = call(SET_ACTIVE_ASSISTANTS, &w);
        shell.uid = 2000;
        shell.security_context = b"u:r:shell:s0\0";
        assert_eq!(request(&shell), Err(EX_SECURITY));
        for count in [-1, 1, 1025] {
            let mut w = Writer::default();
            w.interface(DESCRIPTOR).i32(count);
            assert_eq!(
                request(&call(SET_ACTIVE_ASSISTANTS, &w)),
                Err(EX_BAD_PARCELABLE)
            );
        }
        let mut w = Writer::default();
        w.interface(DESCRIPTOR).i32(0);
        assert_eq!(request(&call(SET_RTT, &w)), Ok(Request::Rtt(false)));
        assert_eq!(request(&call(SET_MONO, &w)), Ok(Request::Mono(false)));
        assert_eq!(
            request(&call(CALL_SCREEN_QUERY, &w)),
            Err(EX_BAD_PARCELABLE)
        );
        assert_eq!(request(&call(SET_MONO, w.i32(0))), Err(EX_BAD_PARCELABLE));
    }

    #[test]
    fn capture_state_requires_one_policy_listener_from_system_server() {
        for handle in [0, 3] {
            let mut writer = Writer::default();
            let mut offsets = Vec::new();
            writer.interface(DESCRIPTOR);
            writer.handle(&mut offsets, handle);
            let mut tx = call(REGISTER_CAPTURE_STATE, &writer);
            assert_eq!(request(&tx), Err(EX_BAD_PARCELABLE));
            tx.objects = &offsets;
            if handle == 0 {
                assert_eq!(request(&tx), Err(EX_BAD_PARCELABLE));
                continue;
            }
            assert_eq!(request(&tx), Ok(Request::CaptureState(handle)));
            tx.security_context = b"u:r:shell:s0\0";
            assert_eq!(request(&tx), Err(EX_SECURITY));
            tx.security_context = b"u:r:system_server:s0\0";
            tx.uid = 10001;
            assert_eq!(request(&tx), Err(EX_SECURITY));
            tx.uid = 1000;
            tx.pid = 0;
            assert_eq!(request(&tx), Err(EX_SECURITY));
            writer.i32(1);
            let mut tx = call(REGISTER_CAPTURE_STATE, &writer);
            tx.objects = &offsets;
            assert_eq!(request(&tx), Err(EX_BAD_PARCELABLE));
            writer.handle(&mut offsets, 4);
            let mut tx = call(REGISTER_CAPTURE_STATE, &writer);
            tx.objects = &offsets;
            assert_eq!(request(&tx), Err(EX_BAD_PARCELABLE));
        }
    }

    #[test]
    fn registration_requires_real_handle_and_authenticated_principal() {
        let mut writer = Writer::default();
        writer.interface(DESCRIPTOR);
        let offsets = [writer.bytes.len() as u64];
        writer.i32(0x73682a85).i32(0).i32(3).i32(0).i64(0).i32(12);
        let mut tx = call(REGISTER, &writer);
        assert_eq!(request(&tx), Err(EX_BAD_PARCELABLE));
        tx.objects = &offsets;
        assert_eq!(request(&tx), Ok(Request::Register(3)));
        tx.uid = 2000;
        assert_eq!(request(&tx), Err(EX_SECURITY));
        tx.security_context = b"u:r:shell:s0\0";
        assert_eq!(request(&tx), Err(EX_SECURITY));
        tx.uid = 1000;
        assert_eq!(request(&tx), Err(EX_SECURITY));
    }

    #[test]
    fn policy_rejects_wrong_interface_trailing_fields_and_non_boolean_flags() {
        let mut writer = Writer::default();
        writer.interface("android.media.IAudioFlingerService");
        assert_eq!(request(&call(STRATEGY_LIST, &writer)), Err(EX_SECURITY));
        let mut writer = Writer::default();
        writer.interface(DESCRIPTOR);
        assert_eq!(
            request(&call(STRATEGY_LIST, &writer)),
            Ok(Request::Strategies)
        );
        assert_eq!(request(&call(2, &writer)), Err(EX_UNSUPPORTED_OPERATION));
        writer.i32(2);
        assert_eq!(
            request(&call(STRATEGY_LIST, &writer)),
            Err(EX_BAD_PARCELABLE)
        );
        assert_eq!(
            request(&call(PORT_CALLBACKS, &writer)),
            Err(EX_BAD_PARCELABLE)
        );
        let mut writer = Writer::default();
        writer.interface(DESCRIPTOR).i32(1);
        assert_eq!(
            request(&call(PORT_CALLBACKS, &writer)),
            Ok(Request::Ports(true))
        );
        assert_eq!(
            request(&call(VOLUME_CALLBACKS, &writer)),
            Ok(Request::Volumes(true))
        );
    }
}
