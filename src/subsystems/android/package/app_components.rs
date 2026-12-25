//! The parts of `PackageInfo` that a request asks for by flag, in
//! `PackageInfoUtils.generateWithComponents` order, for the caller's own
//! package. A component outside the profile refuses the whole answer.
use super::super::manifest::{
    FeatureGroupDeclaration, GL_ES_VERSION, REQ_FIVE_WAY_NAV, REQ_HARD_KEYBOARD, REQ_KEYBOARD_TYPE,
    REQ_NAVIGATION, REQ_TOUCH_SCREEN, REQUIRED, ServiceDeclaration, VERSION,
};
use super::super::parcel_info::{
    ConfigurationInfo, FeatureGroupInfo, FeatureInfo, ItemInfo, PermissionInfo, SigningInfo,
};
use super::super::permission_decl;
use super::*;

const GET_ACTIVITIES: i64 = 0x1;
const GET_RECEIVERS: i64 = 0x2;
const GET_SERVICES: i64 = 0x4;
const GET_PROVIDERS: i64 = 0x8;
const GET_SIGNATURES: i64 = 0x40;
const GET_PERMISSIONS: i64 = 0x1000;
const GET_CONFIGURATIONS: i64 = 0x4000;
const GET_SIGNING_CERTIFICATES: i64 = 0x0800_0000;
const MATCH_DISABLED: i64 = MATCH_DISABLED_COMPONENTS | 0x8000;
/// What `getPackageInfo` takes besides `ANSWERED_FLAGS`.
pub(crate) const PARTS: i64 = GET_ACTIVITIES
    | GET_RECEIVERS
    | GET_SERVICES
    | GET_PROVIDERS
    | GET_SIGNATURES
    | GET_PERMISSIONS
    | GET_CONFIGURATIONS
    | GET_SIGNING_CERTIFICATES;
/// `ConfigurationInfo.INPUT_FEATURE_HARD_KEYBOARD`.
const INPUT_FEATURE_HARD_KEYBOARD: i32 = 1;
/// `ConfigurationInfo.INPUT_FEATURE_FIVE_WAY_NAV`.
const INPUT_FEATURE_FIVE_WAY_NAV: i32 = 2;
/// `FeatureInfo.FLAG_REQUIRED`.
const FEATURE_FLAG_REQUIRED: i32 = 1;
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

fn check_attrs(tag: &'static str, attributes: &[Attribute], allowed: &[AndroidAttr]) -> io::Result<()> {
    for attribute in attributes {
        let known = allowed.iter().any(|attr| match attribute.resource_id {
            Some(id) => id == attr.id,
            None => {
                attribute.namespace.as_deref() == Some("http://schemas.android.com/apk/res/android")
                    && attribute.name == attr.name
            }
        });
        if !known {
            return Err(unsupported(format!(
                "<{tag}> attribute {}",
                attribute.name
            )));
        }
    }
    Ok(())
}

fn parse_configuration(attributes: &[Attribute]) -> io::Result<ConfigurationInfo> {
    check_attrs(
        "uses-configuration",
        attributes,
        &[
            REQ_TOUCH_SCREEN,
            REQ_KEYBOARD_TYPE,
            REQ_NAVIGATION,
            REQ_HARD_KEYBOARD,
            REQ_FIVE_WAY_NAV,
        ],
    )?;
    let element = Element {
        tag: "uses-configuration",
        attributes,
    };
    let mut input_features = 0;
    if element.bool(false, REQ_HARD_KEYBOARD)? {
        input_features |= INPUT_FEATURE_HARD_KEYBOARD;
    }
    if element.bool(false, REQ_FIVE_WAY_NAV)? {
        input_features |= INPUT_FEATURE_FIVE_WAY_NAV;
    }
    Ok(ConfigurationInfo {
        req_touch_screen: element.int(0, REQ_TOUCH_SCREEN)?,
        req_keyboard_type: element.int(0, REQ_KEYBOARD_TYPE)?,
        req_navigation: element.int(0, REQ_NAVIGATION)?,
        req_input_features: input_features,
        req_gl_es_version: 0,
    })
}

/// Matches Android 15 r1 `ParsingPackageUtils.parseUsesFeature`.
fn parse_feature(
    attributes: &[Attribute],
    force_required: bool,
) -> io::Result<Option<FeatureInfo>> {
    check_attrs(
        "uses-feature",
        attributes,
        &[NAME, GL_ES_VERSION, REQUIRED, VERSION],
    )?;
    let element = Element {
        tag: "uses-feature",
        attributes,
    };
    let required = force_required || element.bool(true, REQUIRED)?;
    let flags = if required { FEATURE_FLAG_REQUIRED } else { 0 };
    if let Some(name) = element.string(NAME)? {
        return Ok(Some(FeatureInfo {
            name: Some(name),
            version: element.int(0, VERSION)?,
            req_gl_es_version: 0,
            flags,
        }));
    }
    let gl_es_version = element.int(0, GL_ES_VERSION)?;
    if gl_es_version != 0 {
        return Ok(Some(FeatureInfo {
            name: None,
            version: 0,
            req_gl_es_version: gl_es_version,
            flags,
        }));
    }
    Ok(None)
}

/// Matches Android 15 r1 `ParsingPackageUtils.parseFeatureGroup`: every
/// `<uses-feature>` inside a `<feature-group>` is implicitly required.
fn parse_feature_group(group: &FeatureGroupDeclaration) -> io::Result<FeatureGroupInfo> {
    if group.other_child {
        return Err(unsupported("<feature-group> child element"));
    }
    let mut features = Vec::new();
    for attrs in &group.features {
        if let Some(feature) = parse_feature(attrs, true)? {
            features.push(feature);
        }
    }
    Ok(FeatureGroupInfo {
        features: some(features),
    })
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
    if flags & GET_CONFIGURATIONS != 0 {
        let declared = &manifest.declared;
        if declared.config_unmodelled {
            return Err(unsupported("configuration or feature child element"));
        }
        let mut configs = Vec::new();
        for attrs in &declared.uses_configurations {
            configs.push(parse_configuration(attrs)?);
        }
        let mut features = Vec::new();
        for attrs in &declared.uses_features {
            if let Some(feature) = parse_feature(attrs, false)? {
                features.push(feature);
            }
        }
        let mut groups = Vec::new();
        for group in &declared.feature_groups {
            groups.push(parse_feature_group(group)?);
        }
        info.config_preferences = some(configs);
        info.req_features = some(features);
        info.feature_groups = some(groups);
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

#[cfg(test)]
mod tests {
    use super::super::super::parcel_info;
    use super::*;

    fn attr(name: &str, id: u32, value: Value) -> Attribute {
        Attribute {
            namespace: Some("http://schemas.android.com/apk/res/android".into()),
            name: name.into(),
            resource_id: Some(id),
            value,
        }
    }

    #[test]
    fn get_configurations_round_trips_and_enforces_feature_group_required() {
        let mut manifest = Manifest {
            package: "org.example.config".into(),
            ..Default::default()
        };
        manifest.declared.uses_configurations.push(vec![
            attr("reqTouchScreen", REQ_TOUCH_SCREEN.id, Value::Int(3)),
            attr("reqHardKeyboard", REQ_HARD_KEYBOARD.id, Value::Bool(true)),
            attr("reqFiveWayNav", REQ_FIVE_WAY_NAV.id, Value::Bool(true)),
        ]);
        manifest.declared.uses_features.push(vec![
            attr("name", NAME.id, Value::Str("android.hardware.camera".into())),
            attr("required", REQUIRED.id, Value::Bool(false)),
            attr("version", VERSION.id, Value::Int(2)),
        ]);
        manifest
            .declared
            .uses_features
            .push(vec![attr("glEsVersion", GL_ES_VERSION.id, Value::Int(0x2_0000))]);
        manifest.declared.feature_groups.push(FeatureGroupDeclaration {
            features: vec![vec![
                attr("name", NAME.id, Value::Str("android.hardware.bluetooth".into())),
                attr("required", REQUIRED.id, Value::Bool(false)),
            ]],
            other_child: false,
        });

        let mut plain = PackageInfo {
            package_name: Some(manifest.package.clone()),
            application_info: Some(ApplicationInfo::default()),
            ..Default::default()
        };
        complete(&mut plain, &manifest, None, &[], false, 0).unwrap();
        assert_eq!(plain.config_preferences, None);
        assert_eq!(plain.req_features, None);
        assert_eq!(plain.feature_groups, None);

        let mut info = plain.clone();
        complete(&mut info, &manifest, None, &[], false, GET_CONFIGURATIONS).unwrap();
        let reply = parcel_info::package_reply(Some(&info));
        let decoded = parcel_info::read_package_reply(&reply).unwrap().unwrap();
        assert_eq!(
            decoded.config_preferences,
            Some(vec![ConfigurationInfo {
                req_touch_screen: 3,
                req_keyboard_type: 0,
                req_navigation: 0,
                req_input_features: INPUT_FEATURE_HARD_KEYBOARD | INPUT_FEATURE_FIVE_WAY_NAV,
                req_gl_es_version: 0,
            }])
        );
        assert_eq!(
            decoded.req_features,
            Some(vec![
                FeatureInfo {
                    name: Some("android.hardware.camera".into()),
                    version: 2,
                    req_gl_es_version: 0,
                    flags: 0,
                },
                FeatureInfo {
                    name: None,
                    version: 0,
                    req_gl_es_version: 0x2_0000,
                    flags: FEATURE_FLAG_REQUIRED,
                },
            ])
        );
        assert_eq!(
            decoded.feature_groups,
            Some(vec![FeatureGroupInfo {
                features: Some(vec![FeatureInfo {
                    name: Some("android.hardware.bluetooth".into()),
                    version: 0,
                    req_gl_es_version: 0,
                    flags: FEATURE_FLAG_REQUIRED,
                }]),
            }])
        );

        let mut bad = manifest;
        bad.declared
            .uses_features
            .push(vec![attr("unknown", 0x0101_9999, Value::Bool(true))]);
        let mut rejected = plain;
        assert_eq!(
            complete(&mut rejected, &bad, None, &[], false, GET_CONFIGURATIONS)
                .unwrap_err()
                .kind(),
            ErrorKind::Unsupported
        );
    }
}
