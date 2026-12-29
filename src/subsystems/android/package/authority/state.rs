//! Binder routes validate the request before forwarding it to the owner.
//! A component setting can persist state and schedule an app restart.
use super::*;

impl PackageAuthority {
    /// `setComponentEnabledSetting` and its getter, for the caller's own
    /// package.
    fn component_setting(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        if request.i32().map_err(malformed)? != 1 {
            return Err(Refusal::Exception(EX_NULL_POINTER, "component".into()));
        }
        let name = request.string().map_err(malformed)?;
        let class = request.string().map_err(malformed)?;
        if call.code == GET_COMPONENT_ENABLED_SETTING {
            let user = request.i32().map_err(malformed)?;
            finish(request)?;
            if user != 0 {
                return Err(unanswered(format!("user {user}")));
            }
            let package = self.own(call.uid, &name)?;
            reply.i32(package.manifest.component_state(&class));
            return Ok(());
        }
        let state = request.i32().map_err(malformed)?;
        let flags = request.i32().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        let _caller = request.nullable_string().map_err(malformed)?;
        finish(request)?;
        let illegal = |reason: String| Refusal::Exception(EX_ILLEGAL_ARGUMENT, reason);
        if user != 0 {
            return Err(unanswered(format!("user {user}")));
        }
        if !(0..=4).contains(&state) {
            return Err(illegal(format!("Invalid new component state: {state}")));
        }
        let package = (self.packages.iter_mut())
            .find(|p| p.manifest.package == name && p.state.app_id as u32 == call.uid)
            .ok_or_else(|| {
                let reason = "Attempt to change component state of another application";
                Refusal::Exception(EX_SECURITY, reason.into())
            })?;
        if !package.manifest.declares_component(&class) {
            return Err(illegal(format!(
                "Component class {class} does not exist in {name}"
            )));
        }
        if package.manifest.component_state(&class) == state {
            return Ok(());
        }
        (package.manifest)
            .set_component_state(&class, state, &self.save_components)
            .map_err(|error| unanswered(format!("component state not kept: {error}")))?;
        // r1 answers first. ACTION_PACKAGE_CHANGED then ends every process of
        // the package, unless the app asked to stay.
        self.ends_app |= flags & DONT_KILL_APP == 0;
        Ok(())
    }

    pub(super) fn dispatch(&mut self, call: &Call<'_>) -> Result<Vec<u8>, Refusal> {
        let mut request = Reader::new(call.parcel);
        request
            .interface(DESCRIPTOR)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface token".into()))?;
        // The chooser an app builds carries an IntentSender in its extras. The
        // query reads past it: no reference outlives the call or is replied.
        if !call.objects.is_empty() && call.code != QUERY_INTENT_ACTIVITIES {
            return Err(unanswered("objects in a request"));
        }
        // These routes own their whole reply, including the status word.
        match call.code {
            GET_PACKAGE_INFO | GET_APPLICATION_INFO | GET_ACTIVITY_INFO | GET_RECEIVER_INFO
            | GET_SERVICE_INFO | GET_PROVIDER_INFO => {
                return self.info(call, &mut request);
            }
            code if NAMED.contains(&code) => return self.named(call, &mut request),
            _ => {}
        }
        let mut reply = Writer::default();
        reply.i32(0);
        match call.code {
            RESOLVE_CONTENT_PROVIDER => {
                self.own_provider(call, &mut request, &mut reply)?;
            }
            GET_INSTALLED_PACKAGES | GET_INSTALLED_APPLICATIONS => {
                self.installed_list(call, &mut request, &mut reply)?;
            }
            QUERY_CONTENT_PROVIDERS => {
                self.own_providers(call, &mut request, &mut reply)?;
            }
            RESOLVE_SERVICE | QUERY_INTENT_SERVICES | QUERY_INTENT_RECEIVERS => {
                self.own_services(call, &mut request, &mut reply)?;
            }
            SET_COMPONENT_ENABLED_SETTING | GET_COMPONENT_ENABLED_SETTING => {
                self.component_setting(call, &mut request, &mut reply)?;
            }
            QUERY_INTENT_CONTENT_PROVIDERS => {
                use crate::android::intent::Intent;
                if request.i32().map_err(malformed)? != 1 {
                    return Err(unanswered("missing provider intent"));
                }
                let mut intent = Intent::read(&mut request).map_err(|e| {
                    if e.kind() == io::ErrorKind::Unsupported {
                        unanswered("provider intent shape")
                    } else {
                        malformed(e)
                    }
                })?;
                let resolved = request.nullable_string().map_err(malformed)?;
                let flags = request.i64().map_err(malformed)?;
                let user = request.i32().map_err(malformed)?;
                finish(&mut request)?;
                let action = intent
                    .action
                    .take()
                    .filter(|name| !name.is_empty())
                    .ok_or_else(|| unanswered("missing provider action"))?;
                let plain = Intent {
                    content_user_hint: -2,
                    ..Default::default()
                };
                if user != 0
                    || flags != 0
                    || resolved.is_some()
                    || intent != plain
                    || call.uid < FIRST_APPLICATION_UID
                    || !self
                        .packages
                        .iter()
                        .any(|p| p.state.app_id as u32 == call.uid)
                    || self
                        .packages
                        .iter()
                        .any(|p| p.manifest.declared.provider_filter)
                {
                    return Err(unanswered("provider query outside simple action profile"));
                }
                let product =
                    (self.system)().ok_or_else(|| unanswered("provider filter inventory"))?;
                if product.provider_actions.contains(&action.as_str()) {
                    return Err(unanswered("provider action needs resolution"));
                }
                // A complete inventory excludes a match. No provider acquisition.
                reply.i32(1).i32(0);
            }
            QUERY_INTENT_ACTIVITIES => self.own_activities(call, &mut request, &mut reply)?,
            code if others::IDENTITY.contains(&code) => {
                self.identity(call, &mut request, &mut reply)?;
            }
            GET_PACKAGES_FOR_UID => {
                let uid = request.i32().map_err(malformed)? as u32;
                finish(&mut request)?;
                let other = (self.others.iter())
                    .find(|other| other.installed.state.app_id as u32 == uid)
                    .filter(|_| call.uid >= FIRST_APPLICATION_UID);
                if let Some(other) = other {
                    reply.i32(1).string(&other.installed.manifest.package);
                    return Ok(reply.bytes);
                }
                if uid != call.uid || uid < FIRST_APPLICATION_UID {
                    // Visibility of other UIDs needs the system packages.
                    return Err(unanswered(format!("packages of uid {uid}")));
                }
                let names: Vec<&str> = self
                    .packages
                    .iter()
                    .filter(|p| p.state.app_id as u32 == uid)
                    .map(|p| p.manifest.package.as_str())
                    .collect();
                if names.is_empty() {
                    return Err(unanswered(format!("packages of uid {uid}")));
                }
                reply.i32(names.len() as i32);
                for name in names {
                    reply.string(name);
                }
            }
            GET_SYSTEM_AVAILABLE_FEATURES => {
                finish(&mut request)?;
                let features = self
                    .features
                    .as_ref()
                    .map_err(|_| unanswered("system feature inventory"))?;
                let items: Vec<parcel_info::FeatureInfo> = features
                    .iter()
                    .map(|(name, version)| parcel_info::FeatureInfo {
                        name: Some(name.to_owned()),
                        version,
                        req_gl_es_version: 0,
                        flags: 0,
                    })
                    .collect();
                reply.i32(1).i32(items.len() as i32);
                if !items.is_empty() {
                    reply.string("android.content.pm.FeatureInfo");
                }
                for item in &items {
                    reply.i32(1);
                    item.write_to(&mut reply);
                }
            }
            HAS_SYSTEM_FEATURE => {
                let name = request.string().map_err(malformed)?;
                let version = request.i32().map_err(malformed)?;
                finish(&mut request)?;
                reply.i32(i32::from(
                    self.features
                        .as_ref()
                        .map_err(|_| unanswered("system feature inventory"))?
                        .has(&name, version),
                ));
            }
            GET_PERMISSION_CONTROLLER_PACKAGE_NAME => {
                finish(&mut request)?;
                reply.string(
                    (self.system)()
                        .ok_or_else(|| unanswered("permission controller role"))?
                        .permission_controller,
                );
            }
            GET_SDK_SANDBOX_PACKAGE_NAME => {
                finish(&mut request)?;
                reply.string(
                    (self.system)()
                        .ok_or_else(|| unanswered("SDK sandbox role"))?
                        .sdk_sandbox,
                );
            }
            GET_PROPERTY => self.property(call, &mut request, &mut reply)?,
            QUERY_PROPERTY => self.query_property(call, &mut request, &mut reply)?,
            code => return Err(unanswered(format!("code {code}"))),
        }
        Ok(reply.bytes)
    }
}
