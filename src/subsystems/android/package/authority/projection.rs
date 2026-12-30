//! Project installed records for the caller. Absence requires the same
//! image evidence whether the query came from Binder or a neighboring app.
use crate::core::constants::android::storage as storage_paths;
use super::*;

/// With the overlays the framework has on every device.
pub(super) fn themed(mut app: parcel_info::ApplicationInfo) -> parcel_info::ApplicationInfo {
    app.overlay_paths = Some(vec![dynamic_colors::OVERLAY.into()]);
    app
}

/// `android` runs as the system, from its place in the image.
fn placed(
    package: &Installed,
    mut app: parcel_info::ApplicationInfo,
) -> parcel_info::ApplicationInfo {
    if package.manifest.package == PLATFORM {
        let path = Some(package.state.code_path.clone());
        app.flags |= app_info::FLAG_SYSTEM;
        app.private_flags |=
            app_info::PRIVATE_FLAG_PRIVILEGED | app_info::PRIVATE_FLAG_SIGNED_WITH_PLATFORM_KEY;
        (app.source_dir, app.public_source_dir) = (path.clone(), path);
        app.process_name = Some("system".into());
        let data = Some(storage_paths::SYSTEM_DATA_DIR.to_owned());
        app.credential_protected_data_dir = data.clone();
        app.data_dir = data;
    }
    themed(app)
}

impl Installed {
    /// Both PackageInfo routes project certificates only after visibility
    /// and admission have selected the package. This read-only projection
    /// is never evidence for identity checks or installation.
    pub(super) fn reported_signing(
        &self,
        flags: i64,
        microg_compat_enabled: bool,
    ) -> Option<std::borrow::Cow<'_, parcel_info::SigningInfo>> {
        if !parcel_info::PackageInfo::requests_signing(flags) {
            return None;
        }
        self.signing.as_ref().map(|signing| {
            super::microg::effective_signing(microg_compat_enabled, &self.manifest.package, signing)
        })
    }

    pub(crate) fn application_info(
        &self,
        flags: i64,
        now: i64,
    ) -> io::Result<parcel_info::ApplicationInfo> {
        app_info::application_info_with_libraries(
            &self.manifest,
            &self.state,
            flags,
            now,
            self.libraries.as_ref(),
        )
        .map(|app| placed(self, app))
    }

    pub(crate) fn package_info(
        &self,
        flags: i64,
        now: i64,
    ) -> io::Result<parcel_info::PackageInfo> {
        let mut info = match self.libraries.as_ref() {
            Some(proof) => app_info::package_info_with_libraries(
                &self.manifest,
                &self.state,
                flags,
                now,
                Some(proof),
            ),
            None => app_info::package_info(&self.manifest, &self.state, flags, now),
        }?;
        info.application_info = info.application_info.map(|app| placed(self, app));
        Ok(info)
    }
}

impl PackageAuthority {
    pub(super) fn direct_activity(
        &self,
        app: &parcel_info::ApplicationInfo,
        bound_process: &str,
        class: &str,
    ) -> io::Result<parcel_info::ActivityInfo> {
        let manifest = &self.bound(app)?.manifest;
        app_info::activity_info(manifest, app, self.low_ram, class, 0)?
            .filter(|info| {
                manifest.component_enabled(class, info.component.enabled)
                    // ApplicationInfo retains the package default, even when
                    // the visual worker is bound to a private process.
                    && info.component.process_name.as_deref() == Some(bound_process)
                    && matches!(info.launch_mode, 0..=3)
                    && info.document_launch_mode == 0
            })
            .ok_or_else(|| io::ErrorKind::PermissionDenied.into())
    }

    /// The package that a bound application belongs to.
    pub(super) fn bound(&self, app: &parcel_info::ApplicationInfo) -> io::Result<&Installed> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let uid = u32::try_from(app.uid).map_err(|_| denied())?;
        let name = app.item.package_name.as_deref().ok_or_else(denied)?;
        self.own(uid, name).map_err(|_| denied())
    }

    pub(super) fn own(&self, uid: u32, name: &str) -> Result<&Installed, Refusal> {
        self.packages
            .iter()
            .find(|p| p.manifest.package == name && p.state.app_id as u32 == uid)
            .ok_or_else(|| unanswered(format!("package {name} for uid {uid}")))
    }

    /// An ordinary package that is not in the image, asked by its one app.
    pub(super) fn absent(&self, uid: u32, name: &str) -> bool {
        let [app] = self.packages.as_slice() else {
            return false;
        };
        self.single_app_image
            && app.state.app_id as u32 == uid
            && name != app.manifest.package
            && self.other(uid, name).is_none()
            && super::manifest::is_package_name(name)
            && !SYSTEM_PACKAGE_NAMES.contains(&name)
            && (self.system)().is_some()
    }

    /// Short questions about a package by name. Only the caller's own has
    /// an answer besides its absence.
    pub(super) fn named(&self, call: &Call<'_>, request: &mut Reader<'_>) -> Result<Vec<u8>, Refusal> {
        let name = (request.nullable_string().map_err(malformed)?)
            .ok_or_else(|| unanswered("a null package name"))?;
        let flags = match call.code {
            GET_PACKAGE_UID => request.i64().map_err(malformed)?,
            _ => 0,
        };
        // These two take no user.
        let user = match call.code {
            GET_TARGET_SDK_VERSION | GET_INSTALLER_PACKAGE_NAME => 0,
            _ => request.i32().map_err(malformed)?,
        };
        finish(request)?;
        if user != 0 || flags & !app_info::ANSWERED_FLAGS != 0 {
            return Err(unanswered(format!("user {user} or flags {flags:#x}")));
        }
        let mut reply = Writer::default();
        reply.i32(0);
        if self.absent(call.uid, &name) {
            let illegal =
                || Refusal::Exception(EX_ILLEGAL_ARGUMENT, format!("Unknown package: {name}"));
            match call.code {
                GET_PACKAGE_UID | GET_TARGET_SDK_VERSION => reply.i32(-1),
                GET_INSTALLER_PACKAGE_NAME | GET_APPLICATION_ENABLED_SETTING => {
                    return Err(illegal());
                }
                CAN_REQUEST_PACKAGE_INSTALLS => {
                    return Err(Refusal::Exception(EX_SECURITY, "another package".into()));
                }
                // Not available, not instant, or a null object.
                _ => reply.i32(0),
            };
            return Ok(reply.bytes);
        }
        let package = self.seen(call.uid, &name)?;
        match call.code {
            CAN_REQUEST_PACKAGE_INSTALLS if package.state.app_id as u32 != call.uid => {
                return Err(Refusal::Exception(EX_SECURITY, "another package".into()));
            }
            GET_PACKAGE_UID => reply.i32(package.state.app_id),
            GET_TARGET_SDK_VERSION => {
                let sdk = app_info::target_sdk(&package.manifest);
                reply.i32(sdk.map_err(|error| unanswered(error.to_string()))?)
            }
            IS_PACKAGE_AVAILABLE => reply.i32(1),
            CAN_REQUEST_PACKAGE_INSTALLS
                if !(self.requested.iter()).any(|(name, _)| name == REQUEST_INSTALL_PACKAGES) =>
            {
                let reason = format!("Need to declare {REQUEST_INSTALL_PACKAGES} to call this api");
                return Err(Refusal::Exception(EX_SECURITY, reason));
            }
            CAN_REQUEST_PACKAGE_INSTALLS => reply.i32(i32::from(self.can_install_packages)),
            // The user opened the APK. No other app installed it.
            GET_INSTALLER_PACKAGE_NAME => match package.install_source.installing_package.as_deref()
            {
                Some(name) => reply.string(name),
                None => reply.i32(-1),
            },
            // Initiating package and its signature, originating, installing
            // and update owner packages, packageSource.
            GET_INSTALL_SOURCE_INFO => {
                let src = &package.install_source;
                let opt = |r: &mut Writer, value: Option<&str>| match value {
                    Some(name) => {
                        r.string(name);
                    }
                    None => {
                        r.i32(-1);
                    }
                };
                reply.i32(1);
                opt(&mut reply, src.initiating_package.as_deref());
                reply.i32(-1); // initiatingPackageSigningInfo
                opt(&mut reply, src.originating_package.as_deref());
                opt(&mut reply, src.installing_package.as_deref());
                opt(&mut reply, src.update_owner_package.as_deref());
                reply.i32(src.package_source)
            }
            // COMPONENT_ENABLED_STATE_DEFAULT, not an instant app, and the
            // user never allowed it to install others.
            _ => reply.i32(0),
        };
        Ok(reply.bytes)
    }

    pub(super) fn info(&self, call: &Call<'_>, request: &mut Reader<'_>) -> Result<Vec<u8>, Refusal> {
        let component = matches!(
            call.code,
            GET_ACTIVITY_INFO | GET_RECEIVER_INFO | GET_SERVICE_INFO | GET_PROVIDER_INFO
        );
        if component && request.i32().map_err(malformed)? != 1 {
            return Err(Refusal::Exception(
                EX_BAD_PARCELABLE,
                "expected ComponentName".into(),
            ));
        }
        let name = request.nullable_string().map_err(malformed)?;
        let class = component
            .then(|| request.string())
            .transpose()
            .map_err(malformed)?;
        let flags = request.i64().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        finish(request)?;
        if user != 0 {
            return Err(unanswered(format!("user {user}")));
        }
        let name = name.ok_or_else(|| unanswered("a null package name"))?;
        let flags = match component {
            true => flags,
            false => own_user_only(call.uid, user, flags, self.store)?,
        };
        // ComputerEngine returns null for an absent ordinary APK and for its
        // components, whatever the flags ask of it. No app is kept
        // half uninstalled here, so MATCH_UNINSTALLED_PACKAGES finds none.
        // Never infer absence from an ownership denial.
        if self.absent(call.uid, &name) {
            return Ok(parcel_info::package_reply(None));
        }
        let package = self.seen(call.uid, &name)?;
        // `getPackageInfoInternalBody`: the first asks for APEX packages too,
        // which no app here is, and the second for what the image brought.
        let factory = flags & others::MATCH_FACTORY_ONLY != 0;
        let flags = if call.code == GET_PACKAGE_INFO {
            flags & !(others::MATCH_APEX | others::MATCH_FACTORY_ONLY)
        } else {
            flags
        };
        if call.code == GET_SERVICE_INFO {
            let name = class
                .as_deref()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| unanswered("empty service name"))?;
            let manifest = &package.manifest;
            let names = &manifest.declared.service_names;
            if flags & !app_info::ANSWERED_FLAGS != 0
                || names.len() != manifest.services
                || manifest.declared.private_services.len() != manifest.services
            {
                return Err(unanswered("service flags or incomplete inventory"));
            }
            if names.iter().any(|candidate| candidate == name) {
                let refused = |error: io::Error| unanswered(error.to_string());
                let now = (self.uptime_millis)().map_err(refused)?;
                let app = package.application_info(flags, now).map_err(refused)?;
                let info = app_info::service_info(manifest, app, name, flags).map_err(refused)?;
                return Ok(parcel_info::service_reply(info.as_ref()));
            }
            // ComputerEngine.getServiceInfo returns null before generating
            // ApplicationInfo. The client raises NameNotFoundException.
            let mut reply = Writer::default();
            reply.i32(0).i32(0);
            return Ok(reply.bytes);
        }
        let refused = |error: io::Error| unanswered(error.to_string());
        let now = (self.uptime_millis)().map_err(refused)?;
        if call.code == GET_PACKAGE_INFO {
            let mut info =
                (package.package_info(flags & !app_info::PARTS, now)).map_err(refused)?;
            if factory
                && (info.application_info.as_ref())
                    .is_none_or(|app| app.flags & app_info::FLAG_SYSTEM == 0)
            {
                return Ok(parcel_info::package_reply(None));
            }
            let effective = package.reported_signing(flags, self.microg_compat_enabled);
            app_info::complete(
                &mut info,
                &package.manifest,
                effective.as_deref(),
                (self.other(call.uid, &name)).map_or(&self.requested, |other| &other.requested),
                self.low_ram,
                flags,
            )
            .map_err(refused)?;
            return Ok(parcel_info::package_reply(Some(&info)));
        }
        let app_flags = if call.code == GET_PROVIDER_INFO {
            flags & !app_info::GET_URI_PERMISSION_PATTERNS
        } else {
            flags
        };
        let info = package.application_info(app_flags, now).map_err(refused)?;
        let Some(class) = class else {
            return Ok(parcel_info::application_reply(Some(&info)));
        };
        let mut reply = Writer::default();
        reply.i32(0);
        if call.code == GET_RECEIVER_INFO {
            if package.manifest.declared.private_receivers.len() != package.manifest.receivers {
                return Err(unanswered("incomplete receiver inventory"));
            }
            let receiver =
                app_info::receiver_info(&package.manifest, info, &class, flags).map_err(refused)?;
            reply.i32(i32::from(receiver.is_some()));
            if let Some(receiver) = receiver {
                receiver.write_to(&mut reply);
            }
        } else if call.code == GET_PROVIDER_INFO {
            let provider =
                app_info::provider_info(&package.manifest, info, &class, flags).map_err(refused)?;
            reply.i32(i32::from(provider.is_some()));
            if let Some(provider) = provider {
                provider.write_to(&mut reply);
            }
        } else {
            let activity =
                app_info::activity_info(&package.manifest, &info, self.low_ram, &class, flags)
                    .map_err(refused)?;
            reply.i32(i32::from(activity.is_some()));
            if let Some(activity) = activity {
                activity.write_to(&mut reply);
            }
        }
        Ok(reply.bytes)
    }
}
