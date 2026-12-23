//! The parts of `PackageInfo` that a request asks for by flag, in
//! `PackageInfoUtils.generateWithComponents` order, for the caller's own
//! package. A component outside the profile refuses the whole answer.
use super::super::manifest::ServiceDeclaration;
use super::super::parcel_info::{ItemInfo, PermissionInfo, SigningInfo};
use super::super::permission_decl;
use super::*;

const GET_ACTIVITIES: i64 = 0x1;
const GET_RECEIVERS: i64 = 0x2;
const GET_SERVICES: i64 = 0x4;
const GET_PROVIDERS: i64 = 0x8;
const GET_SIGNATURES: i64 = 0x40;
const GET_PERMISSIONS: i64 = 0x1000;
const GET_SIGNING_CERTIFICATES: i64 = 0x0800_0000;
const MATCH_DISABLED: i64 = MATCH_DISABLED_COMPONENTS | 0x8000;
/// What `getPackageInfo` takes besides `ANSWERED_FLAGS`.
pub(crate) const PARTS: i64 = GET_ACTIVITIES
    | GET_RECEIVERS
    | GET_SERVICES
    | GET_PROVIDERS
    | GET_SIGNATURES
    | GET_PERMISSIONS
    | GET_SIGNING_CERTIFICATES;
/// `PermissionInfo.FLAG_INSTALLED`.
const PERMISSION_INSTALLED: i32 = 1 << 30;

fn classes(
    manifest: &Manifest,
    tag: &'static str,
    list: &[ServiceDeclaration],
) -> io::Result<Vec<String>> {
    list.iter()
        .map(|declaration| {
            let attributes = &declaration.attributes;
            let name = Element { tag, attributes }.string(NAME)?;
            class_name(&manifest.package, name).ok_or_else(|| invalid("component name"))
        })
        .collect()
}

/// `ArrayUtils.trimToSize`: no match is a null array, not an empty one.
fn some<T>(items: Vec<T>) -> Option<Vec<T>> {
    (!items.is_empty()).then_some(items)
}

/// `requested` is what the package asks for, with the state of the session.
pub(crate) fn complete(
    info: &mut PackageInfo,
    manifest: &Manifest,
    signing: Option<&SigningInfo>,
    requested: &[(String, i32)],
    low_ram: bool,
    flags: i64,
) -> io::Result<()> {
    let app = (info.application_info.clone()).ok_or_else(|| invalid("no application"))?;
    let shared = flags & !PARTS;
    if flags & GET_PERMISSIONS != 0 {
        let mut declared = Vec::new();
        for attributes in &manifest.declared.permissions {
            // Neither a label, a group nor a description is modelled.
            let named = |a: &&Attribute| matches!(a.name.as_str(), "name" | "protectionLevel");
            if attributes.iter().filter(named).count() != attributes.len() {
                return Err(unsupported("a described permission"));
            }
        }
        for definition in permission_decl::definitions(manifest)? {
            declared.push(PermissionInfo {
                item: ItemInfo {
                    name: Some(definition.name),
                    package_name: Some(definition.package),
                    show_user_icon: USER_NULL,
                    ..Default::default()
                },
                protection_level: definition.protection_level,
                flags: PERMISSION_INSTALLED,
            });
        }
        info.permissions = some(declared);
        if !requested.is_empty() {
            let (names, states) = requested.iter().cloned().unzip();
            info.requested_permissions = Some(names);
            info.requested_permissions_flags = Some(states);
        }
    }
    if flags & (GET_SIGNATURES | GET_SIGNING_CERTIFICATES) != 0 {
        let signing = signing.ok_or_else(|| unsupported("an unread signature"))?;
        info.signature = (flags & GET_SIGNATURES != 0).then(|| signing.certificate.clone());
        info.signing = (flags & GET_SIGNING_CERTIFICATES != 0).then(|| signing.clone());
    }
    if flags & GET_ACTIVITIES != 0 {
        let mut found = Vec::new();
        for activity in &manifest.activity_declarations {
            if !manifest.component_enabled(&activity.name, activity.enabled) {
                if flags & MATCH_DISABLED != 0 {
                    return Err(unsupported("a disabled activity"));
                }
                continue;
            }
            found.extend(activity_info(
                manifest,
                &app,
                low_ram,
                &activity.name,
                shared,
            )?);
        }
        info.activities = some(found);
    }
    let declared = &manifest.declared;
    if flags & GET_RECEIVERS != 0 {
        let list = &declared.private_receivers;
        if list.len() != manifest.receivers {
            return Err(unsupported("incomplete receiver inventory"));
        }
        let mut found = Vec::new();
        for class in classes(manifest, "receiver", list)? {
            found.extend(receiver_info(manifest, app.clone(), &class, shared)?);
        }
        info.receivers = some(found);
    }
    if flags & GET_SERVICES != 0 {
        let list = &declared.private_services;
        let mut found = Vec::new();
        for class in classes(manifest, "service", list)? {
            found.extend(service_info(manifest, app.clone(), &class, shared)?);
        }
        info.services = some(found);
    }
    if flags & GET_PROVIDERS != 0 {
        let classes = provider_classes(manifest)?;
        let mut found = Vec::new();
        for class in &classes {
            found.extend(provider_info(manifest, app.clone(), class, shared)?);
        }
        info.providers = some(found);
    }
    Ok(())
}
