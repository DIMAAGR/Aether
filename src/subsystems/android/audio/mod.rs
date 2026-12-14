//! Android 15 r1 IAudioPolicyService control plane, scoped to one Binder domain.
//! No hardware, stream or capture authority. See frameworks/av/services/audiopolicy.
mod parameters;
mod strategies;

use super::binder::{
    Domain, FixturePrincipal, Parcel, STATUS_CODE,
    host_service::{Call, HostClient, HostService, Service, Stability},
    wire::{Reader, Writer},
};
use std::{collections::BTreeMap, io, os::unix::net::UnixStream};
use strategies::STRATEGIES;

const NAME: &str = "media.audio_policy";
const DESCRIPTOR: &str = "android.media.IAudioPolicyService";
const REGISTER: u32 = 51;
const PORT_CALLBACKS: u32 = 52;
const VOLUME_CALLBACKS: u32 = 53;
const STRATEGY_LIST: u32 = 80;
const EX_SECURITY: i32 = -1;
const EX_BAD_PARCELABLE: i32 = -2;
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

fn write_strategies(out: &mut Writer) {
    out.i32(STRATEGIES.len() as i32);
    for strategy in STRATEGIES {
        out.parcelable(|item| {
            item.i32(strategy.id)
                .string(strategy.name)
                .i32(strategy.attributes.len() as i32);
            for a in strategy.attributes {
                item.parcelable(|ex| {
                    ex.parcelable(|attr| {
                        // AudioAttributes used for playback have AudioSource::SYS_RESERVED_INVALID.
                        attr.i32(a.content).i32(a.usage).i32(-1).i32(a.flags);
                        attr.i32(i32::from(!a.tag.is_empty()));
                        if !a.tag.is_empty() {
                            attr.string(a.tag);
                        }
                    });
                    ex.i32(a.stream).i32(a.group);
                });
            }
        });
    }
}

#[derive(Debug, PartialEq)]
enum Request {
    Register(u32),
    Ports(bool),
    Volumes(bool),
    Strategies,
    CommunicationOutputs,
    Index { group: i32, maximum: bool },
}

// Exact attributes produced by the configured AudioProductStrategy Java objects.
// No general strategy fallback for unrelated or future capture requests.
const MAX_VOLUME: u32 = 23;
const MIN_VOLUME: u32 = 24;
const DEVICES: u32 = 26;
fn query(reader: &mut Reader<'_>, code: u32) -> Result<Request, i32> {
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
    let attr = STRATEGIES
        .iter()
        .flat_map(|s| s.attributes)
        .find(|a| (a.content, a.usage, a.flags, a.tag) == (content, usage, flags, tag.as_str()))
        .ok_or(EX_UNSUPPORTED_OPERATION)?;
    if code == DEVICES {
        if reader.i32().map_err(|_| EX_BAD_PARCELABLE)? != 0 || attr.stream != 0 {
            return Err(EX_UNSUPPORTED_OPERATION);
        }
        return Ok(Request::CommunicationOutputs);
    }
    Ok(Request::Index {
        group: attr.group,
        maximum: code == MAX_VOLUME,
    })
}

fn system_server(call: &Call<'_>) -> bool {
    call.pid != 0 && call.uid == 1000 && call.security_context == b"u:r:system_server:s0\0"
}

fn request(call: &Call<'_>) -> Result<Request, i32> {
    let system = system_server(call);
    let shell = call.uid == 2000 && call.security_context == b"u:r:shell:s0\0";
    if call.pid == 0 || !(system || shell && call.code == STRATEGY_LIST) {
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
    if flinger && (!system || call.code != parameters::REGISTER) {
        return Err(EX_UNSUPPORTED_OPERATION);
    }
    let code = if flinger { REGISTER } else { call.code };
    if call.objects.len() != usize::from(code == REGISTER) {
        return Err(EX_BAD_PARCELABLE);
    }
    let result = match code {
        REGISTER => {
            let handle = reader.handle().map_err(|_| EX_BAD_PARCELABLE)?;
            if handle == 0 {
                return Err(EX_BAD_PARCELABLE);
            }
            Request::Register(handle)
        }
        PORT_CALLBACKS | VOLUME_CALLBACKS => {
            let enabled = match reader.i32() {
                Ok(0) => false,
                Ok(1) => true,
                _ => return Err(EX_BAD_PARCELABLE),
            };
            if call.code == PORT_CALLBACKS {
                Request::Ports(enabled)
            } else {
                Request::Volumes(enabled)
            }
        }
        STRATEGY_LIST => Request::Strategies,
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
}

struct Policy<'a> {
    service: &'a HostService,
    clients: BTreeMap<(u64, u32, u32), Client>,
    flinger: bool,
    failed: bool,
}

impl Policy<'_> {
    fn transact(&mut self, call: &Call<'_>) -> Result<Writer, i32> {
        let key = (call.node, call.uid, call.pid);
        let mut out = Writer::default();
        out.i32(0);
        match request(call)? {
            Request::Register(handle) => {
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
            Request::CommunicationOutputs => {
                // This host endpoint is constituted without any device grants.
                // No preferred client, policy mix or default can name an output.
                // Engine::getDevicesForProductStrategy then returns an empty vector.
                out.i32(0);
                eprintln!("audio: voice route has no admitted output");
            }
            Request::Index { group, maximum } => {
                let (_, low, high) = strategies::INITIAL_RANGES
                    .iter()
                    .find(|v| v.0 == group)
                    .ok_or(EX_ILLEGAL_STATE)?;
                let value = if maximum { *high } else { *low };
                out.i32(value);
                eprintln!("audio: group={group} maximum={maximum} index={value}");
            }
            Request::Strategies => {
                write_strategies(&mut out);
                eprintln!("audio: strategies={} uid={}", STRATEGIES.len(), call.uid);
            }
        }
        Ok(out)
    }
}

impl Service for Policy<'_> {
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        let mut reply = Writer::default();
        let descriptor = if call.node == parameters::NODE {
            parameters::DESCRIPTOR
        } else {
            DESCRIPTOR
        };
        if call.node == parameters::NODE && !self.flinger {
            reply.i32(EX_ILLEGAL_STATE).string(descriptor).i32(0);
        } else if self.reply_flags(call.node, call.code) == STATUS_CODE {
            reply.i32(parameters::without_hal(call));
        } else {
            match call.code {
                0x5f50_4e47 => {}
                0x5f4e_5446 => {
                    reply.string(descriptor);
                }
                _ => match self.transact(call) {
                    Ok(result) => reply = result,
                    Err(code) => {
                        eprintln!("audio: rejected code={} exception={code}", call.code);
                        reply.i32(code).string(descriptor).i32(0);
                    }
                },
            }
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    fn reply_flags(&self, node: u64, code: u32) -> u32 {
        if self.flinger && node == parameters::NODE && code == parameters::SET_PARAMETERS {
            STATUS_CODE
        } else {
            0
        }
    }

    fn released(&mut self, node: u64) {
        if node == parameters::NODE {
            self.flinger = false;
        }
    }

    fn active(&self) -> bool {
        !self.failed
    }

    fn died(&mut self, cookie: u64) {
        let before = self.clients.len();
        self.clients
            .retain(|_, client| u64::from(client.handle) != cookie);
        if self.clients.len() != before {
            self.failed = self.service.forget(cookie as u32, cookie, true).is_err();
            eprintln!(
                "audio: released handle={cookie} remaining={}",
                self.clients.len()
            );
        }
    }
}

#[doc(hidden)]
pub fn serve(channel: UnixStream, parameters: bool) -> io::Result<()> {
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
        service: &service,
        clients: BTreeMap::new(),
        failed: false,
    };
    println!("audio: registered");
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
            Err(EX_UNSUPPORTED_OPERATION)
        );
        assert_eq!(
            request(&call(MAX_VOLUME, &attributes(-1, 9876))),
            Err(EX_UNSUPPORTED_OPERATION)
        );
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
