//! Posse do nó de contexto e mediação de transações em um domínio Binder.

mod authorization;
mod connection;
mod context;
mod request;

use authorization::{
    activity_peers, activity_region_peers, allows_shared_request, allows_withheld, apps,
    font_binding, hosted_storage_call, profile_request, provider_file, settings_request,
    window_add, window_peers,
};
use context::host_ready;
use super::{
    SharedRegion,
    context_transport::RemoteContext,
    first_use::FirstUse,
    host_service::HostEvent,
    members::{Member, Members},
    offers::{Offer, PackageOffers},
    parcel::{
        self, Caller, Delivery, Endpoint, FLAT_BINDER_FLAG_ACCEPTS_FDS, Incoming, Message, Parcel,
    },
    policy::{FixturePrincipal, Policy},
    reference_capture::ReferenceCapture,
    transaction_count::TransactionCount,
    wire,
};
use crate::{
    android::admission::AdmittedApp,
    platforms::{process_identity::ProcessIdentity, unix_rights},
    subsystems::android::properties::Readiness,
};
use std::{
    fs::File,
    io::Write,
    os::{
        fd::{AsFd, OwnedFd},
        unix::net::UnixStream,
    },
    sync::{Arc, Mutex, Weak},
    time::Duration,
};

#[test]
fn native_event_and_broker_close_remain_observable_together() {
    use crate::platforms::fd_events::{pipe, read_marker, write_marker};
    let [signal, broker] = pipe(false).map_err(std::io::Error::from).unwrap();
    let [host, writer] = pipe(true).map_err(std::io::Error::from).unwrap();
    let [display, owner] = pipe(true).map_err(std::io::Error::from).unwrap();
    let (grant, retire) = UnixStream::pair().unwrap();
    let event = |deadline| HostEvent::Activity {
        display: display.as_fd(),
        finish: host.as_fd(),
        storage: Some(grant.as_fd()),
        choice: None,
        notices: None,
        media: None,
        network: None,
        pages: None,
        packages: None,
        deadline,
    };
    assert!(host_ready(signal.as_fd(), event(Some(std::time::Instant::now()))).unwrap());
    let ready = || host_ready(signal.as_fd(), HostEvent::Readable(host.as_fd()));
    let deadline = std::time::Instant::now() + Duration::from_millis(2);
    assert!(
        host_ready(
            signal.as_fd(),
            HostEvent::DisconnectUntil(host.as_fd(), deadline)
        )
        .unwrap()
    );
    assert!(std::time::Instant::now() >= deadline);
    let (response, mut app) = UnixStream::pair().unwrap();
    app.write_all(b"r").unwrap();
    for preview in [None, Some(host.as_fd())] {
        assert!(
            host_ready(
                signal.as_fd(),
                HostEvent::Display {
                    display: display.as_fd(),
                    preview,
                    input: std::array::from_fn(|i| if i == 0 {
                        Some(response.as_fd())
                    } else {
                        None
                    }),
                    deadline: None
                }
            )
            .unwrap()
        );
    }
    // Keep Binder readable. If the modal descriptor is skipped, poll
    // returns immediately for Binder alone and host_ready must be false.
    write_marker(broker.as_fd()).unwrap();
    let (quiet, _peer) = UnixStream::pair().unwrap();
    for preview in [None, Some(host.as_fd())] {
        for base in [None, Some(quiet.as_fd())] {
            assert!(
                host_ready(
                    signal.as_fd(),
                    HostEvent::Display {
                        display: display.as_fd(),
                        preview,
                        input: std::array::from_fn(|i| match i {
                            0 => base,
                            n if n + 1 == crate::android::display::MAX_WINDOWS =>
                                Some(response.as_fd()),
                            _ => None,
                        }),
                        deadline: None
                    }
                )
                .unwrap()
            );
        }
    }
    assert!(
        !host_ready(
            signal.as_fd(),
            HostEvent::Display {
                display: display.as_fd(),
                preview: None,
                input: std::array::from_fn(|i| if i == 0 { Some(quiet.as_fd()) } else { None }),
                deadline: None
            }
        )
        .unwrap()
    );
    read_marker(signal.as_fd()).unwrap();
    write_marker(writer.as_fd()).unwrap();
    assert!(ready().unwrap());
    drop(broker);
    assert!(ready().unwrap());
    read_marker(host.as_fd()).unwrap();
    assert!(!ready().unwrap());
    assert!(!host_ready(signal.as_fd(), event(None)).unwrap());
    drop(owner);
    assert!(host_ready(signal.as_fd(), event(None)).unwrap());
    retire.shutdown(std::net::Shutdown::Write).unwrap();
    assert_eq!(
        host_ready(signal.as_fd(), event(None)).unwrap_err().kind(),
        std::io::ErrorKind::ConnectionAborted
    );
    drop(writer);
    crate::shared::testing::eventually(|| ready().is_err());
    assert!(host_ready(signal.as_fd(), HostEvent::Disconnect(host.as_fd())).unwrap());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ContextNode {
    pub binder: u64,
    pub cookie: u64,
    pub flags: u32,
}

pub(crate) enum ContextError {
    Busy,
    Denied,
    DifferentUid,
    PolicyUnavailable,
}

struct Context {
    last_uid: Option<u32>,
    node: Weak<ContextNode>,
    endpoint: Weak<Endpoint>,
}

enum ContextOwner {
    Local(Box<Authority>),
    Remote(Arc<RemoteContext>),
}

pub(crate) enum Lease {
    Local { _node: Arc<ContextNode> },
    Remote { _connection: RemoteLease },
}

pub(crate) struct RemoteLease(Arc<RemoteContext>);

/// Autoridade compartilhada do domínio experimental, fora dos workers.
pub(super) struct Authority {
    #[cfg(feature = "keystore")]
    pub(super) startup: Option<Box<super::startup::Startup>>,
    first_use: Option<Box<FirstUse>>,
    transactions: Option<Box<TransactionCount>>,
    capture: Option<Box<ReferenceCapture>>,
    pub(super) package_offers: Option<Mutex<PackageOffers>>,
    // Only a domain composed with hosted windows can select an app here.
    hosted_windows: Option<AdmittedApp>,
    policy: Mutex<Policy>,
    context: Mutex<Context>,
    readiness: Option<Mutex<Readiness>>,
    pub(super) members: Members,
    pub(super) activity_launch: Option<UnixStream>,
    pub(super) network: crate::android::netd::control::Control,
    // Where the lmkd of the session receives its clients.
    lmkd: Mutex<Option<UnixStream>>,
}


/// A process of the session, as the authority hands it to lmkd.
pub(crate) struct AdmittedProcess {
    pub(crate) identity: ProcessIdentity,
    pub(crate) name: String,
    /// Reads as closed once the process leaves the session.
    pub(crate) ended: File,
}

/// Dados do processo admitido. O papel vem do compositor, nunca do convidado.
pub(crate) struct Domain {
    principal: FixturePrincipal,
    owner: ContextOwner,
}

#[test]
fn withheld_notification_bitmap_is_admitted_for_set_service_foreground_and_facades() {
    use crate::android::activity::authority::{
        ACTIVITY_MANAGER_NODE, FIRST_FACADE_NODE, SET_SERVICE_FOREGROUND,
    };
    use crate::android::visual_fixture::VisualFixture;
    let hosted = FixturePrincipal::HostedActivity(VisualFixture::Counter.app());
    assert!(allows_withheld(hosted, FIRST_FACADE_NODE, 1));
    assert!(allows_withheld(
        hosted,
        ACTIVITY_MANAGER_NODE,
        SET_SERVICE_FOREGROUND
    ));
    let caller = FixturePrincipal::VisualProbe(VisualFixture::Counter.app());
    assert!(allows_shared_request(
        caller,
        hosted,
        (1 << 36) + 1,
        6,
        0
    ));
    assert!(!allows_shared_request(
        caller,
        hosted,
        (1 << 36) + 1,
        6,
        super::parcel::ONE_WAY
    ));
    assert!(!allows_shared_request(caller, hosted, 1 << 36, 6, 0));
    assert!(!allows_shared_request(
        caller,
        hosted,
        (1 << 36) + 1,
        12,
        0
    ));
    assert!(!allows_shared_request(
        caller,
        FixturePrincipal::SystemServer,
        (1 << 36) + 1,
        6,
        0
    ));
    // Negative controls: other AMS codes and non-hosted principals stay refused.
    assert!(!allows_withheld(hosted, ACTIVITY_MANAGER_NODE, 1));
    assert!(!allows_withheld(
        FixturePrincipal::SystemServer,
        ACTIVITY_MANAGER_NODE,
        SET_SERVICE_FOREGROUND
    ));
}

#[test]
fn hosted_font_binding_is_restricted_to_the_admitted_process() {
    use super::parcel::ONE_WAY;
    use crate::android::{activity::authority::captured_start, visual_fixture::VisualFixture};
    use FixturePrincipal::*;
    let app = VisualFixture::Counter.app();
    let other = AdmittedApp::all()
        .find(|candidate| *candidate != app)
        .unwrap();
    let start = captured_start();
    let owner = start.host_principal(app).unwrap();
    let client = VisualProbe(app);
    let parcel = start.bind.parcel(start.font_map.as_ref()).unwrap();
    assert!(matches!(parcel.region, Some(super::SharedRegion::Fonts(_))));
    let bytes = &parcel.bytes;
    assert!(font_binding(owner, client, 5, ONE_WAY, bytes));
    assert!(font_binding(SystemServer, client, 5, ONE_WAY, bytes));
    assert!(!font_binding(
        HostedActivity(other),
        client,
        5,
        ONE_WAY,
        bytes
    ));
    assert!(!font_binding(
        HostedActivity(other),
        VisualProbe(other),
        5,
        ONE_WAY,
        bytes
    ));
    assert!(!font_binding(client, owner, 5, ONE_WAY, bytes));
    assert!(!font_binding(owner, client, 5, 0, bytes));
    assert!(!font_binding(owner, client, 6, ONE_WAY, bytes));
    let named = |process: String| {
        let mut parcel = super::wire::Writer::default();
        parcel
            .interface("android.app.IApplicationThread")
            .string(&process);
        font_binding(owner, client, 5, ONE_WAY, &parcel.bytes)
    };
    assert!(named(format!("{}:remote", app.package())));
    assert!(!named(format!("{}.remote", app.package())));
    assert!(!named(format!("{}:remote", other.package())));

    // ADR 110: declared global processes are authorized by exact manifest
    // declaration bound to the session, never by package-name prefix.
    #[cfg(feature = "keystore")]
    {
        let declared = vec![
            "org.example.adr110".to_owned(),
            "org.example.adr110:priv".to_owned(),
            "org.global.worker".to_owned(),
        ];
        let ext = AdmittedApp::bind_session(
            "1".repeat(64),
            "2".repeat(64),
            "org.example.adr110".into(),
            1,
            "org.example.adr110.Main".into(),
            35,
            declared,
            Vec::new(),
        )
        .expect("bind external session");
        let ext_owner = FixturePrincipal::HostedActivity(ext);
        let ext_client = VisualProbe(ext);
        let check = |sender, process: &str| {
            let mut parcel = super::wire::Writer::default();
            parcel
                .interface("android.app.IApplicationThread")
                .string(process);
            font_binding(sender, ext_client, 5, ONE_WAY, &parcel.bytes)
        };
        assert!(check(ext_owner, "org.example.adr110"));
        assert!(check(ext_owner, "org.example.adr110:priv"));
        assert!(check(ext_owner, "org.global.worker"));
        // Undeclared names are refused even when sharing the package prefix!
        assert!(!check(ext_owner, "org.example.adr110.undeclared"));
        assert!(!check(ext_owner, "org.example.adr110:undeclared"));
        // Another app's principal can never bind this session's global process.
        assert!(!check(HostedActivity(other), "org.global.worker"));
    }
}

#[test]
fn font_binding_checks_process_identity_and_direction() {
    use super::parcel::ONE_WAY;
    use FixturePrincipal::{ActivityProbe, Shell, SystemServer, SystemUi};
    for (recipient, other) in [(SystemUi, ActivityProbe), (ActivityProbe, SystemUi)] {
        let mut parcel = super::wire::Writer::default();
        parcel
            .interface("android.app.IApplicationThread")
            .string(recipient.name());
        let bytes = &parcel.bytes;
        assert!(font_binding(SystemServer, recipient, 5, ONE_WAY, bytes));
        assert!(!font_binding(SystemServer, other, 5, ONE_WAY, bytes));
        assert!(!font_binding(Shell, recipient, 5, ONE_WAY, bytes));
        assert!(!font_binding(SystemServer, recipient, 5, 0, bytes));
        assert!(!font_binding(SystemServer, recipient, 6, ONE_WAY, bytes));
        for end in 0..bytes.len() {
            assert!(!font_binding(
                SystemServer,
                recipient,
                5,
                ONE_WAY,
                &bytes[..end]
            ));
        }
    }
}

#[test]
fn only_the_authority_asks_its_own_app_for_a_file() {
    use FixturePrincipal::*;
    let mut apps = AdmittedApp::all();
    let (app, other) = (apps.next().unwrap(), apps.next().unwrap());
    let named = |name: &str| {
        let mut w = super::wire::Writer::default();
        w.interface(name);
        w.bytes
    };
    let ask = named("android.content.IContentProvider");
    let (host, client) = (HostedActivity(app), VisualProbe(app));
    assert!(provider_file(host, client, 14, 0x10, &ask));
    for (sender, receiver, code, flags, bytes) in [
        (HostedActivity(other), client, 14, 0x10, &ask),
        (SystemServer, client, 14, 0x10, &ask),
        (client, host, 14, 0x10, &ask),
        (client, client, 14, 0x10, &ask),
        (host, SurfaceFlinger, 14, 0x10, &ask),
        (host, client, 15, 0x10, &ask),
        (host, client, 14, 0x11, &ask),
        (
            host,
            client,
            14,
            0x10,
            &named("android.app.IActivityManager"),
        ),
        (host, client, 14, 0x10, &Vec::new()),
    ] {
        assert!(!provider_file(sender, receiver, code, flags, bytes));
    }
}

#[test]
fn window_channel_reply_scope_is_specific_to_the_synchronous_session_call() {
    use FixturePrincipal::{SurfaceFlinger, SystemServer, SystemUi};
    let mut w = super::wire::Writer::default();
    w.interface("android.view.IWindowSession");
    let b = &w.bytes;
    assert!(window_add(
        None,
        FixturePrincipal::ActivityProbe,
        SystemServer,
        0,
        2,
        b
    ));
    assert!(window_add(None, SystemUi, SystemServer, 0, 2, b));
    assert!(!window_add(
        None,
        SystemUi,
        SystemServer,
        super::parcel::ONE_WAY,
        2,
        b
    ));
    assert!(!window_add(None, SystemUi, SystemServer, 0, 3, b));
    assert!(!window_add(None, SystemUi, SurfaceFlinger, 0, 2, b));
    assert!(!window_add(None, SystemServer, SystemUi, 0, 2, b));
    for end in 0..b.len() {
        assert!(!window_add(None, SystemUi, SystemServer, 0, 2, &b[..end]));
    }
}

#[test]
fn hosted_window_channel_is_exclusive_to_the_admitted_app_and_compositor() {
    use FixturePrincipal::*;
    let mut apps = AdmittedApp::all();
    let app = apps.next().unwrap();
    let client = VisualProbe(app);
    let other = VisualProbe(apps.next().unwrap());
    let mut w = super::wire::Writer::default();
    w.interface("android.view.IWindowSession");
    let add = |caller, owner, flags, code, bytes| {
        window_add(Some(app), caller, owner, flags, code, bytes)
    };
    assert!(add(client, SurfaceFlinger, 0, 2, &w.bytes[..]));
    for (caller, owner) in [
        (other, SurfaceFlinger),
        (SystemUi, SurfaceFlinger),
        (ActivityProbe, SurfaceFlinger),
        (HomeProbe, SurfaceFlinger),
        (client, SystemServer),
        (SurfaceFlinger, client),
    ] {
        assert!(!window_peers(Some(app), caller, owner));
        assert!(!add(caller, owner, 0, 2, &w.bytes));
    }
    assert!(!add(
        client,
        SurfaceFlinger,
        super::parcel::ONE_WAY,
        2,
        &w.bytes
    ));
    assert!(!add(client, SurfaceFlinger, 0, 3, &w.bytes));
    assert!(!add(client, SurfaceFlinger, 0, 2, &w.bytes[1..]));
    assert!(!window_peers(None, client, SurfaceFlinger));
    assert!(window_peers(None, client, SystemServer));
}

#[test]
fn profile_lookup_is_specific_to_service_and_package() {
    for (service, package, expected) in [
        (
            "android.view.IGraphicsStats",
            "dev.aether.activityprobe",
            true,
        ),
        ("android.view.IGraphicsStats", "android", false),
        (
            "android.view.IGraphicsStats",
            "dev.aether.probes.hello",
            false,
        ),
        (
            "android.view.IWindowSession",
            "dev.aether.activityprobe",
            false,
        ),
    ] {
        let mut w = super::wire::Writer::default();
        w.interface(service);
        w.string(package);
        assert_eq!(
            profile_request(
                &w.bytes,
                FixturePrincipal::VisualProbe(
                    crate::android::visual_fixture::VisualFixture::Hello.app()
                )
            )
            .unwrap_or(false),
            package == "dev.aether.probes.hello"
        );
        assert_eq!(
            profile_request(&w.bytes, FixturePrincipal::ActivityProbe).unwrap_or(false),
            expected
        );
    }
}

#[test]
fn hosted_storage_does_not_grant_general_peer_access() {
    use super::parcel::{ACCEPT_FDS, CLEAR_BUF, ONE_WAY};
    use FixturePrincipal::*;
    let app = AdmittedApp::all().next().unwrap();
    let owner = HostedActivity(app);
    assert!(!activity_peers(owner, Vold));
    let flags = ACCEPT_FDS | CLEAR_BUF;
    for code in [1, 4, 6, 48] {
        let parcel = crate::android::vold::storage_request(code).unwrap();
        let check =
            |from, to, node, flags| hosted_storage_call(from, to, node, code, flags, &parcel);
        assert!(check(owner, Vold, 1, flags));
        assert!(!check(Vold, owner, 1, flags));
        assert!(!check(VisualProbe(app), Vold, 1, flags));
        assert!(!check(owner, Keystore, 1, flags));
        assert!(!check(owner, Vold, 2, flags));
        assert!(!check(owner, Vold, 1, ACCEPT_FDS));
        assert!(!check(owner, Vold, 1, flags | ONE_WAY));
    }
}

#[test]
fn generation_access_requires_the_provider_read_contract() {
    use super::wire::Writer;
    let request = |authority: &str, method: &str, size| {
        let mut w = Writer::default();
        w.interface("android.content.IContentProvider")
            .i32(size)
            .i32(1000)
            .string(authority)
            .string(method);
        w.bytes
    };
    use crate::android::activity::authority::SETTINGS_NODE;
    use FixturePrincipal::*;
    let mut apps = AdmittedApp::all();
    let app = apps.next().unwrap();
    let client = VisualProbe(app);
    let owner = HostedActivity(app);
    let reference = |bytes: &[u8], visual| {
        settings_request(
            if visual { client } else { ActivityProbe },
            SystemServer,
            1,
            21,
            0,
            bytes,
        )
    };
    let valid = request("settings", "GET_global", 8);
    let listing = request("settings", "LIST_config", 8);
    assert!(reference(&listing, true));
    for (prefix, track, allowed, activity_allowed) in [
        ("autofill/", true, true, false),
        ("runtime/", true, true, false),
        ("runtime/", false, false, false),
        ("private/", true, false, false),
        ("textclassifier/", true, true, true),
        ("device_config_overrides/", true, true, true),
        ("textclassifier/", false, false, false),
        ("device_config_overrides/", false, false, false),
    ] {
        let mut w = Writer::default();
        w.bytes.extend_from_slice(&listing);
        w.i32(-1);
        let units = prefix.encode_utf16().collect::<Vec<_>>();
        use super::bundle::{Reply, write};
        let mut extras = vec![("_prefix", Reply::String(Some(&units)))];
        if track {
            extras.push(("_track_generation", Reply::String(None)));
        }
        write(&mut w, extras);
        let granted = |bytes: &[u8]| settings_request(client, owner, SETTINGS_NODE, 21, 0, bytes);
        assert_eq!(granted(&w.bytes), allowed);
        assert_eq!(reference(&w.bytes, false), activity_allowed);
        for role in [HomeProbe, SystemUi, Shell] {
            assert!(!settings_request(role, SystemServer, 1, 21, 0, &w.bytes));
        }
        assert!(!settings_request(
            ActivityProbe,
            Keystore,
            1,
            21,
            0,
            &w.bytes
        ));
        assert!(!settings_request(
            ActivityProbe,
            owner,
            SETTINGS_NODE,
            21,
            0,
            &w.bytes
        ));
        assert!(!settings_request(
            ActivityProbe,
            SystemServer,
            1,
            20,
            0,
            &w.bytes
        ));
        assert!(!settings_request(
            ActivityProbe,
            SystemServer,
            1,
            21,
            super::parcel::ONE_WAY,
            &w.bytes
        ));
        w.i32(0);
        assert!(!granted(&w.bytes));
        assert!(!reference(&w.bytes, false));
    }
    assert!(!reference(&listing, false));
    assert!(reference(&valid, false));
    for n in 0..valid.len() {
        assert!(!reference(&valid[..n], true));
    }
    for bad in [
        request("other", "GET_global", 8),
        request("settings", "PUT_global", 8),
        request("settings", "PUT_config", 8),
        request("other", "LIST_config", 8),
        request("settings", "LIST_secure", 8),
        request("settings", "GET_global", i32::MAX),
        request("settings", "GET_global", -4),
    ] {
        assert!(!reference(&bad, true));
    }
    assert!(settings_request(
        client,
        owner,
        SETTINGS_NODE,
        21,
        0,
        &valid
    ));
    assert!(!settings_request(
        client,
        owner,
        SETTINGS_NODE + 1,
        21,
        0,
        &valid
    ));
    assert!(!settings_request(
        client,
        owner,
        SETTINGS_NODE,
        21,
        super::parcel::ONE_WAY,
        &valid
    ));
    assert!(!settings_request(
        client,
        owner,
        SETTINGS_NODE,
        20,
        0,
        &valid
    ));
    for caller in [
        SystemUi,
        ActivityProbe,
        HomeProbe,
        VisualProbe(apps.next().unwrap()),
    ] {
        assert!(!activity_region_peers(caller, owner));
        assert!(!settings_request(
            caller,
            owner,
            SETTINGS_NODE,
            21,
            0,
            &valid
        ));
    }
    // The hosted provider answers all three tables, but a listing still
    // needs a public prefix.
    for (method, hosted) in [
        ("GET_secure", true),
        ("GET_system", true),
        ("LIST_config", false),
        ("PUT_secure", false),
        ("PUT_system", false),
        ("LIST_system", false),
    ] {
        let bytes = request("settings", method, 8);
        assert_eq!(
            settings_request(client, owner, SETTINGS_NODE, 21, 0, &bytes),
            hosted,
            "{method}"
        );
        assert_eq!(reference(&bytes, true), hosted || method == "LIST_config");
    }
    assert!(!activity_region_peers(client, SurfaceFlinger));
    assert!(owner.is_host_service());
    assert!(activity_peers(owner, client) && activity_peers(client, owner));
    assert!(activity_peers(owner, ServiceManager));
    assert!(activity_peers(SurfaceFlinger, owner));
    for peer in [
        SystemServer,
        Keystore,
        Netd,
        Shell,
        ActivityProbe,
        HomeProbe,
        HostedActivity(app),
    ] {
        assert!(!activity_peers(owner, peer) && !activity_peers(peer, owner));
    }
}

#[test]
fn hosted_generation_reaches_only_the_live_reader_after_fd_policy() {
    use super::host_service::{Call, NODE, Service};
    use crate::android::{
        activity::authority::SETTINGS_NODE, settings, visual_fixture::VisualFixture,
    };
    use std::io::Read;

    let app = VisualFixture::Counter.app();
    let provider = Endpoint::new(32, FixturePrincipal::HostedActivity(app), None);
    let client = Endpoint::new(42, FixturePrincipal::VisualProbe(app), None);
    let (channel, mut policy) = UnixStream::pair().unwrap();
    channel
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let broker = Authority::new(channel, None).unwrap();
    let mut service = settings::captured_provider();
    let (bytes, objects, _) = settings::exchanges().remove(0);
    let live = Arc::new(());
    let caller = Caller {
        endpoint: client.clone(),
        tid: 1,
        transaction: Arc::downgrade(&live),
        settings_read: settings_request(
            client.principal,
            provider.principal,
            SETTINGS_NODE,
            21,
            0,
            &bytes,
        ),
        profile_request: false,
        window_add: false,
        provider_file: false,
        allocate_graphics: false,
        lookup: None,
        capture: None,
    };
    assert!(caller.settings_read);
    let mut deliver = |caller: &Caller, status, files| {
        let reply = service.answer(&Call {
            node: NODE,
            code: 21,
            pid: client.pid,
            uid: 10009,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &bytes,
            objects: &objects,
        });
        assert!(matches!(
            reply.region,
            Some(super::SharedRegion::Settings(_))
        ));
        broker.send_reply(&provider, 1, caller, status, reply, files)
    };
    let receive = || client.receive(false, None, |_| true).unwrap();
    policy.write_all(&[0, 1]).unwrap();
    for result in [
        deliver(&caller, true, true),
        deliver(&caller, false, false),
        deliver(
            &Caller {
                settings_read: false,
                ..caller.clone()
            },
            false,
            true,
        ),
        deliver(&caller, false, true),
    ] {
        assert_eq!(
            result.unwrap_err().kind(),
            std::io::ErrorKind::PermissionDenied
        );
    }
    assert!(receive().is_none());
    deliver(&caller, false, true).unwrap();
    let Some(Message::Reply { parcel, .. }) = receive() else {
        panic!("expected generation reply")
    };
    assert!(
        crate::platforms::memory::file::readonly_shm(parcel.file.as_deref().unwrap(), 16384)
            .unwrap()
    );
    drop(live);
    deliver(&caller, false, true).unwrap();
    assert!(receive().is_none());
    drop(broker);
    let query = b"u:r:untrusted_app:s0:c9,c256,c512,c768 u:r:system_server:s0 fd use";
    let mut frame = (query.len() as u16).to_le_bytes().to_vec();
    frame.extend(query);
    let mut queries = Vec::new();
    policy.read_to_end(&mut queries).unwrap();
    assert_eq!(queries, frame.repeat(2));
}

#[test]
fn only_the_authorized_display_owner_can_enable_window_channels() {
    use FixturePrincipal::*;
    let mut apps = AdmittedApp::all();
    let app = apps.next().unwrap();
    let other = apps.next().unwrap();
    let (channel, mut policy) = UnixStream::pair().unwrap();
    channel
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let mut broker = Authority::new(channel, None).unwrap();
    policy.write_all(&[1, 1, 0, 1, 1, 1]).unwrap();
    for (owner, plan) in [
        (SystemServer, Some(app)),
        (HostedActivity(other), Some(app)),
        (HostedActivity(app), None),
        (SurfaceFlinger, None),
        (HostedActivity(app), Some(app)),
    ] {
        assert!(broker.authorize_display(owner, plan).is_err());
        assert!(broker.hosted_windows.is_none());
    }
    broker
        .authorize_display(HostedActivity(app), Some(app))
        .unwrap();
    assert_eq!(broker.hosted_windows, Some(app));
}

#[test]
fn context_replacement_is_exclusive_and_requires_fresh_policy_after_revoke() {
    use std::{io::Read, sync::Barrier, thread};
    let (channel, mut fixture) = UnixStream::pair().unwrap();
    let authority = Authority::new(channel, None).unwrap();
    let manager = FixturePrincipal::ServiceManager;
    let first = Endpoint::new(7, manager, None);
    let next = Endpoint::new(8, manager, None);
    let node = ContextNode {
        binder: 1,
        cookie: 2,
        flags: 0,
    };
    let acquire = |endpoint| authority.install_context(node, manager, Some(endpoint));

    // Respostas do avaliador de teste. Busy não deve consultar a política.
    let policy = thread::spawn(move || {
        fixture
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        for answer in [1, 1, 0] {
            let mut len = [0; 2];
            fixture.read_exact(&mut len).unwrap();
            let mut query = vec![0; u16::from_le_bytes(len) as usize];
            fixture.read_exact(&mut query).unwrap();
            assert_eq!(
                query,
                b"u:r:servicemanager:s0 u:r:servicemanager:s0 binder set_context_mgr"
            );
            fixture.write_all(&[answer]).unwrap();
        }
    });
    let Ok(lease) = acquire(&first) else {
        panic!("first owner")
    };
    assert!(matches!(acquire(&next), Err(ContextError::Busy)));
    let ready = Barrier::new(2);
    let result = thread::scope(|scope| {
        scope.spawn(|| {
            ready.wait();
            authority.revoke(Some(lease));
        });
        ready.wait();
        acquire(&next)
    });
    let replacement = match result {
        Ok(lease) => lease,
        Err(ContextError::Busy) => acquire(&next).ok().expect("replacement after revoke"),
        Err(_) => panic!("unexpected replacement failure"),
    };
    assert!(!authority.owns_context(&first));
    assert!(authority.owns_context(&next));
    assert!(matches!(acquire(&first), Err(ContextError::Busy)));
    authority.revoke(Some(replacement));
    assert!(matches!(acquire(&first), Err(ContextError::Denied)));
    assert!(!authority.owns_context(&first));
    assert!(!authority.owns_context(&next));
    policy.join().unwrap();
}

#[cfg(all(test, feature = "keystore"))]
#[test]
fn hosted_observation_is_private_optional_and_ends_once() -> std::io::Result<()> {
    use FixturePrincipal::*;
    use std::io::Read;
    use std::os::fd::OwnedFd;
    for count in [false, true] {
        let (channel, _policy) = UnixStream::pair()?;
        let mut owner = Authority::direct(channel, None)?;
        assert!(
            owner.first_use.is_none() && owner.transactions.is_none() && owner.capture.is_none()
        );
        let (out, mut input) = UnixStream::pair()?;
        input.set_read_timeout(Some(std::time::Duration::from_secs(2)))?;
        owner.observe(File::from(OwnedFd::from(out)), count);
        assert!(owner.capture.is_none());
        let trace = owner.first_use.as_ref().unwrap();
        let app = crate::android::visual_fixture::VisualFixture::Counter.app();
        let client = (50, VisualProbe(app));
        let host = (33, HostedActivity(app));
        trace.dispatched(
            host,
            (34, ServiceManager),
            0,
            3,
            Some(Offer {
                owner: host,
                binder: 11,
                name: "display".into(),
            }),
            None,
        );
        for _ in 0..2 {
            trace.dispatched(client, host, 11, 1, None, None);
            if let Some(totals) = &owner.transactions {
                let mut parcel = super::wire::Writer::default();
                parcel
                    .interface("org.example.Private")
                    .string("private argument");
                totals.call(client.1, host.1, &parcel.bytes, 1, false);
            }
        }
        owner.finish_observation()?;
        owner.finish_observation()?;
        let mut text = String::new();
        input.read_to_string(&mut text)?;
        assert_eq!(text.matches("binder-first ").count(), 1);
        assert_eq!(
            text.matches("binder-count-end ").count(),
            usize::from(count)
        );
        assert!(!text.contains("org.example") && !text.contains("private argument"));
        if count {
            assert!(text.contains("interface=<other> code=1 oneway=0 n=2"));
            assert!(text.ends_with("binder-count-end keys=1 absent=0\n"));
        }
    }
    Ok(())
}
