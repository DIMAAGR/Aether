//! Package-wide arrays and permission declarations. Keep the direct and
//! embedded PermissionInfo envelopes distinct, sharing only the field body.
use super::{ActivityInfo, ApplicationInfo, ItemInfo, ProviderInfo, ServiceInfo, primitives::Out};
use crate::subsystems::android::binder::wire::Writer;
#[cfg(test)]
use {
    super::primitives::{In, unsupported},
    std::io,
};

/// Android 15 r1 `PackageInfo` with the fields selected by the package authority.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PackageInfo {
    pub(crate) package_name: Option<String>,
    pub(crate) split_names: Option<Vec<String>>,
    pub(crate) version_code: i32,
    pub(crate) version_code_major: i32,
    pub(crate) version_name: Option<String>,
    pub(crate) base_revision_code: i32,
    pub(crate) split_revision_codes: Option<Vec<i32>>,
    pub(crate) shared_user_id: Option<String>,
    pub(crate) shared_user_label: i32,
    pub(crate) application_info: Option<ApplicationInfo>,
    pub(crate) first_install_time: i64,
    pub(crate) last_update_time: i64,
    pub(crate) gids: Option<Vec<i32>>,
    pub(crate) requested_permissions: Option<Vec<String>>,
    pub(crate) requested_permissions_flags: Option<Vec<i32>>,
    pub(crate) install_location: i32,
    pub(crate) is_stub: bool,
    pub(crate) core_app: bool,
    pub(crate) required_for_all_users: bool,
    pub(crate) restricted_account_type: Option<String>,
    pub(crate) required_account_type: Option<String>,
    pub(crate) overlay_target: Option<String>,
    pub(crate) overlay_category: Option<String>,
    pub(crate) overlay_priority: i32,
    pub(crate) overlay_is_static: bool,
    pub(crate) compile_sdk_version: i32,
    pub(crate) compile_sdk_version_codename: Option<String>,
    pub(crate) is_apex: bool,
    pub(crate) is_active_apex: bool,
    pub(crate) archive_time_millis: i64,
    pub(crate) apex_package_name: Option<String>,
    pub(crate) activities: Option<Vec<ActivityInfo>>,
    pub(crate) receivers: Option<Vec<ActivityInfo>>,
    pub(crate) services: Option<Vec<ServiceInfo>>,
    pub(crate) providers: Option<Vec<ProviderInfo>>,
    pub(crate) permissions: Option<Vec<PermissionInfo>>,
    /// The certificate in the deprecated `signatures`.
    pub(crate) signature: Option<Vec<u8>>,
    pub(crate) config_preferences: Option<Vec<ConfigurationInfo>>,
    pub(crate) req_features: Option<Vec<FeatureInfo>>,
    pub(crate) feature_groups: Option<Vec<FeatureGroupInfo>>,
    pub(crate) signing: Option<SigningInfo>,
}

/// Android 15 r1 `ConfigurationInfo`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ConfigurationInfo {
    pub(crate) req_touch_screen: i32,
    pub(crate) req_keyboard_type: i32,
    pub(crate) req_navigation: i32,
    pub(crate) req_input_features: i32,
    pub(crate) req_gl_es_version: i32,
}

impl ConfigurationInfo {
    #[cfg(test)]
    fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        Ok(Self {
            req_touch_screen: r.int()?,
            req_keyboard_type: r.int()?,
            req_navigation: r.int()?,
            req_input_features: r.int()?,
            req_gl_es_version: r.int()?,
        })
    }

    fn write(&self, w: &mut Out<'_>) {
        w.int(self.req_touch_screen);
        w.int(self.req_keyboard_type);
        w.int(self.req_navigation);
        w.int(self.req_input_features);
        w.int(self.req_gl_es_version);
    }
}

/// Android 15 r1 `FeatureInfo`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FeatureInfo {
    pub(crate) name: Option<String>,
    pub(crate) version: i32,
    pub(crate) req_gl_es_version: i32,
    pub(crate) flags: i32,
}

impl FeatureInfo {
    #[cfg(test)]
    fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        Ok(Self {
            name: r.s8()?,
            version: r.int()?,
            req_gl_es_version: r.int()?,
            flags: r.int()?,
        })
    }

    pub(crate) fn write_to(&self, reply: &mut Writer) {
        self.write(&mut Out(reply));
    }

    fn write(&self, w: &mut Out<'_>) {
        w.s8(self.name.as_deref());
        w.int(self.version);
        w.int(self.req_gl_es_version);
        w.int(self.flags);
    }
}

/// Android 15 r1 `FeatureGroupInfo`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FeatureGroupInfo {
    pub(crate) features: Option<Vec<FeatureInfo>>,
}

impl FeatureGroupInfo {
    #[cfg(test)]
    fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        Ok(Self {
            features: r.typed_array(FeatureInfo::read)?,
        })
    }

    fn write(&self, w: &mut Out<'_>) {
        w.typed(self.features.as_deref(), |w, f| f.write(w));
    }
}

/// Android 15 r1 `PermissionInfo` as projected from the declaration.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PermissionInfo {
    pub(crate) item: ItemInfo,
    pub(crate) protection_level: i32,
    pub(crate) flags: i32,
    pub(crate) group: Option<String>,
    pub(crate) background: Option<String>,
    pub(crate) description_res: i32,
}

impl PermissionInfo {
    /// `PackageInfoUtils.generatePermissionInfo`. The certificates that a few
    /// permissions of the platform know are hidden there and left out here.
    pub(crate) fn of(definition: super::super::permission_decl::Definition) -> Self {
        let described = definition.described;
        Self {
            item: ItemInfo {
                name: Some(definition.name),
                package_name: Some(definition.package),
                label_res: described.label_res,
                non_localized_label: described.label,
                ..Default::default()
            },
            protection_level: definition.protection_level,
            flags: described.flags,
            group: described.group,
            background: described.background,
            description_res: described.description_res,
        }
    }

    /// Matches Android 15 r1 `PermissionInfo.writeToParcel` (calling
    /// `PackageItemInfo.writeToParcel` first, then `protectionLevel`, `flags`,
    /// `group`, `backgroundPermission`, `descriptionRes`, `requestRes`,
    /// `nonLocalizedDescription`, and `knownCerts`).
    pub(crate) fn write_to(&self, reply: &mut Writer) {
        let mut w = Out(reply);
        self.write_fields(&mut w);
        w.absent(); // knownCerts: null in a direct reply
    }

    // Both paths carry the same projected fields. Only the trailing
    // certificate set distinguishes null (direct) from empty (declared).
    fn write_fields(&self, w: &mut Out<'_>) {
        self.item.write(w);
        w.int(self.protection_level);
        w.int(self.flags);
        w.s8(self.group.as_deref());
        w.s8(self.background.as_deref());
        w.int(self.description_res);
        w.int(0); // requestRes
        w.int(1); // TextUtils.writeToParcel(null): plain CharSequence
        w.s8(None); // nonLocalizedDescription
    }
}

/// Android 15 r1 `SigningDetails` of one signer with optional rotation history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SigningInfo {
    pub(crate) scheme: i32,
    pub(crate) certificate: Vec<u8>,
    /// From the oldest certificate to the current one, with the capabilities
    /// of each. Empty without rotation.
    pub(crate) past: Vec<(Vec<u8>, i32)>,
}

impl SigningInfo {
    /// The one that the deprecated questions still use, from before rotation.
    pub(crate) fn oldest(&self) -> &[u8] {
        self.past
            .first()
            .map_or(&self.certificate, |(cert, _)| cert)
    }
}

impl PackageInfo {
    #[cfg(test)]
    pub(super) fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        let package_name = r.s8()?;
        let split_names = r.s8_array()?;
        let (version_code, version_code_major) = (r.int()?, r.int()?);
        let version_name = r.s8()?;
        let base_revision_code = r.int()?;
        let split_revision_codes = r.int_array()?;
        let shared_user_id = r.s8()?;
        let shared_user_label = r.int()?;
        let application_info = if r.flag()? {
            Some(ApplicationInfo::read(r)?)
        } else {
            None
        };
        let (first_install_time, last_update_time) = (r.long()?, r.long()?);
        let gids = r.int_array()?;
        // activities, receivers, services, providers, instrumentation, permissions
        for _ in 0..6 {
            r.absent()?;
        }
        let requested_permissions = r.s8_array()?;
        let requested_permissions_flags = r.int_array()?;
        // signatures
        r.absent()?;
        let config_preferences = r.typed_array(ConfigurationInfo::read)?;
        let req_features = r.typed_array(FeatureInfo::read)?;
        let feature_groups = r.typed_array(FeatureGroupInfo::read)?;
        // attributions
        r.absent()?;
        let install_location = r.int()?;
        let (is_stub, core_app, required_for_all_users) = (r.flag()?, r.flag()?, r.flag()?);
        let restricted_account_type = r.s8()?;
        let required_account_type = r.s8()?;
        let overlay_target = r.s8()?;
        let overlay_category = r.s8()?;
        let overlay_priority = r.int()?;
        let overlay_is_static = r.flag()?;
        let compile_sdk_version = r.int()?;
        let compile_sdk_version_codename = r.s8()?;
        if r.flag()? {
            return Err(unsupported()); // signingInfo
        }
        let (is_apex, is_active_apex) = (r.flag()?, r.flag()?);
        let archive_time_millis = r.long()?;
        let apex_package_name = if r.flag()? { r.s8()? } else { None };
        Ok(Self {
            package_name,
            split_names,
            version_code,
            version_code_major,
            version_name,
            base_revision_code,
            split_revision_codes,
            shared_user_id,
            shared_user_label,
            application_info,
            first_install_time,
            last_update_time,
            gids,
            requested_permissions,
            requested_permissions_flags,
            install_location,
            is_stub,
            core_app,
            required_for_all_users,
            restricted_account_type,
            required_account_type,
            overlay_target,
            overlay_category,
            overlay_priority,
            overlay_is_static,
            compile_sdk_version,
            compile_sdk_version_codename,
            config_preferences,
            req_features,
            feature_groups,
            is_apex,
            is_active_apex,
            archive_time_millis,
            apex_package_name,
            ..Self::default()
        })
    }

    /// The components share the application, which the parcel holds once.
    pub(crate) fn write_to(&self, writer: &mut Writer) {
        self.write(&mut Out(writer));
    }

    pub(super) fn write(&self, w: &mut Out<'_>) {
        let mut application = None;
        w.s8(self.package_name.as_deref());
        w.s8_array(self.split_names.as_deref());
        w.int(self.version_code);
        w.int(self.version_code_major);
        w.s8(self.version_name.as_deref());
        w.int(self.base_revision_code);
        w.int_array(self.split_revision_codes.as_deref());
        w.s8(self.shared_user_id.as_deref());
        w.int(self.shared_user_label);
        match &self.application_info {
            Some(info) => {
                w.int(1);
                application = Some(w.0.bytes.len());
                info.write(w);
            }
            None => w.int(0),
        }
        w.long(self.first_install_time);
        w.long(self.last_update_time);
        w.int_array(self.gids.as_deref());
        w.typed(self.activities.as_deref(), |w, info| {
            info.write_squashed(w, &mut application);
        });
        w.typed(self.receivers.as_deref(), |w, info| {
            info.write_squashed(w, &mut application);
        });
        w.typed(self.services.as_deref(), |w, info| {
            info.write_squashed(w, &mut application);
        });
        w.typed(self.providers.as_deref(), |w, info| {
            info.write_squashed(w, &mut application);
        });
        w.absent(); // instrumentation
        w.typed(self.permissions.as_deref(), |w, info| {
            info.write_fields(w);
            w.int(0); // ParsedPermission.getKnownCerts returns an empty set.
        });
        w.s8_array(self.requested_permissions.as_deref());
        w.int_array(self.requested_permissions_flags.as_deref());
        let signature = self.signature.as_ref().map(std::slice::from_ref);
        w.typed(signature, |w, certificate| w.byte_array(certificate));
        w.typed(self.config_preferences.as_deref(), |w, c| c.write(w));
        w.typed(self.req_features.as_deref(), |w, f| f.write(w));
        w.typed(self.feature_groups.as_deref(), |w, g| g.write(w));
        w.absent(); // attributions
        w.int(self.install_location);
        w.flag(self.is_stub);
        w.flag(self.core_app);
        w.flag(self.required_for_all_users);
        w.s8(self.restricted_account_type.as_deref());
        w.s8(self.required_account_type.as_deref());
        w.s8(self.overlay_target.as_deref());
        w.s8(self.overlay_category.as_deref());
        w.int(self.overlay_priority);
        w.flag(self.overlay_is_static);
        w.int(self.compile_sdk_version);
        w.s8(self.compile_sdk_version_codename.as_deref());
        match &self.signing {
            Some(signing) => {
                w.int(1);
                w.int(0); // not SigningDetails.UNKNOWN
                w.int(1);
                w.int(1);
                w.byte_array(&signing.certificate);
                w.int(signing.scheme);
                w.absent(); // public keys, which r1 serializes in Java
                // `Signature` puts no capability in a parcel.
                let past = (!signing.past.is_empty()).then_some(signing.past.as_slice());
                w.typed(past, |w, (cert, _)| w.byte_array(cert));
            }
            None => w.int(0),
        }
        w.flag(self.is_apex);
        w.flag(self.is_active_apex);
        w.long(self.archive_time_millis);
        match &self.apex_package_name {
            Some(name) => {
                w.int(1);
                w.s8(Some(name));
            }
            None => w.int(0),
        }
    }
}
