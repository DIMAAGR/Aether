//! A Binder service whose implementation is host code. It is one more
//! participant of the session domain: the original Service Manager decides the
//! registration and the broker attaches the authenticated caller to each call.

use crate::core::constants::android::binder::{INVALID_OPERATION, TYPE_BINDER};

pub(crate) mod artd;
#[cfg(feature = "keystore")]
pub(crate) mod launch;
use super::{
    Delivery, Domain, Parcel, STRONG, WEAK,
    parcel::{ACCEPT_FDS, FAILED_TRANSACTION, ONE_WAY},
    wire::{Reader, TYPE_HANDLE, Writer},
};
use std::{
    io::{self, ErrorKind},
    time::{Duration, Instant},
};

mod client;
mod contract;
mod registration;

pub(crate) use contract::{Call, HostEvent, Service, Stability, push_binder, push_stable_binder};

const SERVICE_MANAGER: u32 = 0;
const CHECK_SERVICE: u32 = 2;
const ADD_SERVICE: u32 = 3;
// Operations over a reference, as the broker numbers them.
use crate::core::constants::android::binder::RELEASE;
use crate::core::constants::android::binder::RETAIN;
const DUMP_PRIORITY_DEFAULT: i32 = 8;
// Primary service node. Additional names on this endpoint need distinct nodes.
pub(crate) const NODE: u64 = 1;
// The service has one thread, so it reuses one receive slot.
const SLOT: u32 = 0;
// Also receives a synchronous reply during Service::answer while SLOT
// still belongs to the outer call.
const HELD_SLOT: u32 = 1;

/// One participant of the session domain with a single thread.
pub(crate) struct HostClient {
    domain: Domain,
    tid: i64,
}

pub(crate) struct HostService(HostClient);

pub(crate) struct HeldHandle<'a>(&'a Domain, u32);

#[test]
fn void_calls_require_exact_success_without_objects() {
    let mut reply = Parcel::new(vec![0; 4], vec![]);
    HostService::void_status(&reply).unwrap();
    reply.offsets.push(0);
    assert!(HostService::void_status(&reply).is_err());
    for bytes in [vec![], vec![0; 3], vec![0; 5], vec![255; 4]] {
        assert!(HostService::void_status(&Parcel::new(bytes, vec![])).is_err());
    }
}

#[test]
fn reentrant_callbacks_get_status_before_the_original_reply() -> io::Result<()> {
    for dead in [false, true] {
        let (socket, peer) = std::os::unix::net::UnixStream::pair()?;
        let client = HostClient::new(Domain::remote(
            socket,
            super::FixturePrincipal::SystemServer,
        )?);
        let broker = std::thread::spawn(move || {
            super::context_transport::reentrant_peer(peer, HELD_SLOT, dead)
        });
        let result = client.transact_parcel(HELD_SLOT, 7, 31, &Parcel::new(Vec::new(), Vec::new()));
        if dead {
            assert_eq!(result.err().unwrap().kind(), ErrorKind::NotConnected);
        } else {
            let reply = result?;
            client.domain.free_buffer(HELD_SLOT)?;
            HostService::void_status(&reply)?;
        }
        broker.join().unwrap()?;
    }
    Ok(())
}

#[cfg(test)]
mod publication_tests {
    use super::*;
    use crate::android::binder::{FixturePrincipal, parcel::Endpoint};

    #[test]
    fn publication_refuses_existing_window_or_invalid_start_before_lookup() {
        use crate::android::activity::authority::{ActivityAuthority, captured_start};
        let (socket, peer) = std::os::unix::net::UnixStream::pair().unwrap();
        let domain = Domain::remote(
            socket,
            captured_start()
                .host_principal(crate::android::visual_fixture::VisualFixture::Counter.app())
                .unwrap(),
        )
        .unwrap();
        drop(peer);
        let publisher = HostService(HostClient::new(domain));
        let mut start = captured_start();
        let mut duplicate = ActivityAuthority::new(&publisher, captured_start());
        assert_eq!(
            duplicate.publish_window(Duration::ZERO).unwrap_err().kind(),
            ErrorKind::AlreadyExists
        );
        start.bind.services.retain(|(name, _)| name != "window");
        let screen = crate::android::display::DisplayConfiguration::new(1080, 2400, 420).unwrap();
        let mut clean = captured_start();
        clean.bind.services.retain(|(name, _)| name != "window");
        let app = crate::android::visual_fixture::VisualFixture::Counter.app();
        let other = crate::android::admission::AdmittedApp::all()
            .find(|v| *v != app)
            .unwrap();
        let mut plan = crate::display::private_display(screen).unwrap();
        let settings = clean.settings.take();
        assert_eq!(
            clean
                .prepare_windows(app, &mut plan, false)
                .unwrap_err()
                .kind(),
            ErrorKind::NotConnected
        );
        assert!(plan.windows.is_none());
        clean.settings = settings;
        assert!(clean.prepare_windows(other, &mut plan, false).is_err());
        assert!(plan.windows.is_none());
        let mut revoked = crate::display::private_display(screen).unwrap();
        revoked.revocation().revoke();
        assert_eq!(
            clean
                .prepare_windows(app, &mut revoked, false)
                .unwrap_err()
                .kind(),
            ErrorKind::NotConnected
        );
        clean.prepare_windows(app, &mut plan, false).unwrap();
        assert_eq!(
            clean
                .prepare_windows(app, &mut plan, false)
                .unwrap_err()
                .kind(),
            ErrorKind::AlreadyExists
        );
        let mut ready = ActivityAuthority::new(&publisher, clean);
        let _owner = ready.arm_finish(Duration::from_secs(15)).unwrap();
        assert!(ready.run_until_destroyed().is_err());
        fn sendable<T: Send + 'static>(_: T) {}
        sendable(plan);
        start.uid += 1;
        let mut invalid = ActivityAuthority::new(&publisher, start);
        assert_eq!(
            invalid.publish_window(Duration::ZERO).unwrap_err().kind(),
            ErrorKind::PermissionDenied
        );
    }

    #[test]
    fn the_manager_receives_the_compositor_node_through_the_publisher() {
        let owner = Endpoint::new(32, FixturePrincipal::SurfaceFlinger, None);
        let publisher = Endpoint::new(
            33,
            FixturePrincipal::HostedActivity(
                crate::android::visual_fixture::VisualFixture::Counter.app(),
            ),
            None,
        );
        let manager = Endpoint::new(34, FixturePrincipal::ServiceManager, None);
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.i32(0);
        push_binder(&mut w, &mut objects, 5);
        let mut reply = Parcel::new(w.bytes, objects);
        assert!(HostService::service_handle(&reply).is_err());
        reply
            .transfer(&owner, 32, &publisher, |_| Ok(true))
            .unwrap();
        let handle = HostService::service_handle(&reply).unwrap();
        publisher.change_reference(handle, RETAIN).unwrap();
        drop(reply);
        let (w, offsets) = HostService::remote_registration("window", handle);
        let mut call = Parcel::new(w.bytes, offsets);
        use crate::android::binder::offers::Offer;
        assert!(
            matches!(Offer::decode(&publisher, manager.principal, 3, &call),
            Some(Offer { owner: (32, FixturePrincipal::SurfaceFlinger), binder: 5, name }) if name == "window")
        );
        assert!(Offer::decode(&owner, manager.principal, 3, &call).is_none());
        let (wrong, offsets) = HostService::remote_registration("package", handle);
        assert!(
            Offer::decode(
                &publisher,
                manager.principal,
                3,
                &Parcel::new(wrong.bytes, offsets)
            )
            .is_none()
        );
        assert!(
            call.transfer(&publisher, 33, &manager, |_| Ok(false))
                .is_err()
        );
        call.transfer(&publisher, 33, &manager, |_| Ok(true))
            .unwrap();
        call.transfer(&manager, 34, &owner, |_| Ok(true)).unwrap();
        let mut read = Reader::with_objects(&call.bytes, &call.offsets);
        read.interface("android.os.IServiceManager").unwrap();
        assert_eq!(read.string().unwrap(), "window");
        assert_eq!(read.nullable_local_binder().unwrap(), Some(5));
        assert!(read.is_empty());
        publisher.change_reference(handle, RELEASE).unwrap();
        let (w, offsets) = HostService::remote_registration("window", handle);
        let mut expired = Parcel::new(w.bytes, offsets);
        assert!(
            expired
                .transfer(&publisher, 33, &manager, |_| Ok(true))
                .is_err()
        );
    }
}
