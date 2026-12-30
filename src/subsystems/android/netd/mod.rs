//! Android 15 r1 INetd control plane. EventReporter owns listeners until
//! Binder death. This session has no IP interface grants or route authority.
//! Based on system/netd/server/{NetdNativeService,EventReporter}.cpp.
//! Copyright (C) The Android Open Source Project, Apache License 2.0.

use crate::core::constants::android::binder::{INTERFACE, PING};
use crate::core::constants::android::identity::{SYSTEM_SERVER_CONTEXT, SYSTEM_UID};
use crate::core::constants::android::parcel::{
    EX_BAD_PARCELABLE, EX_ILLEGAL_STATE, EX_SECURITY, EX_SERVICE_SPECIFIC, EX_UNSUPPORTED_OPERATION,
};
use crate::core::constants::android::service_log;

mod apps;
#[cfg(feature = "keystore")]
pub(crate) mod certificates;
pub(crate) mod control;
mod permissions;
mod resolver;

#[cfg(test)]
pub(crate) use apps::local as local_network;
#[cfg(feature = "keystore")]
pub(crate) use apps::serve as serve_app;
pub(crate) use apps::{Network, Wanted};

use super::binder::{
    Domain, FixturePrincipal, Parcel,
    host_service::{Call, HostClient, HostService, Service, Stability},
    refusal,
    wire::{Reader, Writer},
};
use crate::subsystems::guest_abi::network::ip_available;
use std::{collections::BTreeSet, io, os::unix::net::UnixStream};

const NAME: &str = "netd";
const DESCRIPTOR: &str = "android.net.INetd";
const TETHER_GET_STATS: u32 = 14;
const BANDWIDTH_SET_GLOBAL_ALERT: u32 = 49;
const FIREWALL_SET_TYPE: u32 = 76;
const REGISTER_UNSOLICITED_EVENT_LISTENER: u32 = 90;

#[doc(hidden)]
pub fn serve(channel: UnixStream, dns: bool) -> io::Result<()> {
    let domain = Domain::remote(channel, FixturePrincipal::Netd)?;
    let service = HostService::register_with_security_context(domain, NAME, Stability::System)?;
    service
        .domain()
        .network_control(control::Request::Activate)?;
    // Publish only after INetd owns this domain. A failure on the second
    // registration never changes the authority or the primary Binder node.
    let resolver = if dns {
        match resolver::Resolver::publish(&service) {
            Ok(node) => Some(node),
            Err(e) => {
                refusal::note(format_args!("dnsresolver: registration failed: {e}"));
                None
            }
        }
    } else {
        None
    };
    println!("netd: registered");
    let mut reporter = Reporter {
        service: &service,
        resolver,
        listeners: BTreeSet::new(),
        permissions: permissions::Permissions::default(),
        failed: false,
    };
    service.run(&mut reporter)?;
    if reporter.failed {
        return Err(io::Error::other("netd listener release failed"));
    }
    Ok(())
}

#[doc(hidden)]
pub fn visible(channel: UnixStream, principal: FixturePrincipal) -> io::Result<bool> {
    // The differential observer checks both boundaries on the same
    // authenticated endpoint. A private grant must never survive the service.
    let domain = Domain::remote(channel, principal)?;
    let generation = domain.network_control(control::Request::Open);
    let client = HostClient::new(domain);
    resolver::observe(&client)?;
    let Some(reply) = client.call_by_name(NAME, DESCRIPTOR, INTERFACE)? else {
        let expected = match principal {
            FixturePrincipal::Shell => io::ErrorKind::PermissionDenied,
            FixturePrincipal::SystemServer => io::ErrorKind::NotConnected,
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        };
        if !generation.is_err_and(|e| e.kind() == expected) {
            return Err(io::Error::other("unexpected private netd admission"));
        }
        refusal::note(format_args!("netd control: {expected:?}"));
        return Ok(false);
    };
    if !matches!(principal, FixturePrincipal::SystemServer) || generation? == 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    refusal::note_static(service_log::NETD_ACTIVE);
    let mut reader = Reader::new(&reply);
    if reader.string()? != DESCRIPTOR || !reader.is_empty() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(true)
}

struct Reporter<'a> {
    service: &'a HostService,
    resolver: Option<resolver::Resolver>,
    listeners: BTreeSet<u32>,
    permissions: permissions::Permissions,
    failed: bool,
}

// The only admitted NETWORK_STACK caller here is the original SystemServer.
// Never infer the permission from the numeric UID of another host service.
fn authorize(call: &Call<'_>) -> Result<(), i32> {
    if call.uid != SYSTEM_UID || call.security_context != SYSTEM_SERVER_CONTEXT {
        return Err(EX_SECURITY);
    }
    Ok(())
}

// INetd.tetherGetStats returns a non-null array, one row per upstream
// since netd startup. This profile has never admitted an IP interface.
// Do not substitute host counters or manufacture a row with zero bytes.
fn tether_stats(call: &Call<'_>) -> Result<Vec<u8>, i32> {
    authorize(call)?;
    if call.pid == 0 || call.code != TETHER_GET_STATS || ip_available() {
        return Err(EX_UNSUPPORTED_OPERATION);
    }
    let mut reader = Reader::new(call.parcel);
    reader.interface(DESCRIPTOR).map_err(|_| EX_SECURITY)?;
    if !reader.is_empty() || !call.objects.is_empty() {
        return Err(EX_BAD_PARCELABLE);
    }
    let mut reply = Writer::default();
    reply.i32(0).i32(0); // no exception, typed array length
    Ok(reply.bytes)
}

// BandwidthController::setGlobalAlert rejects zero before touching quota
// state. Without an IP family the environment has no global byte source.
// Never arm a counter based on Unix traffic or the host's interfaces.
fn global_alert(call: &Call<'_>) -> Result<(i32, &'static str), i32> {
    authorize(call)?;
    let mut reader = Reader::new(call.parcel);
    reader.interface(DESCRIPTOR).map_err(|_| EX_SECURITY)?;
    let bytes = reader.i64().map_err(|_| EX_BAD_PARCELABLE)?;
    if !reader.is_empty() || !call.objects.is_empty() {
        return Err(EX_BAD_PARCELABLE);
    }
    if bytes == 0 {
        return Ok((34, "Numerical result out of range")); // Linux ERANGE
    }
    if ip_available() {
        // A future IP grant requires actual threshold delivery.
        return Err(EX_UNSUPPORTED_OPERATION);
    }
    Ok((95, "Operation not supported")) // Linux EOPNOTSUPP
}

fn listener(call: &Call<'_>) -> Result<u32, i32> {
    authorize(call)?;
    if call.code != REGISTER_UNSOLICITED_EVENT_LISTENER {
        return Err(EX_UNSUPPORTED_OPERATION);
    }
    let mut reader = Reader::with_objects(call.parcel, call.objects);
    reader.interface(DESCRIPTOR).map_err(|_| EX_SECURITY)?;
    let handle = reader.handle().map_err(|_| EX_BAD_PARCELABLE)?;
    if !reader.is_empty() || call.objects.len() != 1 || handle == 0 {
        return Err(EX_BAD_PARCELABLE);
    }
    Ok(handle)
}

// r1 FirewallController starts in DENYLIST mode with no interface
// rules. Reasserting that mode takes the unchanged-state branch. Reject
// any transition, and stop relying on this invariant if IP is admitted.
fn confirm_initial_firewall(call: &Call<'_>) -> Result<(), i32> {
    authorize(call)?;
    let mut r = Reader::new(call.parcel);
    r.interface(DESCRIPTOR).map_err(|_| EX_SECURITY)?;
    let mode = r.i32().map_err(|_| EX_BAD_PARCELABLE)?;
    if !r.is_empty() || !call.objects.is_empty() || !matches!(mode, 0 | 1) {
        return Err(EX_BAD_PARCELABLE);
    }
    if mode != 1 || ip_available() {
        return Err(EX_UNSUPPORTED_OPERATION);
    }
    refusal::note_static(service_log::NETD_DENYLIST_UNCHANGED);
    Ok(())
}

impl Reporter<'_> {
    fn update(&mut self, call: &Call<'_>) -> Result<(), i32> {
        if call.code == FIREWALL_SET_TYPE {
            return confirm_initial_firewall(call);
        }
        if matches!(call.code, permissions::SET | permissions::CLEAR) {
            return self.permissions.update(call);
        }
        let handle = listener(call)?;
        if !self.listeners.contains(&handle) {
            self.service
                .watch(handle, u64::from(handle))
                .map_err(|_| EX_ILLEGAL_STATE)?;
            self.listeners.insert(handle);
            refusal::note(format_args!("netd: watching listener {handle}"));
        }
        Ok(())
    }
}

fn reject(reply: &mut Writer, code: u32, exception: i32) {
    refusal::reject(
        reply,
        "INetd",
        exception,
        format_args!("netd: rejected code={code} exception={exception}"),
    );
}

impl Service for Reporter<'_> {
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        if call.node != super::binder::host_service::NODE {
            return resolver::answer(self.resolver.as_ref(), call);
        }
        let mut reply = Writer::default();
        match call.code {
            PING => {}
            INTERFACE => {
                reply.string(DESCRIPTOR);
            }
            TETHER_GET_STATS => match tether_stats(call) {
                Ok(bytes) => return Parcel::new(bytes, Vec::new()),
                Err(exception) => reject(&mut reply, call.code, exception),
            },
            BANDWIDTH_SET_GLOBAL_ALERT => match global_alert(call) {
                Ok((errno, message)) => {
                    // BinderUtil::statusFromErrcode writes a positive Linux
                    // errno after the empty remote stack trace header.
                    reply
                        .i32(EX_SERVICE_SPECIFIC)
                        .string(message)
                        .i32(0)
                        .i32(errno);
                    refusal::note(format_args!("netd: global alert unavailable errno={errno}"));
                }
                Err(exception) => reject(&mut reply, call.code, exception),
            },
            _ => match self.update(call) {
                Ok(()) => {
                    reply.i32(0);
                }
                Err(exception) => reject(&mut reply, call.code, exception),
            },
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    fn released(&mut self, node: u64) {
        resolver::Resolver::released(&mut self.resolver, node);
    }

    fn active(&self) -> bool {
        !self.failed
    }

    fn died(&mut self, cookie: u64) {
        if let Ok(handle) = u32::try_from(cookie)
            && self.listeners.remove(&handle)
        {
            self.failed = self.service.forget(handle, cookie, true).is_err();
            refusal::note(format_args!(
                "netd: listener {handle} died, remaining {}",
                self.listeners.len()
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firewall_only_confirms_existing_policy_for_system_server() {
        let check = |mode, uid, extra| {
            let mut w = Writer::default();
            w.interface(DESCRIPTOR).i32(mode);
            if extra {
                w.i32(1);
            }
            confirm_initial_firewall(&Call {
                node: 1,
                pid: 4,
                uid,
                security_context: b"u:r:system_server:s0\0",
                code: 76,
                parcel: &w.bytes,
                objects: &[],
            })
        };
        assert_eq!(check(1, 1000, false), Ok(()));
        assert_eq!(check(0, 1000, false), Err(EX_UNSUPPORTED_OPERATION));
        assert_eq!(check(1, 2000, false), Err(EX_SECURITY));
        assert_eq!(check(2, 1000, false), Err(EX_BAD_PARCELABLE));
        assert_eq!(check(1, 1000, true), Err(EX_BAD_PARCELABLE));
    }

    #[test]
    fn upstream_inventory_is_empty_only_for_an_authenticated_synchronous_query() {
        let mut writer = Writer::default();
        writer.interface(DESCRIPTOR);
        let mut call = Call {
            node: super::super::binder::host_service::NODE,
            pid: 7,
            uid: 1000,
            security_context: b"u:r:system_server:s0\0",
            code: TETHER_GET_STATS,
            parcel: &writer.bytes,
            objects: &[],
        };
        assert_eq!(tether_stats(&call).unwrap(), [0; 8]);
        call.uid = 2000;
        assert_eq!(tether_stats(&call), Err(EX_SECURITY));
        call.uid = 1000;
        call.security_context = b"u:r:netd:s0\0";
        assert_eq!(tether_stats(&call), Err(EX_SECURITY));
        call.security_context = b"u:r:system_server:s0\0";
        call.pid = 0;
        assert_eq!(tether_stats(&call), Err(EX_UNSUPPORTED_OPERATION));
        call.pid = 7;
        call.objects = &[0];
        assert_eq!(tether_stats(&call), Err(EX_BAD_PARCELABLE));
        call.objects = &[];
        let mut wrong = Writer::default();
        wrong.interface("android.net.IOther");
        call.parcel = &wrong.bytes;
        assert_eq!(tether_stats(&call), Err(EX_SECURITY));
        let mut tail = writer.bytes.clone();
        tail.extend_from_slice(&0i32.to_le_bytes());
        call.parcel = &tail;
        assert_eq!(tether_stats(&call), Err(EX_BAD_PARCELABLE));
    }

    #[test]
    fn global_alert_requires_authority_and_reports_unavailable_ip_accounting() {
        let mut writer = Writer::default();
        writer.interface(DESCRIPTOR).i64(1_i64 << 40);
        let mut call = Call {
            node: 1,
            pid: 7,
            uid: 1000,
            security_context: b"u:r:system_server:s0\0",
            code: BANDWIDTH_SET_GLOBAL_ALERT,
            parcel: &writer.bytes,
            objects: &[],
        };
        assert_eq!(global_alert(&call).unwrap().0, 95);
        call.uid = 2000;
        assert_eq!(global_alert(&call), Err(EX_SECURITY));
        call.uid = 1000;
        call.security_context = b"u:r:netd:s0\0";
        assert_eq!(global_alert(&call), Err(EX_SECURITY));
        call.security_context = b"u:r:system_server:s0\0";
        call.objects = &[0];
        assert_eq!(global_alert(&call), Err(EX_BAD_PARCELABLE));
        call.objects = &[];
        call.parcel = &writer.bytes[..writer.bytes.len() - 1];
        assert_eq!(global_alert(&call), Err(EX_BAD_PARCELABLE));
        let mut zero = Writer::default();
        zero.interface(DESCRIPTOR).i64(0);
        call.parcel = &zero.bytes;
        assert_eq!(global_alert(&call).unwrap().0, 34);
        let mut extra = Writer::default();
        extra.interface(DESCRIPTOR).i64(42).i32(0);
        call.parcel = &extra.bytes;
        assert_eq!(global_alert(&call), Err(EX_BAD_PARCELABLE));
        call.parcel = &[];
        assert_eq!(global_alert(&call), Err(EX_SECURITY));
    }

    #[test]
    fn listener_requires_authenticated_server_and_translated_handle() {
        let mut writer = Writer::default();
        writer.interface(DESCRIPTOR);
        let offset = writer.bytes.len() as u64;
        let objects = [offset];
        writer.i32(0x73682a85).i32(0).i32(9).i32(0).i64(0).i32(12);
        let mut call = Call {
            node: 1,
            pid: 7,
            uid: 1000,
            security_context: b"u:r:system_server:s0\0",
            code: REGISTER_UNSOLICITED_EVENT_LISTENER,
            parcel: &writer.bytes,
            objects: &objects,
        };
        assert_eq!(listener(&call), Ok(9));
        call.uid = 2000;
        assert_eq!(listener(&call), Err(EX_SECURITY));
        call.uid = 1000;
        call.security_context = b"u:r:hal_health_default:s0\0";
        assert_eq!(listener(&call), Err(EX_SECURITY));
        call.security_context = b"u:r:system_server:s0\0";
        call.objects = &[];
        assert_eq!(listener(&call), Err(EX_BAD_PARCELABLE));
        call.objects = &objects;
        call.parcel = &writer.bytes[..offset as usize];
        assert_eq!(listener(&call), Err(EX_BAD_PARCELABLE));
        call.parcel = &[];
        assert_eq!(listener(&call), Err(EX_SECURITY));
        call.code = 2;
        assert_eq!(listener(&call), Err(EX_UNSUPPORTED_OPERATION));
    }
}
