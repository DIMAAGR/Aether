//! Hold one channel lock through the frame, rights and reply.
use super::*;

// Both policy operations return just the status byte. Other is a complete
// refusal here, so exchange_with_file can keep the channel open.
fn policy_status(_: &mut UnixStream, code: u8) -> io::Result<()> {
    match code {
        0 => Ok(()),
        2 => Err(io::ErrorKind::PermissionDenied.into()),
        _ => Err(io::ErrorKind::Other.into()),
    }
}

// Both fixed-size display replies use a single denial code. Any other
// nonzero byte is an invalid frame, not a complete policy refusal.
fn display_value<const N: usize>(channel: &mut UnixStream, status: u8) -> io::Result<[u8; N]> {
    match status {
        0 => {
            let mut value = [0; N];
            channel.read_exact(&mut value)?;
            Ok(value)
        }
        2 => Err(io::ErrorKind::PermissionDenied.into()),
        _ => Err(io::ErrorKind::InvalidData.into()),
    }
}

impl RemoteContext {
    pub(in super::super) fn new(mut channel: UnixStream) -> io::Result<Self> {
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
    pub(in super::super) fn disconnect(&self) {
        let channel = self.channel.lock().unwrap_or_else(|e| e.into_inner());
        Self::retire_channel(&channel);
    }

    pub(in super::super) fn install(&self, node: ContextNode) -> Result<(), ContextError> {
        let mut message = [0; 21];
        message[0] = INSTALL;
        message[1..5].copy_from_slice(&node.flags.to_le_bytes());
        message[5..13].copy_from_slice(&node.binder.to_le_bytes());
        message[13..].copy_from_slice(&node.cookie.to_le_bytes());
        self.request(&message)
    }

    pub(in super::super) fn release(&self) {
        let _ = self.request(&[RELEASE]);
    }

    pub(in super::super) fn require_manager_policy(&self) -> io::Result<()> {
        self.exchange(&[REQUIRE_MANAGER_POLICY], policy_status)
    }

    pub(in super::super) fn compute_access(&self, tid: i64, request: &[u8]) -> io::Result<Vec<u8>> {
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
            // Preserve every other complete policy_error refusal. A byte
            // outside that protocol cannot confirm the next frame boundary.
            4 | 6 | 7 => Err(io::ErrorKind::Other.into()),
            _ => Err(io::ErrorKind::InvalidData.into()),
        })
    }

    pub(in super::super) fn network_control(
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

    pub(in super::super) fn display_descriptor(&self) -> io::Result<[u8; 32]> {
        self.exchange(&[DESCRIBE_DISPLAY], display_value)
    }

    pub(in super::super) fn require_verity_policy(&self) -> io::Result<()> {
        self.exchange(&[REQUIRE_VERITY_POLICY], policy_status)
    }

    pub(in super::super) fn watch_display(&self) -> io::Result<File> {
        self.exchange(&[WATCH_DISPLAY], |channel, code| match code {
            0 => unix_rights::receive_marked_descriptor(channel.as_fd()),
            2 => Err(io::ErrorKind::PermissionDenied.into()),
            _ => Err(io::ErrorKind::InvalidData.into()),
        })
    }

    pub(in super::super) fn connect_zygote(&self) -> io::Result<UnixStream> {
        self.receive_stream(CONNECT_ZYGOTE)
    }

    pub(in super::super) fn connect_lmkd(&self) -> io::Result<UnixStream> {
        self.receive_stream(CONNECT_LMKD)
    }

    pub(in super::super) fn connect_display_vsync(&self) -> io::Result<UnixStream> {
        self.receive_stream(CONNECT_DISPLAY_VSYNC)
    }

    pub(in super::super) fn display_refresh_hz(&self) -> io::Result<u32> {
        self.exchange(&[DISPLAY_REFRESH_HZ], display_value)
            .map(u32::from_le_bytes)
    }

    pub(in super::super) fn serve_lmkd(&self) -> io::Result<UnixStream> {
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

    pub(in super::super) fn admit_process(&self, pid: i32) -> io::Result<AdmittedProcess> {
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

    pub(in super::super) fn suspend_blocker(&self, acquire: bool, name: &[u8]) -> io::Result<()> {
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

    pub(in super::super) fn submit_parcel(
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

    pub(in super::super) fn thread_exit(&self, tid: i64) -> io::Result<()> {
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

    pub(in super::super) fn receive_parcel(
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

    pub(in super::super) fn looper_entered(&self) -> io::Result<()> {
        self.exchange(&[LOOPER_ENTERED], |_, code| match code {
            0 => Ok(()),
            _ => Err(io::ErrorKind::InvalidData.into()),
        })
    }

    pub(in super::super) fn death_notification(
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

    pub(in super::super) fn acknowledge(&self, binder: u64, cookie: u64, kind: u8) -> io::Result<()> {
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
    pub(in super::super) fn retire(&self, binder: u64, force: bool) -> io::Result<bool> {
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

    pub(in super::super) fn free_buffer(&self, slot: u32) -> io::Result<()> {
        self.exchange(&slot_frame(FREE_BUFFER, slot), |_, code| match code {
            0 => Ok(()),
            _ => Err(io::ErrorKind::Other.into()),
        })
    }

    pub(in super::super) fn node_counts(&self, handle: u32) -> io::Result<(u32, u32)> {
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

    pub(in super::super) fn change_reference(&self, handle: u32, operation: u8) -> io::Result<()> {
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

    pub(super) fn exchange<T>(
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
            Self::retire_channel(&channel);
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
            Self::retire_channel(&channel);
        }
        response
    }

    fn retire_channel(channel: &UnixStream) {
        // After peer EOF, Darwin may reject Both and still allow a write.
        // Shut down that direction first, before the next caller gets the lock.
        let _ = channel.shutdown(Shutdown::Write);
        let _ = channel.shutdown(Shutdown::Read);
    }
}
