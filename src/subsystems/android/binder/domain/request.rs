//! Transfer first, then commit observations only for a successful post.
use crate::core::constants::android::interfaces as descriptors;
use super::*;

/// The answer to one question for every object of a parcel: the policy stays
/// locked, and both roles fixed, until the last of them.
fn once(
    answer: &mut Option<bool>,
    ask: impl FnOnce() -> std::io::Result<bool>,
) -> std::io::Result<bool> {
    if answer.is_none() {
        *answer = Some(ask()?);
    }
    Ok(*answer == Some(true))
}

impl Authority {
    pub(in super::super) fn send_call(
        &self,
        mut source: Caller,
        handle: u32,
        code: u32,
        flags: u32,
        mut parcel: Parcel,
        parent: Option<&Caller>,
    ) -> std::io::Result<Arc<Endpoint>> {
        use std::io::ErrorKind;
        let context = self.context.lock().map_err(|_| ErrorKind::Other)?;
        let endpoint = &source.endpoint;
        let (node, target) = if handle == 0 {
            let node = context.node.upgrade().ok_or(ErrorKind::NotConnected)?;
            (
                *node,
                context.endpoint.upgrade().ok_or(ErrorKind::NotConnected)?,
            )
        } else {
            let object = endpoint.object(handle)?;
            parcel.pin_target(&object)?;
            (
                object.node,
                object.owner.upgrade().ok_or(ErrorKind::NotConnected)?,
            )
        };
        let mut policy = self.policy.lock().map_err(|_| ErrorKind::Other)?;
        if parcel.tube.is_some()
            || parcel.input_channel
            || parcel.document
            || parcel.bridge
            || parcel.provided
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        if parcel.shared
            && !allows_shared_request(
                endpoint.principal,
                target.principal,
                node.binder,
                code,
                flags,
            )
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        if parcel.withheld && !allows_withheld(target.principal, node.binder, code) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        use crate::android::activity::authority::{
            ACTIVITY_MANAGER_NODE, PUBLISH_CONTENT_PROVIDERS,
        };
        if matches!(target.principal, FixturePrincipal::HostedActivity(_))
            // Notification tokens and callbacks must originate at the
            // calling endpoint, before transfer turns both into handles. A
            // Notification also brings back the PendingIntents of the target.
            && ((node.binder == ACTIVITY_MANAGER_NODE && code == PUBLISH_CONTENT_PROVIDERS)
                || node.binder == crate::android::facades::NOTIFICATION_NODE)
            && !parcel.offsets.iter().all(|&offset| {
                parcel.local_export(offset)
                    || (node.binder == crate::android::facades::NOTIFICATION_NODE
                        && code == crate::android::facades::ENQUEUE_NOTIFICATION
                        && parcel.returns(offset, endpoint, &target))
            })
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let storage = hosted_storage_call(
            endpoint.principal,
            target.principal,
            node.binder,
            code,
            flags,
            &parcel,
        );
        if !storage && !activity_peers(endpoint.principal, target.principal) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        // Hosted ISurfaceComposer::setTransactionState. In the supported
        // two-object synchronous forms the last object is the producer's
        // own listener or apply token. Check before transfer turns either
        // local exports or forwarded references into destination handles.
        if self.hosted_windows.is_some()
            && node.binder == 3
            && code == 8
            && flags & super::parcel::ONE_WAY == 0
            && let [_, last] = parcel.offsets.as_slice()
            && window_peers(self.hosted_windows, endpoint.principal, target.principal)
            && !parcel.local_export(*last)
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        source.provider_file = provider_file(
            endpoint.principal,
            target.principal,
            code,
            flags,
            &parcel.bytes,
        );
        source.window_add = window_add(
            self.hosted_windows,
            endpoint.principal,
            target.principal,
            flags,
            code,
            &parcel.bytes,
        );
        // Match the call shape before comparing principals or reading strings.
        // HomeProbe may use a window, but profile_request never grants it a profile.
        source.profile_request = code == 1
            && flags & super::parcel::ONE_WAY == 0
            && parcel.offsets.len() == 1
            && parcel.file.is_none()
            && matches!(target.principal, FixturePrincipal::SystemServer)
            && matches!(
                endpoint.principal,
                FixturePrincipal::ActivityProbe | FixturePrincipal::VisualProbe(_)
            )
            && profile_request(&parcel.bytes, endpoint.principal).unwrap_or(false);
        source.settings_read = settings_request(
            endpoint.principal,
            target.principal,
            node.binder,
            code,
            flags,
            &parcel.bytes,
        );
        // ActivityProbe and visual fixtures use the same appId in different volumes.
        // Reject the headless principal before the allocator sees any request.
        if matches!(target.principal, FixturePrincipal::GraphicsAllocator)
            && matches!(endpoint.principal, FixturePrincipal::ActivityProbe)
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        source.allocate_graphics =
            matches!(
                endpoint.principal,
                FixturePrincipal::SystemUi
                    | FixturePrincipal::HomeProbe
                    | FixturePrincipal::VisualProbe(_)
            ) && matches!(target.principal, FixturePrincipal::GraphicsAllocator)
                && code == 2
                && flags & super::parcel::ONE_WAY == 0
                && super::wire::Reader::new(&parcel.bytes)
                    .interface(super::super::super::graphics_allocator::DESCRIPTOR)
                    .is_ok();
        if matches!(
            parcel.region,
            Some(
                super::SharedRegion::Profile(_)
                    | super::SharedRegion::Settings(_)
                    | super::SharedRegion::Graphics(_)
            )
        ) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        if let Some(super::SharedRegion::Drawing(size, producer)) = parcel.region {
            if producer != 0
                || endpoint.pid == 0
                || !matches!(
                    endpoint.principal,
                    FixturePrincipal::SystemUi
                        | FixturePrincipal::HomeProbe
                        | FixturePrincipal::VisualProbe(_)
                )
                || !matches!(target.principal, FixturePrincipal::SurfaceFlinger)
                || node.binder != 3
                || code != 8
                || flags != 0x11
                || super::wire::Reader::new(&parcel.bytes)
                    .interface(descriptors::SURFACE_COMPOSER)
                    .is_err()
            {
                return Err(ErrorKind::PermissionDenied.into());
            }
            // Android oneway calls expose pid 0. Only the host compositor
            // receives the authenticated producer identity out of band.
            parcel.region = Some(super::SharedRegion::Drawing(size, endpoint.pid));
        } else if parcel.region.is_some()
            && !font_binding(
                endpoint.principal,
                target.principal,
                code,
                flags,
                &parcel.bytes,
            )
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        // HostService erases these requests before returning the slot. Never
        // deliver a key through a guest arena, a file, or an unmarked parcel.
        if matches!(target.principal, super::FixturePrincipal::Vold)
            && code == 44
            && flags & super::parcel::CLEAR_BUF == 0
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        if matches!(target.principal, super::FixturePrincipal::Keystore) {
            use super::parcel::{CLEAR_BUF, ONE_WAY};
            let access = match (node.binder, code) {
                (2, 1) | (4.., 1..=4) => Some("use"),
                (2, 3) => Some("rebind"),
                (1, 2) => Some("get_info"),
                (1, 5) => Some("delete"),
                _ => None,
            };
            if flags & ONE_WAY != 0
                || parcel.file.is_some()
                || !parcel.offsets.is_empty()
                || (matches!((node.binder, code), (2, 1 | 3) | (3, 2) | (4.., 1..=4))
                    && flags & CLEAR_BUF == 0)
                || (node.binder == 3
                    && code == 2
                    && !policy.change_keystore_user(endpoint.principal)?)
            {
                return Err(ErrorKind::PermissionDenied.into());
            }
            if let Some(op) = access
                && !policy.locksettings_key(endpoint.principal, op)?
            {
                return Err(ErrorKind::PermissionDenied.into());
            }
        }
        if flags & super::parcel::CLEAR_BUF != 0
            && !storage
            && !(matches!(endpoint.principal, super::FixturePrincipal::SystemServer)
                && matches!(
                    target.principal,
                    super::FixturePrincipal::Vold | super::FixturePrincipal::Keystore
                )
                && flags & super::parcel::ONE_WAY == 0
                && parcel.file.is_none())
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        if !policy.binder_call(endpoint.principal, target.principal)? {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let packages = self.package_offers.as_ref().filter(|_| {
            code == 3
                && matches!(endpoint.principal, FixturePrincipal::SystemServer)
                && matches!(target.principal, FixturePrincipal::ServiceManager)
        });
        let offer = if packages.is_some() || self.first_use.is_some() {
            Offer::decode_at(endpoint, target.principal, code, &parcel)
        } else {
            None
        };
        let lookup = if let Some(count) = &self.transactions {
            let request = count.call(
                endpoint.principal,
                target.principal,
                &parcel.bytes,
                code,
                flags & super::parcel::ONE_WAY != 0,
            );
            let interest = self.first_use.as_ref().and_then(|_| {
                let (name, complete) = request.as_ref()?;
                FirstUse::interest(&parcel, name, *complete)
            });
            source.lookup = request.map(|(name, _)| name);
            interest
        } else {
            self.first_use
                .as_ref()
                .and_then(|_| FirstUse::lookup(target.principal, code, &parcel))
        };
        // Never materialize a private payload in the reference log. Leaving
        // the caller without a capture ID also excludes its eventual reply.
        if let Some(capture) = &self.capture
            && !parcel.clear
        {
            source.capture = capture.request(
                endpoint.principal,
                target.principal,
                &parcel.bytes,
                &parcel.offsets,
                code,
            );
        }
        let sender = (endpoint.pid, endpoint.principal);
        let mut transfer = None;
        parcel.transfer(endpoint, source.tid, &target, |file| {
            if file {
                if node.flags & FLAT_BINDER_FLAG_ACCEPTS_FDS == 0 {
                    return Ok(false);
                }
                policy.fd_use(target.principal, endpoint.principal)
            } else {
                once(&mut transfer, || {
                    policy.binder_transfer(endpoint.principal, target.principal)
                })
            }
        })?;
        // Capture only after transfer, while the translated handle is
        // still pinned. A refused post drops the witness without an event.
        let offer = offer.map(|(offer, offset)| {
            let witness = self.first_use.as_ref()
                .filter(|trace| trace.tracks_releases())
                .and_then(|_| target.offered_object(&parcel, offset));
            (offer, witness)
        });
        #[cfg(feature = "keystore")]
        let observation = self
            .startup
            .as_ref()
            .and_then(|s| s.request(endpoint, &target, code, &parcel.bytes));
        let result = target.post(Message::Call(Incoming {
            code,
            flags,
            parcel,
            target: node,
            reply: source,
            return_to: parent
                .filter(|caller| {
                    flags & super::parcel::ONE_WAY == 0 && Arc::ptr_eq(&caller.endpoint, &target)
                })
                .map(|caller| caller.transaction.clone()),
            queued: std::time::Instant::now(),
        }));
        if result.is_ok() {
            #[cfg(feature = "keystore")]
            if let Some(mark) = observation {
                mark.commit();
            }
            if let (Some(gate), Some((Offer { name, .. }, _))) = (packages, &offer)
                && matches!(name.as_str(), "package" | "activity")
                && let Ok(mut gate) = gate.lock()
            {
                gate.observe(sender.0, name);
            }
            if let Some(trace) = &self.first_use {
                trace.delivered(
                    sender,
                    (target.pid, target.principal),
                    node.binder,
                    code,
                    offer,
                    lookup,
                );
            }
        }
        result.map(|()| target)
    }

    pub(in super::super) fn send_reply(
        &self,
        endpoint: &Arc<Endpoint>,
        tid: i64,
        caller: &Caller,
        status_reply: bool,
        mut parcel: Parcel,
        allows_files: bool,
    ) -> std::io::Result<()> {
        if let Some(super::SharedRegion::Profile(pid)) = parcel.region
            && (status_reply
                || !allows_files
                || !caller.profile_request
                || pid != caller.endpoint.pid
                || !matches!(endpoint.principal, FixturePrincipal::SystemServer)
                || !matches!(
                    caller.endpoint.principal,
                    FixturePrincipal::ActivityProbe
                        | FixturePrincipal::HomeProbe
                        | FixturePrincipal::VisualProbe(_)
                ))
        {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        // Only the authority of the app hands over what the user chose, and
        // only to that app.
        if parcel.withheld {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        if (parcel.document || parcel.bridge)
            && (status_reply
                || !allows_files
                || !matches!(endpoint.principal, FixturePrincipal::HostedActivity(_))
                || !activity_region_peers(caller.endpoint.principal, endpoint.principal))
        {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        // A file goes from app to app with the access of its open.
        if parcel.provided && apps(endpoint.principal, caller.endpoint.principal) {
            parcel.provided = false;
            parcel.shared = true;
        }
        if parcel.shared
            && (status_reply
                || !allows_files
                || !apps(endpoint.principal, caller.endpoint.principal))
        {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        // The app hands over a file of its own, and only because the authority
        // asked its provider to open it.
        if parcel.provided && (status_reply || !allows_files || !caller.provider_file) {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        if parcel.input_channel
            && (status_reply
                || !allows_files
                || !caller.window_add
                || !window_peers(
                    self.hosted_windows,
                    caller.endpoint.principal,
                    endpoint.principal,
                )
                || !parcel.window_channel().unwrap_or(false))
        {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        if matches!(
            parcel.region,
            Some(super::SharedRegion::Fonts(_) | super::SharedRegion::Drawing(..))
        ) || (matches!(parcel.region, Some(super::SharedRegion::Graphics(_)))
            && (status_reply
                || !allows_files
                || !caller.allocate_graphics
                || !matches!(endpoint.principal, FixturePrincipal::GraphicsAllocator)
                || !matches!(
                    caller.endpoint.principal,
                    FixturePrincipal::SystemUi
                        | FixturePrincipal::HomeProbe
                        | FixturePrincipal::VisualProbe(_)
                )))
            || (matches!(parcel.region, Some(super::SharedRegion::Settings(_)))
                && (status_reply
                    || !allows_files
                    || !caller.settings_read
                    || !activity_region_peers(caller.endpoint.principal, endpoint.principal)))
            || (parcel.tube.is_some()
                && (status_reply
                    || !allows_files
                    || !matches!(endpoint.principal, FixturePrincipal::SurfaceFlinger)
                    || !matches!(
                        caller.endpoint.principal,
                        FixturePrincipal::SystemUi
                            | FixturePrincipal::ActivityProbe
                            | FixturePrincipal::HomeProbe
                            | FixturePrincipal::VisualProbe(_)
                    )))
        {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        if status_reply
            && (parcel.bytes.len() != 4 || !parcel.offsets.is_empty() || parcel.file.is_some())
        {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        // A null binder is written without an object offset (libbinder
        // flattenBinder), so a lookup reply with no object found no service.
        if let (Some(count), Some(name)) = (&self.transactions, &caller.lookup)
            && matches!(endpoint.principal, FixturePrincipal::ServiceManager)
            && !status_reply
            && parcel.offsets.is_empty()
        {
            count.absent(caller.endpoint.principal, name.clone());
        }
        // A reply can independently require clearing (private transport tag 8).
        if let (Some(capture), Some(id)) = (&self.capture, caller.capture)
            && !parcel.clear
        {
            capture.reply(id, status_reply, &parcel.bytes, &parcel.offsets);
        }
        let mut policy = self.policy.lock().map_err(|_| std::io::ErrorKind::Other)?;
        if caller.transaction.strong_count() == 0 {
            return Ok(());
        }
        let recipient = &caller.endpoint;
        let mut transfer = None;
        parcel.transfer(endpoint, tid, recipient, |file| {
            if file {
                if !allows_files {
                    return Ok(false);
                }
                policy.fd_use(recipient.principal, endpoint.principal)
            } else {
                once(&mut transfer, || {
                    policy.binder_transfer(endpoint.principal, recipient.principal)
                })
            }
        })?;
        recipient.post(Message::Reply {
            sender: Arc::clone(endpoint),
            destination: caller.transaction.clone(),
            flags: if status_reply {
                super::parcel::STATUS_CODE
            } else {
                0
            },
            parcel,
        })
    }
}
