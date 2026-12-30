//! `PackageInfoUtils.generateServiceInfo` for a service of the caller's own
//! package, and the `ActivityInfo` of a receiver. Nothing runs from here.
use crate::core::constants::android::intent as intent_keys;
use super::super::manifest::{ServiceDeclaration, ServiceFilter};
use super::super::parcel_info::{ActivityInfo, ComponentInfo, MetaValue, ServiceInfo};
use super::launcher::{VISIBLE_TO_INSTANT_APPS, check_attributes, label};
use super::*;
use std::cmp::Reverse;

use crate::android::package::manifest::EXPORTED;
const FOREGROUND_SERVICE_TYPE: AndroidAttr = attr("foregroundServiceType", 0x0101_0599);
const STOP_WITH_TASK: AndroidAttr = attr("stopWithTask", 0x0101_036a);
pub(super) const DIRECT_BOOT_AWARE: AndroidAttr = attr("directBootAware", 0x0101_0505);
const SINGLE_USER: AndroidAttr = attr("singleUser", 0x0101_03bf);
/// `ServiceInfo.FLAG_STOP_WITH_TASK`.
const FLAG_STOP_WITH_TASK: i32 = 1;
/// The same bits in `ActivityInfo`, for a receiver, and in `ServiceInfo`.
/// Only user 0 exists, so the first changes where nothing runs.
const COMPONENT_FLAGS: [(AndroidAttr, i32); 2] = [
    (SINGLE_USER, 0x4000_0000),
    (VISIBLE_TO_INSTANT_APPS, 0x0010_0000),
];

fn component_flags(element: &Element<'_>) -> io::Result<i32> {
    let mut flags = 0;
    for (attribute, flag) in COMPONENT_FLAGS {
        if element.bool(false, attribute)? {
            flags |= flag;
        }
    }
    Ok(flags)
}

fn declared<'a>(
    manifest: &Manifest,
    tag: &'static str,
    list: &'a [ServiceDeclaration],
    class: &str,
) -> io::Result<Option<(&'a ServiceDeclaration, Element<'a>)>> {
    let mut found = None;
    for declaration in list {
        let element = Element {
            tag,
            attributes: &declaration.attributes,
        };
        let name = class_name(&manifest.package, element.string(NAME)?)
            .ok_or_else(|| invalid("component name"))?;
        if name == class && found.replace((declaration, element)).is_some() {
            return Err(unsupported("component declared twice"));
        }
    }
    Ok(found)
}

/// `PackageUserStateUtils.isMatch` for user 0, which is unlocked.
pub(super) fn matches(enabled: bool, direct_boot_aware: bool, flags: i64) -> bool {
    let boot = flags & (MATCH_DIRECT_BOOT_UNAWARE | MATCH_DIRECT_BOOT_AWARE);
    (enabled || flags & MATCH_DISABLED_COMPONENTS != 0)
        && (boot != MATCH_DIRECT_BOOT_AWARE || direct_boot_aware)
        && (boot != MATCH_DIRECT_BOOT_UNAWARE || !direct_boot_aware)
}

/// A receiver of the package. `None` when it does not match `flags`.
pub(crate) fn receiver_info(
    manifest: &Manifest,
    app: ApplicationInfo,
    class: &str,
    flags: i64,
) -> io::Result<Option<ActivityInfo>> {
    let list = &manifest.declared.private_receivers;
    let Some((declaration, receiver)) = declared(manifest, "receiver", list, class)? else {
        return Ok(None);
    };
    check_attributes(
        &receiver,
        &[
            NAME,
            ENABLED,
            EXPORTED,
            LABEL,
            ICON,
            ROUND_ICON,
            PERMISSION,
            DIRECT_BOOT_AWARE,
            VISIBLE_TO_INSTANT_APPS,
            SINGLE_USER,
            PROCESS,
        ],
    )?;
    let enabled = receiver.bool(true, ENABLED)?;
    let direct_boot_aware = receiver.bool(false, DIRECT_BOOT_AWARE)?;
    let active = app.enabled && manifest.component_enabled(class, enabled);
    if !matches(active, direct_boot_aware, flags) {
        return Ok(None);
    }
    let (label_res, non_localized_label) = label(&receiver)?;
    Ok(Some(ActivityInfo {
        permission: receiver
            .string(PERMISSION)?
            .or_else(|| app.permission.clone()),
        flags: component_flags(&receiver)?,
        component: ComponentInfo {
            item: ItemInfo {
                name: Some(class.to_owned()),
                package_name: app.item.package_name.clone(),
                icon: receiver.resource(ICON)?,
                label_res,
                non_localized_label,
                show_user_icon: USER_NULL,
                metadata: (flags & GET_META_DATA != 0)
                    .then(|| app_metadata::bundle(&declaration.metadata))
                    .transpose()?
                    .flatten(),
                ..Default::default()
            },
            process_name: component_process(manifest, &app, &receiver)?,
            attribution_tags: Some(Vec::new()),
            enabled,
            exported: receiver.bool(!declaration.filters.is_empty(), EXPORTED)?,
            direct_boot_aware,
            application: app,
            ..Default::default()
        },
        known_embedding_certs: Some(Vec::new()),
        ..Default::default()
    }))
}

/// `None` is the answer of r1 for a component that does not match `flags`.
/// An undeclared class is also `None` once the inventory is complete.
pub(crate) fn service_info(
    manifest: &Manifest,
    app: ApplicationInfo,
    class: &str,
    flags: i64,
) -> io::Result<Option<ServiceInfo>> {
    let services = &manifest.declared.private_services;
    if services.len() != manifest.services {
        return Err(unsupported("incomplete service inventory"));
    }
    let Some((declaration, service)) = declared(manifest, "service", services, class)? else {
        return Ok(None);
    };
    check_attributes(
        &service,
        &[
            NAME,
            ENABLED,
            EXPORTED,
            LABEL,
            ICON,
            ROUND_ICON,
            PERMISSION,
            DIRECT_BOOT_AWARE,
            VISIBLE_TO_INSTANT_APPS,
            SINGLE_USER,
            FOREGROUND_SERVICE_TYPE,
            STOP_WITH_TASK,
            PROCESS,
        ],
    )?;
    let enabled = service.bool(true, ENABLED)?;
    let direct_boot_aware = service.bool(false, DIRECT_BOOT_AWARE)?;
    let active = app.enabled && manifest.component_enabled(class, enabled);
    if !matches(active, direct_boot_aware, flags) {
        return Ok(None);
    }
    let (label_res, non_localized_label) = label(&service)?;
    Ok(Some(ServiceInfo {
        permission: service
            .string(PERMISSION)?
            .or_else(|| app.permission.clone()),
        flags: component_flags(&service)?
            | if service.bool(false, STOP_WITH_TASK)? {
                FLAG_STOP_WITH_TASK
            } else {
                0
            },
        foreground_service_type: service.int(0, FOREGROUND_SERVICE_TYPE)?,
        component: ComponentInfo {
            item: ItemInfo {
                name: Some(class.to_owned()),
                package_name: app.item.package_name.clone(),
                icon: service.resource(ICON)?,
                label_res,
                non_localized_label,
                show_user_icon: USER_NULL,
                metadata: (flags & GET_META_DATA != 0)
                    .then(|| app_metadata::bundle(&declaration.metadata))
                    .transpose()?
                    .flatten(),
                ..Default::default()
            },
            process_name: component_process(manifest, &app, &service)?,
            attribution_tags: Some(Vec::new()),
            enabled,
            // Without the attribute, a filter exports the service.
            exported: service.bool(!declaration.filters.is_empty(), EXPORTED)?,
            direct_boot_aware,
            application: app,
            ..Default::default()
        },
    }))
}

/// Another app as this session knows it, which has none of its installation.
pub(super) fn foreign_with_libraries(
    manifest: &Manifest,
    uid: u32,
    libraries: Option<&AbsentOptionalLibraries>,
) -> io::Result<ApplicationInfo> {
    let state = PackageState {
        code_path: code_path(&manifest.package, &[0; 16], &[0; 16]),
        app_id: uid as i32,
        se_info: "default".into(),
        primary_cpu_abi: None,
        first_install_time: 0,
        last_update_time: 0,
        stopped: false,
        splits: Vec::new(),
    };
    application(&parse_with_libraries(manifest, libraries)?, &state, 0, 0)
}

/// What another app needs to know of a service before it binds it.
pub(crate) struct Offer {
    pub(crate) exported: bool,
    pub(crate) permission: Option<String>,
}

/// `None` for a service that is not there or that the APK disables. The user
/// of the other app may have changed that since: its own session decides.
pub(crate) fn offered_with_libraries(
    manifest: &Manifest,
    class: &str,
    libraries: Option<&AbsentOptionalLibraries>,
) -> io::Result<Option<Offer>> {
    Ok(
        service_info(
            manifest,
            foreign_with_libraries(manifest, 10_000, libraries)?,
            class,
            0,
        )?
        .map(|info| Offer {
            exported: info.component.exported,
            permission: info.permission,
        }),
    )
}

/// The same for an Activity that this manifest declares once and enabled.
pub(crate) fn offered_activity(
    manifest: &Manifest,
    class: &str,
    libraries: Option<&AbsentOptionalLibraries>,
) -> io::Result<Option<Offer>> {
    let listed = (manifest.activity_declarations.iter())
        .filter(|a| a.name == class && manifest.component_enabled(&a.name, a.enabled));
    if listed.count() != 1 {
        return Ok(None);
    }
    let app = foreign_with_libraries(manifest, 10_000, libraries)?;
    let info = crate::android::package::app_info::activity_info(manifest, &app, false, class, 0)?;
    Ok(info.map(|info| Offer {
        exported: info.component.exported,
        permission: info.permission,
    }))
}

/// The components of one kind whose filters accept the Intent, each with the
/// first filter that does, as `ComponentResolver` answers: the highest
/// priority first, then those with the default category, then the order the
/// parser leaves them in: `android:order`, and the manifest for equal ones.
fn accepting<'a>(
    package: &str,
    tag: &'static str,
    declared: &'a [ServiceDeclaration],
    action: Option<&str>,
    categories: &[String],
) -> io::Result<Vec<(String, &'a ServiceFilter)>> {
    let mut found = Vec::new();
    for declaration in declared {
        let Some(filter) = declaration.accepted(action, categories) else {
            continue;
        };
        if filter.unmodelled {
            return Err(unsupported("filter attribute without a model"));
        }
        let element = Element {
            tag,
            attributes: &declaration.attributes,
        };
        let class = class_name(package, element.string(NAME)?)
            .ok_or_else(|| invalid("component name"))?;
        let order = declaration.filters.iter().map(|f| f.order).max();
        found.push((order.unwrap_or(0).max(0), class, filter));
    }
    let default = |filter: &ServiceFilter| {
        (filter.categories.iter()).any(|c| c == intent_keys::CATEGORY_DEFAULT)
    };
    found.sort_by_key(|(order, _, filter)| {
        (Reverse(filter.priority), !default(filter), Reverse(*order))
    });
    Ok((found.into_iter()).map(|(_, class, filter)| (class, filter)).collect())
}

pub(in super::super) fn matching_services<'a>(
    manifest: &'a Manifest,
    action: Option<&str>,
    categories: &[String],
) -> io::Result<Vec<(String, &'a ServiceFilter)>> {
    let declared = &manifest.declared.private_services;
    accepting(&manifest.package, "service", declared, action, categories)
}

pub(in super::super) fn matching_receivers<'a>(
    manifest: &'a Manifest,
    action: &str,
    categories: &[String],
) -> io::Result<Vec<(String, &'a ServiceFilter)>> {
    let declared = &manifest.declared.private_receivers;
    accepting(&manifest.package, "receiver", declared, Some(action), categories)
}

/// The classes of [`matching_services`].
pub(crate) fn accepting_services(
    manifest: &Manifest,
    action: Option<&str>,
    categories: &[String],
) -> io::Result<Vec<String>> {
    let found = matching_services(manifest, action, categories)?;
    Ok(found.into_iter().map(|(class, _)| class).collect())
}

/// The classes of [`matching_receivers`], each with its priority.
pub(crate) fn accepting_receivers(
    manifest: &Manifest,
    action: &str,
    categories: &[String],
) -> io::Result<Vec<(String, i32)>> {
    let found = matching_receivers(manifest, action, categories)?;
    Ok((found.into_iter())
        .map(|(class, filter)| (class, filter.priority))
        .collect())
}

/// The enabled services that answer the action `name` and point to a resource
/// with metadata of that same name, as `RegisteredServicesCache` looks for them.
pub(crate) fn described_services(manifest: &Manifest, name: &str) -> io::Result<Vec<(String, u32)>> {
    let mut found = Vec::new();
    for declaration in &manifest.declared.private_services {
        if !declaration.accepts(Some(name), &[]) {
            continue;
        }
        let element = Element {
            tag: "service",
            attributes: &declaration.attributes,
        };
        let class = class_name(&manifest.package, element.string(NAME)?)
            .ok_or_else(|| invalid("service name"))?;
        if !manifest.component_enabled(&class, element.bool(true, ENABLED)?) {
            continue;
        }
        // The last of a repeated key is the one that counts.
        let resource = app_metadata::bundle(&declaration.metadata)?
            .into_iter()
            .flatten()
            .find_map(|(key, value)| match value {
                MetaValue::Integer(id) if key == name && id != 0 => Some(id as u32),
                _ => None,
            });
        if let Some(resource) = resource {
            found.push((class, resource));
        }
    }
    Ok(found)
}
