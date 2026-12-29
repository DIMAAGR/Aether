use super::*;

pub(crate) fn answers(code: u32) -> bool {
    matches!(
        code,
        HAS_FEATURES
            | GET_ACCOUNT_BY_FEATURES
            | GET_ACCOUNTS_BY_FEATURES
            | EDIT_PROPERTIES
            | RENAME_ACCOUNT
            | REMOVE_ACCOUNT
            | GET_AUTH_TOKEN
            | ADD_ACCOUNT
            | UPDATE_CREDENTIALS
            | CONFIRM_CREDENTIALS
    )
}

/// The calls that name a type and no account.
fn about_type(code: u32) -> bool {
    matches!(
        code,
        GET_ACCOUNT_BY_FEATURES | GET_ACCOUNTS_BY_FEATURES | ADD_ACCOUNT | EDIT_PROPERTIES
    )
}

/// The calls that ask the authenticator about one account after the other.
pub(super) fn searches(code: u32) -> bool {
    matches!(code, GET_ACCOUNT_BY_FEATURES | GET_ACCOUNTS_BY_FEATURES)
}

pub(in super::super) fn owns(node: u64) -> bool {
    (FIRST_ACCOUNT_NODE..LAST_ACCOUNT_NODE).contains(&node)
}

pub(super) fn put_text(w: &mut Writer, text: Option<&str>) {
    match text {
        Some(text) => w.string(text),
        None => w.i32(-1),
    };
}

pub(super) fn put_strings(w: &mut Writer, strings: Option<&[String]>) {
    w.i32(strings.map_or(-1, |strings| strings.len() as i32));
    for string in strings.unwrap_or_default() {
        w.string(string);
    }
}

fn strings(request: &mut Reader<'_>) -> io::Result<Option<Vec<String>>> {
    // A null list is a count of its own.
    if Reader::new(request.rest().get(..4).unwrap_or_default()).i32()? == -1 {
        request.i32()?;
        return Ok(None);
    }
    request.list(Reader::string).map(Some)
}

/// `writeTypedObject` of a Bundle.
pub(super) fn bundle(request: &mut Reader<'_>) -> io::Result<Option<PrivateExtras>> {
    match request.i32()? {
        0 => Ok(None),
        _ => PrivateExtras::read(request),
    }
}

impl Ask {
    /// The arguments after the response, in the order of the AIDL.
    pub(super) fn read(code: u32, request: &mut Reader<'_>) -> Result<Self, Refusal> {
        let mut ask = Self {
            code,
            ..Default::default()
        };
        let bad = |what: &str| Refusal::Exception(EX_ILLEGAL_ARGUMENT, format!("{what} is null"));
        if about_type(code) {
            ask.account_type = (request.nullable_string().map_err(malformed)?)
                .ok_or_else(|| bad("accountType"))?;
        } else if let Some((account_type, name)) =
            facades::accounts::nullable_account(request).map_err(malformed)?
        {
            (ask.account_type, ask.name) = (account_type, Some(name));
        } else {
            return Err(bad("account"));
        }
        let flag = |request: &mut Reader<'_>| request.i32().map(|word| word != 0);
        let mut user = 0;
        (|| {
            match code {
                HAS_FEATURES => {
                    ask.features = strings(request)?;
                    user = request.i32()?;
                    request.nullable_string()?;
                }
                GET_ACCOUNT_BY_FEATURES | GET_ACCOUNTS_BY_FEATURES => {
                    ask.features = strings(request)?;
                    request.nullable_string()?;
                }
                EDIT_PROPERTIES => ask.launch = flag(request)?,
                RENAME_ACCOUNT => ask.kind = request.nullable_string()?,
                REMOVE_ACCOUNT => {
                    ask.launch = flag(request)?;
                    user = request.i32()?;
                }
                CONFIRM_CREDENTIALS => {
                    ask.options = bundle(request)?;
                    ask.launch = flag(request)?;
                    user = request.i32()?;
                }
                _ => {
                    ask.kind = request.nullable_string()?;
                    if code == ADD_ACCOUNT {
                        ask.features = strings(request)?;
                    }
                    if code == GET_AUTH_TOKEN {
                        ask.notify = flag(request)?;
                    }
                    ask.launch = flag(request)?;
                    ask.options = bundle(request)?;
                }
            }
            io::Result::Ok(())
        })()
        .map_err(malformed)?;
        finish(request)?;
        if user != 0 {
            return Err(Refusal::Exception(EX_SECURITY, "invalid user".into()));
        }
        if code == HAS_FEATURES && ask.features.is_none() {
            return Err(bad("features"));
        }
        Ok(ask)
    }

    /// Between two sessions. Objects of the app do not go along.
    pub(in super::super) fn write(&self, w: &mut Writer) {
        w.i32(self.code as i32).string(&self.account_type);
        put_text(w, self.name.as_deref());
        put_text(w, self.kind.as_deref());
        put_strings(w, self.features.as_deref());
        w.i32(self.launch.into()).i32(self.notify.into());
        w.i32(self.options.is_some().into());
        if let Some(options) = &self.options {
            options.write(w);
        }
    }

    pub(in super::super) fn receive(request: &mut Reader<'_>) -> io::Result<Self> {
        let ask = Self {
            code: request.i32()? as u32,
            account_type: request.string()?,
            name: request.nullable_string()?,
            kind: request.nullable_string()?,
            features: strings(request)?,
            launch: request.i32()? != 0,
            notify: request.i32()? != 0,
            options: bundle(request)?,
        };
        if !request.is_empty()
            || !answers(ask.code)
            || ask.code == RENAME_ACCOUNT
            || ask.name.is_none() != about_type(ask.code)
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(ask)
    }

    pub(super) fn account(&self) -> Option<(String, String)> {
        Some((self.account_type.clone(), self.name.clone()?))
    }
}

impl Outcome {
    pub(in super::super) fn write(&self, w: &mut Writer, objects: &mut Vec<u64>) {
        match self {
            Self::Result(result) => {
                w.i32(0);
                result.write_with_objects(w, objects, |_| false);
            }
            Self::Error(code, message) => {
                w.i32(1).i32(*code).string(message);
            }
            Self::Choose(account_type, names) => {
                w.i32(2).string(account_type);
                put_strings(w, Some(names));
            }
        }
    }

    pub(in super::super) fn receive(request: &mut Reader<'_>) -> io::Result<Self> {
        let outcome = match request.i32()? {
            0 => Self::Result(PrivateExtras::read(request)?.ok_or(io::ErrorKind::InvalidData)?),
            1 => Self::Error(request.i32()?, request.string()?),
            2 => Self::Choose(request.string()?, request.list(Reader::string)?),
            _ => return Err(io::ErrorKind::InvalidData.into()),
        };
        match request.is_empty() {
            true => Ok(outcome),
            false => Err(io::ErrorKind::InvalidData.into()),
        }
    }
}

impl Outcome {
    /// The app opens a screen first, and the result of the screen follows.
    pub(in super::super) fn continues(&self, ask: &Ask) -> bool {
        let Self::Result(result) = self else {
            return false;
        };
        ask.launch
            && !matches!(ask.code, HAS_FEATURES)
            && (result.whole_entries()).is_ok_and(|entries| has(&entries, KEY_INTENT))
    }
}

impl Asker {
    pub(in super::super) fn handle(self) -> Option<u32> {
        match self {
            Self::Own { response, .. } => Some(response),
            Self::Other { session, .. } => Some(session),
            Self::Adding { .. } => None,
        }
    }
}
