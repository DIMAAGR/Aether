use super::*;

/// The one sticky broadcast that reaches an app here. It says the same as
/// `BatteryManager` and `PowerManager`: a full battery on AC power.
fn battery() -> io::Result<Intent> {
    const FLAGS: i32 = 0x6000_0010; // as the reference sends it
    let units: Vec<u16> = "Li-ion".encode_utf16().collect();
    let mut extras = Writer::default();
    bundle::write(
        &mut extras,
        vec![
            ("status", Reply::Integer(5)), // BATTERY_STATUS_FULL
            ("health", Reply::Integer(2)), // BATTERY_HEALTH_GOOD
            ("present", Reply::Boolean(true)),
            ("level", Reply::Integer(100)),
            ("scale", Reply::Integer(100)),
            ("battery_low", Reply::Boolean(false)),
            ("plugged", Reply::Integer(1)), // BATTERY_PLUGGED_AC
            ("voltage", Reply::Integer(5000)),
            ("temperature", Reply::Integer(250)),
            ("technology", Reply::String(Some(&units))),
        ],
    );
    Ok(Intent {
        action: Some(BATTERY_CHANGED.into()),
        flags: FLAGS,
        content_user_hint: -2,
        extras: PrivateExtras::read(&mut Reader::new(&extras.bytes))?,
        ..Default::default()
    })
}

/// `Parcel.writeStringArray`, where null is no entry.
pub(super) fn strings(request: &mut Reader<'_>) -> Result<Vec<String>, Refusal> {
    let count = request.i32().map_err(malformed)?;
    if !(-1..=256).contains(&count) {
        return Err(invalid());
    }
    (0..count)
        .map(|_| request.string().map_err(malformed))
        .collect()
}

fn optional(request: &mut Reader<'_>) -> Result<Vec<String>, Refusal> {
    match request.i32().map_err(malformed)? {
        0 => Ok(Vec::new()),
        1 => strings(request),
        _ => Err(invalid()),
    }
}

impl Filter {
    /// `IntentFilter.writeToParcel` and the permission that follows it.
    pub(super) fn read(request: &mut Reader<'_>, receiver: u32, pid: u32) -> Result<Self, Refusal> {
        let actions = strings(request)?;
        let categories = optional(request)?;
        let schemes = optional(request)?;
        let mut data = false;
        for _ in 0..3 {
            data |= !optional(request)?.is_empty();
        }
        // Scheme specific parts, authorities and paths.
        for _ in 0..3 {
            data |= request.i32().map_err(malformed)? != 0;
            if data {
                break;
            }
        }
        let mut permission = None;
        let mut priority = 0;
        if !data {
            priority = request.i32().map_err(malformed)?;
            // Partial types twice, verification, instant app, order.
            for _ in 0..5 {
                request.i32().map_err(malformed)?;
            }
            if request.i32().map_err(malformed)? != 0 {
                return Err(unanswered("receiver filter extras"));
            }
            if request.i32().map_err(malformed)? != 0 {
                return Err(unanswered("receiver filter groups"));
            }
            permission = request.nullable_string().map_err(malformed)?;
            let user = request.i32().map_err(malformed)?;
            let _exported = request.i32().map_err(malformed)?;
            finish(request)?;
            if !matches!(user, -2..=0) {
                return Err(Refusal::Exception(EX_SECURITY, "another user".into()));
            }
        }
        Ok(Self {
            receiver,
            pid,
            priority,
            actions,
            categories,
            data,
            schemes,
            permission,
        })
    }

    pub(super) fn accepts(&self, intent: &Intent) -> bool {
        // `IntentFilter.matchData` without types, authorities or paths.
        let scheme = (intent.uri.as_ref()).and_then(|(_, uri)| Some(uri.split_once(':')?.0));
        !self.data
            && intent.mime_type.is_none()
            && match scheme {
                Some(scheme) => self.schemes.iter().any(|asked| asked == scheme),
                None => self.schemes.is_empty() && intent.uri.is_none(),
            }
            && (intent.action.as_ref()).is_some_and(|action| self.actions.contains(action))
            && (intent.categories.iter()).all(|category| self.categories.contains(category))
    }
}

impl Broadcasts {
    /// Whether a receiver asks for one of these actions.
    pub(in super::super) fn listens(&self, actions: &[&str]) -> bool {
        (self.filters.iter())
            .any(|f| !f.data && f.actions.iter().any(|a| actions.contains(&a.as_str())))
    }

    pub(in super::super) fn died(&mut self, receiver: u32) {
        self.filters.retain(|filter| filter.receiver != receiver);
        for record in &mut self.confirmed {
            let gone = |target: &mut Target| matches!(target, Target::Registered { receiver: r, .. } if *r == receiver);
            record.result_to.take_if(gone);
        }
    }
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(in super::super) fn broadcast_call(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        let denied = |reason: &str| Refusal::Exception(EX_SECURITY, reason.into());
        request
            .interface(ACTIVITY_MANAGER)
            .map_err(|_| denied("interface"))?;
        if !self.session_client(call)
            || !FixturePrincipal::matches_visual_context(call.security_context)
        {
            return Err(denied("receiver outside the admitted session"));
        }
        if call.code == UNREGISTER {
            let receiver = request.handle().map_err(malformed)?;
            finish(request)?;
            let before = self.broadcasts.filters.len();
            self.broadcasts.filters.retain(|f| f.receiver != receiver);
            for _ in self.broadcasts.filters.len()..before {
                self.services.release(self.app, receiver);
            }
            return Ok(());
        }
        if Some(request.handle().map_err(malformed)?) != self.thread_of(call.pid) {
            return Err(denied("unknown application thread"));
        }
        if call.code == SEND {
            self.send_broadcast(call, request)?;
            reply.i32(0); // ActivityManager.BROADCAST_SUCCESS
            return Ok(());
        }
        let name = request.nullable_string().map_err(malformed)?;
        if name.as_ref() != Some(&self.start.bind.package_name) {
            return Err(denied("another calling package"));
        }
        let _feature = request.nullable_string().map_err(malformed)?;
        let _id = request.nullable_string().map_err(malformed)?;
        let receiver = request.nullable_handle().map_err(malformed)?;
        if request.i32().map_err(malformed)? != 1 {
            return Err(invalid());
        }
        let filter = Filter::read(request, receiver.unwrap_or_default(), call.pid)?;
        let sticky = !filter.data
            && filter
                .actions
                .iter()
                .any(|action| action == BATTERY_CHANGED);
        if receiver.is_some() {
            if self.broadcasts.filters.len() >= MAX_RECEIVERS {
                return Err(Refusal::Exception(
                    EX_ILLEGAL_STATE,
                    "Too many receivers, total of 1000".into(),
                ));
            }
            self.services.hold(self.app, filter.receiver)?;
            self.broadcasts.filters.push(filter);
        }
        if !sticky {
            reply.i32(0);
            return Ok(());
        }
        let battery = battery().map_err(malformed)?;
        reply.i32(1);
        battery.write(reply);
        // A receiver also gets it, besides the answer of the registration.
        match receiver {
            Some(receiver) => {
                let pid = call.pid;
                let delivery = Delivery {
                    intent: &battery,
                    results: &Results::default(),
                    ordered: false,
                    sticky: true,
                    assumed: true,
                };
                self.schedule_receiver(&Target::Registered { receiver, pid }, &delivery)
            }
            None => Ok(()),
        }
    }
}
