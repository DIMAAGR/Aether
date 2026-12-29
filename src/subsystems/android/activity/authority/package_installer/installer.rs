use super::*;

impl<A: App> ActivityAuthority<'_, A> {
    pub(in super::super) fn package_installer_call(
        &mut self,
        call: &Call<'_>,
        input_file: Option<&File>,
    ) -> Parcel {
        if matches!(call.code, PING | INTERFACE) {
            let mut reply = Writer::default();
            if call.code == INTERFACE {
                reply.string(if call.node == PACKAGE_INSTALLER_NODE {
                    INSTALLER_DESCRIPTOR
                } else {
                    SESSION_DESCRIPTOR
                });
            }
            return Parcel::new(reply.bytes, Vec::new());
        }
        let mut reply = Writer::default();
        let mut offsets = Vec::new();
        let mut file_out = None;
        let result = if call.node == PACKAGE_INSTALLER_NODE {
            self.answer_installer(call, &mut reply, &mut offsets)
        } else {
            self.answer_session(call, input_file, &mut reply, &mut offsets, &mut file_out)
        };
        if let Err(Refusal::Exception(exception, reason)) = result {
            eprintln!(
                "package-installer: unanswered node={} code={} exception={exception} reason={reason:?}",
                call.node, call.code
            );
            let mut err = Writer::default();
            err.i32(exception).string(&reason).i32(0);
            return Parcel::new(err.bytes, Vec::new());
        }
        let mut parcel = Parcel::new(reply.bytes, offsets);
        match file_out {
            Some(Handed::Reading(file)) => {
                parcel.file = Some(Arc::new(file));
                parcel.document = true;
            }
            Some(Handed::Bridge(end)) => {
                parcel.file = Some(Arc::new(end));
                parcel.bridge = true;
            }
            None => {}
        }
        parcel
    }

    fn answer_installer(
        &mut self,
        call: &Call<'_>,
        reply: &mut Writer,
        offsets: &mut Vec<u64>,
    ) -> Result<(), Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request
            .interface(INSTALLER_DESCRIPTOR)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
        let caller_pkg = self.start.bind.package_name.as_str();
        let caller_uid = self.start.uid;
        match call.code {
            CREATE_SESSION => {
                let params = SessionParams::read(&mut request)?;
                let installer_pkg = request.nullable_string().map_err(malformed)?;
                let attr_tag = request.nullable_string().map_err(malformed)?;
                let user_id = request.i32().map_err(malformed)?;
                finish(&request)?;
                if user_id != 0 {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "user outside the admitted session".into(),
                    ));
                }
                if installer_pkg
                    .as_deref()
                    .is_some_and(|name| name != caller_pkg)
                {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "installerPackageName does not match caller".into(),
                    ));
                }
                if !matches!(params.mode, MODE_FULL_INSTALL | MODE_INHERIT_EXISTING) {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_ARGUMENT,
                        format!("Invalid install mode: {}", params.mode),
                    ));
                }
                if self.installer.sessions.len() >= MAX_SESSIONS {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_ARGUMENT,
                        "too many active install sessions".into(),
                    ));
                }
                self.installer.next_id =
                    self.installer.next_id.checked_add(1).ok_or_else(|| {
                        Refusal::Exception(EX_ILLEGAL_ARGUMENT, "session id exhausted".into())
                    })?;
                let id = self.installer.next_id;
                let session = Session::create(
                    id,
                    caller_pkg.to_owned(),
                    attr_tag,
                    caller_uid,
                    params,
                    &std::env::temp_dir(),
                )
                .map_err(|e| unanswered(format!("create staging dir: {e}")))?;
                self.installer.sessions.insert(id, session);
                self.installer.notify(self.app, ON_SESSION_CREATED, |w| {
                    w.i32(id);
                });
                reply.i32(0).i32(id);
            }
            UPDATE_SESSION_APP_ICON => {
                let id = request.i32().map_err(malformed)?;
                if request.i32().map_err(malformed)? != 0 {
                    protocol::skip_bitmap(&mut request).map_err(malformed)?;
                }
                finish(&request)?;
                self.own_session(id)?;
                reply.i32(0);
            }
            UPDATE_SESSION_APP_LABEL => {
                let id = request.i32().map_err(malformed)?;
                let label = request.nullable_string().map_err(malformed)?;
                finish(&request)?;
                let session = self.own_session_mut(id)?;
                session.params.app_label = label.map(|s| s.chars().take(128).collect());
                reply.i32(0);
            }
            ABANDON_SESSION => {
                let id = request.i32().map_err(malformed)?;
                finish(&request)?;
                self.abandon_session(id)?;
                reply.i32(0);
            }
            OPEN_SESSION => {
                let id = request.i32().map_err(malformed)?;
                finish(&request)?;
                let node = {
                    let session = self.own_session(id)?;
                    if session.committed {
                        return Err(Refusal::Exception(
                            EX_SECURITY,
                            "Session already committed".into(),
                        ));
                    }
                    session.node
                };
                reply.i32(0);
                push_binder(reply, offsets, node);
            }
            GET_SESSION_INFO => {
                let id = request.i32().map_err(malformed)?;
                finish(&request)?;
                reply.i32(0);
                match self
                    .installer
                    .sessions
                    .get(&id)
                    .filter(|s| s.belongs_to(caller_pkg))
                {
                    Some(session) => {
                        reply.i32(1);
                        session.write_info(reply);
                    }
                    None => {
                        reply.i32(0);
                    }
                }
            }
            GET_ALL_SESSIONS => {
                let user_id = request.i32().map_err(malformed)?;
                finish(&request)?;
                if user_id != 0 {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "user outside the admitted session".into(),
                    ));
                }
                reply.i32(0);
                self.installer.write_session_slice(reply, caller_pkg);
            }
            GET_MY_SESSIONS => {
                let pkg = request.string().map_err(malformed)?;
                let user_id = request.i32().map_err(malformed)?;
                finish(&request)?;
                if user_id != 0 || pkg != caller_pkg {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "sessions of another package or user".into(),
                    ));
                }
                reply.i32(0);
                self.installer.write_session_slice(reply, caller_pkg);
            }
            GET_STAGED_SESSIONS => {
                finish(&request)?;
                reply.i32(0).i32(1).i32(0); // empty ParceledListSlice
            }
            REGISTER_CALLBACK => {
                let handle = request.handle().map_err(malformed)?;
                let user_id = request.i32().map_err(malformed)?;
                finish(&request)?;
                if user_id != 0 {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "user outside the admitted session".into(),
                    ));
                }
                if self.installer.callbacks.len() >= MAX_CALLBACKS {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_ARGUMENT,
                        "too many PackageInstaller callbacks".into(),
                    ));
                }
                if !self.installer.callbacks.contains(&handle) {
                    self.installer.callbacks.push(handle);
                }
                reply.i32(0);
            }
            UNREGISTER_CALLBACK => {
                let handle = request.handle().map_err(malformed)?;
                finish(&request)?;
                self.installer.callbacks.retain(|&h| h != handle);
                reply.i32(0);
            }
            _ => return Err(unanswered("IPackageInstaller operation")),
        }
        Ok(())
    }
}
