//! `PackageInfoUtils.generateServiceInfo` for a service of the caller's own
//! package, and the `ActivityInfo` of a receiver. Nothing runs from here.
use super::super::manifest::ServiceDeclaration;
use super::super::parcel_info::{ActivityInfo, ComponentInfo, MetaValue, ServiceInfo};
use super::launcher::{VISIBLE_TO_INSTANT_APPS, check_attributes, label};
use super::*;

use crate::android::package::manifest::EXPORTED;
const FOREGROUND_SERVICE_TYPE: AndroidAttr = attr("foregroundServiceType", 0x0101_0599);
const STOP_WITH_TASK: AndroidAttr = attr("stopWithTask", 0x0101_036a);
pub(super) const DIRECT_BOOT_AWARE: AndroidAttr = attr("directBootAware", 0x0101_0505);
const FLAG_STOP_WITH_TASK: i32 = 1;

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
    let receiver_flags = if receiver.bool(false, VISIBLE_TO_INSTANT_APPS)? {
        0x0010_0000 // ActivityInfo.FLAG_VISIBLE_TO_INSTANT_APP
    } else {
        0
    };
    Ok(Some(ActivityInfo {
        permission: receiver
            .string(PERMISSION)?
            .or_else(|| app.permission.clone()),
        flags: receiver_flags,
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
            FOREGROUND_SERVICE_TYPE,
            STOP_WITH_TASK,
            PROCESS,
        ],
    )?;
    let _visible_to_instant_apps = service.bool(false, VISIBLE_TO_INSTANT_APPS)?;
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
        flags: if service.bool(false, STOP_WITH_TASK)? {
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

/// The classes whose filters accept the Intent, in manifest order.
pub(crate) fn accepting_services(
    manifest: &Manifest,
    action: Option<&str>,
    categories: &[String],
) -> io::Result<Vec<String>> {
    (manifest.declared.private_services.iter())
        .filter(|declaration| declaration.accepts(action, categories))
        .map(|declaration| {
            if declaration.filters.iter().any(|filter| filter.described) {
                return Err(unsupported("service filter with its own attributes"));
            }
            let element = Element {
                tag: "service",
                attributes: &declaration.attributes,
            };
            class_name(&manifest.package, element.string(NAME)?)
                .ok_or_else(|| invalid("service name"))
        })
        .collect()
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

/// The receivers whose filters accept a broadcast, in manifest order.
pub(crate) fn accepting_receivers(
    manifest: &Manifest,
    action: &str,
    categories: &[String],
) -> io::Result<Vec<String>> {
    (manifest.declared.private_receivers.iter())
        .filter(|declaration| declaration.accepts(Some(action), categories))
        .map(|declaration| {
            let element = Element {
                tag: "receiver",
                attributes: &declaration.attributes,
            };
            class_name(&manifest.package, element.string(NAME)?)
                .ok_or_else(|| invalid("receiver name"))
        })
        .collect()
}
