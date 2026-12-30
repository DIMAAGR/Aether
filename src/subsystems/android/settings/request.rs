//! Decode provider calls and preserve the distinction between exceptions and status.
use super::*;
use crate::android::binder::refusal::note;

impl Table {
    fn of(method: &str) -> Option<Self> {
        match method {
            "GET_global" => Some(Self::Global),
            "GET_system" => Some(Self::System),
            "GET_secure" => Some(Self::Secure),
            _ => None,
        }
    }
}

fn malformed(_: io::Error) -> Refusal {
    Refusal::Database(DB_ILLEGAL_ARGUMENT, "malformed request".into())
}

pub(super) fn unanswered(reason: impl Into<String>) -> Refusal {
    Refusal::Database(DB_UNSUPPORTED_OPERATION, reason.into())
}

// DeviceConfig.PUBLIC_NAMESPACES in r1.
pub(in super::super) fn public_namespace(namespace: &str) -> bool {
    matches!(
        namespace,
        "autofill"
            | "textclassifier"
            | "runtime"
            | "statsd_java"
            | "statsd_java_boot"
            | "selection_toolbar"
            | "device_policy_manager"
            | "content_capture"
    )
}

fn config_request(extras: &[(String, bundle::Value)]) -> Option<(&str, bool)> {
    let mut prefix = None;
    let mut tracking = false;
    for (key, value) in extras {
        match (key.as_str(), value) {
            ("_prefix", bundle::Value::String(p))
                if prefix.is_none()
                    && (p == OVERRIDES || public_namespace(p.strip_suffix('/')?)) =>
            {
                prefix = Some(p.as_str())
            }
            (TRACK_GENERATION, bundle::Value::Null) if !tracking => tracking = true,
            _ => return None,
        }
    }
    Some((prefix?, tracking))
}

fn tracked_config_request_for(mut input: Reader<'_>, allows: impl FnOnce(&str) -> bool) -> bool {
    matches!(input.nullable_string(), Ok(None))
        && matches!(bundle::read(&mut input), Ok(Some(extras)) if input.is_empty()
            && matches!(config_request(&extras), Some((prefix, true)) if allows(prefix)))
}

pub(crate) fn tracked_config_request(input: Reader<'_>) -> bool {
    tracked_config_request_for(input, |_| true)
}

pub(crate) fn tracked_textclassifier_request(input: Reader<'_>) -> bool {
    tracked_config_request_for(input, |prefix| {
        matches!(prefix, "textclassifier/" | OVERRIDES)
    })
}

impl SettingsAuthority {
    fn call(&mut self, call: &Call<'_>) -> Result<Parcel, Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(DESCRIPTOR).map_err(|_| {
            Refusal::Exception(
                EX_SECURITY,
                "Binder invocation to an incorrect interface".into(),
            )
        })?;
        // AttributionSourceState: the provider reads the calling uid from
        // Binder, never from the attribution.
        let size = usize::try_from(request.i32().map_err(malformed)?)
            .ok()
            .and_then(|size| size.checked_sub(4))
            .ok_or_else(|| malformed(io::ErrorKind::InvalidData.into()))?;
        request.take(size).map_err(malformed)?;
        let authority = request.nullable_string().map_err(malformed)?;
        let method = request.nullable_string().map_err(malformed)?;
        let name = request.nullable_string().map_err(malformed)?;
        let extras = bundle::read(&mut request).map_err(|error| match error.kind() {
            io::ErrorKind::Unsupported => unanswered("extras value type"),
            _ => malformed(error),
        })?;
        if !request.is_empty() {
            return Err(malformed(io::ErrorKind::InvalidData.into()));
        }
        // ContentProvider.Transport.validateIncomingAuthority.
        let authority = authority.unwrap_or_default();
        if authority != AUTHORITY {
            return Err(Refusal::Exception(
                EX_SECURITY,
                format!(
                    "The authority {authority} does not match the one of the contentProvider: {AUTHORITY}"
                ),
            ));
        }
        if call.uid / PER_USER_RANGE != 0 {
            return Err(unanswered(format!("user {}", call.uid / PER_USER_RANGE)));
        }
        let method = method.unwrap_or_default();
        if method == "LIST_config" && name.is_none() && (self.callers)(call.uid).is_some() {
            let (prefix, tracking) = extras
                .as_deref()
                .and_then(config_request)
                .ok_or_else(|| unanswered("config prefix"))?;
            // DeviceConfig applies overrides in the consumer. Never return
            // overrides for a namespace the caller cannot read directly.
            let rows = self
                .config
                .prefix(prefix)
                .filter(|(key, _)| {
                    prefix != OVERRIDES
                        || key[OVERRIDES.len()..]
                            .split_once(':')
                            .is_some_and(|(ns, _)| public_namespace(ns))
                })
                .collect();
            #[cfg(feature = "counter-audit")]
            note(format_args!(
                "settings-authority: code={} uid={} LIST_config prefix={prefix} tracking={tracking}",
                call.code, call.uid
            ));
            return Ok(Self::reply(
                Reply::StringMap(rows),
                tracking
                    .then(|| self.config_generations.track(prefix))
                    .flatten(),
            ));
        }
        if let Some(name) = name.as_deref()
            && let Some(reply) = self.kept_reply(&method, name, extras.as_deref())
        {
            return Ok(reply);
        }
        // `mutateGlobalSetting` and `mutateSecureSetting` ask this first. No app
        // here holds a permission that r1 keeps for the system.
        if matches!(method.as_str(), "PUT_global" | "PUT_secure") {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "Permission denial, must have one of: \
                 [android.permission.WRITE_SECURE_SETTINGS]"
                    .into(),
            ));
        }
        let table = Table::of(&method).ok_or_else(|| unanswered(format!("method {method}")))?;
        let name = name.ok_or_else(|| unanswered("null name"))?;
        self.enforce_readable(call.uid, table, &name)?;
        let tracking = extras
            .as_ref()
            .is_some_and(|extras| extras.iter().any(|(key, _)| key == TRACK_GENERATION));
        self.value_reply(table, &name, tracking)
    }

    /// `packageValueForCallResult`. Borrow the immutable row once, including
    /// for identity and index selection, while publishing to a separate registry.
    fn value_reply(&mut self, table: Table, name: &str, tracking: bool) -> Result<Parcel, Refusal> {
        let store = match table {
            Table::Global => &self.global,
            Table::System => &self.system,
            Table::Secure => &self.secure,
        };
        let covered = store.covers(name);
        let identity = table == Table::Secure && name == ANDROID_ID;
        let value = if covered || identity {
            store.get(name)
        } else {
            None
        };
        if identity && value.is_none() {
            return Err(unanswered("android_id needs a per-app identity"));
        }
        // Only identify declared keys in the response to the caller.
        if !covered {
            return Err(unanswered(match self.keys(table).get(name) {
                Some(_) => format!("unmodelled initial {table:?} setting {name}"),
                None => format!("unmodelled initial {table:?} setting"),
            }));
        }
        let predefined = tracking && (value.is_some() || self.keys(table).get(name).is_some());
        let key = if predefined { name } else { UNSET };
        let tracker = tracking
            .then(|| self.generations.as_mut()?[table as usize].track(key))
            .flatten();
        Ok(Self::reply(Reply::String(value), tracker))
    }

    pub(super) fn reply(
        value: Reply<'_>,
        tracker: Option<(usize, i32, generation::Region)>,
    ) -> Parcel {
        let mut entries = Vec::with_capacity(if tracker.is_some() { 4 } else { 1 });
        entries.push((VALUE, value));
        let mut region = None;
        if let Some((index, generation, exported)) = tracker {
            entries.push((TRACK_GENERATION, Reply::IntArray));
            entries.push((GENERATION_INDEX, Reply::Integer(index as i32)));
            entries.push((GENERATION, Reply::Integer(generation)));
            region = Some(exported);
        }
        let mut reply = Writer::default();
        reply.i32(0);
        let offsets = bundle::write(&mut reply, entries);
        let mut parcel = Parcel::new(reply.bytes, offsets);
        if let Some((label, file)) = region {
            parcel.file = Some(file);
            parcel.region = Some(SharedRegion::Settings(label));
        }
        parcel
    }
}

impl Service for SettingsAuthority {
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        if self.reply_flags(call.node, call.code) == STATUS_CODE {
            note(format_args!(
                "settings-authority: unknown code={} uid={}",
                call.code, call.uid
            ));
            return Parcel::new(UNKNOWN_TRANSACTION.to_le_bytes().to_vec(), Vec::new());
        }
        let mut reply = Writer::default();
        let refusal = match call.code {
            PING => None,
            INTERFACE => {
                reply.string(DESCRIPTOR);
                None
            }
            CALL => match self.call(call) {
                Ok(parcel) => return parcel,
                Err(refusal) => Some(refusal),
            },
            // r1 opens only the ringtone caches, and no ringtone is cached.
            OPEN_FILE | OPEN_ASSET_FILE | OPEN_TYPED_ASSET_FILE => Some(Refusal::Database(
                DB_FILE_NOT_FOUND,
                "Direct file access no longer supported; ringtone playback is available \
                 through android.media.Ringtone"
                    .into(),
            )),
            code => Some(unanswered(format!("code {code}"))),
        };
        // Emit a refusal once, at the Binder boundary. The Android reply may
        // include caller-supplied method or key text. Keep it out of host logs,
        // even when counter-audit is enabled.
        match refusal {
            None => {}
            Some(Refusal::Exception(exception, reason)) => {
                note(format_args!(
                    "settings-authority: refused code={} uid={} exception={exception}",
                    call.code, call.uid
                ));
                reply.i32(exception).string(&reason).i32(0);
            }
            Some(Refusal::Database(code, reason)) => {
                note(format_args!(
                    "settings-authority: unanswered code={} uid={} database={code}",
                    call.code, call.uid
                ));
                reply.i32(code).string(&reason);
            }
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    fn oneway(&mut self, call: &Call<'_>) {
        let kind = if ONEWAY_CODES.contains(&call.code) {
            "unanswered"
        } else {
            "unknown"
        };
        note(format_args!(
            "settings-authority: {kind} oneway code={} uid={}",
            call.code, call.uid
        ));
    }

    fn reply_flags(&self, node: u64, code: u32) -> u32 {
        if node == NODE && (PROVIDER_CODES.contains(&code) || matches!(code, PING | INTERFACE)) {
            0
        } else {
            STATUS_CODE
        }
    }
}
