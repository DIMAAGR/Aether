//! Transporte privado da posse do contexto Binder entre workers supervisionados.

use super::{
    ContextError, ContextNode, FixturePrincipal, STRONG, WEAK,
    domain::{AdmittedProcess, Authority, Lease},
    parcel::{
        self, ACCEPT_FDS, Caller, Delivery, Endpoint, Message, ONE_WAY, Parcel, ReceivedParcel,
    },
};
#[cfg(feature = "keystore")]
use crate::core::constants::environment as env_keys;
use crate::{
    platforms::{process, process_identity::ProcessIdentity, unix_rights},
    subsystems::android::{
        properties::{Readiness, serve_participant, serve_readiness},
        suspend_blocker::{Observation, ObservedBlockers, SuspendBlockers},
    },
};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read, Write},
    net::Shutdown,
    os::fd::{AsFd, OwnedFd},
    os::unix::net::UnixStream,
    sync::{Arc, Mutex},
    time::Duration,
};

mod admission;
mod client;
mod delivery;
mod endpoint;

pub(crate) use admission::hosted_visual_app;
#[cfg(test)]
use admission::validate_activity_roles;
use delivery::{
    MAX_CHAIN_DEPTH, TransactionFrame, eligible_transaction, late_pickup, notify_dead,
    notify_frames, notify_undelivered, send_death, send_parcel_files, send_received,
};
#[cfg(test)]
use endpoint::serve_endpoint;
use endpoint::{serve, serve_with_observer};

const INSTALL: u8 = 1;
const RELEASE: u8 = 2;
const REQUIRE_MANAGER_POLICY: u8 = 3;
const COMPUTE_ACCESS: u8 = 4;
const MAX_ACCESS_SIZE: usize = 768;
const CALL: u8 = 5;
const REPLY: u8 = 6;
const RECEIVE: u8 = 7;
const WAIT_FOR_WORK: u8 = 15; // reply to RECEIVE only
const FREE_BUFFER: u8 = 8;
const CHANGE_REFERENCE: u8 = 9;
const DEATH_WATCH: u8 = 10;
const LOOPER_ENTERED: u8 = 11;
const THREAD_EXIT: u8 = 12;
const ACK_NODE: u8 = 13;
const NODE_WORK: u8 = 14;
const ACQUIRE_SUSPEND_BLOCKER: u8 = 15;
const RELEASE_SUSPEND_BLOCKER: u8 = 16;
const DISABLE_AUTO_SUSPEND: u8 = 17;
const ENABLE_AUTO_SUSPEND: u8 = 18;
const DESCRIBE_DISPLAY: u8 = 19;
const VERIFY_DISPLAY: u8 = 20;
const REVOKE_DISPLAY: u8 = 21;
const WATCH_DISPLAY: u8 = 22;
const REQUIRE_VERITY_POLICY: u8 = 23;
const CONNECT_LMKD: u8 = 24;
const SERVE_LMKD: u8 = 25;
const ADMIT_PROCESS: u8 = 26;
const CONNECT_DISPLAY_VSYNC: u8 = 27;
const DISPLAY_REFRESH_HZ: u8 = 28;
const NODE_COUNTS: u8 = 29;
const NETWORK_CONTROL: u8 = 30;
const CONNECT_ZYGOTE: u8 = 31;
const RECEIVE_OR_WAIT: u8 = 32;
const RETIRE_NODE: u8 = 33;

pub(super) struct RemoteContext {
    channel: Mutex<UnixStream>,
}

fn read_access_frame(channel: &mut UnixStream) -> io::Result<Vec<u8>> {
    let mut packed = [0; 2];
    channel.read_exact(&mut packed)?;
    let len = usize::from(u16::from_le_bytes(packed));
    if len > MAX_ACCESS_SIZE {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = vec![0; len];
    channel.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn slot_frame(opcode: u8, slot: u32) -> [u8; 5] {
    let mut frame = [0; 5];
    frame[0] = opcode;
    frame[1..].copy_from_slice(&slot.to_le_bytes());
    frame
}

fn read_slot(channel: &mut UnixStream) -> io::Result<u32> {
    let mut bytes = [0; 4];
    channel.read_exact(&mut bytes)?;
    let slot = u32::from_le_bytes(bytes);
    if slot >= super::BROKER_SLOTS as u32 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(slot)
}

fn policy_error(error: io::Error) -> u8 {
    match error.kind() {
        io::ErrorKind::PermissionDenied => 2,
        io::ErrorKind::InvalidInput => 5,
        io::ErrorKind::NotConnected | io::ErrorKind::BrokenPipe => 6,
        io::ErrorKind::WouldBlock => 7,
        _ => 4,
    }
}

// The supervisor has already launched the child when it returns an endpoint.
// If no thread can serve it, close admission to this generation and let the
// supervisor reap on disconnect. A busy generation keeps its original reader.
fn activate_artd(
    slot: &mut Option<UnixStream>,
    start: impl FnOnce(UnixStream) -> io::Result<()>,
) -> io::Result<()> {
    let Some(endpoint) = request_artd(slot)? else {
        return Ok(());
    };
    start(endpoint).inspect_err(|_| {
        if let Some(control) = slot.take() {
            crate::platforms::unix_stream::retire(&control);
        }
    })
}

// The supervisor serializes starts and owns the child. Each generation gets
// a fresh Binder connection. A live child retains its original endpoint.
fn request_artd(slot: &mut Option<UnixStream>) -> io::Result<Option<UnixStream>> {
    let mut control = slot.as_ref().ok_or(io::ErrorKind::NotConnected)?;
    control.set_read_timeout(Some(Duration::from_secs(2)))?;
    control.set_write_timeout(Some(Duration::from_secs(2)))?;
    let (server, client) = UnixStream::pair()?;
    unix_rights::send_marked_file(control.as_fd(), &File::from(OwnedFd::from(client)))?;
    // The supervisor exits on refusal. Once the endpoint has been sent, a
    // missing or unknown reply also leaves no way to match a later request.
    // Revoke duplicates and consume the property worker's slot before reuse.
    let mut reply = [0];
    let error = match control.read_exact(&mut reply) {
        Ok(()) if reply == [1] => return Ok(Some(server)),
        Ok(()) if reply == [2] => return Ok(None),
        Ok(()) => io::Error::other("artd launch refused"),
        Err(error) => error,
    };
    crate::platforms::unix_stream::retire(control);
    *slot = None;
    Err(error)
}

#[test]
fn the_activity_endpoint_has_one_client_and_excludes_the_reference() {
    use FixturePrincipal::*;
    let mut apps = crate::android::admission::AdmittedApp::all();
    let app = apps.next().unwrap();
    let other = VisualProbe(apps.next().unwrap());
    let host = HostedActivity(app);
    let client = VisualProbe(app);
    for denied in [
        vec![host],
        vec![host, other],
        vec![host, client, other],
        vec![host, host, client],
        vec![SystemServer, host, client],
        vec![ActivityProbe, host, client],
        vec![HomeProbe, host, client],
        vec![SystemUi, host, client],
        vec![SurfaceFlinger, host, client],
    ] {
        assert!(validate_activity_roles(denied.into_iter()).is_err());
    }
    assert_eq!(
        validate_activity_roles([host, client].into_iter()).unwrap(),
        Some(app)
    );
    assert_eq!(
        validate_activity_roles([SystemServer, client].into_iter()).unwrap(),
        None
    );
}

#[test]
fn only_the_matching_live_display_selects_a_hosted_visual_product() {
    use crate::android::{
        activity::authority::captured_start, display::DisplayConfiguration,
        visual_fixture::VisualFixture,
    };
    use FixturePrincipal::*;
    let app = VisualFixture::Counter.app();
    let host = HostedActivity(app);
    let roles = [ServiceManager, host, VisualProbe(app)];
    let check =
        |display: Option<&(usize, crate::android::display::PrivateDisplay)>, property, managed| {
            hosted_visual_app(roles.into_iter(), [property].into_iter(), display, managed)
        };
    assert!(check(None, ServiceManager, false).is_err());
    let screen = DisplayConfiguration::new(1080, 2400, 420).unwrap();
    let mut display = (1, crate::display::private_display(screen).unwrap());
    assert!(check(Some(&display), ServiceManager, false).is_err());
    let mut start = captured_start();
    start.bind.services.clear();
    start.prepare_windows(app, &mut display.1, false).unwrap();
    display.0 = 2;
    assert!(check(Some(&display), ServiceManager, false).is_err());
    display.0 = 1;
    assert!(check(Some(&display), SystemServer, false).is_err());
    assert!(check(Some(&display), host, false).is_err());
    assert!(check(Some(&display), ServiceManager, true).is_err());
    assert_eq!(
        check(Some(&display), ServiceManager, false).unwrap(),
        Some(app)
    );
    drop(RevokeDisplay(display.1.revocation()));
    assert_eq!(
        check(Some(&display), ServiceManager, false)
            .unwrap_err()
            .kind(),
        io::ErrorKind::NotConnected
    );
    assert_eq!(
        hosted_visual_app(
            [ServiceManager, SystemServer, VisualProbe(app)].into_iter(),
            [SystemServer].into_iter(),
            None,
            true
        )
        .unwrap(),
        None
    );
}

// The manager or sole hosted client can disappear before attach, when there is
// no application thread to watch. Wake both consumers even on unwind.
struct RevokeDisplay(crate::android::display::DisplayRevocation);

impl Drop for RevokeDisplay {
    fn drop(&mut self) {
        self.0.revoke();
    }
}

/// A participant that enters a domain already open.
pub(crate) enum Arrival {
    /// One more process of the hosted app.
    Process(UnixStream, std::sync::mpsc::SyncSender<()>),
    /// Another app, whose session is on the other side of a bridge.
    Neighbor(UnixStream, &'static super::policy::PeerIdentity),
}

/// Subscribers are local to one launch. A missing handshake or a failed
/// publication drops every sender without announcing readiness.
pub(crate) struct ManagerChannel {
    socket: UnixStream,
    listeners: Vec<std::sync::mpsc::Sender<()>>,
    /// More participants, as the session brings them. It ends when the
    /// session drops the other side.
    pub(crate) arrivals: Option<std::sync::mpsc::Receiver<Arrival>>,
}

impl ManagerChannel {
    pub(crate) fn new(socket: UnixStream) -> Self {
        Self {
            socket,
            listeners: Vec::new(),
            arrivals: None,
        }
    }

    pub(crate) fn subscribe(&mut self) -> std::sync::mpsc::Receiver<()> {
        let (sender, receiver) = std::sync::mpsc::channel();
        self.listeners.push(sender);
        receiver
    }

    fn serve(self, publish: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        serve_readiness(self.socket, move || {
            publish()?;
            for listener in self.listeners {
                let _ = listener.send(());
            }
            Ok(())
        })
    }
}

#[test]
fn manager_wakes_launch_and_compositor_only_on_authorized_publication() -> io::Result<()> {
    use std::sync::mpsc::TryRecvError;
    for mode in ["cancel", "malformed", "deny", "publish"] {
        let (mut peer, socket) = UnixStream::pair()?;
        let mut manager = ManagerChannel::new(socket);
        let opening = manager.subscribe();
        let compositor = manager.subscribe();
        if mode == "cancel" {
            peer.shutdown(Shutdown::Write)?;
        } else {
            peer.write_all(&0x0002_0001u32.to_le_bytes())?;
            for value in [
                "servicemanager.ready",
                if mode == "malformed" { "false" } else { "true" },
            ] {
                peer.write_all(&(value.len() as u32).to_le_bytes())?;
                peer.write_all(value.as_bytes())?;
            }
        }
        let mut attempted = false;
        manager.serve(|| {
            attempted = true;
            assert_eq!(opening.try_recv(), Err(TryRecvError::Empty));
            if mode == "deny" {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            Ok(())
        })?;
        assert_eq!(attempted, matches!(mode, "publish" | "deny"));
        if mode != "cancel" {
            let mut status = [0; 4];
            peer.read_exact(&mut status)?;
            assert_eq!(status == [0; 4], mode == "publish");
        }
        for listener in [opening, compositor] {
            if mode == "publish" {
                assert_eq!(listener.try_recv(), Ok(()));
            }
            assert_eq!(listener.try_recv(), Err(TryRecvError::Disconnected));
        }
    }
    Ok(())
}

pub(crate) enum SessionControl {
    Adapter(UnixStream, Option<UnixStream>),
    #[cfg(feature = "keystore")]
    Observe {
        output: Option<File>,
        startup: Option<File>,
        count: bool,
    },
}

type SuspendObserver<'a> = dyn Fn(usize, u64, Observation) + Sync + 'a;
type SuspendWatch<'a> = (usize, &'a SuspendObserver<'a>);

fn suspend_watch<'a>(
    index: usize,
    identity: FixturePrincipal,
    observer: Option<&'a SuspendObserver<'a>>,
) -> Option<SuspendWatch<'a>> {
    let observe = observer?;
    // The original participant vector bounds the ordinal. Do not renumber
    // after filtering roles or confuse two channels served by the same PID.
    matches!(identity, FixturePrincipal::SystemServer).then_some((index + 1, observe))
}

enum Blockers<F: FnMut(Observation)> {
    Plain(SuspendBlockers),
    Observed(ObservedBlockers<F>),
}

impl<F: FnMut(Observation)> Blockers<F> {
    fn change(&mut self, acquire: bool, name: &[u8]) -> io::Result<()> {
        match self {
            Self::Plain(owner) => owner.change(acquire, name),
            Self::Observed(owner) => owner.change(acquire, name),
        }
    }
}

pub(crate) fn supervise(
    policy: UnixStream,
    participants: Vec<(UnixStream, FixturePrincipal, Option<[OwnedFd; 2]>)>,
    readiness: Option<(ManagerChannel, Readiness)>,
    property_participants: Vec<(UnixStream, FixturePrincipal)>,
    display: Option<(usize, crate::android::display::PrivateDisplay)>,
    artd: Option<UnixStream>,
    control: Option<SessionControl>,
) -> io::Result<()> {
    supervise_observed(
        policy,
        participants,
        readiness,
        property_participants,
        display,
        artd,
        control,
        None,
    )
}

pub(crate) fn supervise_observed(
    policy: UnixStream,
    participants: Vec<(UnixStream, FixturePrincipal, Option<[OwnedFd; 2]>)>,
    readiness: Option<(ManagerChannel, Readiness)>,
    property_participants: Vec<(UnixStream, FixturePrincipal)>,
    mut display: Option<(usize, crate::android::display::PrivateDisplay)>,
    mut artd: Option<UnixStream>,
    control: Option<SessionControl>,
    observer: Option<&SuspendObserver<'_>>,
) -> io::Result<()> {
    let selection = admission::select_visual(
        participants.iter().map(|p| p.1),
        property_participants.iter().map(|p| p.1),
        display.as_ref(),
        matches!(control, Some(SessionControl::Adapter(..))),
    )?;
    let hosted = selection.hosted;
    if hosted.is_some() && readiness.is_none() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let (mut property_channel, readiness) = match readiness {
        Some((stream, property)) => {
            if !participants.first().is_some_and(|(_, role, notify)| {
                matches!(role, FixturePrincipal::ServiceManager) && notify.is_some()
            }) {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            (Some(stream), Some(property))
        }
        None => (None, None),
    };
    let arrivals = (property_channel.as_mut()).and_then(|manager| manager.arrivals.take());
    let compositor_ready = match (&mut property_channel, hosted) {
        (Some(manager), Some(_)) => Some(manager.subscribe()),
        _ => None,
    };
    let mut authority = if hosted.is_some() {
        Authority::direct(policy, readiness)?
    } else {
        Authority::new(policy, readiness)?
    };
    match control {
        Some(SessionControl::Adapter(channel, offers)) => {
            #[cfg(feature = "keystore")]
            if std::env::var_os(env_keys::STARTUP_MARKS).as_deref() == Some("1".as_ref()) {
                authority.startup = Some(super::startup::Startup::new(None));
            }
            authority.activity_launch = Some(channel);
            authority.package_offers = offers.map(super::offers::PackageOffers::new);
        }
        #[cfg(feature = "keystore")]
        Some(SessionControl::Observe {
            output,
            count,
            startup,
        }) => {
            if hosted.is_none() {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            if let Some(file) = output {
                authority.observe(file, count);
            }
            if let Some(file) = startup {
                authority.startup = Some(super::startup::Startup::new(Some(file)));
            }
        }
        None => {}
    }
    if let Some((index, grant)) = &display {
        let owner = participants
            .get(*index)
            .ok_or(io::ErrorKind::PermissionDenied)?
            .1;
        if grant.windows.is_some() && !grant.active() {
            return Err(io::ErrorKind::NotConnected.into());
        }
        authority.authorize_display(
            owner,
            grant.windows.as_ref().map(|publication| publication.app),
        )?;
    }
    // Take the weak revocation before the owner consumes the grant.
    // A failed local compositor cannot leave the activity blocked on a
    // display whose input and presentation owner has already returned.
    let compositor_display = hosted
        .zip(display.as_ref())
        .map(|(_, (_, grant))| RevokeDisplay(grant.revocation()));
    let mut manager_display = hosted
        .zip(display.as_ref())
        .map(|(_, (_, grant))| RevokeDisplay(grant.revocation()));
    let mut visual_client = hosted
        .zip(display.as_ref())
        .map(|(app, (_, grant))| (app, RevokeDisplay(grant.revocation())));
    let compositor = if property_channel.is_some() {
        display
            .as_mut()
            .map(|(_, display)| {
                let preview = if let Some((stream, continuous)) = display.preview.take() {
                    let app = selection.preview.ok_or(io::ErrorKind::PermissionDenied)?;
                    Some((app, stream, continuous))
                } else {
                    None
                };
                let windows = display.windows.take();
                UnixStream::pair()
                    .map(|(server, client)| (display.view(), server, client, preview, windows))
            })
            .transpose()?
    } else {
        None
    };
    let result: io::Result<()> = std::thread::scope(|scope| {
        let compositor = compositor.map(|(display, server, client, preview, windows)| {
            let authority = &authority;
            let endpoint = scope.spawn(move || {
                serve(
                    authority,
                    server,
                    FixturePrincipal::SurfaceFlinger,
                    None,
                    None,
                    None,
                )
            });
            let compositor = scope.spawn(move || {
                let _display_owner = compositor_display;
                if let Some(ready) = compositor_ready {
                    ready.recv().map_err(|_| io::ErrorKind::NotConnected)?;
                    if display.configuration().is_none() || !authority.manager_is_listening() {
                        return Err(io::ErrorKind::NotConnected.into());
                    }
                } else {
                    while display.alive() && !authority.manager_is_listening() {
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                }
                if display.alive() {
                    crate::subsystems::android::display::serve(
                        client,
                        display,
                        preview,
                        windows.map(|plan| *plan),
                    )
                } else {
                    Ok(())
                }
            });
            (endpoint, compositor)
        });
        if let Some((app, arrivals)) = hosted.zip(arrivals) {
            let authority = &authority;
            scope.spawn(move || {
                for arrival in arrivals {
                    let (channel, role, installed) = match arrival {
                        Arrival::Process(channel, ready) => {
                            (channel, FixturePrincipal::VisualProbe(app), Some(ready))
                        }
                        Arrival::Neighbor(channel, other) => {
                            (channel, FixturePrincipal::OtherApp(other), None)
                        }
                    };
                    let reader = std::thread::Builder::new().spawn_scoped(scope, move || {
                        // Acknowledge ownership before any Binder operation.
                        // The caller may be waiting inside the activity authority.
                        if installed.is_some_and(|ready| ready.send(()).is_err()) {
                            return;
                        }
                        if let Err(error) = serve(authority, channel, role, None, None, None) {
                            let _ = writeln!(
                                io::stderr(),
                                "later participant {}: {error}",
                                role.name()
                            );
                        }
                    });
                    if let Err(error) = reader {
                        // Dropping the closure closes the channel and cancels
                        // its rendezvous. Unrelated arrivals remain admissible.
                        let _ = writeln!(io::stderr(), "later participant thread: {error}");
                    }
                }
            });
        }
        let property_workers: Vec<_> = property_participants
            .into_iter()
            .map(|(channel, identity)| {
                let authority = &authority;
                let mut supervisor = if matches!(identity, FixturePrincipal::ServiceManager) {
                    artd.take()
                } else {
                    None
                };
                scope.spawn(move || {
                    serve_participant(channel, |name, value, durable| {
                        if matches!(identity, FixturePrincipal::ServiceManager) {
                            // Only the dedicated manager channel can request this interface.
                            if supervisor.is_none()
                                || name != b"ctl.interface_start"
                                || value != b"aidl/artd"
                                || !durable
                                || !matches!(authority.authorize_artd_start(), Ok(true))
                            {
                                return 0x20;
                            }
                            let started = activate_artd(&mut supervisor, |endpoint| {
                                std::thread::Builder::new().spawn_scoped(scope, move || {
                                    if let Err(error) = serve(
                                        authority,
                                        endpoint,
                                        FixturePrincipal::Artd,
                                        None,
                                        None,
                                        None,
                                    ) {
                                        let _ = writeln!(io::stderr(), "artd Binder: {error}");
                                    }
                                })?;
                                Ok(())
                            });
                            return match started {
                                Ok(()) => 0,
                                Err(error) => {
                                    let _ = writeln!(io::stderr(), "artd control: {error}");
                                    0x20
                                }
                            };
                        }
                        authority.set_session_property(identity, name, value, durable)
                    })
                })
            })
            .collect();
        let workers: Vec<_> = participants
            .into_iter()
            .enumerate()
            .map(|(index, (channel, identity, notification))| {
                let grant = if display.as_ref().is_some_and(|(owner, _)| *owner == index) {
                    display.take().map(|(_, value)| value)
                } else {
                    None
                };
                let authority = &authority;
                let property = property_channel.take();
                let manager_guard = property.as_ref().and_then(|_| manager_display.take());
                let client = match identity {
                    FixturePrincipal::VisualProbe(app) => {
                        visual_client.take_if(|(owner, _)| *owner == app)
                    }
                    _ => None,
                };
                scope.spawn(move || {
                    let _client = client;
                    let _manager = manager_guard;
                    let watch = suspend_watch(index, identity, observer);
                    serve_with_observer(
                        authority,
                        channel,
                        identity,
                        notification,
                        property,
                        grant,
                        watch,
                    )
                })
            })
            .collect();
        // Observe every fixed participant explicitly. Leaving a second panic
        // for thread::scope to propagate would bypass the transport verdict.
        let mut results = crate::core::contracts::completion::MonitorResults::new(Ok(()));
        for worker in workers {
            results.record("worker Binder interrompido", worker.join());
        }
        if let Some((endpoint, compositor)) = compositor {
            results.record("compositor Binder interrompido", compositor.join());
            results.record("canal do compositor Binder interrompido", endpoint.join());
        }
        for worker in property_workers {
            results.record("property service worker interrupted", worker.join());
        }
        results.finish()
    });
    result?;
    authority.finish_observation()
}

#[test]
fn local_channels_never_replace_or_revoke_a_process_membership() -> io::Result<()> {
    use crate::android::visual_fixture::VisualFixture;
    use FixturePrincipal::*;
    let (channel, _policy) = UnixStream::pair()?;
    let authority = Authority::new(channel, None)?;
    let pid = std::process::id();
    let (mut reader, mut writer) = UnixStream::pair()?;
    writer.write_all(&[1])?;
    reader.read_exact(&mut [0])?;
    let process = ProcessIdentity::of_peer(reader.as_fd())?;
    let _member = authority.members.join(process, Shell)?;
    let run = |role, claimed: u32| -> io::Result<()> {
        let (server, mut client) = UnixStream::pair()?;
        client.write_all(&claimed.to_le_bytes())?;
        client.shutdown(Shutdown::Write)?;
        serve(&authority, server, role, None, None, None)
    };
    for role in [HostedActivity(VisualFixture::Counter.app()), SurfaceFlinger] {
        assert_eq!(
            run(role, pid + 1).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        run(role, pid)?;
        assert!(matches!(
            authority.members.find(pid as i32).unwrap().principal,
            Shell
        ));
    }
    Ok(())
}

#[test]
fn netd_end_of_enumeration_keeps_transport_but_invalid_status_revokes_it() {
    use crate::android::netd::control::Request;
    let (client, mut server) = UnixStream::pair().unwrap();
    let remote = RemoteContext::new(client).unwrap();
    server
        .write_all(&[9, 8, 10, 0, 1, 0, 0, 0, 0, 0, 0, 0, 255])
        .unwrap();
    for kind in [
        io::ErrorKind::NotFound,
        io::ErrorKind::Unsupported,
        io::ErrorKind::StorageFull,
    ] {
        assert_eq!(
            remote
                .network_control(Request::FirstOwner(1))
                .unwrap_err()
                .kind(),
            kind
        );
    }
    assert_eq!(remote.network_control(Request::Open).unwrap(), 1);
    assert_eq!(
        remote.network_control(Request::Open).unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );
    assert!(remote.network_control(Request::Open).is_err());
}

#[test]
fn display_tokens_and_consumer_channels_are_scoped_to_the_admitted_session() {
    // The transport uses process-scoped endpoints and live descriptor
    // passing. Keep them separate from descriptor lifecycle tests.
    crate::shared::testing::isolated(
        module_path!(),
        "display_tokens_and_consumer_channels_are_scoped_to_the_admitted_session",
        || {
            for _ in 0..16 {
                verify_display_channels().unwrap();
            }
        },
    );
}

#[cfg(test)]
fn verify_display_channels() -> io::Result<()> {
    use crate::android::display::DisplayConfiguration;
    use std::thread;
    fn endpoint() -> io::Result<(RemoteContext, thread::JoinHandle<io::Result<()>>)> {
        let grant = crate::display::private_display(DisplayConfiguration::new(1080, 2400, 420)?)?;
        let (client, server) = UnixStream::pair()?;
        let remote = RemoteContext::new(client)?;
        Ok((
            remote,
            thread::spawn(move || {
                let (channel, _policy) = UnixStream::pair()?;
                let authority = Authority::new(channel, None)?;
                serve(
                    &authority,
                    server,
                    FixturePrincipal::SystemServer,
                    None,
                    None,
                    Some(grant),
                )
                .inspect_err(|e| eprintln!("endpoint error: {e}"))
            }),
        ))
    }
    fn submit(context: &RemoteContext, op: u8, descriptor: &[u8; 32]) -> io::Result<u8> {
        let mut body = [op; 17];
        body[1..].copy_from_slice(&descriptor[..16]);
        context.exchange(&body, |_, code| Ok(code))
    }
    fn pulse(client: &mut UnixStream) -> io::Result<()> {
        client.set_read_timeout(Some(Duration::from_secs(2)))?;
        // Mirror the guest's readiness-first consumption of this socket.
        // Require data, not a hangup, before requesting the full record.
        let queue = crate::platforms::fd_events::ReadQueue::new()?;
        queue.change(client.as_fd(), Some(1))?;
        client.write_all(&[1])?;
        let ready = queue.wait(1, Some(Duration::from_secs(2)))?;
        assert_eq!(ready.len(), 1);
        assert!(ready[0].token == 1 && !ready[0].error && !ready[0].hangup);
        let mut bytes = [0; 24];
        client
            .read_exact(&mut bytes)
            .unwrap_or_else(|err| panic!("pulse record {client:?}: {err}"));
        assert_ne!(&bytes[8..16], &[0; 8]);
        Ok(())
    }
    let (a, first) = endpoint()?;
    let (b, second) = endpoint()?;
    let left = a.display_descriptor()?;
    let right = b.display_descriptor()?;
    assert_eq!(&left[16..], &right[16..]);
    for op in [VERIFY_DISPLAY, REVOKE_DISPLAY] {
        assert_eq!(submit(&a, op, &right)?, 2);
        assert_eq!(submit(&b, op, &left)?, 2);
    }
    let mut pending = a.connect_display_vsync()?;
    let mut live = a.connect_display_vsync()?;
    let mut independent = b.connect_display_vsync()?;
    pending.write_all(&[1])?;
    drop(pending);
    pulse(&mut live)?;
    assert_eq!(submit(&a, REVOKE_DISPLAY, &left)?, 0);
    assert_eq!(submit(&a, VERIFY_DISPLAY, &left)?, 2);
    assert!(a.connect_display_vsync().is_err());
    assert_eq!(live.read(&mut [0])?, 0);
    pulse(&mut independent)?;
    let (c, third) = endpoint()?;
    assert_eq!(submit(&c, REVOKE_DISPLAY, &left)?, 2);
    pulse(&mut c.connect_display_vsync()?)?;
    // A descriptor without its acceptance marker must not survive.
    let (abandoned, worker) = endpoint()?;
    let mut stale = abandoned.exchange(&[CONNECT_DISPLAY_VSYNC], |socket, status| {
        assert_eq!(status, 0);
        let file = unix_rights::receive_marked_descriptor(socket.as_fd())?;
        let stream = UnixStream::from(OwnedFd::from(file));
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("timeout before abandonment");
        socket.write_all(&[0])?;
        Ok(stream)
    })?;
    assert_eq!(
        worker.join().unwrap().unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );
    assert_eq!(stale.read(&mut [0]).expect("abandoned stream EOF"), 0);
    pulse(&mut independent).expect("surviving consumer");
    drop((a, b, c));
    for worker in [first, second, third] {
        worker.join().unwrap()?;
    }
    Ok(())
}

/// Transport peer for the host client's synchronous callback refusal.
/// The outer request's buffer must remain untouched throughout.
#[cfg(test)]
pub(super) fn reentrant_peer(mut peer: UnixStream, slot: u32, dead: bool) -> io::Result<()> {
    peer.set_read_timeout(Some(Duration::from_secs(3)))?;
    let mut pid = [0; 4];
    peer.read_exact(&mut pid)?;
    assert_eq!(u32::from_le_bytes(pid), std::process::id());
    let mut call = [0; 21];
    peer.read_exact(&mut call)?;
    assert_eq!(call[0], CALL);
    assert!(parcel::read_parcel(&peer, ACCEPT_FDS)?.bytes.is_empty());
    peer.write_all(&[0])?;
    let receive = |peer: &mut UnixStream| -> io::Result<()> {
        let mut request = [0; 13];
        peer.read_exact(&mut request)?;
        assert_eq!(request[0], RECEIVE_OR_WAIT);
        assert_eq!(request[1..9], call[1..9]);
        assert_eq!(request[9..], slot.to_le_bytes());
        Ok(())
    };
    for code in [11, 12, 0] {
        receive(&mut peer)?;
        if code == 0 && dead {
            return peer.write_all(&[10]);
        }
        send_received(
            &mut peer,
            &ReceivedParcel {
                binder: 1,
                cookie: 1,
                code,
                pid: 77,
                uid: 1000,
                flags: 0,
                reply: code == 0,
                parcel: Parcel::new(vec![0; 4], Vec::new()),
                security_context: Vec::new(),
            },
        )?;
        let mut free = [0; 5];
        peer.read_exact(&mut free)?;
        assert_eq!(free, slot_frame(FREE_BUFFER, slot));
        peer.write_all(&[0])?;
        if code != 0 {
            let mut reply = [0; 21];
            peer.read_exact(&mut reply)?;
            assert_eq!(reply[0], REPLY);
            assert_eq!(reply[1..9], call[1..9]);
            assert_eq!(reply[9..17], [0; 8]);
            assert_eq!(reply[17..], parcel::STATUS_CODE.to_le_bytes());
            let status = parcel::read_parcel(&peer, parcel::STATUS_CODE)?;
            assert!(status.offsets.is_empty());
            assert_eq!(status.bytes, (-38i32).to_le_bytes());
            peer.write_all(&[0])?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;

/// A broker that allows every access, for tests of what runs over it.
#[cfg(test)]
pub(super) mod testing {
    use super::*;
    use std::{collections::HashMap, sync::Mutex};

    pub(in super::super) struct Session {
        authority: Arc<Authority>,
        endpoints: Mutex<HashMap<u32, (Arc<Endpoint>, UnixStream)>>,
    }

    #[track_caller]
    pub(in super::super) fn eventually_ok(condition: impl FnMut() -> bool) {
        crate::shared::testing::eventually(condition);
    }

    impl Session {
        pub(in super::super) fn new() -> io::Result<Self> {
            let (channel, mut policy) = UnixStream::pair()?;
            std::thread::spawn(move || {
                while parcel_query(&mut policy).is_ok() && policy.write_all(&[1]).is_ok() {}
            });
            Ok(Self {
                authority: Arc::new(Authority::direct(channel, None)?),
                endpoints: Mutex::default(),
            })
        }

        /// A participant with a process id of its own.
        pub(in super::super) fn open<'scope>(
            &self,
            scope: &'scope std::thread::Scope<'scope, '_>,
            role: FixturePrincipal,
            pid: u32,
        ) -> io::Result<super::super::Domain> {
            let endpoint = Endpoint::new(pid, role, None);
            let (mut server, client) = UnixStream::pair()?;
            let domain = super::super::Domain::remote(client, role)?;
            server.read_exact(&mut [0; 4])?;
            let entry = (endpoint.clone(), server.try_clone()?);
            self.endpoints.lock().unwrap().insert(pid, entry);
            let authority = self.authority.clone();
            scope.spawn(move || {
                let _ = serve_endpoint(&authority, &endpoint, server, None, false);
            });
            Ok(domain)
        }

        /// Hand a node of one participant to another, outside any call.
        pub(in super::super) fn give(&self, from: u32, node: u64, to: u32) -> io::Result<u32> {
            let endpoints = self.endpoints.lock().unwrap();
            let (mut writer, mut offsets) = (super::super::wire::Writer::default(), Vec::new());
            super::super::host_service::push_binder(&mut writer, &mut offsets, node);
            let mut parcel = Parcel::new(writer.bytes, offsets);
            parcel.transfer(&endpoints[&from].0, 1, &endpoints[&to].0, |_| Ok(true))?;
            let handle = super::super::wire::Reader::with_objects(&parcel.bytes, &parcel.offsets)
                .handle()?;
            // The receiver keeps one reference after the parcel is gone.
            endpoints[&to].0.change_reference(handle, 2)?;
            Ok(handle)
        }

        pub(in super::super) fn close(&self, pid: u32) {
            let _ = self.endpoints.lock().unwrap()[&pid]
                .1
                .shutdown(Shutdown::Both);
        }

        /// Lets the scope end, whatever happened inside it.
        pub(in super::super) fn guard(&self) -> impl Drop + '_ {
            struct Guard<'a>(&'a Session);
            impl Drop for Guard<'_> {
                fn drop(&mut self) {
                    let endpoints = self.0.endpoints.lock().unwrap_or_else(|e| e.into_inner());
                    for (_, channel) in endpoints.values() {
                        let _ = channel.shutdown(Shutdown::Both);
                    }
                }
            }
            Guard(self)
        }
    }

    fn parcel_query(policy: &mut UnixStream) -> io::Result<()> {
        let mut size = [0; 2];
        policy.read_exact(&mut size)?;
        policy.read_exact(&mut vec![0; usize::from(u16::from_le_bytes(size))])
    }
}
