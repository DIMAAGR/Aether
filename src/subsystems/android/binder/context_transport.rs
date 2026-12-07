//! Transporte privado da posse do contexto Binder entre workers supervisionados.

use super::{
    ContextError, ContextNode, FixturePrincipal,
    domain::{Authority, Lease},
    parcel::{self, Endpoint, MAX_PARCEL, Message, Parcel, ReceivedParcel},
};
use std::{
    io::{self, Read, Write},
    net::Shutdown,
    os::fd::OwnedFd,
    os::unix::net::UnixStream,
    sync::Mutex,
    time::Duration,
};

const INSTALL: u8 = 1;
const RELEASE: u8 = 2;
const REQUIRE_MANAGER_POLICY: u8 = 3;
const COMPUTE_ACCESS: u8 = 4;
const MAX_ACCESS_SIZE: usize = 768;
const CALL: u8 = 5;
const REPLY: u8 = 6;
const RECEIVE: u8 = 7;
const FREE_BUFFER: u8 = 8;
const CHANGE_REFERENCE: u8 = 9;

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

    pub(super) fn compute_access(&self, request: &[u8]) -> io::Result<Vec<u8>> {
        if request.len() > MAX_ACCESS_SIZE {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut frame = Vec::with_capacity(3 + request.len());
        frame.push(COMPUTE_ACCESS);
        frame.extend_from_slice(&(request.len() as u16).to_le_bytes());
        frame.extend_from_slice(request);
        self.exchange(&frame, |channel, code| match code {
            0 => read_access_frame(channel),
            2 => Err(io::ErrorKind::PermissionDenied.into()),
            5 => Err(io::ErrorKind::InvalidInput.into()),
            _ => Err(io::ErrorKind::Other.into()),
        })
    }

    pub(super) fn submit_parcel(
        &self,
        reply: bool,
        handle: u32,
        code: u32,
        parcel: &Parcel,
    ) -> io::Result<()> {
        if parcel.bytes.len() > MAX_PARCEL {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut frame = vec![if reply { REPLY } else { CALL }];
        frame.extend_from_slice(&handle.to_le_bytes());
        frame.extend_from_slice(&code.to_le_bytes());
        parcel::write_parcel(&mut frame, parcel)?;
        self.exchange(&frame, |_, code| match code {
            0 => Ok(()),
            2 => Err(io::ErrorKind::PermissionDenied.into()),
            5 => Err(io::ErrorKind::InvalidInput.into()),
            6 => Err(io::ErrorKind::NotConnected.into()),
            7 => Err(io::ErrorKind::WouldBlock.into()),
            _ => Err(io::ErrorKind::Other.into()),
        })
    }

    pub(super) fn receive_parcel(&self) -> io::Result<Option<ReceivedParcel>> {
        self.exchange(&[RECEIVE], |channel, kind| {
            if kind == 7 {
                return Ok(None);
            }
            if kind == 10 {
                return Ok(Some(ReceivedParcel {
                    binder: 0,
                    cookie: 0,
                    code: 0,
                    pid: 0,
                    uid: 0,
                    reply: false,
                    dead: true,
                    parcel: Parcel {
                        bytes: Vec::new(),
                        object: None,
                        reference: None,
                    },
                    security_context: Vec::new(),
                }));
            }
            if !matches!(kind, 8 | 9) {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let mut metadata = [0; 28];
            channel.read_exact(&mut metadata)?;
            let word =
                |i| u32::from_le_bytes(metadata[i..i + 4].try_into().expect("metadado Binder"));
            let long =
                |i| u64::from_le_bytes(metadata[i..i + 8].try_into().expect("endereço Binder"));
            Ok(Some(ReceivedParcel {
                binder: long(0),
                cookie: long(8),
                code: word(16),
                pid: word(20),
                uid: word(24),
                reply: kind == 9,
                dead: false,
                parcel: parcel::read_parcel(&mut *channel)?,
                security_context: parcel::read_payload(channel)?,
            }))
        })
    }

    pub(super) fn free_buffer(&self) -> io::Result<()> {
        self.exchange(&[FREE_BUFFER], |_, code| match code {
            0 => Ok(()),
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
        let mut channel = self.channel.lock().map_err(|_| io::ErrorKind::Other)?;
        let mut result = [0];
        if let Err(error) = channel
            .write_all(request)
            .and_then(|()| channel.read_exact(&mut result))
        {
            // Revokes any lease on the broker side if delivery is ambiguous.
            let _ = channel.shutdown(Shutdown::Both);
            return Err(error);
        }
        let response = read_response(&mut channel, result[0]);
        if response.as_ref().is_err_and(|error| {
            !matches!(
                error.kind(),
                io::ErrorKind::InvalidInput
                    | io::ErrorKind::PermissionDenied
                    | io::ErrorKind::Other
            )
        }) {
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

fn policy_error(error: io::Error) -> u8 {
    match error.kind() {
        io::ErrorKind::PermissionDenied => 2,
        io::ErrorKind::InvalidInput => 5,
        io::ErrorKind::NotConnected | io::ErrorKind::BrokenPipe => 6,
        io::ErrorKind::WouldBlock => 7,
        _ => 4,
    }
}

pub(crate) fn supervise(
    policy: UnixStream,
    participants: Vec<(UnixStream, FixturePrincipal, Option<[OwnedFd; 2]>)>,
) -> io::Result<()> {
    let authority = Authority::new(policy)?;
    std::thread::scope(|scope| {
        let workers: Vec<_> = participants
            .into_iter()
            .map(|(channel, identity, notification)| {
                let authority = &authority;
                scope.spawn(move || serve(authority, channel, identity, notification))
            })
            .collect();
        for worker in workers {
            worker
                .join()
                .map_err(|_| io::Error::other("worker Binder interrompido"))??;
        }
        Ok(())
    })
}

fn serve(
    authority: &Authority,
    mut channel: UnixStream,
    identity: FixturePrincipal,
    notification: Option<[OwnedFd; 2]>,
) -> io::Result<()> {
    let mut pid = [0; 4];
    channel.read_exact(&mut pid)?;
    let pid = u32::from_le_bytes(pid);
    if pid == 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let endpoint = Endpoint::new(pid, identity, notification);
    let mut return_to: Option<std::sync::Arc<Endpoint>> = None;
    let mut received_reference = None;
    let mut lease: Option<Lease> = None;
    let mut opcode = [0];
    let result = (|| -> io::Result<()> {
        while let Ok(()) = channel.read_exact(&mut opcode) {
            let code = match opcode[0] {
                INSTALL => {
                    let mut data = [0; 20];
                    channel.read_exact(&mut data)?;
                    let node = ContextNode {
                        flags: u32::from_le_bytes(data[..4].try_into().expect("flags do nó")),
                        binder: u64::from_le_bytes(data[4..12].try_into().expect("endereço do nó")),
                        cookie: u64::from_le_bytes(data[12..].try_into().expect("cookie do nó")),
                    };
                    match authority.install_context(node, identity, Some(&endpoint)) {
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
                    endpoint.drop_buffer_reference(received_reference.take());
                    notify_dead(&endpoint, false, return_to.take());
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
                        return_to.as_ref().map(|peer| peer.principal),
                    ) {
                        Ok(result) => {
                            let mut frame = Vec::with_capacity(3 + result.len());
                            frame.push(0);
                            frame.extend_from_slice(&(result.len() as u16).to_le_bytes());
                            frame.extend_from_slice(&result);
                            channel.write_all(&frame)?;
                            continue;
                        }
                        Err(error) => policy_error(error),
                    }
                }
                CALL | REPLY => {
                    let mut numbers = [0; 8];
                    channel.read_exact(&mut numbers)?;
                    let handle = u32::from_le_bytes(numbers[..4].try_into().unwrap());
                    let code = u32::from_le_bytes(numbers[4..].try_into().unwrap());
                    let parcel = parcel::read_parcel(&mut channel)?;
                    let outcome = if opcode[0] == CALL {
                        authority.send_call(&endpoint, handle, code, parcel)
                    } else if let Some(reply) = return_to.take() {
                        authority.send_reply(&endpoint, &reply, parcel)
                    } else {
                        Err(io::ErrorKind::InvalidInput.into())
                    };
                    outcome.map_or_else(policy_error, |()| 0)
                }
                RECEIVE => match endpoint.take()? {
                    Some(Message::Call(call)) => {
                        received_reference = call.parcel.reference;
                        let node = call.target;
                        if return_to.is_some() {
                            return Err(io::ErrorKind::Unsupported.into());
                        }
                        let record = ReceivedParcel {
                            binder: node.binder,
                            cookie: node.cookie,
                            code: call.code,
                            pid: call.reply.pid,
                            uid: call.reply.principal.uid(),
                            reply: false,
                            dead: false,
                            parcel: call.parcel,
                            security_context: if node.flags & 0x1000 == 0 {
                                Vec::new()
                            } else {
                                let mut sid = call.reply.principal.context().as_bytes().to_vec();
                                sid.push(0);
                                sid
                            },
                        };
                        return_to = Some(call.reply);
                        send_received(&mut channel, &record)?;
                        continue;
                    }
                    Some(Message::Reply(parcel)) => {
                        received_reference = parcel.reference;
                        let record = ReceivedParcel {
                            binder: 0,
                            cookie: 0,
                            code: 0,
                            pid: 0,
                            uid: 0,
                            reply: true,
                            dead: false,
                            parcel,
                            security_context: Vec::new(),
                        };
                        send_received(&mut channel, &record)?;
                        continue;
                    }
                    Some(Message::Dead) => 10,
                    None => 7,
                },
                FREE_BUFFER => {
                    endpoint.drop_buffer_reference(received_reference.take());
                    0
                }
                CHANGE_REFERENCE => {
                    let mut data = [0; 5];
                    channel.read_exact(&mut data)?;
                    let handle = u32::from_le_bytes(data[1..].try_into().unwrap());
                    endpoint
                        .change_reference(handle, data[0])
                        .map_or_else(policy_error, |()| 0)
                }
                _ => return Err(io::ErrorKind::InvalidData.into()),
            };
            if channel.write_all(&[code]).is_err() {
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
    endpoint.drop_buffer_reference(received_reference.take());
    notify_dead(&endpoint, true, return_to.take());
    result
}

fn send_received(channel: &mut UnixStream, parcel: &ReceivedParcel) -> io::Result<()> {
    let mut header = [0; 29];
    header[0] = if parcel.reply { 9 } else { 8 };
    header[1..9].copy_from_slice(&parcel.binder.to_le_bytes());
    header[9..17].copy_from_slice(&parcel.cookie.to_le_bytes());
    header[17..21].copy_from_slice(&parcel.code.to_le_bytes());
    header[21..25].copy_from_slice(&parcel.pid.to_le_bytes());
    header[25..29].copy_from_slice(&parcel.uid.to_le_bytes());
    channel.write_all(&header)?;
    parcel::write_parcel(&mut *channel, &parcel.parcel)?;
    parcel::write_payload(channel, &parcel.security_context)
}

fn notify_dead(endpoint: &Endpoint, closing: bool, active: Option<std::sync::Arc<Endpoint>>) {
    if let Some(caller) = active {
        let _ = caller.post(Message::Dead);
    }
    for message in endpoint.drain(closing) {
        match message {
            Message::Call(call) => {
                endpoint.drop_buffer_reference(call.parcel.reference);
                let _ = call.reply.post(Message::Dead);
            }
            Message::Reply(parcel) => endpoint.drop_buffer_reference(parcel.reference),
            Message::Dead => {}
        }
    }
}
