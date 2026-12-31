//! Android 15 r1 IAudioPolicyService control plane, scoped to one Binder domain.
//! No hardware, stream or capture authority. See frameworks/av/services/audiopolicy.

use crate::core::constants::android::binder::INTERFACE;
use crate::core::constants::android::parcel::{
    EX_BAD_PARCELABLE, EX_ILLEGAL_ARGUMENT, EX_ILLEGAL_STATE, EX_SECURITY, EX_UNSUPPORTED_OPERATION,
};

mod dose;
mod identity;
mod parameters;
#[cfg(feature = "keystore")]
mod player;
mod strategies;

mod attributes;
mod events;
mod protocol;
use protocol::{app, system_server};
mod volume;

use attributes::{playback_stream, query, write_strategies, write_volume_groups};
#[cfg(test)]
use events::{notice, remove_clients_by_handle};
#[cfg(test)]
use protocol::request;
use volume::{init_volume, set_index, stream_db, stream_group};

use super::binder::{
    Domain, FixturePrincipal, Parcel, STATUS_CODE,
    host_service::{Call, HeldHandle, HostClient, HostService, Service, Stability, push_binder},
    refusal::note,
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

const INIT_STREAM_VOLUME: u32 = 18;
const SET_ATTRIBUTE_INDEX: u32 = 21;
const MAX_VOLUME: u32 = 23;
const MIN_VOLUME: u32 = 24;
const DEVICES: u32 = 26;

struct Client {
    handle: u32,
    ports: bool,
    volumes: bool,
    sessions: identity::Sessions,
}

type Clients = BTreeMap<(u64, u32, u32), Client>;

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

#[derive(Debug, PartialEq)]
enum Notice {
    SystemReady,
    Absolute(Output, bool, i32),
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
        crate::core::constants::android::binder::FLAT_BINDER_FLAG_TXN_SECURITY_CTX as i32,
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
        client.call_by_name(parameters::NAME, parameters::DESCRIPTOR, INTERFACE)?
    {
        let mut descriptor = Reader::new(&info);
        if descriptor.string()? != parameters::DESCRIPTOR || !descriptor.is_empty() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        note(format_args!("audio: flinger visible"));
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
