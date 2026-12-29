use super::*;

pub(crate) fn known(code: u32) -> bool {
    matches!(
        code,
        GET_PERMISSION_INFO | SHOULD_SHOW_RATIONALE | CHECK_PERMISSION
    )
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(in super::super) fn request_permissions(
        &mut self,
        code: i32,
        who: String,
        names: Vec<String>,
    ) -> Result<i32, Refusal> {
        self.refresh_choices();
        let (prompts, extended) = self.start.permissions.plan(self.start.uid, &names);
        self.record(&extended, Decision::Allow);
        let request = Request {
            token: self.token(),
            about: About::Permissions(who, code, names),
            prompts: prompts.into(),
            since: Instant::now(),
        };
        if request.prompts.is_empty()
            || self.start.actions.is_none()
            || self.requests.waiting.len() == MAX_REQUESTS
        {
            // Answered at once with the current state, as the r1
            // PermissionController does when there is nothing to ask. The
            // Activity on top does not change, not even in a transition.
            let token = request.token;
            let result = self.request_result(request.about, false)?;
            self.schedule(&[Item::Result { token, result }])?;
        } else {
            self.requests.waiting.push_back(request);
        }
        Ok(0)
    }

    /// The app opened the screen where the user allows a token.
    pub(in super::super) fn request_consent(
        &mut self,
        id: u64,
        wanted: Option<i32>,
    ) -> Result<i32, Refusal> {
        let request = Request {
            token: self.token(),
            about: About::Token(id, wanted),
            prompts: (self.consent_purpose(id))
                .map(|purpose| Prompt {
                    purpose,
                    permissions: Vec::new(),
                })
                .into_iter()
                .collect(),
            since: Instant::now(),
        };
        if request.prompts.is_empty()
            || self.start.actions.is_none()
            || self.requests.waiting.len() == MAX_REQUESTS
        {
            self.conclude(request, false);
        } else {
            self.requests.waiting.push_back(request);
        }
        Ok(0)
    }

    /// Which account the app gets. Without a window nobody can say.
    pub(in super::super) fn request_choice(
        &mut self,
        mut choices: Vec<choice::Offer>,
        hears: choice::Hears,
    ) {
        // With nothing to choose from, Android goes on to the new account.
        if matches!(choices[..], [choice::Offer::Add(_)]) {
            return self.take_offer(self.token(), choices.pop(), Vec::new(), hears);
        }
        self.choose_again(self.token(), choices, hears);
    }

    pub(in super::super) fn choose_again(
        &mut self,
        token: Token,
        choices: Vec<choice::Offer>,
        hears: choice::Hears,
    ) {
        let request = Request {
            token,
            prompts: VecDeque::new(),
            since: Instant::now(),
            about: About::Account(choices, hears),
        };
        if matches!(&request.about, About::Account(choices, _) if choices.is_empty())
            || self.start.actions.is_none()
            || self.requests.waiting.len() == MAX_REQUESTS
        {
            self.conclude(request, false);
        } else {
            self.requests.waiting.push_back(request);
        }
    }

    /// The user answered the list on screen. `u16::MAX` is nobody.

    pub(in super::super) fn permission_manager(&mut self, call: &Call<'_>) -> Parcel {
        let mut reply = Writer::default();
        if call.code == GET_PERMISSION_INFO {
            match self.permission_info(call) {
                Ok(Some(info)) => {
                    reply.i32(0).i32(1);
                    info.write_to(&mut reply);
                }
                Ok(None) => {
                    reply.i32(0).i32(0);
                }
                Err(Refusal::Exception(exception, reason)) => {
                    eprintln!(
                        "activity-authority: unanswered permissionmgr code={} exception={exception} reason={reason:?}",
                        call.code
                    );
                    reply.i32(exception).string(&reason).i32(0);
                }
            }
            return Parcel::new(reply.bytes, Vec::new());
        }
        match self.own_permission(call) {
            Ok(answer) => {
                reply.i32(0).i32(answer);
            }
            Err(Refusal::Exception(exception, reason)) => {
                eprintln!(
                    "activity-authority: unanswered permissionmgr code={} exception={exception} reason={reason:?}",
                    call.code
                );
                reply.i32(exception).string(&reason).i32(0);
            }
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    fn permission_info(
        &self,
        call: &Call<'_>,
    ) -> Result<Option<crate::android::package::parcel_info::PermissionInfo>, Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request
            .interface(facades::PERMISSION_MANAGER)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
        let name = request.nullable_string().map_err(malformed)?;
        let package = request.nullable_string().map_err(malformed)?;
        let flags = request.i32().map_err(malformed)?;
        finish(&request)?;
        if !call.objects.is_empty() {
            return Err(unanswered("objects in getPermissionInfo"));
        }
        if package.as_deref() != Some(self.start.bind.package_name.as_str()) {
            return Err(unanswered("permission info for another package"));
        }
        if flags & !GET_META_DATA != 0 {
            return Err(unanswered("unsupported getPermissionInfo flags"));
        }
        let Some(name) = name else {
            return Ok(None);
        };
        let Some(def) = self.start.permissions.definition(&name) else {
            return Ok(None);
        };
        Ok(Some(
            crate::android::package::parcel_info::PermissionInfo::of(def.clone()),
        ))
    }

    fn own_permission(&mut self, call: &Call<'_>) -> Result<i32, Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request
            .interface(facades::PERMISSION_MANAGER)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
        let package = request.nullable_string().map_err(malformed)?;
        let permission = request.nullable_string().map_err(malformed)?;
        let default_device = if call.code == CHECK_PERMISSION {
            let device = request.nullable_string().map_err(malformed)?;
            device.is_none_or(|device| device == DEFAULT_DEVICE)
        } else {
            request.i32().map_err(malformed)? == 0
        };
        let user = request.i32().map_err(malformed)?;
        finish(&request)?;
        if !default_device || user != 0 || !call.objects.is_empty() {
            return Err(unanswered("another device or user"));
        }
        if package.as_deref() != Some(self.start.bind.package_name.as_str()) {
            return Err(unanswered("permission of another package"));
        }
        let Some(permission) = permission else {
            return match call.code {
                CHECK_PERMISSION => Ok(PERMISSION_DENIED),
                _ => Ok(0),
            };
        };
        self.refresh_for(&permission);
        let uid = self.start.uid;
        if call.code == CHECK_PERMISSION {
            return (self.start.permissions)
                .check(Some(&permission), uid, 0, uid)
                .map_err(|_| unanswered("permission check outside the admitted profile"));
        }
        Ok(i32::from(
            self.start.permissions.rationale(uid, &permission),
        ))
    }
}
