use super::*;

impl<A: App> ActivityAuthority<'_, A> {
    pub(in super::super) fn service_call(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
        offsets: &mut Vec<u64>,
    ) -> Result<(), Refusal> {
        request
            .interface(ACTIVITY_MANAGER)
            .map_err(|_| denied("interface"))?;
        if !self.session_client(call)
            || !FixturePrincipal::matches_visual_context(call.security_context)
        {
            return Err(denied("service outside the admitted session"));
        }
        match call.code {
            START_SERVICE => {
                self.service_caller(call, request)?;
                let intent = self.service_intent(request)?;
                let _foreground = request.i32().map_err(malformed)?;
                self.own_name(request)?;
                let _feature = request.nullable_string().map_err(malformed)?;
                self.own_user(request)?;
                match self.start_own_service(intent)? {
                    Some(Ok(class)) => {
                        reply.i32(1).string(&self.start.bind.package_name);
                        reply.string(&class);
                    }
                    // What ContextImpl turns into its exception.
                    Some(Err(reason)) => {
                        reply.i32(1).string("!!").string(&reason);
                    }
                    None => {
                        reply.i32(0);
                    }
                }
            }
            STOP_SERVICE => {
                self.service_caller(call, request)?;
                let intent = self.service_intent(request)?;
                self.own_user(request)?;
                let class = self.service_class(&intent)?;
                let found = self
                    .services
                    .live
                    .iter()
                    .position(|r| Some(&r.class) == class.as_ref());
                reply.i32(i32::from(found.is_some()));
                if let Some(at) = found {
                    self.services.live[at].started = false;
                    self.bring_down_if_unused(at)?;
                }
            }
            BIND_SERVICE | BIND_SERVICE_INSTANCE => {
                self.service_caller(call, request)?;
                if let Some(token) = request.nullable_local_binder().map_err(malformed)?
                    && token != self.handoff.node()
                    && !self.covered(token)
                {
                    return Err(denied("unknown activity"));
                }
                let intent = self.service_intent(request)?;
                let connection = request.handle().map_err(malformed)?;
                let flags = request.i64().map_err(malformed)?;
                if call.code == BIND_SERVICE_INSTANCE
                    && request.nullable_string().map_err(malformed)?.is_some()
                {
                    return Err(unanswered("isolated service instance"));
                }
                self.own_name(request)?;
                self.own_user(request)?;
                let own = &self.start.bind.package_name;
                reply.i32(if neighbors::other_package(&intent, own).is_some() {
                    self.bind_other(intent, connection, flags)?
                } else {
                    self.bind_own(intent, Holder::App(connection), flags)?
                        .into()
                });
            }
            UNBIND_SERVICE => {
                let connection = request.handle().map_err(malformed)?;
                finish(request)?;
                let other = self.unbind_other(connection);
                reply.i32(i32::from(
                    self.unbind_service(Holder::App(connection))? || other,
                ));
            }
            PUBLISH_SERVICE => {
                let token = self.service_token(request)?;
                let intent = Self::intent(request)?;
                let binder = request.nullable_handle().map_err(malformed)?;
                finish(request)?;
                self.publish_service(token, &intent, binder)?;
            }
            UNBIND_FINISHED => {
                let token = self.service_token(request)?;
                let intent = Self::intent(request)?;
                let rebind = request.i32().map_err(malformed)? != 0;
                finish(request)?;
                self.unbind_finished(token, &intent, rebind)?;
            }
            STOP_SERVICE_TOKEN => {
                let class = self.service_name(request)?;
                let token = self.service_token(request)?;
                let start = request.i32().map_err(malformed)?;
                finish(request)?;
                reply.i32(i32::from(self.stop_token(&class, token, start)?));
            }
            SET_SERVICE_FOREGROUND => {
                let class = self.service_name(request)?;
                let token = self.service_token(request)?;
                let id = request.i32().map_err(malformed)?;
                let notification = request.i32().map_err(malformed)? != 0;
                // The flags and the type are the last words, past a
                // notification that may be read only in part.
                let [flags, wanted] = (call.parcel.last_chunk::<8>())
                    .map(|bytes| {
                        let word = i64::from_le_bytes(*bytes);
                        [word as i32, (word >> 32) as i32]
                    })
                    .ok_or_else(|| malformed(io::ErrorKind::InvalidData.into()))?;
                if self.set_foreground(&class, token, id, notification, [flags, wanted])? {
                    self.post_service(token, id, request)?;
                }
            }
            GET_FOREGROUND_SERVICE_TYPE => {
                self.service_name(request)?;
                let token = self.service_token(request)?;
                finish(request)?;
                reply.i32(
                    self.services
                        .find(token)
                        .and_then(|r| r.foreground)
                        .unwrap_or(0),
                );
            }
            PEEK_SERVICE => {
                let intent = self.service_intent(request)?;
                self.own_name(request)?;
                finish(request)?;
                let class = self.service_class(&intent)?;
                let binder = (self.services.live.iter())
                    .find(|record| Some(&record.class) == class.as_ref())
                    .and_then(|record| record.bindings.iter().find(|b| b.published.is_some()))
                    .and_then(|binding| binding.published.flatten());
                match binder {
                    Some(handle) => reply.handle(offsets, handle),
                    None => reply.null_binder(),
                }
            }
            code => return Err(unanswered(format!("service code {code}"))),
        }
        Ok(())
    }

    fn service_caller(&self, call: &Call<'_>, request: &mut Reader<'_>) -> Result<(), Refusal> {
        if Some(request.handle().map_err(malformed)?) == self.thread_of(call.pid) {
            Ok(())
        } else {
            Err(denied("unknown application thread"))
        }
    }

    fn own_name(&self, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let name = request.nullable_string().map_err(malformed)?;
        if name.as_ref() == Some(&self.start.bind.package_name) {
            Ok(())
        } else {
            Err(denied("another calling package"))
        }
    }

    fn own_user(&self, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let user = request.i32().map_err(malformed)?;
        finish(request)?;
        if matches!(user, 0 | -2) {
            Ok(())
        } else {
            Err(denied("another user"))
        }
    }

    pub(super) fn service_token(&self, request: &mut Reader<'_>) -> Result<u64, Refusal> {
        (request.nullable_local_binder().map_err(malformed)?)
            .filter(|token| *token >= FIRST_SERVICE_NODE)
            .ok_or_else(|| denied("unknown service token"))
    }

    fn service_name(&self, request: &mut Reader<'_>) -> Result<String, Refusal> {
        if request.i32().map_err(malformed)? != 1
            || request.string().map_err(malformed)? != self.start.bind.package_name
        {
            return Err(denied("another package"));
        }
        request.string().map_err(malformed)
    }

    pub(in super::super) fn intent(request: &mut Reader<'_>) -> Result<Intent, Refusal> {
        if request.i32().map_err(malformed)? != 1 {
            return Err(malformed(io::ErrorKind::InvalidData.into()));
        }
        let intent = Intent::read_activity(request).map_err(|error| match error.kind() {
            io::ErrorKind::Unsupported => unanswered("service Intent fields"),
            _ => malformed(error),
        })?;
        if intent.clip.is_some() {
            return Err(unanswered("service Intent with clip data"));
        }
        Ok(intent)
    }

    /// An Intent and the type its data resolves to.
    fn service_intent(&self, request: &mut Reader<'_>) -> Result<Intent, Refusal> {
        let intent = Self::intent(request)?;
        request.nullable_string().map_err(malformed)?;
        Ok(intent)
    }

    pub(in super::super) fn service_info(
        &self,
        intent: &Intent,
    ) -> Result<Option<(String, ServiceInfo)>, Refusal> {
        let Some(info) = self.resolved_service(intent)? else {
            return Ok(None);
        };
        let class = info.component.item.name.clone();
        Ok(class.map(|class| (class, info)))
    }

    // STOP and PEEK discard the parcel after the same manifest checks.
    fn service_class(&self, intent: &Intent) -> Result<Option<String>, Refusal> {
        Ok(self
            .resolved_service(intent)?
            .and_then(|info| info.component.item.name))
    }

    fn resolved_service(&self, intent: &Intent) -> Result<Option<ServiceInfo>, Refusal> {
        let bind = &self.start.bind;
        let own = |package: &String| *package == bind.package_name;
        if !intent.component.as_ref().is_none_or(|(p, _)| own(p))
            || !intent.package.as_ref().is_none_or(own)
        {
            return Ok(None);
        }
        let packages = (self.start.packages.as_ref()).ok_or_else(|| unanswered("no packages"))?;
        packages
            .own_service(&bind.info, intent)
            .map_err(|error| unanswered(error.to_string()))
    }
}
