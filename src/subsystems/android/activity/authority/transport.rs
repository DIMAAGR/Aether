use super::*;

// Labels are selected by this transport. Keep the allowlist here so even
// an accidental literal from a new caller cannot introduce a free field.
fn report_refusal(service: &'static str, code: u32, exception: i32) {
    use std::io::Write as _;
    let service = match service {
        "activity" | "locale" | "uimode" | "permissionmgr" | "documents" | "document-grant"
        | "installer" | "media" | "broadcast" | "provider" | "cover" => service,
        _ => "unknown",
    };
    let _ = writeln!(
        std::io::stderr(),
        "level=WARN event=activity.refused service={service} code={code} exception={exception}"
    );
}

/// Only the response carries the exception text. Its contents may include
/// a URI, a host error or an application value. Callers supply an empty
/// value writer after discarding any partial result and object offsets.
pub(super) fn write_refusal(
    reply: &mut Writer,
    service: &'static str,
    code: u32,
    exception: i32,
    reason: &str,
) {
    reply.i32(exception).string(reason).i32(0);
    report_refusal(service, code, exception);
}

fn report_io(operation: &'static str, error: &io::Error) {
    use std::io::Write as _;
    let kind = error.kind();
    let _ = writeln!(
        std::io::stderr(),
        "level=WARN event=activity.io operation={operation} kind={kind:?}"
    );
}

fn report_failure(operation: &'static str, exception: i32) {
    use std::io::Write as _;
    let _ = writeln!(
        std::io::stderr(),
        "level=WARN event=activity.failed operation={operation} exception={exception}"
    );
}

fn notice(event: &'static str, code: u32) {
    use std::io::Write as _;
    let _ = writeln!(
        std::io::stderr(),
        "level=WARN event=activity.{event} code={code}"
    );
}

pub(super) fn service_reply(
    service: &'static str,
    call: &Call<'_>,
    answer: impl FnOnce(&mut Writer) -> Result<(), Refusal>,
) -> Parcel {
    // Restricted to value replies without offsets, files or references.
    let mut reply = Writer::default();
    reply.i32(0);
    if let Err(Refusal::Exception(code, reason)) = answer(&mut reply) {
        // Drop any partial payload, retaining at most the small allocation
        // used for the status and a scalar result if finish rejected input.
        const SCALAR_CAPACITY: usize = 16;
        if reply.bytes.capacity() <= SCALAR_CAPACITY {
            reply.bytes.clear();
        } else {
            reply = Writer::default();
        }
        write_refusal(&mut reply, service, call.code, code, &reason);
    }
    Parcel::new(reply.bytes, Vec::new())
}

impl<A: App> ActivityAuthority<'_, A> {
    /// Follows the shared storage while the app observes its media.
    fn tell_media_observers(&mut self) {
        let Some(facades) = &self.facades else {
            return;
        };
        if !facades.observes_media() {
            self.observed = None;
            return;
        }
        let news = match &mut self.observed {
            Some(None) => return,
            Some(Some(observed)) => observed.news(),
            None => {
                let Some(root) = self.media().root else {
                    return;
                };
                media::Observed::new(root).map(|observed| {
                    self.observed = Some(Some(observed));
                    Vec::new()
                })
            }
        };
        match news {
            Ok(news) => {
                for (flags, uris) in news {
                    facades.changed(flags, &uris, None);
                }
            }
            Err(error) => {
                report_io("media-watch", &error);
                self.observed = Some(None);
            }
        }
    }

    /// Report a failed alarm and do not queue it for a second delivery.
    fn fire_alarms(&mut self) -> io::Result<()> {
        if !self.bound() {
            return Ok(());
        }
        let Some(facades) = &mut self.facades else {
            return Ok(());
        };
        for sender in facades.due_alarms()? {
            match self.send_pending(Some(sender), None, None) {
                Ok(result) => {
                    use std::io::Write as _;
                    let _ = writeln!(
                        std::io::stderr(),
                        "level=INFO event=activity.alarm result={result}"
                    );
                }
                Err(Refusal::Exception(exception, _)) => report_failure("alarm", exception),
            }
        }
        Ok(())
    }
}

impl<A: App> Service for ActivityAuthority<'_, A> {
    fn event_source(&mut self) -> io::Result<Option<HostEvent<'_>>> {
        self.let_go();
        self.start.check_display()?;
        let Some(drain) = &mut self.drain else {
            return Ok(None);
        };
        if drain.deadline.is_some_and(|limit| Instant::now() >= limit) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        loop {
            match read_marker(drain.reader.as_fd()) {
                Ok(()) if drain.deadline.is_none() => {
                    let deadline = Instant::now()
                        .checked_add(drain.timeout)
                        .ok_or(io::ErrorKind::InvalidInput)?;
                    drain.deadline = Some(deadline);
                    self.finish()?;
                    break;
                }
                Ok(()) => return Err(io::ErrorKind::InvalidData.into()),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) => return Err(error),
            }
        }
        while let Some(reply) = match &mut self.start.actions {
            Some(actions) => actions.reply()?,
            None => None,
        } {
            self.notice_answered(reply);
        }
        let choice = match &mut self.start.actions {
            Some(actions) => actions.selection()?,
            None => None,
        };
        if let Some(Choice::Document(path)) = choice {
            self.document_chosen(path)?;
        } else if let Some(Choice::Permission(allow)) = choice {
            self.permission_answered(allow)?;
        } else if let Some(Choice::Account(index)) = choice {
            self.choice_answered(index)?;
        } else if let Some(Choice::Settings) = choice {
            self.settings_left()?;
        } else if let Some(Choice::Language(index)) = choice {
            let (token, tags) = self.picker.take().ok_or(io::ErrorKind::InvalidData)?;
            if index != u16::MAX
                && self.state == State::Resumed
                && self.token() == token
                && self.drain.as_ref().is_some_and(|d| d.deadline.is_none())
                && let Some(languages) = &mut self.start.languages
            {
                let tag = if index == 0 {
                    ""
                } else {
                    tags.get(usize::from(index) - 1)
                        .ok_or(io::ErrorKind::InvalidData)?
                        .as_str()
                };
                (languages.save)(tag)?;
                languages.selected = (!tag.is_empty()).then(|| tag.to_owned());
                // The choice is already saved. A session that cannot apply
                // it now still opens with it the next time.
                if self.window_drawn
                    && let Err(Refusal::Exception(exception, _)) = self.change_language(tag)
                {
                    report_failure("language", exception);
                }
            }
        }
        self.apply_language();
        let retry = self.advance_requests();
        let mut deadline = self.drain.as_ref().and_then(|drain| drain.deadline);
        for retry in [retry, self.apply_size()].into_iter().flatten() {
            deadline = Some(deadline.map_or(retry, |limit| limit.min(retry)));
        }
        if let Some(facades) = &mut self.facades
            && let Some(expiry) =
                facades.toast_deadline(Instant::now(), || match &mut self.start.actions {
                    Some(actions) => actions.hide_toast(),
                    None => Ok(false),
                })?
        {
            deadline = Some(deadline.map_or(expiry, |limit| limit.min(expiry)));
        }
        self.fire_alarms()?;
        self.tell_media_observers();
        if let Some(facades) = &mut self.facades {
            facades.tell_network_callbacks();
        }
        for next in [
            self.restart_services(),
            self.attend_neighbors(),
            self.attend_broadcasts(),
            self.attend_jobs(),
        ]
        .into_iter()
        .flatten()
        {
            deadline = Some(deadline.map_or(next, |limit| limit.min(next)));
        }
        self.attend_accounts();
        self.attend_packages();
        self.attend_pages();
        if let Some(next) = self
            .facades
            .as_ref()
            .map(|f| f.next_alarm())
            .transpose()?
            .flatten()
        {
            deadline = Some(deadline.map_or(next, |limit| limit.min(next)));
        }
        Ok(self
            .drain
            .as_ref()
            .map(|drain| match (&self.start.display, deadline) {
                (Some((_, disconnect)), deadline) => HostEvent::Activity {
                    display: disconnect.as_fd(),
                    finish: drain.reader.as_fd(),
                    deadline,
                    choice: self.start.actions.as_ref().and_then(|a| a.pending()),
                    notices: self.start.actions.as_ref().and_then(|a| a.notices()),
                    storage: self.storage.map(|lease| lease.signal()),
                    media: (self.observed.iter().flatten().next()).map(media::Observed::signal),
                    network: self.facades.as_ref().and_then(|f| f.network_signal()),
                    pages: self.start.pages.as_ref().and_then(|p| p.signal()),
                    packages: self.start.others.as_ref().and_then(|o| o.packages_signal()),
                },
                (None, Some(limit)) => HostEvent::DisconnectUntil(drain.reader.as_fd(), limit),
                (None, None) => HostEvent::Readable(drain.reader.as_fd()),
            }))
    }

    fn active(&self) -> bool {
        !matches!(self.state, State::Destroyed | State::Lost) && !self.ends_app()
    }

    fn died(&mut self, cookie: u64) {
        if let Ok(handle) = u32::try_from(cookie) {
            self.companion_died(handle);
            self.neighbor_died(handle);
            self.service_binder_died(handle);
            self.forget_asked(handle);
            self.account_asker_died(handle);
            self.web_app_died(handle);
        }
        if let Some(facades) = &mut self.facades {
            facades.died(cookie);
        }
        if let Some(display) = &mut self.display {
            display.died(cookie);
        }
        if let Some(at) = (self.providers.iter()).position(|known| u64::from(known.1) == cookie) {
            let (_, provider) = self.providers.swap_remove(at);
            if let Err(error) = self.app.forget(provider, true) {
                report_io("provider-release", &error);
            }
        }
        if self
            .thread
            .is_some_and(|thread| u64::from(thread) == cookie)
        {
            self.state = State::Lost;
            if let Err(error) = self.release_thread(true) {
                report_io("thread-release", &error);
            }
        }
    }

    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        self.answer_with_file(call, None)
    }

    fn answer_with_file(&mut self, call: &Call<'_>, input_file: Option<&File>) -> Parcel {
        if self.reply_flags(call.node, call.code) == STATUS_CODE {
            notice("unknown", call.code);
            return Parcel::new(UNKNOWN_TRANSACTION.to_le_bytes().to_vec(), Vec::new());
        }
        let session = matches!(call.node, USER_NODE | MOUNT_NODE | STORAGE_STATS_NODE);
        if session && !self.session_client(call) {
            let mut reply = Writer::default();
            reply
                .i32(EX_SECURITY)
                .string("service outside the admitted session")
                .i32(0);
            return Parcel::new(reply.bytes, Vec::new());
        }
        if call.node >= DISPLAY_NODE && !session {
            if self.session_client(call) {
                if call.node == documents::PROVIDER_NODE {
                    return self.documents.answer(call);
                }
                if call.node == media::PROVIDER_NODE {
                    let mut cursors = std::mem::take(&mut self.cursors);
                    let reply = self.media().answer(call, &mut cursors);
                    self.cursors = cursors;
                    return reply;
                }
                if cursor::Cursors::owns(call.node) {
                    return self.cursors.answer(call);
                }
                if call.node == facades::URI_GRANTS_NODE && !matches!(call.code, PING | INTERFACE) {
                    let package = &self.start.bind.package_name;
                    return self.documents.answer_grants(call, package);
                }
                if call.node == facades::LOCALE_NODE && !matches!(call.code, PING | INTERFACE) {
                    return self.answer_locales(call);
                }
                if call.node == facades::UI_MODE_NODE && !matches!(call.code, PING | INTERFACE) {
                    return self.answer_ui_mode(call);
                }
                if call.node == facades::PERMISSION_MANAGER_NODE
                    && !matches!(call.code, PING | INTERFACE)
                {
                    return self.permission_manager(call);
                }
                if !matches!(call.code, PING | INTERFACE)
                    && let Some(reply) = self.web_call(call)
                {
                    return reply;
                }
                if let Some(reply) = self.identity_call(call) {
                    return reply;
                }
                if call.node == facades::APP_OPS_NODE {
                    self.refresh_all_files();
                }
                let install_packages =
                    call.node == facades::APP_OPS_NODE && self.install_packages_allowed();
                let battery_optimization =
                    call.node == facades::DEVICE_IDLE_NODE && self.battery_optimization_allowed();
                if call.node == facades::CONTENT_NODE {
                    self.find_observed(call);
                }
                let notifications =
                    call.node == facades::NOTIFICATION_NODE && self.notifications_allowed();
                let exact_alarms = call.node == facades::ALARM_NODE && self.exact_alarms_allowed();
                if jobs::owns(call.node) {
                    return self.job_callback(call);
                }
                if call.node == facades::JOBS_NODE && !matches!(call.code, PING | INTERFACE) {
                    return self.job_call(call);
                }
                if package_installer::PackageInstaller::owns(call.node) {
                    return self.package_installer_call(call, input_file);
                }
                if call.node == facades::ACCOUNT_NODE && !matches!(call.code, PING | INTERFACE) {
                    self.find_authenticators(call.code);
                    if accounts::answers(call.code) {
                        return self.account_call(call);
                    }
                }
                if call.node >= FIRST_FACADE_NODE
                    && let Some(facades) = &mut self.facades
                {
                    facades.allow_notifications(notifications);
                    if exact_alarms {
                        facades.allow_exact_alarms();
                    }
                    if call.node == facades::APP_OPS_NODE {
                        facades.set_install_packages(install_packages);
                    }
                    if call.node == facades::DEVICE_IDLE_NODE {
                        facades.set_battery_optimization(battery_optimization);
                    }
                    let resumed = self.state == State::Resumed;
                    let settings = self.start.settings.as_ref().map(|(_, s)| s);
                    let reply = facades.answer_with_toast(
                        &self.start.bind.package_name,
                        settings,
                        call,
                        |action| tell_mac(&mut self.start.actions, resumed, action),
                    );
                    if call.node == facades::CONTENT_NODE {
                        // Followed before the app goes on, so it hears of
                        // what it does next.
                        self.tell_media_observers();
                        if call.code == facades::content::NOTIFY && reply.bytes == [0; 4] {
                            self.tell_neighbors(call);
                        }
                    }
                    return reply;
                }
                let local = Call {
                    node: NODE,
                    ..*call
                };
                if call.node == PACKAGE_NODE {
                    if call.code == package_installer::GET_PACKAGE_INSTALLER {
                        let mut reply = Writer::default();
                        let mut offsets = Vec::new();
                        let mut request = Reader::with_objects(call.parcel, call.objects);
                        match request.interface(crate::android::package::authority::DESCRIPTOR) {
                            Ok(()) if request.is_empty() && call.objects.is_empty() => {
                                reply.i32(0);
                                push_binder(
                                    &mut reply,
                                    &mut offsets,
                                    package_installer::PACKAGE_INSTALLER_NODE,
                                );
                            }
                            _ => {
                                reply
                                    .i32(EX_SECURITY)
                                    .string("invalid getPackageInstaller request")
                                    .i32(0);
                            }
                        }
                        return Parcel::new(reply.bytes, offsets);
                    }
                    self.find_packages(&local);
                    if call.code == crate::android::package::authority::HAS_SYSTEM_FEATURE
                        && self.has_web_feature(&local)
                    {
                        let mut reply = Writer::default();
                        reply.i32(0).i32(1);
                        return Parcel::new(reply.bytes, Vec::new());
                    }
                    if self.start.packages.is_some() {
                        let can_install = self.install_packages_allowed();
                        if let Some(packages) = &mut self.start.packages {
                            packages.can_install_packages = can_install;
                            packages.store = self.start.permissions.store(self.start.uid);
                        }
                    }
                }
                match (call.node, &mut self.start.packages, &mut self.display) {
                    (PACKAGE_NODE, Some(packages), _) => {
                        // A grant can change in the session.
                        packages.requested = self.start.permissions.requested(self.start.uid);
                        return packages.answer(&local);
                    }
                    (DISPLAY_NODE, _, Some(display)) => return display.answer(&local),
                    _ => {}
                }
            }
            let mut reply = Writer::default();
            reply
                .i32(EX_SECURITY)
                .string("service outside the admitted session")
                .i32(0);
            return Parcel::new(reply.bytes, Vec::new());
        }
        if call.node == SETTINGS_NODE {
            if self.active()
                && self.bound()
                && self.settings_issued
                && self.own_process(call)
                && let Some((_, provider)) = &mut self.start.settings
            {
                if self.start.permissions.store(self.start.uid) {
                    provider.keep_for_itself();
                }
                // The anonymous node is the provider's root in this endpoint.
                return provider.answer(&Call {
                    node: NODE,
                    ..*call
                });
            }
            let mut reply = Writer::default();
            reply
                .i32(EX_SECURITY)
                .string("settings not acquired by the attached process")
                .i32(0);
            return Parcel::new(reply.bytes, Vec::new());
        }
        let mut reply = Writer::default();
        match call.code {
            PING => {}
            INTERFACE => match call.node {
                MOUNT_NODE => {
                    reply.string(storage::DESCRIPTOR);
                }
                STORAGE_STATS_NODE => {
                    reply.string(storage_stats::DESCRIPTOR);
                }
                USER_NODE => {
                    reply.string(USER_MANAGER);
                }
                ACTIVITY_TASK_MANAGER_NODE => {
                    reply.string(ACTIVITY_TASK_MANAGER);
                }
                CONTROLLER_NODE => {
                    reply.string(CLIENT_CONTROLLER);
                }
                // A plain Binder has no descriptor.
                node if node == CONNECTION_NODE || neighbors::providers::is_link(node) => {
                    reply.i32(-1);
                }
                _ => {
                    reply.string(ACTIVITY_MANAGER);
                }
            },
            _ => match self.dispatch(call) {
                Ok(parcel) => return parcel,
                Err(Refusal::Exception(exception, reason)) => {
                    write_refusal(&mut reply, "activity", call.code, exception, &reason);
                }
            },
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    fn oneway(&mut self, call: &Call<'_>) {
        if self.web_message(call) {
            return;
        }
        if self.neighbor_call(call) {
            return;
        }
        if self.account_answered(call) {
            return;
        }
        if call.node == ACTIVITY_MANAGER_NODE && call.code == broadcasts::FINISH {
            if let Err(Refusal::Exception(exception, _)) = self.receiver_finished(call) {
                report_refusal("broadcast", call.code, exception);
            }
            return;
        }
        if call.node == ACTIVITY_MANAGER_NODE && call.code == neighbors::providers::REMOVE_PROVIDER
        {
            let mut request = Reader::with_objects(call.parcel, call.objects);
            if let Err(Refusal::Exception(exception, _)) =
                self.provider_call(call, &mut request, &mut Writer::default())
            {
                report_refusal("provider", call.code, exception);
            }
            return;
        }
        if (FIRST_SENDER_NODE..services::FIRST_SERVICE_NODE).contains(&call.node) {
            notice("pending-unhandled", call.code);
            return;
        }
        if matches!(call.node, documents::PROVIDER_NODE | media::PROVIDER_NODE) {
            let answered = if self.session_notification(call) {
                provider::type_question(call).and_then(|(uri, callback)| {
                    let kind = if call.node == media::PROVIDER_NODE {
                        self.media().kind(&uri)
                    } else {
                        self.documents.kind(&uri)
                    };
                    self.app.send(callback, 1, provider::type_answer(kind))
                })
            } else {
                Err(io::ErrorKind::PermissionDenied.into())
            };
            if let Err(error) = answered {
                report_io("provider-type", &error);
            }
            return;
        }
        if call.node >= FIRST_FACADE_NODE && !package_installer::PackageInstaller::owns(call.node) {
            if self.session_notification(call)
                && let Some(facades) = &mut self.facades
            {
                facades.oneway(call, &self.start.bind.package_name);
            } else {
                notice("facade-rejected", call.code);
            }
            return;
        }
        if call.node == PACKAGE_NODE {
            if self.session_notification(call)
                && let Some(packages) = &mut self.start.packages
            {
                packages.oneway(&Call {
                    node: NODE,
                    ..*call
                });
            } else {
                notice("package-rejected", call.code);
            }
            return;
        }
        if call.node == self.handoff.node() && call.code == WINDOW_SIZED {
            if !self.window_sized(call) {
                notice("size-rejected", call.code);
            }
            return;
        }
        if call.node == self.handoff.node() && matches!(call.code, WINDOW_DRAWN | WINDOW_PRESENTED)
        {
            if call.uid == 1000
                && call.pid == 0
                && call.security_context == b"u:r:surfaceflinger:s0\0"
                && call.objects.is_empty()
                && let Ok(bytes) = call.parcel.try_into()
            {
                let pid = u32::from_le_bytes(bytes);
                if call.code == WINDOW_DRAWN {
                    self.window_drawn(pid);
                } else if pid == self.start.pid {
                    self.window_presented = true;
                    if let Err(Refusal::Exception(exception, _)) = self.cover() {
                        report_refusal("cover", call.code, exception);
                    }
                }
            } else {
                notice("draw-rejected", call.code);
            }
            return;
        }
        // These manager opcodes are disjoint. Check the node, code and
        // session before consuming the token so every route starts at byte 0.
        let mut request = Reader::with_objects(call.parcel, call.objects);
        if call.node == ACTIVITY_MANAGER_NODE
            && call.code == services::SERVICE_DONE_EXECUTING
            && self.session_notification(call)
            && request.interface(ACTIVITY_MANAGER).is_ok()
            && self.service_done(&mut request)
        {
            return;
        }
        if call.node == ACTIVITY_MANAGER_NODE
            && call.code == GET_MIME_TYPE_FILTER_ASYNC
            && self.session_notification(call)
        {
            if let Err(error) = request
                .interface(ACTIVITY_MANAGER)
                .and_then(|()| self.mime_type(&mut request))
            {
                report_io("mime-type", &error);
            }
            return;
        }
        if call.node == ACTIVITY_MANAGER_NODE
            && call.code == processes::FROZEN_BINDER_TRANSACTION_DETECTED
            && self.session_notification(call)
        {
            let parsed = request.interface(ACTIVITY_MANAGER).and_then(|()| {
                // Parse all four fields for the wire contract. Their values
                // are supplied by the sender and do not belong in a log.
                for _ in 0..4 {
                    request.i32()?;
                }
                finish(&request).map_err(|_| io::Error::from(io::ErrorKind::InvalidData))
            });
            if parsed.is_ok() && call.objects.is_empty() {
                use std::io::Write as _;
                let _ = writeln!(std::io::stderr(), "level=INFO event=activity.frozen-notice");
            } else {
                notice("frozen-rejected", call.code);
            }
            return;
        }
        let accepted = call.node == CONTROLLER_NODE
            && self.session_notification(call)
            && request.interface(CLIENT_CONTROLLER).is_ok()
            && match call.code {
                ACTIVITY_IDLE => self.activity(&mut request).is_ok(),
                REPORT_SIZE_CONFIGURATIONS => self.size_buckets(call, &mut request).is_ok(),
                ACTIVITY_LOCAL_RELAUNCH | ACTIVITY_RELAUNCHED => {
                    self.live_activity(call, &mut request).is_ok()
                }
                ACTIVITY_STOPPED => self.stopped(call, &mut request),
                ACTIVITY_RESUMED => self.resumed(call, &mut request),
                ACTIVITY_DESTROYED => self.destroyed(call, &mut request),
                ON_BACK_PRESSED => self.back_pressed(call, &mut request).is_ok(),
                _ => false,
            };
        if !accepted {
            notice("oneway-unhandled", call.code);
        }
    }

    fn reply_flags(&self, node: u64, code: u32) -> u32 {
        if package_installer::PackageInstaller::owns(node) {
            return if package_installer::PackageInstaller::known(node, code) {
                0
            } else {
                STATUS_CODE
            };
        }
        if jobs::owns(node) {
            return if jobs::known(code) { 0 } else { STATUS_CODE };
        }
        if node >= FIRST_SENDER_NODE {
            return if self.senders.issued(node) && matches!(code, PING | INTERFACE) {
                0
            } else {
                STATUS_CODE
            };
        }
        if node >= FIRST_FACADE_NODE {
            return self
                .facades
                .as_ref()
                .map_or(STATUS_CODE, |f| f.reply_flags(node, code));
        }
        let served = match node {
            documents::PROVIDER_NODE | media::PROVIDER_NODE => Some(provider::known(code)),
            _ if cursor::Cursors::owns(node) => Some(cursor::Cursors::known(code)),
            _ => None,
        };
        if let Some(known) = served {
            return if known { 0 } else { STATUS_CODE };
        }
        if node == PACKAGE_NODE {
            if code == package_installer::GET_PACKAGE_INSTALLER && self.start.packages.is_some() {
                return 0;
            }
            return self
                .start
                .packages
                .as_ref()
                .map_or(STATUS_CODE, |owner| owner.reply_flags(NODE, code));
        }
        if node == DISPLAY_NODE {
            return self
                .display
                .as_ref()
                .map_or(STATUS_CODE, |display| display.reply_flags(NODE, code));
        }
        if node == SETTINGS_NODE {
            return self
                .start
                .settings
                .as_ref()
                .map_or(STATUS_CODE, |(_, provider)| {
                    provider.reply_flags(NODE, code)
                });
        }
        let known = match node {
            CONNECTION_NODE => false,
            MOUNT_NODE => storage::answers(code),
            STORAGE_STATS_NODE => storage_stats::answers(code),
            USER_NODE => matches!(
                code,
                IS_USER_UNLOCKING_OR_UNLOCKED | IS_USER_UNLOCKED | GET_PROFILE_IDS
            ),
            ACTIVITY_MANAGER_NODE if processes::answers(code) => true,
            ACTIVITY_MANAGER_NODE if neighbors::providers::answers(code) => true,
            ACTIVITY_MANAGER_NODE if services::answers(code) || broadcasts::answers(code) => true,
            ACTIVITY_MANAGER_NODE => matches!(
                code,
                ATTACH_APPLICATION
                    | PUBLISH_CONTENT_PROVIDERS
                    | FINISH_ATTACH_APPLICATION
                    | GET_CONTENT_PROVIDER
                    | CHECK_PERMISSION_FOR_DEVICE
                    | GET_INTENT_SENDER_WITH_FEATURE
                    | CANCEL_INTENT_SENDER
                    | GET_INFO_FOR_INTENT_SENDER
                    | SEND_INTENT_SENDER
                    | pages::ADD_PACKAGE_DEPENDENCY
            ),
            ACTIVITY_TASK_MANAGER_NODE => {
                matches!(
                    code,
                    START_ACTIVITY | GET_ACTIVITY_CLIENT_CONTROLLER | GET_DEVICE_CONFIGURATION_INFO
                )
            }
            CONTROLLER_NODE => matches!(
                code,
                GET_DISPLAY_ID
                    | GET_TASK_FOR_ACTIVITY
                    | MOVE_ACTIVITY_TASK_TO_BACK
                    | ON_BACK_PRESSED
                    | GET_CALLING_ACTIVITY
                    | GET_CALLING_PACKAGE
                    | WILL_ACTIVITY_BE_VISIBLE
                    | FINISH_ACTIVITY
                    | FINISH_ACTIVITY_AFFINITY
                    | SET_REQUESTED_ORIENTATION
                    | GET_REQUESTED_ORIENTATION
                    | SET_TASK_DESCRIPTION
                    | OVERRIDE_PENDING_TRANSITION
                    | ACTIVITY_TOP_RESUMED_STATE_LOST
                    | ACTIVITY_PAUSED
                    | ACTIVITY_IDLE
                    | ACTIVITY_RESUMED
                    | ACTIVITY_STOPPED
                    | ACTIVITY_DESTROYED
                    | REPORT_SIZE_CONFIGURATIONS
            ),
            _ => false,
        };
        if known || matches!(code, PING | INTERFACE) {
            0
        } else {
            STATUS_CODE
        }
    }
}
