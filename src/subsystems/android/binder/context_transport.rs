//! Transporte privado da posse do contexto Binder entre workers supervisionados.

use super::{
    ContextError, ContextNode, FixturePrincipal,
    domain::{AdmittedProcess, Authority, Lease},
    parcel::{
        self, ACCEPT_FDS, Caller, Delivery, Endpoint, Message, ONE_WAY, Parcel,
        ReceivedParcel,
    },
};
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
#[cfg(test)]
use admission::validate_activity_roles;
pub(crate) use admission::hosted_visual_app;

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

impl RemoteContext {
    pub(super) fn new(mut channel: UnixStream) -> io::Result<Self> {
        channel.peer_addr()?;
        channel.set_nonblocking(false)?;
        let timeout = Some(Duration::from_secs(3));
        channel.set_read_timeout(timeout)?;
        channel.set_write_timeout(timeout)?;
        // The trusted worker sends its native process identity before the ELF runs.
        channel.write_all(&std::process::id().to_le_bytes())?;
        Ok(Self {
            channel: Mutex::new(channel),
        })
    }

    /// Leave the domain. Whoever holds something of this participant sees it die.
    pub(super) fn disconnect(&self) {
        let channel = self.channel.lock().unwrap_or_else(|e| e.into_inner());
        let _ = channel.shutdown(Shutdown::Both);
    }

    pub(super) fn install(&self, node: ContextNode) -> Result<(), ContextError> {
        let mut message = [0; 21];
        message[0] = INSTALL;
        message[1..5].copy_from_slice(&node.flags.to_le_bytes());
        message[5..13].copy_from_slice(&node.binder.to_le_bytes());
        message[13..].copy_from_slice(&node.cookie.to_le_bytes());
        self.request(&message)
    }

    pub(super) fn release(&self) {
        let _ = self.request(&[RELEASE]);
    }

    pub(super) fn require_manager_policy(&self) -> io::Result<()> {
        self.exchange(&[REQUIRE_MANAGER_POLICY], |_, code| match code {
            0 => Ok(()),
            2 => Err(io::ErrorKind::PermissionDenied.into()),
            _ => Err(io::ErrorKind::Other.into()),
        })
    }

    pub(super) fn compute_access(&self, tid: i64, request: &[u8]) -> io::Result<Vec<u8>> {
        if request.len() > MAX_ACCESS_SIZE {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut frame = Vec::with_capacity(1 + 8 + 2 + request.len());
        frame.push(COMPUTE_ACCESS);
        frame.extend_from_slice(&tid.to_le_bytes());
        frame.extend_from_slice(&(request.len() as u16).to_le_bytes());
        frame.extend_from_slice(request);
        self.exchange(&frame, |channel, code| match code {
            0 => read_access_frame(channel),
            2 => Err(io::ErrorKind::PermissionDenied.into()),
            5 => Err(io::ErrorKind::InvalidInput.into()),
            _ => Err(io::ErrorKind::Other.into()),
        })
    }

    pub(super) fn network_control(
        &self,
        request: crate::android::netd::control::Request,
    ) -> io::Result<u64> {
        let mut frame = [NETWORK_CONTROL; 1 + crate::android::netd::control::FRAME];
        frame[1..].copy_from_slice(&request.encode());
        // A complete protocol error (including end of UID enumeration)
        // is a reply. Only a broken or malformed frame revokes transport.
        self.exchange(&frame, |channel, status| {
            use io::ErrorKind::*;
            let error = match status {
                0 => {
                    let mut value = [0; 8];
                    channel.read_exact(&mut value)?;
                    return Ok(Ok(u64::from_le_bytes(value)));
                }
                2 => PermissionDenied,
                4 => Other,
                5 => InvalidInput,
                6 => NotConnected,
                8 => Unsupported,
                9 => NotFound,
                10 => StorageFull,
                _ => return Err(InvalidData.into()),
            };
            Ok(Err(error.into()))
        })?
    }

    pub(super) fn display_descriptor(&self) -> io::Result<[u8; 32]> {
        self.exchange(&[DESCRIBE_DISPLAY], |channel, status| {
            if status != 0 {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            let mut descriptor = [0; 32];
            channel.read_exact(&mut descriptor)?;
            Ok(descriptor)
        })
    }

    pub(super) fn require_verity_policy(&self) -> io::Result<()> {
        self.exchange(&[REQUIRE_VERITY_POLICY], |_, code| match code {
            0 => Ok(()),
            2 => Err(io::ErrorKind::PermissionDenied.into()),
            _ => Err(io::ErrorKind::Other.into()),
        })
    }

    pub(super) fn watch_display(&self) -> io::Result<File> {
        self.exchange(&[WATCH_DISPLAY], |channel, code| match code {
            0 => unix_rights::receive_marked_descriptor(channel.as_fd()),
            2 => Err(io::ErrorKind::PermissionDenied.into()),
            _ => Err(io::ErrorKind::InvalidData.into()),
        })
    }

    pub(super) fn connect_zygote(&self) -> io::Result<UnixStream> {
        self.receive_stream(CONNECT_ZYGOTE)
    }

    pub(super) fn connect_lmkd(&self) -> io::Result<UnixStream> {
        self.receive_stream(CONNECT_LMKD)
    }

    pub(super) fn connect_display_vsync(&self) -> io::Result<UnixStream> {
        self.receive_stream(CONNECT_DISPLAY_VSYNC)
    }

    pub(super) fn display_refresh_hz(&self) -> io::Result<u32> {
        self.exchange(&[DISPLAY_REFRESH_HZ], |channel, status| {
            if status != 0 {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            let mut hz = [0; 4];
            channel.read_exact(&mut hz)?;
            Ok(u32::from_le_bytes(hz))
        })
    }

    pub(super) fn serve_lmkd(&self) -> io::Result<UnixStream> {
        self.receive_stream(SERVE_LMKD)
    }

    fn receive_stream(&self, request: u8) -> io::Result<UnixStream> {
        self.exchange(&[request], |channel, code| match code {
            0 => {
                let file = unix_rights::receive_marked_descriptor(channel.as_fd())?;
                if request == CONNECT_DISPLAY_VSYNC {
                    channel.write_all(&[CONNECT_DISPLAY_VSYNC])?;
                }
                Ok(UnixStream::from(OwnedFd::from(file)))
            }
            2 => Err(io::ErrorKind::PermissionDenied.into()),
            6 => Err(io::ErrorKind::NotConnected.into()),
            7 => Err(io::ErrorKind::WouldBlock.into()),
            _ => Err(io::ErrorKind::Other.into()),
        })
    }

    pub(super) fn admit_process(&self, pid: i32) -> io::Result<AdmittedProcess> {
        let mut frame = [ADMIT_PROCESS; 5];
        frame[1..].copy_from_slice(&pid.to_le_bytes());
        self.exchange(&frame, |channel, code| match code {
            0 => {
                let mut identity = [0; ProcessIdentity::SIZE];
                let mut len = [0];
                channel.read_exact(&mut identity)?;
                channel.read_exact(&mut len)?;
                let mut name = vec![0; usize::from(len[0])];
                channel.read_exact(&mut name)?;
                Ok(AdmittedProcess {
                    identity: ProcessIdentity::from_bytes(identity),
                    name: String::from_utf8(name).map_err(|_| io::ErrorKind::InvalidData)?,
                    ended: unix_rights::receive_marked_descriptor(channel.as_fd())?,
                })
            }
            2 => Err(io::ErrorKind::PermissionDenied.into()),
            6 => Err(io::ErrorKind::NotConnected.into()),
            _ => Err(io::ErrorKind::Other.into()),
        })
    }

    pub(super) fn suspend_blocker(&self, acquire: bool, name: &[u8]) -> io::Result<()> {
        let len = u8::try_from(name.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
        let opcode = match (name.is_empty(), acquire) {
            (true, true) => DISABLE_AUTO_SUSPEND,
            (true, false) => ENABLE_AUTO_SUSPEND,
            (false, true) => ACQUIRE_SUSPEND_BLOCKER,
            (false, false) => RELEASE_SUSPEND_BLOCKER,
        };
        let mut storage = [0; 2 + u8::MAX as usize];
        let frame = &mut storage[..2 + name.len()];
        frame[0] = opcode;
        frame[1] = len;
        frame[2..].copy_from_slice(name);
        self.exchange(frame, |_, code| match code {
            0 => Ok(()),
            2 => Err(io::ErrorKind::PermissionDenied.into()),
            5 => Err(io::ErrorKind::InvalidInput.into()),
            7 => Err(io::ErrorKind::WouldBlock.into()),
            _ => Err(io::ErrorKind::Other.into()),
        })
    }

    pub(super) fn submit_parcel(
        &self,
        tid: i64,
        reply: bool,
        handle: u32,
        code: u32,
        flags: u32,
        parcel: &Parcel,
    ) -> io::Result<()> {
        let mut frame = Vec::new();
        let encoded = parcel::encode_parcel(parcel, |size| {
            let mut header = [0; 21];
            header[0] = if reply { REPLY } else { CALL };
            header[1..9].copy_from_slice(&tid.to_le_bytes());
            header[9..13].copy_from_slice(&handle.to_le_bytes());
            header[13..17].copy_from_slice(&code.to_le_bytes());
            header[17..].copy_from_slice(&flags.to_le_bytes());
            frame.reserve_exact(header.len() + size);
            frame.extend_from_slice(&header);
            &mut frame
        });
        // Never send a partial request. Both error paths reach the same wipe.
        let result = encoded.and_then(|()| {
            self.exchange_with_file(&frame, Some(parcel), |_, code| match code {
                0 => Ok(()),
                2 => Err(io::ErrorKind::PermissionDenied.into()),
                5 => Err(io::ErrorKind::InvalidInput.into()),
                6 => Err(io::ErrorKind::NotConnected.into()),
                7 => Err(io::ErrorKind::WouldBlock.into()),
                _ => Err(io::ErrorKind::Other.into()),
            })
        });
        if parcel.clear || flags & parcel::CLEAR_BUF != 0 {
            parcel::wipe(&mut frame);
        }
        result
    }

    pub(super) fn thread_exit(&self, tid: i64) -> io::Result<()> {
        let mut frame = [0; 9];
        frame[0] = THREAD_EXIT;
        frame[1..].copy_from_slice(&tid.to_le_bytes());
        self.exchange(&frame, |_, status| {
            if status == 0 {
                Ok(())
            } else {
                Err(io::ErrorKind::InvalidData.into())
            }
        })
    }

    pub(super) fn receive_parcel(
        &self,
        tid: i64,
        slot: u32,
        nodes_only: bool,
        waitable: bool,
    ) -> io::Result<Option<Delivery>> {
        let mut frame = [0; 13];
        frame[0] = if nodes_only {
            NODE_WORK
        } else if waitable {
            RECEIVE_OR_WAIT
        } else {
            RECEIVE
        };
        frame[1..9].copy_from_slice(&tid.to_le_bytes());
        frame[9..].copy_from_slice(&slot.to_le_bytes());
        self.exchange(&frame, |channel, kind| {
            if kind == 7 {
                return Ok(None);
            }
            if waitable && kind == WAIT_FOR_WORK {
                return Ok(Some(Delivery::Wait(
                    unix_rights::receive_marked_descriptor(channel.as_fd())?,
                )));
            }
            if kind == NODE_WORK {
                let mut bytes = [0; 18];
                channel.read_exact(&mut bytes)?;
                return Ok(Some(Delivery::Node {
                    binder: u64::from_le_bytes(bytes[2..10].try_into().unwrap()),
                    cookie: u64::from_le_bytes(bytes[10..].try_into().unwrap()),
                    acquire: bytes[0],
                    release: bytes[1],
                }));
            }
            if kind == 10 {
                return Ok(Some(Delivery::DeadReply));
            }
            if matches!(kind, 11 | 12) {
                let mut cookie = [0; 8];
                channel.read_exact(&mut cookie)?;
                let cookie = u64::from_le_bytes(cookie);
                return Ok(Some(if kind == 11 {
                    Delivery::Death(cookie)
                } else {
                    Delivery::DeathCleared(cookie)
                }));
            }
            if !matches!(kind, 8 | 9) {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let mut metadata = [0; 32];
            channel.read_exact(&mut metadata)?;
            let word =
                |i| u32::from_le_bytes(metadata[i..i + 4].try_into().expect("metadado Binder"));
            let long =
                |i| u64::from_le_bytes(metadata[i..i + 8].try_into().expect("endereço Binder"));
            Ok(Some(Delivery::Parcel(ReceivedParcel {
                binder: long(0),
                cookie: long(8),
                code: word(16),
                pid: word(20),
                uid: word(24),
                flags: word(28),
                reply: kind == 9,
                parcel: parcel::read_parcel(channel, word(28))?,
                security_context: parcel::read_payload(channel)?,
            })))
        })
    }

    pub(super) fn looper_entered(&self) -> io::Result<()> {
        self.exchange(&[LOOPER_ENTERED], |_, code| match code {
            0 => Ok(()),
            _ => Err(io::ErrorKind::InvalidData.into()),
        })
    }

    pub(super) fn death_notification(
        &self,
        request: bool,
        handle: Option<u32>,
        cookie: u64,
    ) -> io::Result<()> {
        let mut frame = [0; 14];
        frame[0] = DEATH_WATCH;
        frame[1] = if request {
            1
        } else if handle.is_some() {
            2
        } else {
            3
        };
        frame[2..6].copy_from_slice(&handle.unwrap_or_default().to_le_bytes());
        frame[6..].copy_from_slice(&cookie.to_le_bytes());
        self.exchange(&frame, |_, result| match result {
            0 => Ok(()),
            5 => Err(io::ErrorKind::InvalidInput.into()),
            7 => Err(io::ErrorKind::WouldBlock.into()),
            _ => Err(io::ErrorKind::Other.into()),
        })
    }

    pub(super) fn acknowledge(&self, binder: u64, cookie: u64, kind: u8) -> io::Result<()> {
        let mut frame = [0; 18];
        frame[0] = ACK_NODE;
        frame[1] = kind;
        frame[2..10].copy_from_slice(&binder.to_le_bytes());
        frame[10..].copy_from_slice(&cookie.to_le_bytes());
        self.exchange(&frame, |_, status| match status {
            0 => Ok(()),
            5 => Err(io::ErrorKind::InvalidInput.into()),
            _ => Err(io::ErrorKind::InvalidData.into()),
        })
    }

    /// Whether the node is gone. `force` ends it for whoever holds it.
    pub(super) fn retire(&self, binder: u64, force: bool) -> io::Result<bool> {
        let mut frame = [0; 10];
        frame[0] = RETIRE_NODE;
        frame[1] = u8::from(force);
        frame[2..].copy_from_slice(&binder.to_le_bytes());
        self.exchange(&frame, |_, status| match status {
            0 => Ok(true),
            7 => Ok(false),
            2 => Err(io::ErrorKind::PermissionDenied.into()),
            _ => Err(io::ErrorKind::InvalidData.into()),
        })
    }

    pub(super) fn free_buffer(&self, slot: u32) -> io::Result<()> {
        self.exchange(&slot_frame(FREE_BUFFER, slot), |_, code| match code {
            0 => Ok(()),
            _ => Err(io::ErrorKind::Other.into()),
        })
    }

    pub(super) fn node_counts(&self, handle: u32) -> io::Result<(u32, u32)> {
        let mut frame = [NODE_COUNTS; 5];
        frame[1..].copy_from_slice(&handle.to_le_bytes());
        self.exchange(&frame, |channel, code| match code {
            0 => {
                let mut data = [0; 8];
                channel.read_exact(&mut data)?;
                Ok((
                    u32::from_le_bytes(data[..4].try_into().unwrap()),
                    u32::from_le_bytes(data[4..].try_into().unwrap()),
                ))
            }
            2 => Err(io::ErrorKind::PermissionDenied.into()),
            5 => Err(io::ErrorKind::InvalidInput.into()),
            _ => Err(io::ErrorKind::Other.into()),
        })
    }

    pub(super) fn change_reference(&self, handle: u32, operation: u8) -> io::Result<()> {
        let mut frame = [0; 6];
        frame[0] = CHANGE_REFERENCE;
        frame[1] = operation;
        frame[2..].copy_from_slice(&handle.to_le_bytes());
        self.exchange(&frame, |_, code| match code {
            0 => Ok(()),
            5 => Err(io::ErrorKind::InvalidInput.into()),
            _ => Err(io::ErrorKind::Other.into()),
        })
    }

    fn request(&self, request: &[u8]) -> Result<(), ContextError> {
        match self.exchange(request, |_, code| Ok(code)) {
            Ok(0) => Ok(()),
            Ok(1) => Err(ContextError::Busy),
            Ok(2) => Err(ContextError::Denied),
            Ok(3) => Err(ContextError::DifferentUid),
            _ => Err(ContextError::PolicyUnavailable),
        }
    }

    fn exchange<T>(
        &self,
        request: &[u8],
        read_response: impl FnOnce(&mut UnixStream, u8) -> io::Result<T>,
    ) -> io::Result<T> {
        self.exchange_with_file(request, None, read_response)
    }

    fn exchange_with_file<T>(
        &self,
        request: &[u8],
        parcel: Option<&Parcel>,
        read_response: impl FnOnce(&mut UnixStream, u8) -> io::Result<T>,
    ) -> io::Result<T> {
        let mut channel = self.channel.lock().map_err(|_| io::ErrorKind::Other)?;
        let mut result = [0];
        if let Err(error) = channel
            .write_all(request)
            .and_then(|()| {
                parcel.map_or(Ok(()), |parcel| send_parcel_files(channel.as_fd(), parcel))
            })
            .and_then(|()| channel.read_exact(&mut result))
        {
            // Revokes any lease on the broker side if delivery is ambiguous.
            let _ = channel.shutdown(Shutdown::Both);
            // The real driver outlives its clients, so r1 servicemanager
            // retries a failed read forever. Without a supervisor nobody
            // would ever stop it.
            if process::supervisor_gone() {
                process::exit_worker(3);
            }
            return Err(error);
        }
        let response = read_response(&mut channel, result[0]);
        if let Err(error) = &response {
            // After success, a timeout reading the body is not a complete
            // WouldBlock reply. Receive operations encode no work as Ok(None),
            // so every error there also leaves the stream untrustworthy.
            let receiving = matches!(
                request.first().copied(),
                Some(RECEIVE | RECEIVE_OR_WAIT | NODE_WORK)
            );
            let refusal = matches!(
                error.kind(),
                io::ErrorKind::InvalidInput
                    | io::ErrorKind::PermissionDenied
                    | io::ErrorKind::NotConnected
                    | io::ErrorKind::WouldBlock
                    | io::ErrorKind::Other
            );
            if result[0] != 0 && !receiving && refusal {
                return response;
            }
            let _ = channel.shutdown(Shutdown::Both);
        }
        response
    }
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

// The supervisor serializes starts and owns the child. Each generation gets
// a fresh Binder connection. A live child retains its original endpoint.
fn request_artd(mut control: &UnixStream) -> io::Result<Option<UnixStream>> {
    control.set_read_timeout(Some(Duration::from_secs(2)))?;
    control.set_write_timeout(Some(Duration::from_secs(2)))?;
    let (server, client) = UnixStream::pair()?;
    unix_rights::send_marked_file(control.as_fd(), &File::from(OwnedFd::from(client)))?;
    let mut reply = [0];
    if let Err(error) = control.read_exact(&mut reply) {
        let _ = control.shutdown(Shutdown::Both);
        return Err(error);
    }
    match reply {
        [1] => Ok(Some(server)),
        [2] => Ok(None),
        _ => Err(io::Error::other("artd launch refused")),
    }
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
    Process(UnixStream),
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
            if std::env::var_os("AETHER_STARTUP_MARKS").as_deref() == Some("1".as_ref()) {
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
                    let (channel, role) = match arrival {
                        Arrival::Process(channel) => (channel, FixturePrincipal::VisualProbe(app)),
                        Arrival::Neighbor(channel, other) => {
                            (channel, FixturePrincipal::OtherApp(other))
                        }
                    };
                    scope.spawn(move || {
                        if let Err(error) = serve(authority, channel, role, None, None, None) {
                            eprintln!("later participant {}: {error}", role.name());
                        }
                    });
                }
            });
        }
        let property_workers: Vec<_> = property_participants
            .into_iter()
            .map(|(channel, identity)| {
                let authority = &authority;
                let supervisor = if matches!(identity, FixturePrincipal::ServiceManager) {
                    artd.take()
                } else {
                    None
                };
                scope.spawn(move || {
                    serve_participant(channel, |name, value, durable| {
                        if matches!(identity, FixturePrincipal::ServiceManager) {
                            // Only the dedicated manager channel can request this interface.
                            let Some(control) = supervisor.as_ref() else {
                                return 0x20;
                            };
                            if name != b"ctl.interface_start"
                                || value != b"aidl/artd"
                                || !durable
                                || !matches!(authority.authorize_artd_start(), Ok(true))
                            {
                                return 0x20;
                            }
                            return match request_artd(control) {
                                Ok(Some(endpoint)) => {
                                    scope.spawn(move || {
                                        if let Err(error) = serve(
                                            authority,
                                            endpoint,
                                            FixturePrincipal::Artd,
                                            None,
                                            None,
                                            None,
                                        ) {
                                            eprintln!("artd Binder: {error}");
                                        }
                                    });
                                    0
                                }
                                Ok(None) => 0,
                                Err(error) => {
                                    eprintln!("artd control: {error}");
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
        for worker in workers {
            worker
                .join()
                .map_err(|_| io::Error::other("worker Binder interrompido"))??;
        }
        if let Some((endpoint, compositor)) = compositor {
            compositor
                .join()
                .map_err(|_| io::Error::other("compositor Binder interrompido"))??;
            endpoint
                .join()
                .map_err(|_| io::Error::other("canal do compositor Binder interrompido"))??;
        }
        for worker in property_workers {
            worker
                .join()
                .map_err(|_| io::Error::other("property service worker interrupted"))??;
        }
        Ok(())
    });
    result?;
    authority.finish_observation()
}

fn serve(
    authority: &Authority,
    channel: UnixStream,
    identity: FixturePrincipal,
    notification: Option<[OwnedFd; 2]>,
    property: Option<ManagerChannel>,
    display: Option<crate::android::display::PrivateDisplay>,
) -> io::Result<()> {
    serve_with_observer(
        authority,
        channel,
        identity,
        notification,
        property,
        display,
        None,
    )
}

fn serve_with_observer(
    authority: &Authority,
    mut channel: UnixStream,
    identity: FixturePrincipal,
    notification: Option<[OwnedFd; 2]>,
    property: Option<ManagerChannel>,
    display: Option<crate::android::display::PrivateDisplay>,
    watch: Option<SuspendWatch<'_>>,
) -> io::Result<()> {
    let mut pid = [0; 4];
    // The session can cancel a participant before its trusted worker starts.
    // EOF after part of a handshake still signals a malformed channel.
    let first = loop {
        match channel.read(&mut pid[..1]) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => break result?,
        }
    };
    if first == 0 {
        return Ok(());
    }
    channel.read_exact(&mut pid[1..])?;
    let pid = u32::from_le_bytes(pid);
    if pid == 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // Read the handshake before asking Darwin which process wrote it.
    let peer = ProcessIdentity::of_peer(channel.as_fd())
        .ok()
        .filter(|peer| peer.pid() == pid);
    let membership = match identity {
        // Both endpoints run inside this supervisor. Neither owns its PID
        // in the guest process table or needs a process-exit pipe.
        FixturePrincipal::HostedActivity(_)
        | FixturePrincipal::SurfaceFlinger
        | FixturePrincipal::OtherApp(_) => {
            if peer.is_none() || pid != std::process::id() {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            None
        }
        _ => peer
            .map(|process| authority.members.join(process, identity))
            .transpose()?,
    };
    let endpoint = Endpoint::new(pid, identity, notification);
    let Some(property) = property else {
        return run_endpoint(
            authority,
            &endpoint,
            channel,
            display,
            membership.is_some(),
            watch,
        );
    };
    // Only the first, validated ServiceManager receives the property channel.
    let revoke = property.socket.try_clone()?;
    std::thread::scope(|scope| {
        let publisher = scope.spawn(|| property.serve(|| authority.publish_readiness(&endpoint)));
        let result = serve_endpoint(authority, &endpoint, channel, display, membership.is_some());
        let _ = revoke.shutdown(Shutdown::Both);
        let publication = publisher
            .join()
            .map_err(|_| io::Error::other("publicador de prontidão interrompido"))?;
        result.and(publication)
    })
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

fn serve_endpoint(
    authority: &Authority,
    endpoint: &std::sync::Arc<Endpoint>,
    channel: UnixStream,
    display: Option<crate::android::display::PrivateDisplay>,
    authenticated: bool,
) -> io::Result<()> {
    run_endpoint(authority, endpoint, channel, display, authenticated, None)
}

fn run_endpoint(
    authority: &Authority,
    endpoint: &std::sync::Arc<Endpoint>,
    mut channel: UnixStream,
    mut display: Option<crate::android::display::PrivateDisplay>,
    authenticated: bool,
    watch: Option<SuspendWatch<'_>>,
) -> io::Result<()> {
    let netd = crate::android::netd::control::Peer::default();
    let identity = endpoint.principal;
    // Construct after the handshake. Keep the owner in this frame until
    // endpoint cleanup has finished, including a failed reply after commit.
    let mut blockers = match watch {
        Some((ordinal, observe)) => {
            let mut sequence = 0u64;
            Blockers::Observed(ObservedBlockers::new(move |snapshot| {
                if let Some(next) = sequence.checked_add(1) {
                    sequence = next;
                    observe(ordinal, next, snapshot);
                }
            }))
        }
        None => Blockers::Plain(SuspendBlockers::default()),
    };
    let mut stacks = BTreeMap::<i64, Vec<TransactionFrame>>::new();
    let mut received_slots = BTreeMap::<u32, Vec<parcel::BufferReference>>::new();
    let mut asynchronous_caller = None;
    let mut lease: Option<Lease> = None;
    let mut lmkd = false;
    let mut zygote = None;
    let mut opcode = [0];
    let result = (|| -> io::Result<()> {
        // Only disconnects on replies to this worker end its session normally.
        // Admission, policy-service and malformed-input errors still propagate.
        let reply = |result: io::Result<()>| -> io::Result<bool> {
            match result {
                Ok(()) => Ok(true),
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::BrokenPipe
                            | io::ErrorKind::ConnectionReset
                            | io::ErrorKind::NotConnected
                    ) =>
                {
                    Ok(false)
                }
                Err(error) => Err(error),
            }
        };
        while let Ok(()) = channel.read_exact(&mut opcode) {
            // The worker obtains this TID from its attached Linux thread.
            let tid = if matches!(
                opcode[0],
                COMPUTE_ACCESS | CALL | REPLY | RECEIVE | RECEIVE_OR_WAIT | NODE_WORK | THREAD_EXIT
            ) {
                let mut bytes = [0; 8];
                channel.read_exact(&mut bytes)?;
                let tid = i64::from_le_bytes(bytes);
                if tid <= 0 {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                tid
            } else {
                0
            };
            let code = match opcode[0] {
                THREAD_EXIT => {
                    notify_frames(endpoint, stacks.remove(&tid).into_iter().flatten());
                    for message in endpoint.cancel_thread(tid)? {
                        notify_undelivered(endpoint, message);
                    }
                    if let Some((_, thread, _)) = &mut asynchronous_caller
                        && *thread == tid
                    {
                        *thread = 0;
                    }
                    0
                }
                NETWORK_CONTROL => {
                    let mut data = [0; crate::android::netd::control::FRAME];
                    channel.read_exact(&mut data)?;
                    let result =
                        crate::android::netd::control::Request::decode(data).and_then(|request| {
                            if !authenticated {
                                return Err(io::ErrorKind::PermissionDenied.into());
                            }
                            authority.network.apply(identity, &netd, request)
                        });
                    match result {
                        Ok(value) => {
                            let mut frame = [0; 9];
                            frame[1..].copy_from_slice(&value.to_le_bytes());
                            if !reply(channel.write_all(&frame))? {
                                break;
                            }
                            continue;
                        }
                        Err(error) if error.kind() == io::ErrorKind::Unsupported => 8,
                        Err(error) if error.kind() == io::ErrorKind::NotFound => 9,
                        Err(error) if error.kind() == io::ErrorKind::StorageFull => 10,
                        Err(error) => policy_error(error),
                    }
                }
                DESCRIBE_DISPLAY => {
                    if let Some(grant) = display.as_ref().filter(|g| g.active()) {
                        let mut frame = [0; 33];
                        frame[1..].copy_from_slice(&grant.descriptor());
                        if !reply(channel.write_all(&frame))? {
                            break;
                        }
                        continue;
                    }
                    2
                }
                REQUIRE_VERITY_POLICY => authority
                    .require_verity_policy(identity)
                    .map_or_else(policy_error, |()| 0),
                WATCH_DISPLAY => {
                    if let Some(grant) = display.as_ref().filter(|g| g.active()) {
                        if !reply(channel.write_all(&[0]).and_then(|()| {
                            unix_rights::send_marked_file(channel.as_fd(), grant.disconnection())
                        }))? {
                            break;
                        }
                        continue;
                    }
                    2
                }
                CONNECT_DISPLAY_VSYNC => {
                    let stream = display
                        .as_ref()
                        .ok_or(io::ErrorKind::PermissionDenied.into())
                        .and_then(|grant| grant.connect_vsync());
                    match stream {
                        Ok(stream) => {
                            // Keep a local owner while the socket exists only as
                            // SCM_RIGHTS in transit. Serialize acceptance on the
                            // already private request channel, not on each pulse.
                            let owner = File::from(OwnedFd::from(stream));
                            if !reply(channel.write_all(&[0]).and_then(|()| {
                                unix_rights::send_marked_file(channel.as_fd(), &owner)
                            }))? {
                                break;
                            }
                            let previous = channel.read_timeout()?;
                            channel.set_read_timeout(Some(Duration::from_secs(3)))?;
                            let mut ack = [0];
                            channel.read_exact(&mut ack)?;
                            channel.set_read_timeout(previous)?;
                            if ack != [CONNECT_DISPLAY_VSYNC] {
                                return Err(io::ErrorKind::InvalidData.into());
                            }
                            drop(owner);
                            continue;
                        }
                        Err(error) => policy_error(error),
                    }
                }
                DISPLAY_REFRESH_HZ => {
                    if let Some(hz) = display.as_ref().and_then(|grant| grant.refresh_hz()) {
                        let mut frame = [0; 5];
                        frame[1..].copy_from_slice(&hz.to_le_bytes());
                        if !reply(channel.write_all(&frame))? {
                            break;
                        }
                        continue;
                    }
                    2
                }
                CONNECT_ZYGOTE | CONNECT_LMKD | SERVE_LMKD => {
                    let granted = if opcode[0] == CONNECT_ZYGOTE {
                        if let Some(control) = &authority.activity_launch
                            && authenticated
                            && authority.authorize_zygote(endpoint)?
                        {
                            crate::android::zygote::Connection::open(&mut zygote, control)
                                .map(OwnedFd::from)
                        } else {
                            Err(io::ErrorKind::PermissionDenied.into())
                        }
                    } else if opcode[0] == CONNECT_LMKD {
                        authority.connect_lmkd(endpoint)
                    } else {
                        authority.serve_lmkd(identity)
                    };
                    match granted {
                        Ok(stream) => {
                            lmkd |= opcode[0] == SERVE_LMKD;
                            if !reply(channel.write_all(&[0]).and_then(|()| {
                                unix_rights::send_marked_file(channel.as_fd(), &stream.into())
                            }))? {
                                break;
                            }
                            continue;
                        }
                        Err(error) => policy_error(error),
                    }
                }
                ADMIT_PROCESS => {
                    let mut pid = [0; 4];
                    channel.read_exact(&mut pid)?;
                    match authority.admit_process(identity, i32::from_le_bytes(pid)) {
                        Ok(member) => {
                            let name = member.principal.name();
                            let mut frame = vec![0];
                            frame.extend_from_slice(&member.identity.to_bytes());
                            frame.push(name.len() as u8);
                            frame.extend_from_slice(name.as_bytes());
                            if !reply(channel.write_all(&frame).and_then(|()| {
                                unix_rights::send_marked_file(channel.as_fd(), &member.ended)
                            }))? {
                                break;
                            }
                            continue;
                        }
                        Err(error) => policy_error(error),
                    }
                }
                VERIFY_DISPLAY | REVOKE_DISPLAY => {
                    let mut id = [0; 16];
                    channel.read_exact(&mut id)?;
                    if !display
                        .as_ref()
                        .is_some_and(|grant| grant.active() && grant.owns(&id))
                    {
                        2
                    } else {
                        if opcode[0] == REVOKE_DISPLAY {
                            display.take();
                        }
                        0
                    }
                }
                ACQUIRE_SUSPEND_BLOCKER
                | RELEASE_SUSPEND_BLOCKER
                | DISABLE_AUTO_SUSPEND
                | ENABLE_AUTO_SUSPEND => {
                    let mut len = [0];
                    channel.read_exact(&mut len)?;
                    let mut name = vec![0; usize::from(len[0])];
                    channel.read_exact(&mut name)?;
                    let lockout = matches!(opcode[0], DISABLE_AUTO_SUSPEND | ENABLE_AUTO_SUSPEND);
                    let acquire =
                        matches!(opcode[0], ACQUIRE_SUSPEND_BLOCKER | DISABLE_AUTO_SUSPEND);
                    // Release is always available to the owning endpoint, even if policy
                    // becomes unavailable after acquisition.
                    let allowed = if lockout != name.is_empty() {
                        Err(io::ErrorKind::InvalidInput.into())
                    } else if !matches!(identity, FixturePrincipal::SystemServer) {
                        Err(io::ErrorKind::PermissionDenied.into())
                    } else if acquire {
                        authority.authorize_suspend_blocker(identity)
                    } else {
                        Ok(())
                    };
                    match allowed.and_then(|()| blockers.change(acquire, &name)) {
                        Ok(()) => 0,
                        Err(error) => {
                            if error.kind() == io::ErrorKind::Other {
                                eprintln!("suspend blocker: {error}");
                            }
                            policy_error(error)
                        }
                    }
                }
                INSTALL => {
                    let mut data = [0; 20];
                    channel.read_exact(&mut data)?;
                    let node = ContextNode {
                        flags: u32::from_le_bytes(data[..4].try_into().expect("flags do nó")),
                        binder: u64::from_le_bytes(data[4..12].try_into().expect("endereço do nó")),
                        cookie: u64::from_le_bytes(data[12..].try_into().expect("cookie do nó")),
                    };
                    match authority.install_context(node, identity, Some(endpoint)) {
                        Ok(owned) => {
                            lease = Some(owned);
                            0
                        }
                        Err(ContextError::Busy) => 1,
                        Err(ContextError::Denied) => 2,
                        Err(ContextError::DifferentUid) => 3,
                        Err(ContextError::PolicyUnavailable) => 4,
                    }
                }
                RELEASE => {
                    authority.revoke(lease.take());
                    received_slots.clear();
                    asynchronous_caller = None;
                    notify_dead(
                        endpoint,
                        false,
                        std::mem::take(&mut stacks).into_values().flatten(),
                    );
                    0
                }
                LOOPER_ENTERED => {
                    endpoint.mark_looper_entered();
                    0
                }
                REQUIRE_MANAGER_POLICY => authority
                    .require_manager_policy(identity)
                    .map_or_else(policy_error, |()| 0),
                COMPUTE_ACCESS => {
                    let request = read_access_frame(&mut channel)?;
                    match authority.compute_access(
                        &request,
                        identity,
                        stacks
                            .get(&tid)
                            .and_then(|frames| frames.last())
                            .and_then(TransactionFrame::caller)
                            .map(|peer| peer.endpoint.principal)
                            .or_else(|| {
                                asynchronous_caller
                                    .filter(|(_, thread, _)| *thread == tid)
                                    .map(|(_, _, principal)| principal)
                            }),
                    ) {
                        Ok(result) => {
                            let mut frame = Vec::with_capacity(3 + result.len());
                            frame.push(0);
                            frame.extend_from_slice(&(result.len() as u16).to_le_bytes());
                            frame.extend_from_slice(&result);
                            if !reply(channel.write_all(&frame))? {
                                break;
                            }
                            continue;
                        }
                        Err(error) => policy_error(error),
                    }
                }
                CALL | REPLY => {
                    let mut numbers = [0; 12];
                    channel.read_exact(&mut numbers)?;
                    let handle = u32::from_le_bytes(numbers[..4].try_into().unwrap());
                    let code = u32::from_le_bytes(numbers[4..8].try_into().unwrap());
                    let flags = u32::from_le_bytes(numbers[8..].try_into().unwrap());
                    let parcel = parcel::read_parcel(&channel, flags)?;
                    let transactions = stacks.entry(tid).or_default();
                    let outcome = if !parcel::valid_transaction_flags(flags, opcode[0] == REPLY) {
                        Err(io::ErrorKind::InvalidInput.into())
                    } else if opcode[0] == CALL {
                        if transactions.len() >= MAX_CHAIN_DEPTH {
                            Err(io::ErrorKind::WouldBlock.into())
                        } else {
                            let transaction = Arc::new(());
                            let caller = transactions.last().and_then(TransactionFrame::caller);
                            authority
                                .send_call(
                                    Caller {
                                        endpoint: endpoint.clone(),
                                        tid,
                                        transaction: Arc::downgrade(&transaction),
                                        profile_request: false,
                                        settings_read: false,
                                        window_add: false,
                                        provider_file: false,
                                        allocate_graphics: false,
                                        lookup: None,
                                        capture: None,
                                    },
                                    handle,
                                    code,
                                    flags,
                                    parcel,
                                    caller,
                                )
                                .map(|target| {
                                    if flags & ONE_WAY == 0 {
                                        transactions
                                            .push(TransactionFrame::Outbound(target, transaction));
                                    }
                                })
                        }
                    } else if let Some(TransactionFrame::Inbound(reply, allows_files)) =
                        transactions.last()
                    {
                        authority
                            .send_reply(
                                endpoint,
                                tid,
                                reply,
                                flags & parcel::STATUS_CODE != 0,
                                parcel,
                                *allows_files,
                            )
                            .map(|()| {
                                transactions.pop();
                            })
                    } else {
                        Err(io::ErrorKind::InvalidInput.into())
                    };
                    outcome.map_or_else(policy_error, |()| 0)
                }
                RECEIVE | RECEIVE_OR_WAIT | NODE_WORK => {
                    let nodes_only = opcode[0] == NODE_WORK;
                    let slot = read_slot(&mut channel)?;
                    if !nodes_only && received_slots.contains_key(&slot) {
                        return Err(io::ErrorKind::InvalidData.into());
                    }
                    let transactions = stacks.entry(tid).or_default();
                    let mut wake = None;
                    let external = (opcode[0] == RECEIVE_OR_WAIT).then_some(&mut wake);
                    match endpoint.receive(!nodes_only, external, |message| {
                        if let Message::NodeWork(_, target) = message {
                            return target.is_none_or(|target| target == tid);
                        }
                        if nodes_only {
                            return false;
                        }
                        if asynchronous_caller.is_some()
                            && matches!(message, Message::Call(call) if call.flags & ONE_WAY != 0)
                        {
                            return false;
                        }
                        eligible_transaction(transactions.last(), transactions.len(), message)
                    })? {
                        Some(Message::Call(mut call)) => {
                            late_pickup(endpoint, tid, &call);
                            received_slots
                                .insert(slot, std::mem::take(&mut call.parcel.references));
                            let node = call.target;
                            let one_way = call.flags & ONE_WAY != 0;
                            let record = ReceivedParcel {
                                binder: node.binder,
                                cookie: node.cookie,
                                code: call.code,
                                flags: call.flags,
                                pid: if one_way { 0 } else { call.reply.endpoint.pid },
                                uid: call.reply.endpoint.principal.uid(),
                                reply: false,
                                parcel: call.parcel,
                                security_context: if node.flags & 0x1000 == 0 {
                                    Vec::new()
                                } else {
                                    let mut sid =
                                        call.reply.endpoint.principal.context().as_bytes().to_vec();
                                    sid.push(0);
                                    sid
                                },
                            };
                            if one_way {
                                asynchronous_caller =
                                    Some((slot, tid, call.reply.endpoint.principal));
                            } else {
                                transactions.push(TransactionFrame::Inbound(
                                    call.reply,
                                    call.flags & ACCEPT_FDS != 0,
                                ));
                            }
                            if !reply(send_received(&mut channel, &record))? {
                                break;
                            }
                            continue;
                        }
                        Some(Message::Reply {
                            flags, mut parcel, ..
                        }) => {
                            transactions.pop();
                            received_slots.insert(slot, std::mem::take(&mut parcel.references));
                            let record = ReceivedParcel {
                                binder: 0,
                                cookie: 0,
                                code: 0,
                                flags,
                                pid: 0,
                                uid: 0,
                                reply: true,
                                parcel,
                                security_context: Vec::new(),
                            };
                            if !reply(send_received(&mut channel, &record))? {
                                break;
                            }
                            continue;
                        }
                        Some(Message::NodeWork(object, _)) => {
                            let (acquire, release) = object.take_transitions();
                            let mut frame = vec![NODE_WORK, acquire, release];
                            frame.extend_from_slice(&object.node.binder.to_le_bytes());
                            frame.extend_from_slice(&object.node.cookie.to_le_bytes());
                            if !reply(channel.write_all(&frame))? {
                                break;
                            }
                            continue;
                        }
                        Some(Message::Death(cookie)) => {
                            if !reply(send_death(&mut channel, 11, cookie))? {
                                break;
                            }
                            continue;
                        }
                        Some(Message::DeathCleared(cookie)) => {
                            if !reply(send_death(&mut channel, 12, cookie))? {
                                break;
                            }
                            endpoint.forget_watch(cookie);
                            continue;
                        }
                        Some(Message::Dead(_, _)) => {
                            transactions.pop();
                            10
                        }
                        None => {
                            if let Some(reader) = wake {
                                if !reply(channel.write_all(&[WAIT_FOR_WORK]).and_then(|()| {
                                    unix_rights::send_marked_file(channel.as_fd(), &reader)
                                }))? {
                                    break;
                                }
                                continue;
                            }
                            7
                        }
                    }
                }
                FREE_BUFFER => {
                    let slot = read_slot(&mut channel)?;
                    let Some(references) = received_slots.remove(&slot) else {
                        return Err(io::ErrorKind::InvalidData.into());
                    };
                    drop(references);
                    if asynchronous_caller.is_some_and(|(owner, _, _)| owner == slot) {
                        asynchronous_caller = None;
                        endpoint.wake_readers();
                    }
                    0
                }
                ACK_NODE => {
                    let mut bytes = [0; 17];
                    channel.read_exact(&mut bytes)?;
                    match bytes[0] {
                        super::WEAK | super::STRONG => endpoint
                            .acknowledge(
                                u64::from_le_bytes(bytes[1..9].try_into().unwrap()),
                                u64::from_le_bytes(bytes[9..].try_into().unwrap()),
                                bytes[0],
                            )
                            .map_or_else(policy_error, |()| 0),
                        _ => 5,
                    }
                }
                RETIRE_NODE => {
                    let mut data = [0; 9];
                    channel.read_exact(&mut data)?;
                    let binder = u64::from_le_bytes(data[1..].try_into().unwrap());
                    // A guest process ends its nodes by dying, as on Linux.
                    if !matches!(identity, FixturePrincipal::OtherApp(_)) {
                        2
                    } else if endpoint.retire(binder, data[0] != 0) {
                        0
                    } else {
                        7
                    }
                }
                NODE_COUNTS => {
                    let mut handle = [0; 4];
                    channel.read_exact(&mut handle)?;
                    if !authority.owns_context(endpoint) {
                        2
                    } else if let Ok(object) = endpoint.object(u32::from_le_bytes(handle)) {
                        let (strong, weak) = object.node_counts()?;
                        let mut data = [0; 9];
                        data[1..5].copy_from_slice(&strong.to_le_bytes());
                        data[5..].copy_from_slice(&weak.to_le_bytes());
                        if !reply(channel.write_all(&data))? {
                            break;
                        }
                        continue;
                    } else {
                        5
                    }
                }
                CHANGE_REFERENCE => {
                    let mut data = [0; 5];
                    channel.read_exact(&mut data)?;
                    let handle = u32::from_le_bytes(data[1..].try_into().unwrap());
                    endpoint
                        .change_reference(handle, data[0])
                        .map_or_else(policy_error, |()| 0)
                }
                DEATH_WATCH => {
                    let mut data = [0; 13];
                    channel.read_exact(&mut data)?;
                    let handle = u32::from_le_bytes(data[1..5].try_into().unwrap());
                    let cookie = u64::from_le_bytes(data[5..].try_into().unwrap());
                    match data[0] {
                        1 => endpoint.watch_death(handle, cookie),
                        2 => endpoint.update_watch(Some(handle), cookie),
                        3 => endpoint.update_watch(None, cookie),
                        _ => Err(io::ErrorKind::InvalidInput.into()),
                    }
                    .map_or_else(policy_error, |()| 0)
                }
                _ => return Err(io::ErrorKind::InvalidData.into()),
            };
            if stacks.get(&tid).is_some_and(Vec::is_empty) {
                stacks.remove(&tid);
            }
            if !reply(channel.write_all(&[code]))? {
                break;
            }
        }
        Ok(())
    })();
    // EOF or a broken reply drops the lease even when the worker died abruptly.
    if lease.is_some() {
        eprintln!("binder context authority: owner disconnected");
    }
    authority.revoke(lease.take());
    if lmkd {
        authority.retire_lmkd();
    }
    received_slots.clear();
    notify_dead(endpoint, true, stacks.into_values().flatten());
    endpoint.revoke_exports();
    result
}

fn send_death(channel: &mut UnixStream, status: u8, cookie: u64) -> io::Result<()> {
    let mut frame = [0; 9];
    frame[0] = status;
    frame[1..].copy_from_slice(&cookie.to_le_bytes());
    channel.write_all(&frame)
}

fn send_parcel_files(fd: std::os::fd::BorrowedFd<'_>, parcel: &Parcel) -> io::Result<()> {
    if let Some(file) = &parcel.file {
        unix_rights::send_marked_file(fd, file)?;
    }
    if let Some(reader) = &parcel.graphics_reader {
        unix_rights::send_marked_file(fd, reader)?;
    }
    if let Some(credit) = &parcel.graphics_credit {
        unix_rights::send_marked_file(fd, credit)?;
    }
    if let Some(pair) = &parcel.tube {
        for file in pair {
            unix_rights::send_marked_file(fd, file)?;
        }
    }
    Ok(())
}

fn send_received(channel: &mut UnixStream, parcel: &ReceivedParcel) -> io::Result<()> {
    let mut header = [0; 33];
    header[0] = if parcel.reply { 9 } else { 8 };
    header[1..9].copy_from_slice(&parcel.binder.to_le_bytes());
    header[9..17].copy_from_slice(&parcel.cookie.to_le_bytes());
    header[17..21].copy_from_slice(&parcel.code.to_le_bytes());
    header[21..25].copy_from_slice(&parcel.pid.to_le_bytes());
    header[25..29].copy_from_slice(&parcel.uid.to_le_bytes());
    header[29..33].copy_from_slice(&parcel.flags.to_le_bytes());
    use std::io::IoSlice;
    let p = &parcel.parcel;
    let context = parcel.security_context.as_slice();
    parcel::with_layout(p, |prefix, len, suffix| {
        let size = len.to_le_bytes();
        let context_size = parcel::payload_len(context)?.to_le_bytes();
        let mut parts = [
            IoSlice::new(&header),
            IoSlice::new(prefix),
            IoSlice::new(&size),
            IoSlice::new(&p.bytes),
            IoSlice::new(suffix[0]),
            IoSlice::new(suffix[1]),
            IoSlice::new(&context_size),
            IoSlice::new(context),
        ];
        // Valid graphics readers and credits always accompany a file.
        // Without rights the context can travel in the same write. Otherwise
        // SCM_RIGHTS must separate the last parcel byte from the context size.
        if p.file.is_none() && p.tube.is_none() {
            return parcel::write_parts(channel, &mut parts);
        }
        let context_at = parts.len() - 2;
        let (message, security) = parts.split_at_mut(context_at);
        parcel::write_parts(&mut *channel, message)?;
        send_parcel_files(channel.as_fd(), p)?;
        parcel::write_parts(channel, security)
    })
}

// Reentrant work and replies follow the synchronous caller back to its own thread.
const MAX_CHAIN_DEPTH: usize = 16;

enum TransactionFrame {
    Inbound(Caller, bool),
    Outbound(std::sync::Arc<Endpoint>, Arc<()>),
}

impl TransactionFrame {
    fn caller(&self) -> Option<&Caller> {
        match self {
            Self::Inbound(caller, _) => Some(caller),
            Self::Outbound(..) => None,
        }
    }
}

fn eligible_transaction(
    current: Option<&TransactionFrame>,
    depth: usize,
    message: &Message,
) -> bool {
    use std::sync::Arc;
    match (current, message) {
        (None, Message::Call(call)) => call.return_to.is_none(),
        (None, Message::Death(_) | Message::DeathCleared(_)) => true,
        (Some(TransactionFrame::Outbound(target, ticket)), Message::Call(call)) => {
            depth < MAX_CHAIN_DEPTH
                && call
                    .return_to
                    .as_ref()
                    .is_some_and(|parent| parent.as_ptr() == Arc::as_ptr(ticket))
                && Arc::ptr_eq(target, &call.reply.endpoint)
        }
        (
            Some(TransactionFrame::Outbound(target, ticket)),
            Message::Reply {
                sender,
                destination: recipient,
                ..
            }
            | Message::Dead(sender, recipient),
        ) => recipient.as_ptr() == Arc::as_ptr(ticket) && Arc::ptr_eq(target, sender),
        _ => false,
    }
}

fn notify_dead(
    endpoint: &std::sync::Arc<Endpoint>,
    closing: bool,
    active: impl Iterator<Item = TransactionFrame>,
) {
    notify_frames(endpoint, active);
    for message in endpoint.drain(closing) {
        notify_undelivered(endpoint, message);
    }
}

fn notify_undelivered(endpoint: &Arc<Endpoint>, message: Message) {
    if let Message::Call(call) = message
        && call.flags & ONE_WAY == 0
    {
        let _ = call
            .reply
            .endpoint
            .post(Message::Dead(endpoint.clone(), call.reply.transaction));
    }
}

fn notify_frames(
    endpoint: &std::sync::Arc<Endpoint>,
    active: impl Iterator<Item = TransactionFrame>,
) {
    for frame in active {
        if let TransactionFrame::Inbound(caller, _) = frame {
            let _ = caller
                .endpoint
                .post(Message::Dead(endpoint.clone(), caller.transaction));
        }
    }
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

/// A call that waited for a free pool thread past this is reported once, at
/// pickup, from the broker's own timestamps. No cost on the ordinary path.
const LATE_PICKUP: std::time::Duration = std::time::Duration::from_millis(100);

fn late_pickup(endpoint: &Endpoint, tid: i64, call: &super::parcel::Incoming) {
    let waited = call.queued.elapsed();
    if waited >= LATE_PICKUP {
        eprintln!(
            "binder: entrega tardia {} ms para pid={} tid={tid} code={} de pid={} uid={} oneway={}",
            waited.as_millis(),
            endpoint.pid,
            call.code,
            call.reply.endpoint.pid,
            call.reply.endpoint.principal.uid(),
            call.flags & ONE_WAY != 0
        );
    }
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
