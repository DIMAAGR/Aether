//! A participant can lose its connection before or after the broker commits a call.
use super::*;

pub(super) fn serve(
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

pub(super) fn serve_with_observer(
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

pub(super) fn serve_endpoint(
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
