//! Death notifications and node releases have different scopes of ownership.
use crate::core::constants::android::identity::{SYSTEM_SERVER_CONTEXT, SYSTEM_UID};
use crate::core::constants::android::binder::{INTERFACE, PING};
use super::*;

// Clients are ordered by node before uid and pid. AudioManager is held
// only for the parameter service, regardless of other registered nodes.
fn has_parameter_clients(clients: &Clients) -> bool {
    let node = parameters::NODE;
    clients
        .range((node, 0, 0)..=(node, u32::MAX, u32::MAX))
        .next()
        .is_some()
}

pub(super) fn remove_clients_by_handle(clients: &mut Clients, cookie: u64) -> bool {
    let before = clients.len();
    clients.retain(|_, client| u64::from(client.handle) != cookie);
    clients.len() != before
}

pub(super) fn notice(call: &Call<'_>) -> Result<Notice, i32> {
    if call.pid != 0 || call.uid != SYSTEM_UID || call.security_context != SYSTEM_SERVER_CONTEXT {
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
                    if !self.flinger || !has_parameter_clients(&self.clients) {
                        return Err(EX_ILLEGAL_STATE);
                    }
                    // No playback, record or mmap threads in this domain.
                    // Resolve the Java manager through the original Service
                    // Manager only on its authenticated systemReady notice.
                    if self.audio_manager.is_none() {
                        let held = self.service.lookup("audio").map_err(|e| {
                            note(format_args!("audio: AudioManager lookup failed: {e}"));
                            EX_ILLEGAL_STATE
                        })?;
                        self.audio_manager = Some(held);
                        note(format_args!("audio: AudioManager held"));
                    }
                }
                Notice::Absolute(device, enabled, group) => {
                    note(format_args!(
                        "audio: absolute kind={} enabled={enabled} group={group}",
                        device.0
                    ));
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
            note(format_args!(
                "audio: rejected node={} code={} exception={code}",
                call.node, call.code
            ));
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
                    note(format_args!(
                        "audio: rejected identity code={} status={status}",
                        call.code
                    ));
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
                    note(format_args!(
                        "audio: rejected node={} code={} exception={code}",
                        call.node, call.code
                    ));
                    reply.i32(code).string(descriptor).i32(0);
                }
            }
        } else if call.node == parameters::NODE && call.code == parameters::SET_MEMORY {
            match parameters::configure_memory(call, &mut self.memory) {
                Ok(()) => {
                    reply.i32(0);
                }
                Err(status) => {
                    note(format_args!(
                        "audio: rejected code={} status={status}",
                        call.code
                    ));
                    self.status_error = true;
                    return Parcel::new(status.to_le_bytes().to_vec(), Vec::new());
                }
            }
        } else if self.reply_flags(call.node, call.code) == STATUS_CODE {
            reply.i32(parameters::without_hal(call, &mut self.screen_state));
        } else {
            match call.code {
                PING => {}
                INTERFACE => {
                    reply.string(descriptor);
                }
                _ => match self.transact(call) {
                    Ok(result) => reply = result,
                    Err(code) => {
                        note(format_args!(
                            "audio: rejected node={} code={} exception={code}",
                            call.node, call.code
                        ));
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
            note(format_args!(
                "audio: capture listener released handle={cookie}"
            ));
            return;
        }
        if self.dose.owner.is_some_and(|(_, h)| u64::from(h) == cookie) {
            self.dose.died(cookie as u32);
            self.failed |= self.service.forget(cookie as u32, cookie, true).is_err();
            note(format_args!("audio: dose released handle={cookie}"));
            return;
        }
        if remove_clients_by_handle(&mut self.clients, cookie) {
            if self.audio_manager.is_some() && !has_parameter_clients(&self.clients) {
                self.audio_manager = None;
                note(format_args!("audio: AudioManager released"));
            }
            self.failed |= self.service.forget(cookie as u32, cookie, true).is_err();
            note(format_args!(
                "audio: released handle={cookie} remaining={}",
                self.clients.len()
            ));
        }
    }
}
