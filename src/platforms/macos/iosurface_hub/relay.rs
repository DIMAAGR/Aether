//! A single relay receives registrations and wakes matching waiters.
use super::*;

impl IosurfaceHub {
    pub(crate) fn new() -> io::Result<Self> {
        let mut recv_port = 0u32;
        // SAFETY: allocates a private Mach receive right owned by this struct
        // and derives one send right; cleaned up in `Drop` on error or exit.
        unsafe {
            let task = mach_task_self();
            if mach_port_allocate(task, MACH_PORT_RIGHT_RECEIVE, &mut recv_port) != KERN_SUCCESS {
                return Err(io::Error::other("mach_port_allocate failed"));
            }
            if mach_port_insert_right(task, recv_port, recv_port, MACH_MSG_TYPE_MAKE_SEND)
                != KERN_SUCCESS
            {
                mach_port_mod_refs(task, recv_port, MACH_PORT_RIGHT_RECEIVE, -1);
                return Err(io::Error::other("mach_port_insert_right failed"));
            }
        }
        let shared = Arc::new(Shared::default());
        let worker = Arc::clone(&shared);
        let relay = thread::Builder::new()
            .name("iosurface-hub".into())
            .spawn(move || relay_loop(recv_port, &worker))
            .inspect_err(|_| {
                // SAFETY: no thread took the port. Both rights end here.
                unsafe {
                    let task = mach_task_self();
                    mach_port_deallocate(task, recv_port);
                    mach_port_mod_refs(task, recv_port, MACH_PORT_RIGHT_RECEIVE, -1);
                }
            })?;
        Ok(Self {
            recv_port,
            send_port: recv_port,
            shared,
            relay: Mutex::new(Some(relay)),
        })
    }

    pub(crate) fn send_port(&self) -> u32 {
        self.send_port
    }

    pub(super) fn registered(&self, key: Key, size: [u32; 2], wait: Duration) -> Option<Arc<Slot>> {
        let state = self.shared.state.lock().ok()?;
        let mut found = None;
        // A present name ends the wait even if the frame claims the wrong size.
        // Take the matching reference during that same protected lookup.
        let (_state, _) = (self.shared.registered)
            .wait_timeout_while(state, wait, |state| {
                let Some(slot) = state.slots.get(&key) else {
                    return true;
                };
                if [slot.meta.width, slot.meta.height] == size {
                    found = Some(Arc::clone(slot));
                }
                false
            })
            .ok()?;
        found
    }
}

impl Drop for IosurfaceHub {
    fn drop(&mut self) {
        let mut stop = StopMsg {
            hdr: MachMsgHeader {
                msgh_bits: MACH_MSG_TYPE_COPY_SEND,
                msgh_size: size_of::<StopMsg>() as u32,
                msgh_remote_port: self.send_port,
                msgh_local_port: 0,
                msgh_voucher_port: 0,
                msgh_id: MSG_STOP,
            },
        };
        // SAFETY: sends a trivial non-complex stop message to our own receive port.
        unsafe {
            mach_msg(
                (&mut stop as *mut StopMsg).cast(),
                MACH_SEND_MSG | MACH_SEND_TIMEOUT,
                size_of::<StopMsg>() as u32,
                0,
                0,
                500,
                0,
            );
        }
        if let Ok(mut guard) = self.relay.lock()
            && let Some(handle) = guard.take()
        {
            let _ = handle.join();
        }
        // SAFETY: relay thread has exited; release our send and receive rights.
        unsafe {
            let task = mach_task_self();
            mach_port_deallocate(task, self.send_port);
            mach_port_mod_refs(task, self.recv_port, MACH_PORT_RIGHT_RECEIVE, -1);
        }
    }
}

fn relay_loop(recv_port: u32, shared: &Shared) {
    // The hub starts empty and only this relay retires pictures. A new
    // source of retirements would also need to wake the blocked receiver.
    let mut waiting = false;
    loop {
        let mut msg = SlotMsgRecv::default();
        // SAFETY: receives one message into stack buffer sized to include trailer.
        let kr = unsafe {
            mach_msg(
                (&mut msg as *mut SlotMsgRecv).cast(),
                MACH_RCV_MSG | if waiting { MACH_RCV_TIMEOUT } else { 0 },
                0,
                size_of::<SlotMsgRecv>() as u32,
                recv_port,
                1000,
                0,
            )
        };
        if waiting {
            waiting = false;
            if let Ok(mut state) = shared.state.lock() {
                let expired = state.expired(Instant::now());
                waiting = !state.retired.is_empty();
                // The last frame can send an eviction when released.
                drop(state);
                drop(expired);
            }
        }
        if kr == MACH_RCV_TIMED_OUT {
            continue;
        }
        if kr != KERN_SUCCESS {
            break;
        }
        let complex = msg.hdr.msgh_bits & MACH_MSGH_BITS_COMPLEX != 0;
        let right = (complex
            && msg.body.msgh_descriptor_count == 1
            && msg.desc.kind == MACH_MSG_PORT_DESCRIPTOR
            && msg.desc.name != 0)
            .then_some(msg.desc.name);
        let whole = msg.hdr.msgh_size as usize == size_of::<SlotMsgSend>();
        match (msg.hdr.msgh_id, right) {
            (MSG_STOP, None) => break,
            (MSG_PRESENTER_PORT, Some(port)) => welcome(shared, port),
            (MSG_IOSURFACE_SLOT, Some(port)) if whole && valid_meta(&msg.meta) => {
                register(shared, port, msg.meta);
            }
            (MSG_RETIRE, None) if msg.hdr.msgh_size as usize == size_of::<NoteMsg>() => {
                // SAFETY: both are plain `repr(C)` data, and the message has
                // the whole length of the smaller one.
                let note = unsafe { (&raw const msg).cast::<NoteMsg>().read() };
                if let Ok(mut state) = shared.state.lock() {
                    let key = key(&note.meta);
                    if state.slots.contains_key(&key)
                        && !state.retired.iter().any(|(old, _)| *old == key)
                    {
                        state.retired.push_back((key, Instant::now()));
                        waiting = true;
                    }
                }
            }
            // Drop the right of any other message so that none leaks.
            // SAFETY: the message transferred this right to the task.
            (_, Some(port)) => unsafe {
                mach_port_deallocate(mach_task_self(), port);
            },
            _ => {}
        }
    }
}

fn welcome(shared: &Shared, port: u32) {
    // The state is held over the switch, so no registration is left behind.
    let Ok(mut state) = shared.state.lock() else {
        // SAFETY: the right came with the message and nobody else has it.
        unsafe { mach_port_deallocate(mach_task_self(), port) };
        return;
    };
    if let Ok(mut presenter) = shared.presenter.0.lock() {
        if *presenter != 0 {
            // SAFETY: the previous window's send right was owned here.
            unsafe { mach_port_deallocate(mach_task_self(), *presenter) };
        }
        *presenter = port;
    }
    for (surface, meta) in std::mem::take(&mut state.pending_forward) {
        forward_slot(port, surface, meta);
    }
}

/// The window gets the picture before any frame can name it.
pub(super) fn introduce(shared: &Shared, state: &mut HubState, port: u32, meta: SlotMeta) {
    let presenter = shared.presenter.0.lock().map_or(0, |port| *port);
    if presenter != 0 {
        forward_slot(presenter, port, meta);
    } else {
        state.pending_forward.push((port, meta));
    }
}

fn register(shared: &Shared, port: u32, meta: SlotMeta) {
    // SAFETY: the lookup borrows the right and returns an owned reference,
    // released below unless a slot takes it.
    let ptr = unsafe { IOSurfaceLookupFromMachPort(port) };
    // SAFETY: a non-null reference is live here.
    let fits = !ptr.is_null()
        && unsafe {
            IOSurfaceGetWidth(ptr) == meta.width as usize
                && IOSurfaceGetHeight(ptr) == meta.height as usize
                && IOSurfaceGetBytesPerRow(ptr) == meta.bytes_per_row as usize
        };
    // One name is one picture for the whole session.
    let state =
        (shared.state.lock().ok()).filter(|state| fits && !state.slots.contains_key(&key(&meta)));
    let Some(mut state) = state else {
        eprintln!("iosurface: refused registration of slot={}", meta.slot);
        // SAFETY: neither the reference nor the right was handed on.
        unsafe {
            if !ptr.is_null() {
                CFRelease(ptr);
            }
            mach_port_deallocate(mach_task_self(), port);
        }
        return;
    };
    introduce(shared, &mut state, port, meta);
    let slot = Slot {
        ptr,
        meta,
        presenter: Arc::clone(&shared.presenter),
    };
    state.slots.insert(key(&meta), Arc::new(slot));
    drop(state);
    shared.registered.notify_all();
}
