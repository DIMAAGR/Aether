//! Validate fields and caller claims before changing the account map.
use super::*;

/// Set or remove one entry of an account, within the limits of the store.
pub(super) fn put(
    entries: &mut BTreeMap<String, String>,
    key: &str,
    value: Option<String>,
) -> Result<(), Refusal> {
    let Some(value) = value else {
        entries.remove(key);
        return Ok(());
    };
    // The type of a token may name every scope that it opens.
    let invalid = || {
        Refusal::Exception(EX_ILLEGAL_ARGUMENT, "account entry outside the limits".into())
    };
    if key.is_empty() || key.len() > MAX_SECRET_LEN || value.len() > MAX_SECRET_LEN {
        return Err(invalid());
    }
    if let Some(current) = entries.get_mut(key) {
        *current = value;
    } else if entries.len() >= MAX_ENTRIES {
        return Err(invalid());
    } else {
        entries.insert(key.to_owned(), value);
    }
    Ok(())
}

fn write_accounts<'a>(reply: &mut Writer, accounts: impl Iterator<Item = &'a AccountRecord>) {
    write_filtered(reply, accounts, |reply, rec| {
        // Account.writeToParcel: presence(1), name, type, accessId(null)
        reply
            .i32(1)
            .string(&rec.name)
            .string(&rec.account_type)
            .i32(-1);
    });
}

// A filtered array or map has no known count until the final item.
// Use an index across reallocations and evaluate each visibility exactly once.
fn write_filtered<T>(
    reply: &mut Writer,
    items: impl Iterator<Item = T>,
    mut emit: impl FnMut(&mut Writer, T),
) {
    let start = reply.bytes.len();
    reply.i32(0);
    let mut count = 0usize;
    for item in items {
        emit(reply, item);
        count += 1;
    }
    reply.bytes[start..start + 4].copy_from_slice(&(count as i32).to_le_bytes());
}

fn read_account(request: &mut Reader<'_>) -> Result<(String, String), Refusal> {
    match nullable_account(request) {
        Ok(Some(key)) => Ok(key),
        Ok(None) => Err(Refusal::Exception(
            EX_NULL_POINTER,
            "account is null".into(),
        )),
        Err(error) if error.kind() == io::ErrorKind::InvalidInput => Err(Refusal::Exception(
            EX_ILLEGAL_ARGUMENT,
            "invalid account name or type".into(),
        )),
        Err(error) => Err(malformed(error)),
    }
}

/// The type and the name.
pub(crate) fn nullable_account(request: &mut Reader<'_>) -> io::Result<Option<(String, String)>> {
    if request.i32()? == 0 {
        return Ok(None);
    }
    let name = request.string()?;
    let account_type = request.string()?;
    let _access_id = request.nullable_string()?;
    if !valid_id(&name) || !valid_id(&account_type) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(Some((account_type, name)))
}

fn write_nullable(reply: &mut Writer, value: Option<&str>) {
    match value {
        Some(text) => {
            reply.string(text);
        }
        None => {
            reply.i32(-1);
        }
    }
}

// `Parcel.writeValue`.
pub(super) const VAL_STRING: i32 = 0;
pub(super) const VAL_INTEGER: i32 = 1;
const VAL_PARCELABLE: i32 = 4;

/// `writeMap` of package names and visibilities.
pub(super) fn visibilities(request: &mut Reader<'_>) -> io::Result<Vec<(String, i32)>> {
    let count = request.i32()?;
    if count == -1 {
        return Ok(Vec::new());
    }
    if !(0..=MAX_ENTRIES as i32).contains(&count) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    (0..count)
        .map(|_| {
            if request.i32()? != VAL_STRING {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let target = request.string()?;
            if request.i32()? != VAL_INTEGER {
                return Err(io::ErrorKind::InvalidData.into());
            }
            Ok((target, request.i32()?))
        })
        .collect()
}

fn check_visibility(target: &str, visibility: i32) -> Result<(), Refusal> {
    let known = VISIBILITY_UNDEFINED..=VISIBILITY_USER_MANAGED_NOT_VISIBLE;
    if !valid_id(target) || target.contains(['=', ',']) || !known.contains(&visibility) {
        return Err(Refusal::Exception(
            EX_ILLEGAL_ARGUMENT,
            "invalid visibility".into(),
        ));
    }
    Ok(())
}

fn now_ms() -> i64 {
    (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH))
        .map_or(0, |time| time.as_millis() as i64)
}

/// What an app listens to: some types, or `None` for all.

pub(in super::super) fn answer(
    accounts: &mut Accounts,
    listeners: &mut Listeners,
    types: &[Registered],
    call: &Call<'_>,
    package: &str,
    request: &mut Reader<'_>,
    reply: &mut Writer,
) -> Result<(), Refusal> {
    let types = Types(types);
    let denied = || Refusal::Exception(EX_SECURITY, "account outside caller authenticator".into());
    // `isAccountManagedByCaller`, before whether the account exists.
    let own = |account_type: &str| types.managed(account_type).then_some(()).ok_or_else(denied);
    let this_user = |user_id: i32| match user_id {
        0 => Ok(()),
        _ => Err(Refusal::Exception(EX_SECURITY, "invalid user".into())),
    };
    match call.code {
        GET_AUTHENTICATOR_TYPES => {
            let user_id = request.i32().map_err(malformed)?;
            finish(request)?;
            this_user(user_id)?;
            let visible = types.0.iter().filter(|known| known.visible);
            write_filtered(reply, visible, |reply, known| {
                let authenticator = &known.authenticator;
                reply
                    .i32(1)
                    .string(&authenticator.account_type)
                    .string(&authenticator.package)
                    .i32(authenticator.label)
                    .i32(authenticator.icon)
                    .i32(authenticator.small_icon)
                    .i32(authenticator.preferences)
                    .i32(authenticator.custom_tokens.into());
            });
        }
        GET_ACCOUNTS_FOR_PACKAGE => {
            let target = request.nullable_string().map_err(malformed)?;
            let _uid = request.i32().map_err(malformed)?;
            let _op_pkg = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            if target.is_some_and(|target| target != package) {
                return Err(denied());
            }
            let seen = |rec: &&AccountRecord| {
                types.managed(&rec.account_type) || is_visible(resolved(Some(rec), package))
            };
            write_accounts(reply, accounts.read()?.values().filter(seen));
        }
        GET_ACCOUNTS_BY_TYPE_FOR_PACKAGE => {
            let account_type = request.nullable_string().map_err(malformed)?;
            let target = request.nullable_string().map_err(malformed)?;
            let _op_pkg = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            let target = target.as_deref().unwrap_or(package);
            // Only an authenticator asks what another app sees.
            let seen = |rec: &&AccountRecord| {
                let managed = types.managed(&rec.account_type);
                match &account_type {
                    Some(wanted) => {
                        managed
                            && rec.account_type == *wanted
                            && (target == package
                                || resolved(Some(rec), target) != VISIBILITY_NOT_VISIBLE)
                    }
                    None => {
                        target == package && (managed || is_visible(resolved(Some(rec), package)))
                    }
                }
            };
            write_accounts(reply, accounts.read()?.values().filter(seen));
        }
        GET_ACCOUNTS_AS_USER => {
            let account_type = request.nullable_string().map_err(malformed)?;
            let user_id = request.i32().map_err(malformed)?;
            let _op_pkg = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            this_user(user_id)?;
            let seen = |rec: &&AccountRecord| {
                account_type
                    .as_ref()
                    .is_none_or(|wanted| rec.account_type == *wanted)
                    && types.of(&rec.account_type).is_some_and(|known| {
                        known.managed || is_visible(resolved(Some(rec), package))
                    })
            };
            write_accounts(reply, accounts.read()?.values().filter(seen));
        }
        ADD_ACCOUNT_EXPLICITLY | ADD_ACCOUNT_WITH_VISIBILITY => {
            let key = read_account(request)?;
            let password = request.nullable_string().map_err(malformed)?;
            if password
                .as_ref()
                .is_some_and(|text| text.len() > MAX_SECRET_LEN)
            {
                return Err(Refusal::Exception(
                    EX_ILLEGAL_ARGUMENT,
                    "password too long".into(),
                ));
            }
            let mut user_data = BTreeMap::new();
            if request.i32().map_err(malformed)? != 0
                && let Some(extras) = crate::android::binder::bundle::PrivateExtras::read(request)
                    .map_err(malformed)?
            {
                for (k, v) in extras.whole_entries().map_err(malformed)? {
                    if let crate::android::binder::bundle::Extra::Text(val) = v {
                        put(&mut user_data, &k, Some(val))?;
                    }
                }
            }
            let mut visibility = BTreeMap::new();
            if call.code == ADD_ACCOUNT_WITH_VISIBILITY {
                for (target, value) in visibilities(request).map_err(malformed)? {
                    check_visibility(&target, value)?;
                    visibility.insert(target, value);
                }
            }
            let _op_pkg = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            let owner = types
                .of(&key.0)
                .filter(|known| known.managed)
                .ok_or_else(denied)?;
            let record = AccountRecord {
                account_type: key.0.clone(),
                name: key.1.clone(),
                owner_package: owner.authenticator.package.clone(),
                password,
                user_data,
                visibility,
                authenticated_ms: now_ms(),
                ..Default::default()
            };
            let added = accounts.change(|records: &mut Records| {
                if records.contains_key(&key) {
                    return Ok::<_, Refusal>(false);
                }
                records.insert(key.clone(), record.clone());
                Ok(true)
            })?;
            reply.i32(added.into());
        }
        REMOVE_ACCOUNT_EXPLICITLY => {
            let key = read_account(request)?;
            finish(request)?;
            own(&key.0)?;
            reply.i32(accounts.remove(&key)?.into());
        }
        GET_PASSWORD => {
            let key = read_account(request)?;
            finish(request)?;
            own(&key.0)?;
            let record = accounts.read()?.get(&key);
            write_nullable(reply, record.and_then(|rec| rec.password.as_deref()));
        }
        SET_PASSWORD | CLEAR_PASSWORD => {
            let key = read_account(request)?;
            let password = match call.code {
                SET_PASSWORD => request.nullable_string().map_err(malformed)?,
                _ => None,
            };
            finish(request)?;
            own(&key.0)?;
            if password
                .as_ref()
                .is_some_and(|text| text.len() > MAX_SECRET_LEN)
            {
                return Err(Refusal::Exception(
                    EX_ILLEGAL_ARGUMENT,
                    "password too long".into(),
                ));
            }
            accounts.change(|records| {
                if let Some(rec) = records.get_mut(&key) {
                    // `setPasswordInternal` forgets what the old one gave.
                    rec.password.clone_from(&password);
                    rec.auth_tokens.clear();
                }
                Ok::<_, Refusal>(())
            })?;
            accounts.touch(&key);
        }
        GET_USER_DATA => {
            let key = read_account(request)?;
            let field = request.string().map_err(malformed)?;
            finish(request)?;
            own(&key.0)?;
            let record = accounts.read()?.get(&key);
            write_nullable(
                reply,
                record.and_then(|rec| rec.user_data.get(&field).map(String::as_str)),
            );
        }
        SET_USER_DATA | SET_AUTH_TOKEN => {
            let key = read_account(request)?;
            let field = request.string().map_err(malformed)?;
            let value = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            own(&key.0)?;
            accounts.change(|records| match records.get_mut(&key) {
                None => Ok(()),
                Some(rec) if call.code == SET_USER_DATA => {
                    put(&mut rec.user_data, &field, value.clone())
                }
                Some(rec) => put(&mut rec.auth_tokens, &field, value.clone()),
            })?;
        }
        PEEK_AUTH_TOKEN => {
            let key = read_account(request)?;
            let kind = request.string().map_err(malformed)?;
            finish(request)?;
            own(&key.0)?;
            write_nullable(reply, accounts.token(&key, &kind)?.as_deref());
        }
        INVALIDATE_AUTH_TOKEN => {
            // Whoever has a token may say that it does not work any more.
            let account_type = request.string().map_err(malformed)?;
            let token = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            if let Some(token) = token {
                accounts.change(|records| {
                    for rec in records
                        .values_mut()
                        .filter(|r| r.account_type == account_type)
                    {
                        rec.auth_tokens.retain(|_, known| *known != token);
                    }
                    Ok::<_, Refusal>(())
                })?;
            }
        }
        SET_ACCOUNT_VISIBILITY => {
            let key = read_account(request)?;
            let target = request.string().map_err(malformed)?;
            let visibility = request.i32().map_err(malformed)?;
            finish(request)?;
            own(&key.0)?;
            check_visibility(&target, visibility)?;
            let set = accounts.change(|records| {
                let Some(rec) = records.get_mut(&key) else {
                    return Ok::<_, Refusal>(false);
                };
                if rec.visibility.len() >= MAX_ENTRIES && !rec.visibility.contains_key(&target) {
                    return Ok(false);
                }
                rec.visibility.insert(target.clone(), visibility);
                Ok(true)
            })?;
            reply.i32(set.into());
        }
        GET_ACCOUNT_VISIBILITY => {
            let key = read_account(request)?;
            let target = request.string().map_err(malformed)?;
            finish(request)?;
            own(&key.0)?;
            let record = accounts.read()?.get(&key);
            reply.i32(match target.as_str() {
                LEGACY_VISIBLE => record
                    .and_then(|rec| rec.visibility.get(&target).copied())
                    .filter(|set| *set != VISIBILITY_UNDEFINED)
                    .unwrap_or(VISIBILITY_USER_MANAGED_VISIBLE),
                name if name == package => VISIBILITY_VISIBLE,
                name => resolved(record, name),
            });
        }
        GET_PREVIOUS_NAME => {
            let key = read_account(request)?;
            finish(request)?;
            // Android answers any app. Here only those that see the account.
            let record = accounts.read()?.get(&key).filter(|record| {
                types.managed(&key.0) || is_visible(resolved(Some(record), package))
            });
            write_nullable(reply, record.and_then(|rec| rec.previous_name.as_deref()));
        }
        GET_PACKAGES_AND_VISIBILITY => {
            let key = read_account(request)?;
            finish(request)?;
            own(&key.0)?;
            let set = (accounts.read()?.get(&key)).map(|rec| &rec.visibility);
            reply.i32(set.map_or(0, |entries| entries.len() as i32));
            for (target, visibility) in set.into_iter().flatten() {
                reply
                    .i32(VAL_STRING)
                    .string(target)
                    .i32(VAL_INTEGER)
                    .i32(*visibility);
            }
        }
        GET_ACCOUNTS_AND_VISIBILITY => {
            let target = request.nullable_string().map_err(malformed)?;
            let account_type = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            let account_type = account_type.ok_or_else(denied)?;
            own(&account_type)?;
            let target = target.unwrap_or_default();
            let of_type = |rec: &&AccountRecord| rec.account_type == account_type;
            let found = accounts.read()?.values().filter(of_type);
            write_filtered(reply, found, |reply, rec| {
                // Parcel.writeValue counts only the payload after this length.
                reply.i32(VAL_PARCELABLE);
                let start = reply.bytes.len();
                reply
                    .i32(0)
                    .string("android.accounts.Account")
                    .string(&rec.name)
                    .string(&rec.account_type)
                    .i32(-1);
                let len = (reply.bytes.len() - start - 4) as i32;
                reply.bytes[start..start + 4].copy_from_slice(&len.to_le_bytes());
                reply.i32(VAL_INTEGER).i32(match target == package {
                    true => VISIBILITY_VISIBLE,
                    false => resolved(Some(rec), &target),
                });
            });
        }
        REGISTER_ACCOUNT_LISTENER | UNREGISTER_ACCOUNT_LISTENER => {
            let types = match request.i32().map_err(malformed)? {
                -1 => None,
                count @ 0..=64 => Some(
                    (0..count)
                        .map(|_| request.string())
                        .collect::<io::Result<Vec<_>>>()
                        .map_err(malformed)?,
                ),
                _ => return Err(malformed(io::ErrorKind::InvalidData.into())),
            };
            let _op_pkg = request.nullable_string().map_err(malformed)?;
            finish(request)?;
            if call.code == REGISTER_ACCOUNT_LISTENER {
                if listeners.len() >= MAX_ENTRIES {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_STATE,
                        "too many listeners".into(),
                    ));
                }
                // What is there now is not news.
                accounts.read()?;
                listeners.push(types);
            } else if let Some(at) = listeners.iter().position(|known| *known == types) {
                listeners.swap_remove(at);
            }
        }
        _ => {
            return Err(Refusal::Exception(
                EX_UNSUPPORTED_OPERATION,
                "account op".into(),
            ));
        }
    }
    Ok(())
}
