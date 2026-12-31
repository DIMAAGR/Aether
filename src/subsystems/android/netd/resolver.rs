//! Android 15 r1 packages/modules/DnsResolver/{DnsResolverService.cpp,
//! binder/android/net/IDnsResolver.aidl}. Apache-2.0.
//! Binder availability has no bearing on reachability or DNS configuration.
use super::{
    Call, EX_BAD_PARCELABLE, EX_SECURITY, EX_UNSUPPORTED_OPERATION, HostClient, HostService,
    Parcel, Reader, Stability, Writer, io, refusal,
};
use crate::core::constants::android::binder::PING;
use crate::core::constants::android::identity::{SYSTEM_SERVER_CONTEXT, SYSTEM_UID};
use crate::core::constants::android::service_log;

const NAME: &str = "dnsresolver";
const DESCRIPTOR: &str = "android.net.IDnsResolver";
const NODE: u64 = 2;
const IS_ALIVE: u32 = 1;
use crate::core::constants::android::binder::INTERFACE as INTERFACE_TRANSACTION;

// Created exclusively after ServiceManager accepts the node. Its lifetime
// ends with the owning endpoint, independent of the INetd listener set.
pub(super) struct Resolver {
    node: u64,
}

impl Resolver {
    pub(super) fn publish(service: &HostService) -> io::Result<Self> {
        use crate::core::constants::android::binder::FLAT_BINDER_FLAG_TXN_SECURITY_CTX;
        service.add_service(NAME, NODE, Stability::System, FLAT_BINDER_FLAG_TXN_SECURITY_CTX as i32)?;
        Ok(Self { node: NODE })
    }

    // HostService forwards the last strong release for each exported
    // object separately. Losing the resolver never drops INetd listeners.
    pub(super) fn released(current: &mut Option<Self>, node: u64) {
        if current.as_ref().is_some_and(|r| r.node == node) {
            *current = None;
        }
    }

    fn dispatch(&self, call: &Call<'_>, reply: &mut Writer) -> Result<(), i32> {
        match call.code {
            PING => return Ok(()),
            INTERFACE_TRANSACTION => {
                reply.string(DESCRIPTOR);
                return Ok(());
            }
            _ => {}
        }
        // DnsResolverService::checkAnyPermission admits AID_SYSTEM. In
        // this profile only the authenticated system_server may use it.
        if call.uid != SYSTEM_UID || call.security_context != SYSTEM_SERVER_CONTEXT {
            return Err(EX_SECURITY);
        }
        let mut data = Reader::with_objects(call.parcel, call.objects);
        data.interface(DESCRIPTOR).map_err(|_| EX_SECURITY)?;
        if call.code != IS_ALIVE {
            return Err(EX_UNSUPPORTED_OPERATION);
        }
        if !call.objects.is_empty() || !data.is_empty() {
            return Err(EX_BAD_PARCELABLE);
        }
        // AIDL defines isAlive as "the service is responding". Dispatch
        // on the registered node itself is the liveness check.
        reply.i32(0).i32(1);
        Ok(())
    }
}

pub(super) fn answer(resolver: Option<&Resolver>, call: &Call<'_>) -> Parcel {
    let mut reply = Writer::default();
    let result = resolver
        .filter(|r| call.node == r.node)
        .ok_or(EX_SECURITY)
        .and_then(|service| service.dispatch(call, &mut reply));
    if let Err(code) = result {
        refusal::reject(
            &mut reply,
            DESCRIPTOR,
            code,
            format_args!(
                "dnsresolver: rejected transaction {} exception={code}",
                call.code
            ),
        );
    }
    Parcel::new(reply.bytes, Vec::new())
}

pub(super) fn observe(client: &HostClient) -> io::Result<()> {
    let Some(bytes) = client.call_by_name(NAME, DESCRIPTOR, INTERFACE_TRANSACTION)? else {
        refusal::note_static(service_log::DNS_ABSENT);
        return Ok(());
    };
    let mut descriptor = Reader::new(&bytes);
    if descriptor.string()? != DESCRIPTOR || !descriptor.is_empty() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let bytes = client
        .call_by_name(NAME, DESCRIPTOR, IS_ALIVE)?
        .ok_or(io::ErrorKind::NotConnected)?;
    let mut reply = Reader::new(&bytes);
    if reply.i32()? != 0 || reply.i32()? != 1 || !reply.is_empty() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    refusal::note_static(service_log::DNS_ALIVE);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::binder::host_service::NODE as PRIMARY;

    fn request(writer: &Writer) -> Call<'_> {
        Call {
            node: NODE,
            pid: 9,
            uid: 1000,
            security_context: b"u:r:system_server:s0\0",
            code: IS_ALIVE,
            parcel: &writer.bytes,
            objects: &[],
        }
    }
    fn status(service: Option<&Resolver>, call: &Call<'_>) -> i32 {
        Reader::new(&answer(service, call).bytes).i32().unwrap()
    }
    #[test]
    fn resolver_has_a_separate_publication_and_last_release() {
        let mut writer = Writer::default();
        writer.interface(DESCRIPTOR);
        let mut call = request(&writer);
        let mut service = None;
        assert_eq!(status(service.as_ref(), &call), EX_SECURITY);
        service = Some(Resolver { node: NODE });
        Resolver::released(&mut service, PRIMARY);
        assert_eq!(
            answer(service.as_ref(), &call).bytes,
            [0, 0, 0, 0, 1, 0, 0, 0]
        );
        call.node = PRIMARY;
        assert_eq!(status(service.as_ref(), &call), EX_SECURITY);
        call.node = NODE;
        Resolver::released(&mut service, NODE);
        assert_eq!(status(service.as_ref(), &call), EX_SECURITY);
    }
    #[test]
    fn resolver_checks_caller_token_and_exact_arguments() {
        let service = Resolver { node: NODE };
        let mut writer = Writer::default();
        writer.interface(DESCRIPTOR);
        let mut call = request(&writer);
        let check = |c: &Call<'_>| status(Some(&service), c);
        call.uid = 2000;
        assert_eq!(check(&call), EX_SECURITY);
        call.uid = 1000;
        call.security_context = b"u:r:hal_health_default:s0\0";
        assert_eq!(check(&call), EX_SECURITY);
        let mut wrong = Writer::default();
        wrong.interface(super::super::DESCRIPTOR);
        assert_eq!(check(&request(&wrong)), EX_SECURITY);
        let mut call = request(&writer);
        call.objects = &[0];
        assert_eq!(check(&call), EX_BAD_PARCELABLE);
        call.objects = &[];
        for method in 2..=14 {
            call.code = method;
            assert_eq!(check(&call), EX_UNSUPPORTED_OPERATION);
        }
        writer.i32(8);
        assert_eq!(check(&request(&writer)), EX_BAD_PARCELABLE);
    }
}
