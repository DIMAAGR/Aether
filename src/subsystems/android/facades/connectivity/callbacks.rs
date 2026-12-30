//! Observe routes only for jobs and subscriptions, retaining one watch per messenger.
use super::*;
use crate::core::constants::android::permission as permission_names;

impl Networks {
    /// Look at the Mac again. A new way out is a new network.
    pub(super) fn refresh(&mut self) {
        self.current = match ((self.probe)(), self.current.take()) {
            (None, _) => None,
            (Some(link), Some(Current { id, .. })) => Some(Current { id, link }),
            (Some(link), None) => {
                let id = self.next;
                self.next += 1;
                Some(Current { id, link })
            }
        };
    }

    fn has_listeners(&self) -> bool {
        self.requests
            .values()
            .any(|r| r.messenger.is_some() && r.satisfiable)
    }

    /// Subscribe before sampling. Otherwise a change between the probe and
    /// the first wait could leave a job asleep without a deadline to wake it.
    fn start_watch(&mut self) {
        match RouteChanges::watch() {
            Ok(changes) => self.changes = Some(changes),
            Err(error) => note(format_args!("connectivity: changes not followed: {error}")),
        }
        self.refresh();
    }

    /// ActivityAuthority delivers callbacks before attending jobs. An eligible
    /// listener already attempted subscription this turn, even on failure.
    pub(in super::super) fn follow(&mut self, wanted: bool) {
        if wanted && self.changes.is_none() && !self.has_listeners() {
            self.start_watch();
        } else if !wanted && self.followed && !self.has_listeners() {
            self.changes = None;
        }
        self.followed = wanted;
    }

    pub(in super::super) fn has(&self, asked: &Capabilities) -> bool {
        self.current.is_some() && asked.satisfied()
    }

    pub(in super::super) fn shown(&self) -> Option<i32> {
        self.current.as_ref().map(|current| current.id)
    }

    pub(in super::super) fn signal(&self) -> Option<BorrowedFd<'_>> {
        self.changes.as_ref().map(AsFd::as_fd)
    }

    /// Send each callback what it has not heard yet.
    pub(in super::super) fn tell(&mut self, app: &impl App) {
        if self.changes.is_none() {
            // Only callbacks can start the watch here. A job that requested it
            // last turn may already have been cancelled since the failed open.
            if !self.has_listeners() {
                return;
            }
            self.start_watch();
        } else if !self.followed && !self.has_listeners() {
            self.changes = None;
            return;
        } else if self.changes.as_ref().is_some_and(RouteChanges::news) {
            self.refresh();
        }
        let current = &self.current;
        let mut fields = CallbackFields::default();
        for request in self.requests.values_mut() {
            let Some(messenger) = request.messenger.filter(|_| request.satisfiable) else {
                continue;
            };
            if request.told == *current {
                continue;
            }
            let same = matches!((&request.told, current), (Some(a), Some(b)) if a.id == b.id);
            if let Some(told) = request.told.as_ref().filter(|_| !same) {
                notify(
                    app,
                    messenger,
                    CALLBACK_LOST,
                    &request.parcel,
                    told,
                    &mut fields,
                );
            }
            if let Some(current) = current {
                let what = if same {
                    CALLBACK_IP_CHANGED
                } else {
                    CALLBACK_AVAILABLE
                };
                notify(app, messenger, what, &request.parcel, current, &mut fields);
            }
            request.told.clone_from(current);
        }
    }

    fn drop_messenger(&mut self, app: &impl App, id: i32) -> io::Result<()> {
        let Some(handle) = self.requests.remove(&id).and_then(|r| r.messenger) else {
            return Ok(());
        };
        // The callbacks of a process usually share one messenger.
        if (self.requests.values()).any(|other| other.messenger == Some(handle)) {
            return Ok(());
        }
        app.forget(handle, false)
    }

    pub(in super::super) fn release(&mut self, app: &impl App) -> io::Result<()> {
        let mut result = Ok(());
        while let Some(id) = self.requests.keys().next().copied() {
            result = result.and(self.drop_messenger(app, id));
        }
        self.followed = false;
        self.changes = None;
        result
    }

    pub(in super::super) fn died(&mut self, app: &impl App, cookie: u64) -> bool {
        let Ok(handle) = u32::try_from(cookie) else {
            return false;
        };
        // Multiple requests share one death watch. A foreign death still
        // belongs to the other listeners and must not consume a reference.
        let before = self.requests.len();
        self.requests
            .retain(|_, request| request.messenger != Some(handle));
        if self.requests.len() == before {
            return false;
        }
        if let Err(error) = app.forget(handle, true) {
            note(format_args!(
                "connectivity: release dead callback failed: {error}"
            ));
        }
        true
    }

    pub(in super::super) fn answer(
        &mut self,
        app: &impl App,
        call: &Call<'_>,
        package: &str,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        if call.code == GET_PROXY_FOR_NETWORK {
            // A null `Network`, or its net id.
            if request.i32().map_err(malformed)? != 0 {
                request.i32().map_err(malformed)?;
            }
            finish(request)?;
            reply.i32(0);
            return Ok(());
        }
        if matches!(call.code, REQUEST_NETWORK | LISTEN_FOR_NETWORK) {
            return self.register(app, call, package, request, reply);
        }
        if call.code == RELEASE_NETWORK_REQUEST {
            // r1 ignores a request that is not the caller's.
            if request.i32().map_err(malformed)? != 1 {
                return Err(malformed(io::ErrorKind::InvalidData.into()));
            }
            Capabilities::read(request).map_err(malformed)?;
            request.i32().map_err(malformed)?;
            let id = request.i32().map_err(malformed)?;
            request.string().map_err(malformed)?;
            finish(request)?;
            if let Err(error) = self.drop_messenger(app, id) {
                note(format_args!(
                    "connectivity: release of a callback failed: {error}"
                ));
            }
            return Ok(());
        }
        if !self.grants.access {
            return Err(denied(permission_names::ACCESS_NETWORK_STATE));
        }
        // The legacy type, or the network, that is asked for.
        let mut asked = None;
        match call.code {
            GET_NETWORK_INFO | GET_NETWORK_FOR_TYPE => {
                asked = Some(request.i32().map_err(malformed)?);
            }
            GET_LINK_PROPERTIES | GET_NETWORK_CAPABILITIES | GET_NETWORK_INFO_FOR_UID => {
                if request.i32().map_err(malformed)? != 0 {
                    asked = Some(request.i32().map_err(malformed)?);
                }
                if call.code == GET_NETWORK_CAPABILITIES {
                    request.nullable_string().map_err(malformed)?;
                    request.nullable_string().map_err(malformed)?;
                }
                if call.code == GET_NETWORK_INFO_FOR_UID {
                    // No network is blocked here, for any uid.
                    request.i32().map_err(malformed)?;
                    request.i32().map_err(malformed)?;
                }
            }
            _ => {}
        }
        finish(request)?;
        self.refresh();
        let current = self.current.as_ref();
        let known = current.filter(|current| asked == Some(current.id));
        let object = |reply: &mut Writer, fields: Option<Vec<u8>>| {
            reply.i32(i32::from(fields.is_some()));
            reply.bytes.extend(fields.into_iter().flatten());
        };
        let network = |current: &Current| current.id.to_le_bytes().to_vec();
        match call.code {
            GET_ACTIVE_NETWORK => object(reply, current.map(network)),
            GET_NETWORK_FOR_TYPE => object(
                reply,
                current
                    .filter(|_| asked == Some(TYPE_ETHERNET))
                    .map(network),
            ),
            GET_ALL_NETWORKS => {
                reply.i32(i32::from(current.is_some()));
                if let Some(current) = current {
                    object(reply, Some(network(current)));
                }
            }
            GET_ACTIVE_NETWORK_INFO if current.is_some() => {
                network_info(reply, TYPE_ETHERNET, true);
            }
            GET_NETWORK_INFO_FOR_UID if known.is_some() => {
                network_info(reply, TYPE_ETHERNET, true);
            }
            // The radio is there, turned off, as `WifiManager` says.
            GET_NETWORK_INFO if asked == Some(TYPE_WIFI) => network_info(reply, TYPE_WIFI, false),
            GET_NETWORK_INFO if asked == Some(TYPE_ETHERNET) => {
                network_info(reply, TYPE_ETHERNET, current.is_some());
            }
            GET_ALL_NETWORK_INFO => {
                reply.i32(2);
                network_info(reply, TYPE_WIFI, false);
                network_info(reply, TYPE_ETHERNET, current.is_some());
            }
            GET_ACTIVE_LINK_PROPERTIES => object(reply, current.map(Current::link_properties)),
            GET_LINK_PROPERTIES => object(reply, known.map(Current::link_properties)),
            GET_NETWORK_CAPABILITIES => object(reply, known.map(Current::capabilities)),
            // r1 calls no network metered, to be safe.
            IS_ACTIVE_NETWORK_METERED => {
                reply.i32(i32::from(current.is_none()));
            }
            _ => {
                reply.i32(0);
            }
        }
        Ok(())
    }

    pub(super) fn register(
        &mut self,
        app: &impl App,
        call: &Call<'_>,
        package: &str,
        r: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        const TRACK_DEFAULT: i32 = 2;
        const REQUEST: i32 = 3;
        let listening = call.code == LISTEN_FOR_NETWORK;
        if !listening && r.i32().map_err(malformed)? != INVALID_UID {
            return Err(denied(permission_names::NETWORK_SETTINGS));
        }
        let asked = match r.i32().map_err(malformed)? {
            0 => None,
            1 => Some(Capabilities::read(r).map_err(|e| {
                if e.kind() == io::ErrorKind::Unsupported {
                    unanswered("network request shape")
                } else {
                    malformed(e)
                }
            })?),
            _ => return Err(malformed(io::ErrorKind::InvalidData.into())),
        };
        let kind = if listening {
            1
        } else {
            r.i32().map_err(malformed)?
        };
        // `Messenger`, then the binder whose death ends the request. The same
        // process holds both, so the messenger tells for the two.
        let messenger = if r.i32().map_err(malformed)? != 0 {
            r.nullable_handle().map_err(malformed)?.filter(|h| *h != 0)
        } else {
            None
        };
        if !listening && r.i32().map_err(malformed)? != 0 {
            return Err(unanswered("network request with a timeout"));
        }
        r.nullable_handle().map_err(malformed)?;
        if !listening && r.i32().map_err(malformed)? != TYPE_NONE {
            return Err(denied("legacy network type"));
        }
        r.i32().map_err(malformed)?; // callback flags
        let name = r.nullable_string().map_err(malformed)?;
        r.nullable_string().map_err(malformed)?;
        finish(r)?;
        if name.as_deref() != Some(package) {
            return Err(denied("the calling package"));
        }
        let (mut wanted, kind) = match (kind, asked) {
            (1, Some(asked)) if self.grants.access => (asked, "LISTEN"),
            (TRACK_DEFAULT, _) if self.grants.access => {
                (Capabilities::default_network(), "TRACK_DEFAULT")
            }
            (REQUEST, Some(asked)) if self.grants.change => (asked, "REQUEST"),
            (1 | TRACK_DEFAULT, _) if !self.grants.access => {
                return Err(denied(permission_names::ACCESS_NETWORK_STATE));
            }
            (REQUEST, _) if !self.grants.change => {
                return Err(denied(permission_names::CHANGE_NETWORK_STATE));
            }
            _ => return Err(unanswered("network request type")),
        };
        if listening && !self.grants.change {
            wanted.capabilities |= 1 << NET_CAPABILITY_FOREGROUND;
        }
        if self.requests.len() == MAX_REQUESTS {
            // ServiceSpecificException, with an empty remote stack trace.
            reply.bytes.clear();
            reply
                .i32(EX_SERVICE_SPECIFIC)
                .i32(-1)
                .i32(0)
                .i32(TOO_MANY_REQUESTS);
            return Ok(());
        }
        if let Some(handle) = messenger
            && !(self.requests.values()).any(|other| other.messenger == Some(handle))
        {
            app.watch(handle).map_err(|error| {
                note(format_args!("connectivity: callback not kept: {error}"));
                unanswered("network callback not watched")
            })?;
        }
        self.last += 1;
        reply.i32(1);
        let start = reply.bytes.len();
        wanted.write(reply, call.uid as i32, package);
        reply.i32(TYPE_NONE).i32(self.last).string(kind);
        let request = Request {
            messenger,
            parcel: reply.bytes[start..].to_vec(),
            satisfiable: kind == "TRACK_DEFAULT" || wanted.satisfied(),
            told: None,
        };
        // Registration only returns the request. The first listener samples
        // after subscription in tell. Existing watches can be shared at once.
        if self.changes.is_some() && request.messenger.is_some() && request.satisfiable {
            self.refresh();
        }
        self.requests.insert(self.last, request);
        Ok(())
    }
}

/// Per delivery pass in a single app's Networks. All recipients see the
/// same public projection of the current link. LOST refers to an older id
/// and never reads these fields. Keep the request and id per message.
#[derive(Default)]
struct CallbackFields {
    capabilities: Option<Vec<u8>>,
    link: Option<Vec<u8>>,
}

/// `ConnectivityService.callCallbackForRequest`, through `Messenger.send`.
fn notify(
    app: &impl App,
    messenger: u32,
    what: i32,
    request: &[u8],
    network: &Current,
    fields: &mut CallbackFields,
) {
    use bundle::Reply::Parcelable;
    let id = network.id.to_le_bytes();
    let mut entries = vec![
        (
            "NetworkRequest",
            Parcelable("android.net.NetworkRequest", request),
        ),
        ("Network", Parcelable("android.net.Network", &id)),
    ];
    if what == CALLBACK_AVAILABLE {
        let capabilities = fields
            .capabilities
            .get_or_insert_with(|| network.capabilities());
        entries.push((
            "NetworkCapabilities",
            Parcelable("android.net.NetworkCapabilities", capabilities),
        ));
    }
    if what != CALLBACK_LOST {
        let link = fields.link.get_or_insert_with(|| network.link_properties());
        entries.push((
            "LinkProperties",
            Parcelable("android.net.LinkProperties", link),
        ));
    }
    let mut message = Writer::default();
    message.interface(MESSENGER).i32(1);
    // `Message`: what, two arguments (not blocked), no object and no time.
    message.i32(what).i32(0).i32(0).i32(0).i64(0);
    bundle::write(&mut message, entries);
    message.null_binder(); // replyTo
    message.i32(-1).i32(-1); // sender and work source
    if let Err(error) = app.send(messenger, 1, Parcel::new(message.bytes, Vec::new())) {
        note(format_args!(
            "connectivity: callback {what} failed: {error}"
        ));
    }
}
