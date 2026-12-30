use super::*;
use crate::core::constants::android::content as content_types;
use crate::core::constants::android::intent as intent_keys;
use crate::core::constants::android::settings_action as settings_actions;

/// Refuse the options of a start that ask for another display.
pub(super) fn elsewhere(request: &mut Reader<'_>) -> Result<(), Refusal> {
    use crate::android::binder::bundle::Extra;
    use crate::core::constants::android::intent::LAUNCH_DISPLAY_ID as DISPLAY;
    let options = PrivateExtras::read(request).map_err(malformed)?;
    let entries = options
        .as_ref()
        .map_or(Ok(Vec::new()), PrivateExtras::entries);
    match entries {
        Ok(entries) => {
            let named = |(key, value): &(String, Extra<'_>)| {
                key == DISPLAY && !matches!(value, Extra::Integer(-1 | 0))
            };
            if entries.iter().any(named) {
                return Err(unanswered("an Activity on another display"));
            }
        }
        // A value of another type is about an animation or a window.
        Err(error) if error.kind() == io::ErrorKind::Unsupported => {}
        Err(error) => return Err(malformed(error)),
    }
    Ok(())
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(in super::super) fn start_activity(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<i32, Refusal> {
        if !self.session_client(call)
            || !FixturePrincipal::matches_visual_context(call.security_context)
        {
            return Err(denied());
        }
        if self.closing() || self.task.leaving == Leaving::Closing {
            // The app may still resume once more while the session ends.
            return Ok(START_ABORTED);
        }
        if !matches!(self.state, State::Resumed | State::Pausing) {
            return Err(out_of_order(self.state));
        }
        let destination = match self.destination(call, request)? {
            Destination::Private(mut launch, wanted) if launch.intent.extras.is_some() => {
                self.keep_extras(&mut launch.intent)?;
                Destination::Private(launch, wanted)
            }
            other => other,
        };
        let (launch, wanted) = match destination {
            Destination::Permissions(code, who, names) => {
                return self.request_permissions(code, who, names);
            }
            Destination::Accounts(intent, wanted) => {
                let tasked = intent.flags & NEW_TASK != 0;
                if let (true, Some(request)) = (tasked, wanted) {
                    self.deliver(self.token(), request, 0, None)?;
                }
                let choices = (self.account_choices(&intent))
                    .map_err(|error| unanswered(format!("accounts to choose: {error}")))?;
                let hears = Hears::Activity(wanted.filter(|_| !tasked));
                self.request_choice(choices, hears);
                return Ok(0);
            }
            Destination::Consent(id, wanted, tasked) => {
                if let (true, Some(request)) = (tasked, wanted) {
                    // The caller hears of a cancelled result, and no other.
                    self.deliver(self.token(), request, 0, None)?;
                }
                return self.request_consent(id, wanted.filter(|_| !tasked));
            }
            Destination::Settings(wanted, reason) => {
                let token = self.token();
                let shown = (self.start.actions.as_mut()).map(|actions| {
                    actions.open_settings_for(&self.start.bind.package_name, reason)
                });
                return Ok(match shown {
                    Some(Ok(true)) => {
                        self.away = Some((token, wanted));
                        0
                    }
                    Some(Ok(false)) => START_ABORTED,
                    _ => START_INTENT_NOT_RESOLVED,
                });
            }
            Destination::Confirm(id, wanted) => return self.confirm_install(id, wanted),
            Destination::Unresolved(code) => {
                eprintln!("activity-authority: no Activity for the intent, start={code}");
                return Ok(code);
            }
            Destination::Private(launch, Some(request)) if launch.intent.flags & NEW_TASK != 0 => {
                // `ActivityStarter.sendNewTaskResultRequestIfNeeded`: the
                // caller hears of a cancelled result, and no other comes.
                self.deliver(self.token(), request, 0, None)?;
                (launch, None)
            }
            Destination::Private(launch, wanted) => (launch, wanted),
            Destination::Neighbor(intent, wanted) => return self.open_other(*intent, wanted),
            Destination::Host(asked, wanted) => return self.ask_host(asked, wanted),
            Destination::InstallApk(uri, wanted) => {
                return match self.start.permissions.install_packages(self.start.uid) {
                    None => {
                        eprintln!(
                            "activity-authority: install apk refused (REQUEST_INSTALL_PACKAGES not declared)"
                        );
                        Ok(START_INTENT_NOT_RESOLVED)
                    }
                    Some(_) if self.install_packages_allowed() => {
                        let token = self.token();
                        Ok(match self.install_apk(&uri) {
                            Ok(0) => {
                                if let Some(request) = wanted {
                                    self.deliver(token, request, 0, None)?;
                                }
                                0
                            }
                            Ok(code) => code,
                            Err(error) => {
                                eprintln!("activity-authority: install apk failed: {error}");
                                START_INTENT_NOT_RESOLVED
                            }
                        })
                    }
                    Some(_) => {
                        eprintln!(
                            "activity-authority: install apk awaiting unknown-sources consent"
                        );
                        let token = self.token();
                        let shown = (self.start.actions.as_mut()).map(|actions| {
                            actions.open_settings_for(
                                &self.start.bind.package_name,
                                Some("install_packages"),
                            )
                        });
                        Ok(match shown {
                            Some(Ok(true)) => {
                                self.away = Some((token, wanted));
                                0
                            }
                            Some(Ok(false)) => START_ABORTED,
                            _ => START_INTENT_NOT_RESOLVED,
                        })
                    }
                };
            }
            Destination::Languages => {
                let (Some(languages), Some(actions)) =
                    (&self.start.languages, &mut self.start.actions)
                else {
                    return Ok(START_INTENT_NOT_RESOLVED);
                };
                if self.picker.is_some() {
                    return Ok(START_ABORTED);
                }
                let tags = (languages.choices)().map_err(malformed)?;
                if tags.is_empty() {
                    return Ok(START_INTENT_NOT_RESOLVED);
                }
                let selected = tags
                    .iter()
                    .position(|tag| Some(tag) == languages.selected.as_ref())
                    .map_or(0, |i| i + 1);
                return Ok(match actions.choose_language(selected, &tags) {
                    Ok(true) => {
                        self.picker = Some((self.token(), tags));
                        0
                    }
                    Ok(false) => START_ABORTED,
                    Err(_) => START_INTENT_NOT_RESOLVED,
                });
            }
            Destination::Web(url) => {
                let Some(actions) = &mut self.start.actions else {
                    return Ok(START_INTENT_NOT_RESOLVED);
                };
                // No pause, push, or token allocation for a host handoff.
                return Ok(match actions.open_web(&url) {
                    Ok(true) => 0,
                    Ok(false) => START_ABORTED,
                    Err(_) => START_INTENT_NOT_RESOLVED,
                });
            }
        };
        self.open(launch, wanted)
    }

    fn launch_caller(&self, request: &mut Reader<'_>) -> Result<u64, Refusal> {
        let caller = request.position();
        let bind = &self.start.bind;
        if Some(request.handle().map_err(malformed)?) != self.thread
            || request.string().map_err(malformed)? != bind.package_name
            || request.nullable_string().map_err(malformed)?.is_some()
            || request.i32().map_err(malformed)? != 1
        {
            return Err(denied());
        }
        Ok(caller)
    }

    /// The Activity a `PendingIntent` names, with no Activity as its caller.
    pub(in super::super) fn open_pending(&mut self, mut intent: Intent) -> Result<i32, Refusal> {
        if self.closing() || self.task.leaving == Leaving::Closing {
            return Ok(START_ABORTED);
        }
        if !matches!(self.state, State::Resumed | State::Pausing) {
            return Err(out_of_order(self.state));
        }
        if let Some(id) = self.confirmation_of(&intent) {
            return self.confirm_install(id, None);
        }
        intent.flags |= NEW_TASK;
        // Whose the Intent is was settled when the sender was created.
        intent.content_user_hint = -2;
        intent.clip = None;
        match self.own_destination(intent, None, self.start.uid)? {
            Destination::Private(launch, _) => self.open(launch, None),
            _ => Err(unanswered("Activity of another app from a PendingIntent")),
        }
    }

    /// The only other object of a launch: a live `PendingIntent` of the app,
    /// inside the extra that the chooser reads. The Mac does not name an
    /// Android component, so it is never sent.
    pub(in super::super) fn chooser_sender(
        &self,
        call: &Call<'_>,
        intent: &Intent,
        object: u64,
    ) -> bool {
        let Some((value, offset)) = intent.chosen_callback() else {
            return false;
        };
        let place = usize::try_from(object).ok().and_then(|object| {
            let start = object.checked_sub(offset)?;
            call.parcel.get(start..start.checked_add(value.len())?)
        });
        let mut sender = Reader::with_objects(&value[offset..], &[0]);
        place == Some(&value[..])
            && (sender.nullable_local_binder()).is_ok_and(|node| self.senders.owns(node))
    }

    /// Keep what the extras carry as long as a copy of the Intent is here.
    pub(in super::super) fn keep_extras(&mut self, intent: &mut Intent) -> Result<(), Refusal> {
        (intent.extras.as_mut()).map_or(Ok(()), |extras| self.keep_bundle(extras))
    }

    pub(in super::super) fn keep_bundle(
        &mut self,
        extras: &mut PrivateExtras,
    ) -> Result<(), Refusal> {
        // The accepted prefix is the rollback log. Repeated handles
        // each own a hold, even when the service has only one watch.
        let held = extras.handles();
        for (i, &handle) in held.iter().enumerate() {
            if let Err(refusal) = self.services.hold(self.app, handle) {
                for &previous in &held[..i] {
                    self.services.release(self.app, previous);
                }
                return Err(refusal);
            }
        }
        let (senders, accounts) = (&self.senders, &self.accounts);
        extras.keep(Kept::new(held, &self.released), |node| {
            senders.owns(Some(node)) || accounts.passes(node)
        });
        Ok(())
    }

    /// Whether these are not all references of the app, its live senders or
    /// null, in the extras. A file is not passed on.
    pub(in super::super) fn strange_extras(&self, intent: &Intent, objects: usize) -> bool {
        let owns = |node| self.senders.owns(Some(node)) || self.accounts.passes(node);
        (intent.extras.as_ref()).map_or(objects != 0, |extras| extras.strange(objects, owns))
    }

    pub(super) fn destination(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<Destination, Refusal> {
        let mut only_here = false;
        let found = self.find_destination(call, request, &mut only_here)?;
        match found {
            Destination::Private(..)
            | Destination::Neighbor(..)
            | Destination::Consent(..)
            | Destination::Unresolved(_) => Ok(found),
            // The Mac cannot take an object of the app.
            _ if only_here => Err(denied()),
            _ => Ok(found),
        }
    }

    fn find_destination(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        only_here: &mut bool,
    ) -> Result<Destination, Refusal> {
        let caller = self.launch_caller(request)?;
        let bind = &self.start.bind;
        let place = request.position();
        let mut intent = match Intent::read_activity(request) {
            // Fields that only another application could consume.
            Err(error) if error.kind() == io::ErrorKind::Unsupported => {
                return Ok(Destination::Unresolved(START_INTENT_NOT_RESOLVED));
            }
            intent => intent.map_err(malformed)?,
        };
        let end = request.position();
        // An own component receives the data like any other extra.
        let (tag, data) = match intent.uri.take_if(|_| intent.component.is_none()) {
            Some((tag, uri)) => (Some(tag), Some(uri)),
            None => (None, None),
        };
        if data.is_some() && !self.window_drawn {
            // Nobody asked for another application before the first frame.
            return Err(unanswered("external Activity before the first frame"));
        }
        #[cfg(feature = "counter-audit")]
        if data.is_some() {
            eprintln!(
                "activity-authority: VIEW flags={:#x} extended={} type={} id={} package={} component={} categories={} user={} objects={}",
                intent.flags,
                intent.extended_flags,
                intent.mime_type.is_some(),
                intent.identifier.is_some(),
                intent.package.is_some(),
                intent.component.is_some(),
                intent.categories.len(),
                intent.content_user_hint,
                call.objects.len()
            );
        }
        // Intent.resolveTypeIfNeeded: its own type, or what the provider of a
        // content URI answered to the caller.
        let resolved = request.nullable_string().map_err(malformed)?;
        let content = |uri: &String| uri.starts_with("content:");
        let provided = intent.component.is_none()
            && intent.mime_type.is_none()
            && data.as_ref().is_some_and(content);
        if resolved != intent.mime_type && !provided {
            return Err(denied());
        }
        // What the extras carry stays with the Intent. `carried` says whether
        // that is something only an app of this session can take.
        let (inside, outside): (Vec<u64>, Vec<u64>) =
            (call.objects.iter()).partition(|at| (place..end).contains(*at));
        let carried = !inside.is_empty();
        if carried && self.strange_extras(&intent, inside.len()) {
            return Err(denied());
        }
        let result_to = request.position();
        // A service, a receiver or the application itself names no Activity.
        // r1 then opens it in a task, and there is nobody to get a result.
        let named = request.nullable_local_binder().map_err(malformed)?;
        // `ActivityStarter` finds no record for one that is already gone and
        // goes on as if none was named. One that is finishing still counts,
        // but both open in a task (`computeLaunchingTaskFlags`).
        if named.is_some_and(|node| !self.issued(node)) {
            return Err(Refusal::Exception(EX_SECURITY, "unknown activity".into()));
        }
        let source = named.filter(|node| self.lives(Token::Node(*node)));
        if source.is_none_or(|node| self.leaves(node)) {
            intent.flags |= NEW_TASK;
        }
        let who = request.nullable_string().map_err(malformed)?;
        let asks = source.is_some()
            && intent.action.as_deref() == Some(REQUEST_PERMISSIONS)
            && who
                .as_ref()
                .is_some_and(|who| who.starts_with(PERMISSIONS_WHO));
        let chooses = matches!(inside[..], [sender] if self.chooser_sender(call, &intent, sender));
        *only_here = carried && !chooses;
        if who.is_some() && !asks {
            return Err(denied());
        }
        let wanted = request.i32().map_err(malformed)?;
        // START_FLAG_ONLY_IF_NEEDED says something only to an Activity that
        // opens itself again.
        let only_if_needed = match request.i32().map_err(malformed)? {
            0 => false,
            1 => true,
            _ => return Err(denied()),
        };
        // profilerInfo.
        if request.i32().map_err(malformed)? != 0 {
            return Err(denied());
        }
        let itself = |class: &str| {
            let top = &self.start.launch;
            only_if_needed && self::class(top) == Some(class)
        };
        if (intent.component.as_ref())
            .is_some_and(|(name, class)| *name == bind.package_name && itself(class))
        {
            return Err(unanswered("start only if needed of the same Activity"));
        }
        // ActivityOptions say how to show the start and where. The only place
        // is the display of the session, and the change is at once.
        let options = request.position();
        match request.i32().map_err(malformed)? {
            0 => {}
            1 => elsewhere(request)?,
            _ => return Err(denied()),
        }
        // A transition between the two screens brings who hears about it. The
        // change here is at once, so r1's own time limit ends what waits.
        let options = options..request.position();
        finish(request)?;
        let around = outside.into_iter().filter(|at| !options.contains(at));
        if !around.eq([caller].into_iter().chain(named.map(|_| result_to))) {
            return Err(denied());
        }
        let wanted = (wanted >= 0 && source.is_some()).then_some(wanted);
        if let (true, Some(who)) = (asks, who) {
            // PackageManager.buildRequestPermissionsIntent. The package is null
            // without a PermissionController in the session.
            return match wanted {
                Some(code) if data.is_none() && intent.component.is_none() && intent.flags == 0 => {
                    let names = (intent.extras.as_ref())
                        .ok_or_else(denied)?
                        .strings(NAMES, (PERMISSION_DEVICE, 0))
                        .map_err(malformed)?;
                    Ok(Destination::Permissions(code, who, names))
                }
                _ => Err(denied()),
            };
        }
        if intent.component.is_none()
            && intent.asks_own_settings(data.as_deref(), &bind.package_name)
        {
            let reason = match intent.action.as_deref() {
                Some(
                    settings_actions::MANAGE_APP_ALL_FILES_ACCESS_PERMISSION
                    | settings_actions::MANAGE_ALL_FILES_ACCESS_PERMISSION,
                ) => Some("all_files"),
                Some(settings_actions::MANAGE_UNKNOWN_APP_SOURCES) => Some("install_packages"),
                Some(settings_actions::REQUEST_IGNORE_BATTERY_OPTIMIZATIONS) => {
                    Some("battery_optimization")
                }
                _ => None,
            };
            eprintln!(
                "activity-authority: settings handoff action={:?}",
                intent.action
            );
            return Ok(Destination::Settings(wanted, reason));
        }
        if let (None, Some(id)) = (&data, self.confirmation_of(&intent)) {
            return Ok(Destination::Confirm(id, wanted));
        }
        if intent.component.is_none()
            && intent.package.is_none()
            && data.as_ref().is_some_and(content)
        {
            intent.uri = tag.zip(data.clone());
            if let Some(uri) = intent.install_apk_uri(resolved.as_deref()) {
                return Ok(Destination::InstallApk(uri.to_owned(), wanted));
            }
        }
        if let Some(class) = self.matching_activity(&intent, resolved.as_deref(), data.as_deref()) {
            if itself(&class) {
                return Err(unanswered("start only if needed of the same Activity"));
            }
            // `ActivityTaskSupervisor.resolveActivity` names what it found.
            intent.component = Some((bind.package_name.clone(), class));
            intent.uri = tag.zip(data);
            return self.own_destination(intent, wanted, call.uid);
        }
        if data.as_ref().is_some_and(content) {
            intent.uri = tag.zip(data);
            intent.mime_type = resolved;
            return Ok(match intent.host_request() {
                Some(asked) => Destination::Host(asked, wanted),
                None => Destination::Unresolved(START_INTENT_NOT_RESOLVED),
            });
        }
        if let Some(url) = data {
            if wanted.is_some() {
                return Ok(Destination::Unresolved(START_INTENT_NOT_RESOLVED));
            }
            // FLAG_ACTIVITY_NEW_TASK is valid on an external VIEW. It
            // never changes the hosted task or grants access to URI data.
            intent.flags &= !NEW_TASK;
            if intent
                == (Intent {
                    action: Some(settings_actions::APP_LOCALE_SETTINGS.into()),
                    content_user_hint: -2,
                    ..Default::default()
                })
            {
                return if url.strip_prefix("package:") == Some(bind.package_name.as_str()) {
                    Ok(Destination::Languages)
                } else {
                    Err(denied())
                };
            }
            if intent
                != (Intent {
                    action: Some(intent_keys::ACTION_VIEW.into()),
                    content_user_hint: -2,
                    ..Default::default()
                })
            {
                return Ok(Destination::Unresolved(START_INTENT_NOT_RESOLVED));
            }
            return Ok(Destination::Web(url));
        }
        if let Some(asked) = intent.host_request() {
            return Ok(Destination::Host(asked, wanted));
        }
        if is_screen(&intent) {
            return Ok(Destination::Accounts(Box::new(intent), wanted));
        }
        if let Some(id) = self.accounts.consent_of(&intent) {
            let tasked = intent.flags & NEW_TASK != 0;
            return Ok(Destination::Consent(id, wanted, tasked));
        }
        if intent.clip.is_some() {
            // Relaying it would drop content without telling the app.
            return Ok(Destination::Unresolved(START_INTENT_NOT_RESOLVED));
        }
        self.own_destination(intent, wanted, call.uid)
    }

    /// The only Activity of this app that takes an implicit `intent`, when no
    /// program of the Mac would be asked first.
    fn matching_activity(
        &self,
        intent: &Intent,
        mime_type: Option<&str>,
        data: Option<&str>,
    ) -> Option<String> {
        let bind = &self.start.bind;
        let scheme = match data {
            Some(uri) => Some(uri.split_once(':')?.0),
            None => None,
        };
        if intent.component.is_some()
            || intent
                .package
                .as_ref()
                .is_some_and(|name| *name != bind.package_name)
            || intent.clip.is_some()
            || matches!(scheme, Some("http" | "https"))
            || (data.is_none() && intent.host_request().is_some())
        {
            return None;
        }
        let wanted = Wanted {
            action: intent.action.as_deref()?,
            categories: &intent.categories,
            mime_type,
            scheme,
        };
        (self.start.packages.as_ref()?)
            .matching_activity(&bind.info, &bind.process_name, &wanted)
            .ok()?
    }

    /// An Activity of this app that `intent` names.
    pub(super) fn own_destination(
        &self,
        mut intent: Intent,
        wanted: Option<i32>,
        uid: u32,
    ) -> Result<Destination, Refusal> {
        let bind = &self.start.bind;
        let extras = intent.extras.take();
        let Some((package, class)) = intent.component.take() else {
            return Ok(Destination::Unresolved(START_INTENT_NOT_RESOLVED));
        };
        if package != bind.package_name {
            intent.component = Some((package, class));
            intent.extras = extras;
            return Ok(Destination::Neighbor(Box::new(intent), wanted));
        }
        let first = &self.start.launch;
        if intent.package.as_ref().is_some_and(|name| *name != package)
            || intent.extended_flags != 0
            || intent.content_user_hint != -2
        {
            return Err(denied());
        }
        // The component is explicit and private to the caller. Action, type
        // and categories are only data for it. `reuse` reads the flags.
        const PLACED: i32 = NEW_TASK
            | SINGLE_TOP
            | CLEAR_TOP
            | NO_ANIMATION
            | RESET_TASK_IF_NEEDED
            | CLEAR_TASK
            | EXCLUDE_FROM_RECENTS
            | REORDER_TO_FRONT
            | NO_USER_ACTION;
        // Read and write grants say nothing to the app that holds the data.
        let grants = match &intent.uri {
            Some((_, uri)) if uri.starts_with(content_types::URI_PREFIX) => 0b11,
            _ => 0,
        };
        if intent.flags & !(PLACED | NEW_DOCUMENT | grants) != 0 {
            return Err(unanswered(format!(
                "private Activity launch flags={:#x}",
                intent.flags
            )));
        }
        let packages = self.start.packages.as_ref().ok_or_else(denied)?;
        let mut info = packages
            .own_activity(&bind.info, &bind.process_name, &class)
            .map_err(|e| unanswered(e.to_string()))?;
        // The session has one task, so singleInstance shares it too.
        if matches!(info.launch_mode, 2 | 3) {
            // ActivityStarter.computeLaunchingTaskFlags, before the first
            // window and with no other instance in the private task.
            intent.flags |= NEW_TASK;
        }
        // ActivityStarter.adjustLaunchFlagsToDocumentMode: these modes and
        // "never" win over the flag.
        if matches!(info.launch_mode, 2 | 3) || info.document_launch_mode == 3 {
            intent.flags &= !NEW_DOCUMENT;
        }
        // Then a document that nobody waits for goes to a task of its own.
        // One with a result stays in the task that asks.
        let document = intent.flags & NEW_DOCUMENT != 0;
        if document && wanted.is_none() {
            intent.flags |= NEW_TASK;
        }
        scope_affinity(&mut info, bind.info.uid);
        intent.component = Some((package, class));
        // What opened the app stays out: its info, Intent and referrer are
        // replaced, and only the session is the same.
        let mut launch = Box::new(LaunchActivity {
            token: first.token,
            intent,
            ident: first.ident.checked_add(1).ok_or_else(denied)?,
            info,
            config: first.config.clone(),
            override_config: first.override_config.clone(),
            device_id: first.device_id,
            referrer: Some(bind.package_name.clone()),
            proc_state: PROCESS_STATE_TOP,
            forward: first.forward,
            assist_token: first.assist_token,
            activity_client_controller: first.activity_client_controller,
            shareable_activity_token: first.shareable_activity_token,
            launched_from_bubble: first.launched_from_bubble,
            task_fragment_token: first.task_fragment_token,
            initial_caller_info_access_token: first.initial_caller_info_access_token,
            window: first.window.clone(),
        });
        // `RootWindowContainer.FindTaskResult`: a document with the component
        // and the data of the one that opened the task is this same task.
        let same = |(root, first): &(String, Intent)| {
            Some(root.as_str()) == self::class(&launch) && first.uri == launch.intent.uri
        };
        let tasked = launch.intent.flags & NEW_TASK != 0;
        if document && tasked && !self.task.root.as_ref().is_some_and(same) {
            // The data may be private, so only its presence is said.
            let (root, first) = (self.task.root.as_ref()).map_or(("none", false), |(root, i)| {
                (root.as_str(), i.uri.is_some())
            });
            return Err(unanswered(format!(
                "a document in a task of its own flags={:#x} class={} data={} root={root} data={first}",
                launch.intent.flags,
                self::class(&launch).unwrap_or("none"),
                launch.intent.uri.is_some(),
            )));
        }
        if !valid_application(uid, bind, &launch) {
            return Err(denied());
        }
        if let Some(extras) = extras {
            // A request can fit through Binder while its expanded launch
            // (including ActivityInfo and configuration) cannot. Check the
            // actual wire size before pausing. Tokens are fixed-width.
            launch.intent.extras = Some(extras);
            let items = Self::launch_items(launch, self.token());
            let fits = transaction::schedule(&items).0.len() <= crate::android::binder::MAX_PARCEL;
            if !fits {
                return Err(unanswered("private Activity launch exceeds Binder limit"));
            }
            let [Item::Launch(checked), _] = items else {
                unreachable!("launch_items starts with the admitted Activity");
            };
            launch = checked;
        }
        Ok(Destination::Private(launch, wanted))
    }
}
