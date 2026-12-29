//! Keep strong and weak references pinned until the last buffer and acknowledgement.
use super::*;

/// Clear private transport copies before the backing allocation can be reused.
pub(in super::super) fn wipe(bytes: &mut [u8]) {
    for byte in bytes {
        // SAFETY: exclusive live u8 reference, aligned for this store. Volatile
        // keeps the compiler from eliding a final write before deallocation.
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
}

impl Drop for Parcel {
    fn drop(&mut self) {
        if self.clear {
            wipe(&mut self.bytes);
        }
    }
}

impl DeathSubscription {
    fn deliver(&self) -> io::Result<()> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let DeathState::Watching = *state
            && let Some(subscriber) = self.subscriber.upgrade()
        {
            subscriber.post(Message::Death(self.cookie))?;
            *state = DeathState::Delivered { clearing: false };
        }
        Ok(())
    }
}

impl Object {
    fn watch(&self, subscription: &Arc<DeathSubscription>) -> io::Result<()> {
        let mut death = self.death.lock().unwrap_or_else(|e| e.into_inner());
        if death.dead {
            return subscription.deliver();
        }
        death
            .subscriptions
            .retain(|watch| watch.strong_count() != 0);
        if death.subscriptions.len() >= MAX_OBJECTS {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        death.subscriptions.push(Arc::downgrade(subscription));
        Ok(())
    }

    fn mark_dead(&self) {
        let mut death = self.death.lock().unwrap_or_else(|e| e.into_inner());
        death.dead = true;
        for watch in death
            .subscriptions
            .drain(..)
            .filter_map(|watch| watch.upgrade())
        {
            let _ = watch.deliver();
        }
    }
}

impl Drop for BufferReference {
    fn drop(&mut self) {
        if let Self::Imported(receiver, handle) = self
            && let Some(receiver) = receiver.upgrade()
        {
            let _ = receiver.update(*handle, |reference| {
                reference.parcels = reference
                    .parcels
                    .checked_sub(1)
                    .ok_or(io::ErrorKind::InvalidInput)?;
                Ok(())
            });
        }
    }
}

impl Endpoint {
    pub fn new(
        pid: u32,
        principal: FixturePrincipal,
        notification: Option<[OwnedFd; 2]>,
    ) -> Arc<Self> {
        Arc::new(Self {
            pid,
            principal,
            inbox: Mutex::new(Inbox {
                wake: None,
                alive: true,
                messages: VecDeque::new(),
            }),
            changed: Condvar::new(),
            notification,
            looper: AtomicBool::new(false),
            objects: Mutex::new(Objects::default()),
        })
    }

    pub(in super::super) fn mark_looper_entered(&self) {
        self.looper.store(true, Ordering::Release);
    }

    pub(in super::super) fn has_active_looper(&self) -> bool {
        self.notification.is_some() && self.looper.load(Ordering::Acquire)
    }

    pub(super) fn export(self: &Arc<Self>, node: ContextNode) -> io::Result<Arc<Object>> {
        use io::ErrorKind;
        if node.binder == 0 {
            return Err(ErrorKind::InvalidInput.into());
        }
        let mut objects = self.objects.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(object) = objects.exported.get(&node.binder)
            && !(Arc::strong_count(object) == 1
                && object.refs.lock().unwrap_or_else(|e| e.into_inner()).idle())
        {
            if object.node.cookie != node.cookie {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            return Ok(object.clone());
        }
        if objects.exported.len() >= MAX_OBJECTS {
            objects.exported.retain(|_, obj| {
                Arc::strong_count(obj) != 1
                    || !obj.refs.lock().unwrap_or_else(|e| e.into_inner()).idle()
            });
        }
        if objects.exported.len() >= MAX_OBJECTS {
            return Err(ErrorKind::WouldBlock.into());
        }
        let object = Arc::new(Object {
            owner: Arc::downgrade(self),
            node,
            death: Mutex::default(),
            refs: Mutex::default(),
        });
        objects.exported.insert(node.binder, Arc::clone(&object));
        Ok(object)
    }

    pub(super) fn import(&self, object: Arc<Object>, tid: Option<i64>) -> io::Result<u32> {
        let mut objects = self.objects.lock().unwrap_or_else(|e| e.into_inner());
        let address = Arc::as_ptr(&object) as usize;
        if let Some(handle) = objects.handles.get(&address).copied()
            && let Some(reference) = objects.imported.get_mut(&handle)
        {
            if reference.strong_hold.is_none() {
                reference.strong_hold = Some(object.hold(STRONG, tid)?);
            }
            reference.parcels = reference
                .parcels
                .checked_add(1)
                .ok_or(io::ErrorKind::WouldBlock)?;
            return Ok(handle);
        }
        if objects.imported.len() >= MAX_OBJECTS {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let handle = objects
            .last_handle
            .checked_add(1)
            .ok_or(io::ErrorKind::WouldBlock)?;
        objects.last_handle = handle;
        objects.imported.insert(
            handle,
            Reference {
                strong_hold: Some(object.hold(STRONG, tid)?),
                _weak_hold: object.hold(WEAK, tid)?,
                object,
                parcels: 1,
                strong: 0,
                weak: 0,
            },
        );
        objects.handles.insert(address, handle);
        Ok(handle)
    }

    pub(in super::super) fn object(&self, handle: u32) -> io::Result<Arc<Object>> {
        self.objects
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .imported
            .get(&handle)
            .filter(|r| r.strong != 0 || r.parcels != 0)
            .map(|reference| Arc::clone(&reference.object))
            .ok_or(io::ErrorKind::InvalidInput.into())
    }

    /// Borrow the translated reference while the in-flight registration
    /// still owns its parcel. An extra strong reference, even a transient
    /// one, could change the result of export or retire on another thread.
    pub(in super::super) fn offered_object(&self, parcel: &Parcel, offset: usize) -> Option<Weak<Object>> {
        let data = parcel.bytes.get(offset..)?.get(..OBJECT_SIZE)?;
        if !data.starts_with(&TYPE_HANDLE.to_le_bytes()) {
            return None;
        }
        let handle = u32::from_le_bytes(data[8..12].try_into().ok()?);
        let objects = self.objects.lock().ok()?;
        let reference = objects.imported.get(&handle)?;
        (reference.parcels != 0).then(|| Arc::downgrade(&reference.object))
    }

    /// Remove an export. Without `force` only one that nobody holds or is
    /// about to hold, so its owner can account for it. Its holders see it die.
    pub(in super::super) fn retire(&self, binder: u64, force: bool) -> bool {
        let object = loop {
            let mut objects = self.objects.lock().unwrap_or_else(|e| e.into_inner());
            let Some(object) = objects.exported.get(&binder) else {
                return true;
            };
            if !force && !object.refs.lock().unwrap_or_else(|e| e.into_inner()).idle() {
                return false;
            }
            if force || Arc::strong_count(object) == 1 {
                break objects.exported.remove(&binder);
            }
            // Another thread is between finding the node and holding it, or
            // has just let it go. Neither lasts.
            drop(objects);
            std::thread::yield_now();
        };
        if let Some(object) = object {
            object.mark_dead();
        }
        true
    }

    pub(in super::super) fn acknowledge(&self, binder: u64, cookie: u64, kind: u8) -> io::Result<()> {
        let objects = self.objects.lock().unwrap_or_else(|e| e.into_inner());
        objects
            .exported
            .get(&binder)
            .filter(|o| o.node.cookie == cookie)
            .ok_or(io::ErrorKind::InvalidInput)?
            .acknowledge(kind)
    }

    pub(in super::super) fn change_reference(&self, handle: u32, operation: u8) -> io::Result<()> {
        if handle == 0 {
            return Ok(()); // The context reference is bound to the domain.
        }
        self.update(handle, |reference| {
            if operation == 2 && reference.strong_hold.is_none() {
                reference.strong_hold = Some(
                    reference
                        .object
                        .hold(STRONG, None)
                        .map_err(|error| error.kind())?,
                );
            }
            let value = match operation {
                1 | 4 => &mut reference.weak,
                2 | 3 => &mut reference.strong,
                _ => return Err(io::ErrorKind::InvalidInput),
            };
            *value = match operation {
                1 | 2 => value.checked_add(1),
                _ => value.checked_sub(1),
            }
            .ok_or(io::ErrorKind::InvalidInput)?;
            Ok(())
        })
    }

    pub(in super::super) fn watch_death(self: &Arc<Self>, handle: u32, cookie: u64) -> io::Result<()> {
        let object = self.object(handle)?;
        let subscription = Arc::new(DeathSubscription {
            subscriber: Arc::downgrade(self),
            handle,
            cookie,
            state: Mutex::new(DeathState::Watching),
        });
        {
            let mut objects = self.objects.lock().unwrap_or_else(|e| e.into_inner());
            if objects.subscriptions.len() >= MAX_OBJECTS {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            if objects.subscriptions.contains_key(&cookie) {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            objects.subscriptions.insert(cookie, subscription.clone());
        }
        if let Err(error) = object.watch(&subscription) {
            self.forget_watch(cookie);
            return Err(error);
        }
        Ok(())
    }

    pub(in super::super) fn update_watch(&self, handle: Option<u32>, cookie: u64) -> io::Result<()> {
        let subscription = self
            .objects
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .subscriptions
            .get(&cookie)
            .cloned()
            .ok_or(io::ErrorKind::InvalidInput)?;
        if handle.is_some_and(|handle| handle != subscription.handle) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut state = subscription.state.lock().unwrap_or_else(|e| e.into_inner());
        *state = match (handle, *state) {
            (Some(_), DeathState::Delivered { clearing: false }) => {
                DeathState::Delivered { clearing: true }
            }
            (None, DeathState::Delivered { clearing: false }) => DeathState::Acknowledged,
            (None, DeathState::Delivered { clearing: true })
            | (Some(_), DeathState::Watching | DeathState::Acknowledged) => {
                self.post(Message::DeathCleared(cookie))?;
                DeathState::Cleared
            }
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        };
        Ok(())
    }

    pub(in super::super) fn forget_watch(&self, cookie: u64) {
        self.objects
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .subscriptions
            .remove(&cookie);
    }

    pub(in super::super) fn revoke_exports(&self) {
        let exported = {
            let mut objects = self.objects.lock().unwrap_or_else(|e| e.into_inner());
            objects.subscriptions.clear();
            objects.imported.clear();
            objects.handles.clear();
            std::mem::take(&mut objects.exported)
        };
        for object in exported.values() {
            object.mark_dead();
        }
    }

    fn update(
        &self,
        handle: u32,
        change: impl FnOnce(&mut Reference) -> Result<(), io::ErrorKind>,
    ) -> io::Result<()> {
        let mut objects = self.objects.lock().unwrap_or_else(|e| e.into_inner());
        let reference = objects
            .imported
            .get_mut(&handle)
            .ok_or(io::ErrorKind::InvalidInput)?;
        change(reference)?;
        if reference.strong == 0 && reference.parcels == 0 {
            reference.strong_hold = None;
        }
        if reference.strong == 0 && reference.weak == 0 && reference.parcels == 0 {
            let retired = Arc::as_ptr(&reference.object) as usize;
            objects.handles.remove(&retired);
            objects.imported.remove(&handle);
        }
        Ok(())
    }
}
