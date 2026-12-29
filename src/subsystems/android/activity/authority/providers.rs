use super::*;

/// The binders a process published for exactly the providers it was bound to.
pub(super) fn published_providers(
    bind: &BindApplication,
    thread: u32,
    call: &Call<'_>,
    request: &mut Reader<'_>,
) -> Result<Vec<u32>, Refusal> {
    let providers = &bind.providers;
    if providers.is_empty() {
        return Err(unanswered("no provider selected for this process"));
    }
    let denied = || Refusal::Exception(EX_SECURITY, "unexpected provider publication".into());
    if !FixturePrincipal::matches_visual_context(call.security_context) {
        return Err(denied());
    }
    let caller_offset = request.position();
    let caller = request.handle().map_err(malformed)?;
    if caller != thread || request.i32().map_err(malformed)? as usize != providers.len() {
        return Err(denied());
    }
    // ActivityThread.installContentProviders publishes every holder in
    // binding order. ContentProviderHolder writes its ProviderInfo
    // inline and unsquashed. Compare the entire canonical form before
    // accepting any binder.
    let mut offsets = Vec::with_capacity(providers.len() + 1);
    offsets.push(caller_offset);
    let mut handles = Vec::with_capacity(providers.len());
    let mut expected = Writer::default();
    for provider in providers {
        expected.bytes.clear();
        expected.i32(1);
        provider.write_to(&mut expected);
        if request.take(expected.bytes.len()).map_err(malformed)? != expected.bytes {
            return Err(denied());
        }
        offsets.push(request.position());
        let handle = request.handle().map_err(malformed)?;
        if handle == 0
            || handle == caller
            || handles.contains(&handle)
            || request.nullable_handle().map_err(malformed)?.is_some()
            || request.i32().map_err(malformed)? != 1
            || request.i32().map_err(malformed)? != 0
        {
            return Err(denied());
        }
        handles.push(handle);
    }
    if call.objects != offsets {
        return Err(denied());
    }
    finish(request)?;
    Ok(handles)
}

impl<A: App> ActivityAuthority<'_, A> {
    /// `getMimeTypeFilterAsync`, asked after no provider was found. The app
    /// waits for the callback, so an absent provider answers no type.
    pub(super) fn mime_type(&mut self, request: &mut Reader<'_>) -> io::Result<()> {
        if request.i32()? != 1 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let uri = provider::read_uri(request).map_err(|_| io::ErrorKind::InvalidData)?;
        let user = request.i32()?;
        if user != 0 || request.i32()? != 1 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let callback = request.handle()?;
        if !request.is_empty() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // No running provider has it, so only the storage of media may know.
        if let Some(kind) = self.media().kind(&uri) {
            return self
                .app
                .send(callback, 1, provider::type_answer(Some(kind)));
        }
        let mut empty = Writer::default();
        empty.interface("android.os.IRemoteCallback").i32(1).i32(0);
        (self.app).send(callback, 1, Parcel::new(empty.bytes, Vec::new()))
    }

    /// The media the app may read now.
    pub(super) fn media(&self) -> media::Media {
        let (uid, target) = (self.start.uid, self.start.bind.info.target_sdk_version);
        let holds = |name| {
            (self.start.permissions)
                .check(Some(name), uid, 0, uid)
                .is_ok_and(|answer| answer == crate::android::permissions::PERMISSION_GRANTED)
        };
        // READ_MEDIA_* took its place in Tiramisu.
        let old = target < 33 && holds("android.permission.READ_EXTERNAL_STORAGE");
        media::Media {
            root: (self.start.shared_storage.as_ref()).and_then(|storage| {
                crate::platforms::private_files::open_directory(storage, b"0")
                    .inspect_err(|error| eprintln!("media: no shared storage: {error}"))
                    .ok()
            }),
            access: media::Access {
                all: self.start.permissions.all_files(uid),
                images: old || holds("android.permission.READ_MEDIA_IMAGES"),
                video: old || holds("android.permission.READ_MEDIA_VIDEO"),
                audio: old || holds("android.permission.READ_MEDIA_AUDIO"),
            },
        }
    }

    /// `getContentProvider` for the providers this regime serves.
    pub(super) fn content_provider(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
        offsets: &mut Vec<u64>,
    ) -> Result<(), Refusal> {
        let caller = request.handle().map_err(malformed)?;
        let package = request.string().map_err(malformed)?;
        let name = request.string().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        let stable = request.i32().map_err(malformed)? != 0;
        finish(request)?;
        if Some(caller) != self.thread_of(call.pid) || package != self.start.bind.package_name {
            return Err(Refusal::Exception(EX_SECURITY, "caller".into()));
        }
        let Some((info, _)) = &self.start.settings else {
            return Err(unanswered("no settings provider"));
        };
        let own = match name.as_str() {
            documents::AUTHORITY => Some(documents::PROVIDER_NODE),
            media::AUTHORITY if self.start.shared_storage.is_some() => Some(media::PROVIDER_NODE),
            _ => None,
        };
        if let Some(node) = own.filter(|_| user == 0) {
            let mut info = info.clone();
            info.authority = Some(name);
            reply.i32(1);
            info.write_to(reply);
            push_binder(reply, offsets, node);
            push_binder(reply, offsets, CONNECTION_NODE);
            reply.i32(1).i32(0);
            return Ok(());
        }
        if info.authority.as_deref() != Some(name.as_str()) || user != 0 {
            if user != 0 {
                return Err(unanswered(format!("provider {name} user {user}")));
            }
            if self.sibling_provider(call.pid, &name, caller, reply, offsets)?
                || self.other_provider(&name, caller, stable, reply, offsets)?
            {
                return Ok(());
            }
            // No app has it that this one sees. r1 answers no holder.
            eprintln!("activity-authority: no provider for {name}");
            reply.i32(0);
            return Ok(());
        }
        reply.i32(1);
        info.write_to(reply);
        push_binder(reply, offsets, SETTINGS_NODE);
        push_binder(reply, offsets, CONNECTION_NODE);
        // noReleaseNeeded: the provider lives as long as the environment.
        reply.i32(1).i32(0);
        self.settings_issued = true;
        Ok(())
    }

    // Retain only the handles validated against this process's binding.
    pub(super) fn publish_providers(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        if self.state != State::Attached || self.providers_published {
            return Err(out_of_order(self.state));
        }
        let thread = (self.thread).ok_or_else(|| out_of_order(self.state))?;
        let handles = published_providers(&self.start.bind, thread, call, request)?;
        for (place, handle) in handles.into_iter().enumerate() {
            self.app
                .watch(handle)
                .map_err(|_| Refusal::Exception(EX_ILLEGAL_STATE, "provider unavailable".into()))?;
            self.providers.push((place, handle));
        }
        self.providers_published = true;
        Ok(())
    }
}
