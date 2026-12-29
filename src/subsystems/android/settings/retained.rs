//! Session-local data and readable keys have different ownership and lifetime.
use super::*;

impl Kept {
    pub(super) fn len(&self) -> usize {
        self.global.len() + self.secure.len()
    }
}

impl SettingsAuthority {
    pub(crate) fn new(global: Store, callers: Box<dyn Fn(u32) -> Option<Caller> + Send>) -> Self {
        Self {
            global,
            system: Store::unmodelled(),
            secure: Store::unmodelled(),
            config: Store::default(),
            config_generations: Generations::default(),
            generations: Some(Default::default()),
            callers,
            keys: Default::default(),
            kept: None,
        }
    }

    /// The user made this app a store. No setting of the device changes.
    pub(crate) fn keep_for_itself(&mut self) {
        self.kept.get_or_insert_default();
    }

    /// The answer about a name that only the store knows, if this is one.
    pub(super) fn kept_reply(
        &mut self,
        method: &str,
        name: &str,
        extras: Option<&[(String, bundle::Value)]>,
    ) -> Option<Parcel> {
        let (table, writes) = match method {
            "GET_global" => (Table::Global, false),
            "PUT_global" => (Table::Global, true),
            "GET_secure" => (Table::Secure, false),
            "PUT_secure" => (Table::Secure, true),
            _ => return None,
        };
        self.kept.as_ref()?;
        let global = table == Table::Global;
        let store = if global { &self.global } else { &self.secure };
        if self.keys(table).get(name).is_some() || store.get(name).is_some() {
            return None;
        }
        let kept = self.kept.as_mut()?;
        let full = writes && kept.len() >= KEPT_NAMES;
        let names = if global {
            &mut kept.global
        } else {
            &mut kept.secure
        };
        if !writes {
            // Without a generation, so that the client asks again.
            let value = names.get(name).map(Vec::as_slice);
            return Some(Self::reply(Reply::String(value), None));
        }
        let value = extras?.iter().find(|(key, _)| key == VALUE);
        match value.map(|(_, value)| value) {
            Some(bundle::Value::String(value)) => {
                // Avoid allocating the same key for every update. A miss
                // at capacity must still fail before encoding the value.
                let current = names.get_mut(name);
                if full && current.is_none() {
                    return None;
                }
                let units: Vec<u16> = value.encode_utf16().take(KEPT_UNITS + 1).collect();
                if units.len() > KEPT_UNITS {
                    return None;
                }
                if let Some(slot) = current {
                    *slot = units;
                } else {
                    names.insert(name.to_owned(), units);
                }
            }
            Some(bundle::Value::Null) => {
                names.remove(name);
            }
            _ => return None,
        }
        // `SettingsProvider.call` returns a null Bundle for a write.
        let mut reply = Writer::default();
        reply.i32(0).i32(-1);
        Some(Parcel::new(reply.bytes, Vec::new()))
    }

    /// Single ordinary process of user 0, with package facts already
    /// resolved at admission. No package lookup on a provider call.
    pub(crate) fn for_application(
        global: Store,
        info: &crate::android::package::parcel_info::ApplicationInfo,
    ) -> io::Result<Self> {
        let uid = u32::try_from(info.uid).map_err(|_| io::ErrorKind::InvalidData)?;
        if !crate::android::package::app_info::APPLICATION_UIDS.contains(&uid)
            || info.is_system_or_platform_signed()
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let caller = Caller {
            target_sdk: info.target_sdk_version,
            test_only: info.is_test_only(),
            privileged: false,
        };
        Ok(Self::new(
            global,
            Box::new(move |actual| (actual == uid).then_some(caller)),
        ))
    }

    /// Observation can cover only a key already modeled and readable in
    /// this immutable session. This grants no mutation or notification.
    pub(crate) fn can_observe_global(&self, uid: u32, name: &str) -> bool {
        self.global.covers(name) && self.enforce_readable(uid, Table::Global, name).is_ok()
    }

    /// `ANDROID_ID` of the one app of this session. r1 derives it from a key
    /// of the user and the signer of the app. Here the secret is the identity
    /// of the data volume, so it lasts as long as the data of the app, and no
    /// two installations share it.
    pub(crate) fn identify(&mut self, volume: &[u8; 16], package: &str) {
        let source = [b"aether android_id 1\0", &volume[..], package.as_bytes()].concat();
        let digest = crate::shared::algorithms::digest::sha256_hex(&source);
        self.secure.set(ANDROID_ID, &digest[..16]);
    }

    pub(super) fn keys(&self, table: Table) -> &Keys {
        self.keys[table as usize].get_or_init(|| match table {
            Table::Global => Keys::global(),
            Table::System => Keys::system(),
            Table::Secure => Keys::secure(),
        })
    }

    /// `enforceSettingReadable`.
    pub(super) fn enforce_readable(
        &self,
        uid: u32,
        table: Table,
        name: &str,
    ) -> Result<(), Refusal> {
        if uid % PER_USER_RANGE < FIRST_APPLICATION_UID {
            return Ok(());
        }
        let caller = (self.callers)(uid).ok_or_else(|| unanswered(format!("caller uid {uid}")))?;
        if caller.privileged {
            return Ok(());
        }
        if !caller.test_only {
            match self.keys(table).get(name) {
                Some(Key {
                    readable: false, ..
                }) => {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        format!(
                            "Settings key: <{name}> is not readable. From S+, settings keys annotated with @hide are restricted to system_server and system apps only, unless they are annotated with @Readable."
                        ),
                    ));
                }
                Some(Key {
                    max_target_sdk: Some(max),
                    ..
                }) if caller.target_sdk > max => {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        format!(
                            "Settings key: <{name}> is only readable to apps with targetSdkVersion lower than or equal to: {max}"
                        ),
                    ));
                }
                _ => {}
            }
        }
        if name == MULTI_SIM_DATA_CALL && caller.target_sdk >= 31 {
            return Err(unanswered(format!("{name} needs a permission check")));
        }
        Ok(())
    }
}
