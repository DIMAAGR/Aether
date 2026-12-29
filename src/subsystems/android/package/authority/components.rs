//! Component lookups share the authority's live view of visibility and
//! enabled state. Keep process and intent filters at the call site.
use super::*;

impl PackageAuthority {
    /// Classify search metadata of the admitted caller's own component.
    /// The activity authority must verify the live process and its CE grant
    /// before projecting a Binder response. No Search service is offered yet.
    #[allow(
        dead_code,
        reason = "model of G10.3b; Search is not offered before a measured consumer"
    )]
    pub(crate) fn own_searchability(
        &self,
        uid: u32,
        package: &str,
        class: &str,
    ) -> io::Result<SearchLookup> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        if !(FIRST_APPLICATION_UID..20_000).contains(&uid) {
            return Err(denied());
        }
        let installed = self.own(uid, package).map_err(|_| denied())?;
        Ok(installed
            .manifest
            .declared
            .search
            .as_ref()
            .map_or(SearchLookup::Unknown, |search| {
                search.lookup(&installed.manifest, class)
            }))
    }

    // ActivityManager.checkComponentPermission r1 checks ownership before
    // exported. This is an explicit same-process visit, never a public lookup.
    pub(crate) fn own_activity(
        &self,
        app: &parcel_info::ApplicationInfo,
        bound_process: &str,
        class: &str,
    ) -> io::Result<parcel_info::ActivityInfo> {
        self.direct_activity(app, bound_process, class)
    }

    /// r1 `ActivityRecord.occludesParent`, negated.
    pub(crate) fn see_through(
        &self,
        app: &parcel_info::ApplicationInfo,
        activity: &parcel_info::ActivityInfo,
    ) -> bool {
        let theme = if activity.theme != 0 { activity.theme } else { app.theme };
        let name = app.item.package_name.as_deref();
        u32::try_from(app.uid)
            .ok()
            .and_then(|uid| self.own(uid, name?).ok())
            .is_some_and(|package| package.manifest.declared.is_see_through(theme as u32))
    }

    /// The one activity of the caller's own package whose filters accept an
    /// implicit Intent. r1 asks the person when there are more, which nothing
    /// here does, and an app of API 34 reaches only exported ones.
    pub(crate) fn matching_activity(
        &self,
        app: &parcel_info::ApplicationInfo,
        bound_process: &str,
        wanted: &Wanted<'_>,
    ) -> io::Result<Option<String>> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let uid = u32::try_from(app.uid).map_err(|_| denied())?;
        let name = app.item.package_name.as_deref().ok_or_else(denied)?;
        let manifest = &self.own(uid, name).map_err(|_| denied())?.manifest;
        let mut found = None;
        for filter in &manifest.declared.activity_filters {
            if !filter.accepts(wanted) {
                continue;
            }
            let Some(declaration) = manifest.activity_declarations.get(filter.activity) else {
                continue;
            };
            if !manifest.component_enabled(&declaration.name, declaration.enabled) {
                continue;
            }
            if filter.narrowed || declaration.is_alias {
                return Ok(None);
            }
            let info = self.direct_activity(app, bound_process, &declaration.name)?;
            if !info.component.exported && app.target_sdk_version >= 34 {
                continue;
            }
            if found
                .as_ref()
                .is_some_and(|other| *other != declaration.name)
            {
                return Ok(None);
            }
            found = Some(declaration.name.clone());
        }
        Ok(found)
    }

    /// The service of the caller's own package an Intent names, or the
    /// first whose filter accepts it.
    pub(crate) fn own_service(
        &self,
        app: &parcel_info::ApplicationInfo,
        intent: &crate::android::intent::Intent,
    ) -> io::Result<Option<parcel_info::ServiceInfo>> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let uid = u32::try_from(app.uid).map_err(|_| denied())?;
        let name = app.item.package_name.as_deref().ok_or_else(denied)?;
        let manifest = &self.own(uid, name).map_err(|_| denied())?.manifest;
        if let Some((_, class)) = &intent.component {
            return app_info::service_info(manifest, app.clone(), class, 0);
        }
        if intent.uri.is_some() || intent.mime_type.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "service Intent with data and no component",
            ));
        }
        let action = intent.action.as_deref();
        for class in app_info::accepting_services(manifest, action, &intent.categories)? {
            if let Some(info) = app_info::service_info(manifest, app.clone(), &class, 0)? {
                return Ok(Some(info));
            }
        }
        Ok(None)
    }

    /// The provider of an authority in the caller's own package, whatever
    /// process declares it.
    pub(crate) fn declared_provider(
        &self,
        app: &parcel_info::ApplicationInfo,
        authority: &str,
    ) -> io::Result<Option<parcel_info::ProviderInfo>> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let uid = u32::try_from(app.uid).map_err(|_| denied())?;
        let name = app.item.package_name.as_deref().ok_or_else(denied)?;
        let manifest = &self.own(uid, name).map_err(|_| denied())?.manifest;
        match app_info::provider_class(manifest, authority)? {
            Some(class) => app_info::provider_info(manifest, app.clone(), &class, 0),
            None => Ok(None),
        }
    }

    /// The providers one process of the caller's own package publishes.
    pub(crate) fn providers_in(
        &self,
        app: &parcel_info::ApplicationInfo,
        process: &str,
    ) -> io::Result<Vec<parcel_info::ProviderInfo>> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let uid = u32::try_from(app.uid).map_err(|_| denied())?;
        let name = app.item.package_name.as_deref().ok_or_else(denied)?;
        let manifest = &self.own(uid, name).map_err(|_| denied())?.manifest;
        app_info::process_providers(manifest, app, Some(process))
    }

    /// Whether `process` is explicitly declared in the verified manifest of
    /// the calling app (`uid`, `package`), per ADR 110.
    pub(crate) fn declares_process(&self, uid: u32, package: &str, process: &str) -> bool {
        let Ok(installed) = self.own(uid, package) else {
            return false;
        };
        app_info::declared_processes(&installed.manifest)
            .is_ok_and(|list| list.iter().any(|declared| declared == process))
    }

    /// The enabled receivers of the caller's own package for a broadcast it
    /// sends: the one it names, or all whose filter accepts it.
    pub(crate) fn own_receivers(
        &self,
        app: &parcel_info::ApplicationInfo,
        intent: &crate::android::intent::Intent,
    ) -> io::Result<Vec<(i32, parcel_info::ActivityInfo)>> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let uid = u32::try_from(app.uid).map_err(|_| denied())?;
        let name = app.item.package_name.as_deref().ok_or_else(denied)?;
        let manifest = &self.own(uid, name).map_err(|_| denied())?.manifest;
        let classes = match (&intent.component, &intent.action) {
            (Some((_, class)), _) => vec![(class.clone(), 0)],
            // A filter with data is never compared, so none is claimed.
            (None, Some(action)) if intent.uri.is_none() && intent.mime_type.is_none() => {
                app_info::accepting_receivers(manifest, action, &intent.categories)?
            }
            _ => Vec::new(),
        };
        let mut found = Vec::new();
        for (class, priority) in classes {
            let info = app_info::receiver_info(manifest, app.clone(), &class, 0)?;
            found.extend(info.map(|info| (priority, info)));
        }
        Ok(found)
    }

    /// `resolveService`, `queryIntentServices` and `queryIntentReceivers` over
    /// the caller's own package, or the other one the Intent names.
    pub(super) fn own_services(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        use crate::android::intent::Intent;
        let refused = |error: io::Error| unanswered(error.to_string());
        if request.i32().map_err(malformed)? != 1 {
            return Err(unanswered("missing service intent"));
        }
        let mut intent = Intent::read(request).map_err(|error| match error.kind() {
            io::ErrorKind::Unsupported => unanswered("service intent shape"),
            _ => malformed(error),
        })?;
        let resolved = request.nullable_string().map_err(malformed)?;
        let flags = request.i64().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        finish(request)?;
        // MATCH_DEFAULT_ONLY compares filters, and a named component has none
        // to compare. Without a name, it is one more category that the filter
        // must have.
        const DEFAULT_ONLY: i64 = 0x1_0000;
        const DEFAULT: &str = "android.intent.category.DEFAULT";
        if flags & DEFAULT_ONLY != 0 && !intent.categories.iter().any(|c| c == DEFAULT) {
            intent.categories.push(DEFAULT.into());
        }
        let flags = match intent.component {
            Some(_) => flags & !(DEFAULT_ONLY | GET_RESOLVED_FILTER),
            None => flags & !DEFAULT_ONLY,
        };
        let whole = flags & GET_RESOLVED_FILTER != 0;
        let matched = |filter| parcel_info::Matched::new(filter, whole);
        let flags = flags & !GET_RESOLVED_FILTER;
        if user != 0 || resolved.is_some() || flags & !app_info::ANSWERED_FLAGS != 0 {
            return Err(unanswered("service query shape"));
        }
        let own = (self.packages.iter())
            .find(|p| p.state.app_id as u32 == call.uid)
            .ok_or_else(|| unanswered("no package of the caller"))?;
        // An Intent that names no app is compared with the caller's own.
        let package = (intent.component.as_ref().map(|(name, _)| name))
            .or(intent.package.as_ref())
            .and_then(|name| self.other(call.uid, name))
            .map_or(own, |other| &other.installed);
        let manifest = &package.manifest;
        let own = |name: &String| *name == manifest.package;
        let explicit = intent.component.as_ref();
        let visible =
            explicit.is_none_or(|(name, _)| own(name)) && intent.package.as_ref().is_none_or(own);
        if call.code == QUERY_INTENT_RECEIVERS {
            let classes = match (explicit, &intent.action) {
                (_, _) if !visible => Vec::new(),
                (Some((_, class)), _) => vec![(class.clone(), None)],
                (None, Some(action)) => {
                    app_info::matching_receivers(manifest, action, &intent.categories)
                        .map_err(refused)?
                        .into_iter()
                        .map(|(class, filter)| (class, Some(filter)))
                        .collect()
                }
                (None, None) => Vec::new(),
            };
            let mut found = Vec::new();
            if !classes.is_empty() {
                let now = (self.uptime_millis)().map_err(refused)?;
                let app = package.application_info(flags, now).map_err(refused)?;
                for (class, filter) in classes {
                    let info = app_info::receiver_info(manifest, app.clone(), &class, flags)
                        .map_err(refused)?;
                    found.extend(info.map(|info| (info, matched(filter))));
                }
            }
            reply.i32(1).i32(found.len() as i32);
            if !found.is_empty() {
                reply.string("android.content.pm.ResolveInfo");
            }
            for (receiver, matched) in &found {
                reply.i32(1);
                receiver.resolve_info(matched, reply);
            }
            return Ok(());
        }
        let mut found = Vec::new();
        if visible {
            let classes = match explicit {
                Some((_, class)) => vec![(class.clone(), None)],
                None => app_info::matching_services(
                    manifest,
                    intent.action.as_deref(),
                    &intent.categories,
                )
                .map_err(refused)?
                .into_iter()
                .map(|(class, filter)| (class, Some(filter)))
                .collect(),
            };
            let now = (self.uptime_millis)().map_err(refused)?;
            let app = package.application_info(flags, now).map_err(refused)?;
            for (class, filter) in classes {
                let info = app_info::service_info(manifest, app.clone(), &class, flags)
                    .map_err(refused)?;
                found.extend(info.map(|info| (info, matched(filter))));
            }
        }
        if call.code == RESOLVE_SERVICE {
            // The first of equal ones, as chooseBestActivity never runs here.
            reply.i32(i32::from(!found.is_empty()));
            if let Some((service, matched)) = found.first() {
                service.resolve_info(matched, reply);
            }
            return Ok(());
        }
        // ParceledListSlice<ResolveInfo>.
        reply.i32(1).i32(found.len() as i32);
        if !found.is_empty() {
            reply.string("android.content.pm.ResolveInfo");
        }
        for (service, matched) in &found {
            reply.i32(1);
            service.resolve_info(matched, reply);
        }
        Ok(())
    }

    /// `resolveContentProvider`, for the providers of the caller's package
    /// and of the apps it sees. Any other authority is answered as one that
    /// the caller does not see. A provider of the platform is
    /// there, and is never answered as absent.
    pub(super) fn own_provider(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        let authority = request.string().map_err(malformed)?;
        let flags = request.i64().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        finish(request)?;
        let refused = |error: io::Error| unanswered(error.to_string());
        let package = (self.packages.iter())
            .find(|package| package.state.app_id as u32 == call.uid)
            .filter(|_| user == 0)
            .ok_or_else(|| unanswered(format!("provider query of uid {}", call.uid)))?;
        let mut found = None;
        for package in [package]
            .into_iter()
            .chain(self.others.iter().map(|o| &o.installed))
        {
            let class = app_info::provider_class(&package.manifest, &authority).map_err(refused)?;
            found = class.map(|class| (package, class));
            if found.is_some() {
                break;
            }
        }
        let Some((package, class)) = found else {
            let platform = !authority.contains('.')
                || ["android.", "com.android."]
                    .iter()
                    .any(|p| authority.starts_with(p));
            // MediaStore works without a provider package behind it. Whoever
            // looks for that package, as FileUtils does before it reads a
            // media file, goes on without one but not after an exception.
            if platform && authority != "media" {
                return Err(unanswered(format!("authority {authority}")));
            }
            use std::io::Write as _;
            let _ = writeln!(
                std::io::stderr(),
                "level=DEBUG event=package.provider_absent"
            );
            reply.i32(0);
            return Ok(());
        };
        let now = (self.uptime_millis)().map_err(refused)?;
        let app = (package.application_info(flags & !app_info::GET_URI_PERMISSION_PATTERNS, now))
            .map_err(refused)?;
        let provider =
            app_info::provider_info(&package.manifest, app, &class, flags).map_err(refused)?;
        reply.i32(i32::from(provider.is_some()));
        if let Some(provider) = provider {
            provider.write_to(reply);
        }
        Ok(())
    }

    /// `ComputerEngine.queryContentProviders`, over the caller's own package:
    /// no other one is visible in this regime.
    pub(super) fn own_providers(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        let process = request.nullable_string().map_err(malformed)?;
        let uid = request.i32().map_err(malformed)?;
        let flags = request.i64().map_err(malformed)?;
        let metadata = request.nullable_string().map_err(malformed)?;
        finish(request)?;
        if metadata.is_some() {
            return Err(unanswered("providers by metadata"));
        }
        let refused = |error: io::Error| unanswered(error.to_string());
        let package = (self.packages.iter())
            .find(|package| package.state.app_id as u32 == call.uid)
            .ok_or_else(|| unanswered(format!("provider query of uid {}", call.uid)))?;
        let now = (self.uptime_millis)().map_err(refused)?;
        let app = (package.application_info(flags & !app_info::GET_URI_PERMISSION_PATTERNS, now))
            .map_err(refused)?;
        let mut found = Vec::new();
        for class in app_info::provider_classes(&package.manifest).map_err(refused)? {
            let info = app_info::provider_info(&package.manifest, app.clone(), &class, flags);
            found.extend(info.map_err(refused)?);
        }
        if let Some(process) = process {
            found.retain(|info| {
                info.component.process_name.as_ref() == Some(&process) && uid as u32 == call.uid
            });
        }
        found.sort_by_key(|info| std::cmp::Reverse(info.init_order));
        // ParceledListSlice<ProviderInfo>.
        reply.i32(1).i32(found.len() as i32);
        if !found.is_empty() {
            reply.string("android.content.pm.ProviderInfo");
        }
        for info in &found {
            reply.i32(1);
            info.write_to(reply);
        }
        Ok(())
    }

    /// The activities of the session that match an intent: the two queries of
    /// `getLaunchIntentForPackage`, and none when no filter of an installed
    /// package has the action or the named package is not installed. Any other
    /// needs a filter match. It finds none, as it did before this call was
    /// answered, and the log says so: r1 has no error an app would expect here.
    pub(super) fn own_activities(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        use super::{ACTION_MAIN, CATEGORY_INFO, CATEGORY_LAUNCHER};
        use crate::android::intent::Intent;
        let refused = |error: io::Error| unanswered(error.to_string());
        if request.i32().map_err(malformed)? != 1 {
            return Err(unanswered("missing activity intent"));
        }
        let mut intent = Intent::read_activity(request).map_err(|error| match error.kind() {
            io::ErrorKind::Unsupported => unanswered("activity intent shape"),
            _ => malformed(error),
        })?;
        let resolved = request.nullable_string().map_err(malformed)?;
        let flags = request.i64().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        finish(request)?;
        if user != 0 {
            return Err(unanswered("activities of another user"));
        }
        let name = intent.package.take();
        let mut searched = self
            .everyone()
            .filter(|p| name.as_ref().is_none_or(|n| *n == p.manifest.package));
        const DESCRIBE_FLAGS: i64 = 0x1_00c0; // metadata, filter, default only
        if flags & !DESCRIBE_FLAGS == 0
            && intent.component.is_none()
            && intent.action.is_some()
            && !searched.any(|p| {
                let actions = &p.manifest.declared.activity_actions;
                actions.contains(&intent.action) || actions.contains(&None)
            })
        {
            reply.i32(1).i32(0);
            return Ok(());
        }
        let mut unmatched = || {
            use std::io::Write as _;
            let _ = writeln!(
                std::io::stderr(),
                "level=DEBUG event=package.activity_unmatched"
            );
            reply.i32(1).i32(0);
            Ok(())
        };
        let categories = std::mem::take(&mut intent.categories);
        let launcher = match categories.as_slice() {
            [category] if category == CATEGORY_LAUNCHER => true,
            [category] if category == CATEGORY_INFO => false,
            _ => return unmatched(),
        };
        let plain = Intent {
            action: Some(ACTION_MAIN.into()),
            content_user_hint: intent.content_user_hint,
            ..Default::default()
        };
        let Some(name) = name else {
            return unmatched();
        };
        if flags != 0 || resolved.is_some() || intent != plain {
            return unmatched();
        }
        // The caller sees the other ones that were admitted here.
        let package = match self.others.iter().find(|o| o.installed.manifest.package == name) {
            Some(other) => &other.installed,
            None => self.own(call.uid, &name)?,
        };
        let declared = &package.manifest.declared;
        if !launcher {
            if declared.info_category {
                return unmatched();
            }
            reply.i32(1).i32(0);
            return Ok(());
        }
        let class = match (declared.launchers, &package.manifest.launcher_activity) {
            (0, _) => {
                reply.i32(1).i32(0);
                return Ok(());
            }
            (1, Some(class)) if !declared.launcher_filter_described => class,
            _ => return unmatched(),
        };
        let now = (self.uptime_millis)().map_err(refused)?;
        let info = package.application_info(0, now).map_err(refused)?;
        let activity = app_info::activity_info(&package.manifest, &info, self.low_ram, class, 0)
            .map_err(refused)?
            .ok_or_else(|| unanswered("launcher activity"))?;
        // A ParceledListSlice of one ResolveInfo.
        reply
            .i32(1)
            .i32(1)
            .string("android.content.pm.ResolveInfo")
            .i32(1);
        // IntentFilter.MATCH_CATEGORY_EMPTY + MATCH_ADJUSTMENT_NORMAL.
        let matched = parcel_info::Matched {
            code: 0x0010_8000,
            ..Default::default()
        };
        activity.resolve_info(&matched, reply);
        Ok(())
    }
}
