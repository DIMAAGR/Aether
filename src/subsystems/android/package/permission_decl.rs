//! Permission declarations and requests of a parsed package (AET-169 G7),
//! with the Android 15 r1 parser rules: `ParsedPermissionUtils.
//! parsePermission` for `<permission>`, `ParsingPackageUtils.
//! parseUsesPermission` for `<uses-permission>`, then
//! `convertCompatPermissions` and `convertSplitPermissions`.
#![cfg_attr(
    not(any(test, feature = "keystore")),
    expect(
        dead_code,
        reason = "composed by the QuickCore regime (AET-169 G12); remove when it lands"
    )
)]
use crate::core::constants::android::permission as permission_names;
use super::{
    DEVICE_SDK, Manifest,
    axml::{Attribute, Value},
    manifest::{AndroidAttr, find, unknown_feature_flag},
    system_config::{SplitPermission, SystemFeatures},
};
use std::io::{self, ErrorKind};

const NAME: AndroidAttr = AndroidAttr {
    name: "name",
    id: 0x0101_0003,
};
const PROTECTION_LEVEL: AndroidAttr = AndroidAttr {
    name: "protectionLevel",
    id: 0x0101_0009,
};
const MIN_SDK: AndroidAttr = AndroidAttr {
    name: "minSdkVersion",
    id: 0x0101_020c,
};
const MAX_SDK: AndroidAttr = AndroidAttr {
    name: "maxSdkVersion",
    id: 0x0101_0271,
};
const REQUIRED_FEATURE: AndroidAttr = AndroidAttr {
    name: "requiredFeature",
    id: 0x0101_0554,
};
const REQUIRED_NOT_FEATURE: AndroidAttr = AndroidAttr {
    name: "requiredNotFeature",
    id: 0x0101_0555,
};
const USES_PERMISSION_FLAGS: AndroidAttr = AndroidAttr {
    name: "usesPermissionFlags",
    id: 0x0101_0644,
};

const LABEL: AndroidAttr = AndroidAttr {
    name: "label",
    id: 0x0101_0001,
};
const DESCRIPTION: AndroidAttr = AndroidAttr {
    name: "description",
    id: 0x0101_0020,
};
const GROUP: AndroidAttr = AndroidAttr {
    name: "permissionGroup",
    id: 0x0101_000a,
};
const FLAGS: AndroidAttr = AndroidAttr {
    name: "permissionFlags",
    id: 0x0101_03c7,
};
/// Not public: only the package of the platform uses it.
const BACKGROUND: AndroidAttr = AndroidAttr {
    name: "backgroundPermission",
    id: 0x0112_0019,
};
/// What a permission may have besides its name and level. The rest of the
/// styleable, all pictures and `request`, nobody here has declared.
const MODELLED: [&str; 10] = [
    "name",
    "protectionLevel",
    "maxSdkVersion",
    "featureFlag",
    "label",
    "description",
    "permissionGroup",
    "permissionFlags",
    "backgroundPermission",
    "knownCerts",
];
const RESTRICTED: i32 = 0b1100; // hard and soft

// PermissionInfo
pub(crate) const PROTECTION_MASK_BASE: i32 = 0xf;
pub(crate) const PROTECTION_NORMAL: i32 = 0;
pub(crate) const PROTECTION_DANGEROUS: i32 = 1;
pub(crate) const PROTECTION_SIGNATURE: i32 = 2;
const PROTECTION_SIGNATURE_OR_SYSTEM: i32 = 3;
pub(crate) const PROTECTION_INTERNAL: i32 = 4;
pub(crate) const PROTECTION_FLAG_PRIVILEGED: i32 = 0x10;
const PROTECTION_FLAG_APPOP: i32 = 0x40;
const PROTECTION_FLAG_INSTANT: i32 = 0x1000;
pub(crate) const PROTECTION_FLAG_RUNTIME_ONLY: i32 = 0x2000;
const PROTECTION_FLAG_VENDOR_PRIVILEGED: i32 = 0x8000;

fn unsupported(what: impl Into<String>) -> io::Error {
    io::Error::new(ErrorKind::Unsupported, what.into())
}
fn invalid(what: impl Into<String>) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, what.into())
}

fn string(attributes: &[Attribute], attr: AndroidAttr, tag: &str) -> io::Result<Option<String>> {
    Ok(literal(attributes, attr, tag)?.map(str::to_owned))
}

fn literal<'a>(
    attributes: &'a [Attribute],
    attr: AndroidAttr,
    tag: &str,
) -> io::Result<Option<&'a str>> {
    match find(attributes, attr) {
        None => Ok(None),
        Some(Value::Str(value)) => Ok(Some(value)),
        Some(_) => Err(unsupported(format!(
            "<{tag}> android:{} that is not a literal",
            attr.name
        ))),
    }
}

fn int(attributes: &[Attribute], attr: AndroidAttr, tag: &str) -> io::Result<Option<i32>> {
    match find(attributes, attr) {
        None => Ok(None),
        Some(Value::Int(value)) => Ok(Some(*value as i32)),
        Some(_) => Err(unsupported(format!(
            "<{tag}> android:{} that is not an integer",
            attr.name
        ))),
    }
}

/// A permission a package defines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Definition {
    pub(crate) name: String,
    pub(crate) package: String,
    /// After `PermissionInfo.fixProtectionLevel`.
    pub(crate) protection_level: i32,
    pub(crate) described: Described,
}

/// What `ParsedPermission` keeps for `PermissionInfo` alone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Described {
    pub(crate) label_res: i32,
    pub(crate) label: Option<String>,
    pub(crate) description_res: i32,
    pub(crate) group: Option<String>,
    pub(crate) background: Option<String>,
    pub(crate) flags: i32,
    /// An attribute that is not modelled, for who has to tell all of it.
    pub(crate) unknown: Option<String>,
}

impl Described {
    fn read(attributes: &[Attribute], platform: bool, base: i32) -> io::Result<Self> {
        let (label_res, label) = match find(attributes, LABEL) {
            Some(Value::Reference(id)) => (*id as i32, None),
            Some(Value::Str(text)) => (0, Some(text.clone())),
            _ => (0, None),
        };
        let mut flags = int(attributes, FLAGS, "permission")?.unwrap_or(0);
        if !(platform && base == PROTECTION_DANGEROUS) {
            flags &= !RESTRICTED;
        }
        Ok(Self {
            label_res,
            label,
            description_res: match find(attributes, DESCRIPTION) {
                Some(Value::Reference(id)) => *id as i32,
                _ => 0,
            },
            // `getNonResourceString`.
            group: match find(attributes, GROUP) {
                Some(Value::Str(name)) => Some(name.clone()),
                _ => None,
            },
            background: match find(attributes, BACKGROUND) {
                Some(Value::Str(name)) if platform => Some(name.clone()),
                _ => None,
            },
            flags,
            unknown: (attributes.iter())
                // Without the namespace it is nothing to r1: the platform
                // itself has an `android.label` by mistake.
                .find(|a| a.namespace.is_some() && !MODELLED.contains(&a.name.as_str()))
                .map(|a| a.name.clone()),
        })
    }
}

impl Definition {
    pub(crate) fn base(&self) -> i32 {
        self.protection_level & PROTECTION_MASK_BASE
    }
}

/// `PermissionInfo.fixProtectionLevel`.
fn fix_protection_level(mut level: i32) -> i32 {
    if level == PROTECTION_SIGNATURE_OR_SYSTEM {
        level = PROTECTION_SIGNATURE | PROTECTION_FLAG_PRIVILEGED;
    }
    if level & PROTECTION_FLAG_VENDOR_PRIVILEGED != 0 && level & PROTECTION_FLAG_PRIVILEGED == 0 {
        level &= !PROTECTION_FLAG_VENDOR_PRIVILEGED;
    }
    level
}

/// A `<permission-tree>` namespace declared by a package (Android 15 r1).
/// Declaring a tree does not create or grant any permission on its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PermissionTree {
    pub(crate) name: String,
    pub(crate) package: String,
}

/// The `<permission-tree>` elements of a manifest, validated for non-empty
/// literal `android:name`.
pub(crate) fn permission_trees(manifest: &Manifest) -> io::Result<Vec<PermissionTree>> {
    let mut out = Vec::new();
    visit_trees(manifest, |name| {
        out.push(PermissionTree {
            name: name.to_owned(),
            package: manifest.package.clone(),
        });
    })?;
    Ok(out)
}

// Definitions reject malformed trees first, but only the permission registry
// needs to retain their names and owners beyond the manifest borrow.
fn visit_trees(manifest: &Manifest, mut visit: impl FnMut(&str)) -> io::Result<()> {
    for attributes in &manifest.declared.permission_trees {
        if unknown_feature_flag(attributes) {
            continue;
        }
        let name = literal(attributes, NAME, "permission-tree")?
            .filter(|name| !name.is_empty())
            .ok_or_else(|| invalid("<permission-tree> without a name"))?;
        visit(name);
    }
    Ok(())
}

/// The `<permission>` elements of a manifest.
pub(crate) fn definitions(manifest: &Manifest) -> io::Result<Vec<Definition>> {
    visit_trees(manifest, |_| {})?;
    let mut out = Vec::new();
    for attributes in &manifest.declared.permissions {
        if unknown_feature_flag(attributes) {
            continue;
        }
        let name = string(attributes, NAME, "permission")?
            .filter(|name| !name.is_empty())
            .ok_or_else(|| invalid("<permission> without a name"))?;
        if int(attributes, MAX_SDK, "permission")?.is_some_and(|max| max < DEVICE_SDK) {
            continue;
        }
        let level = fix_protection_level(
            int(attributes, PROTECTION_LEVEL, "permission")?.unwrap_or(PROTECTION_NORMAL),
        );
        let base = level & PROTECTION_MASK_BASE;
        let other = level
            & !PROTECTION_MASK_BASE
            & !(PROTECTION_FLAG_APPOP | PROTECTION_FLAG_INSTANT | PROTECTION_FLAG_RUNTIME_ONLY);
        if other != 0 && base != PROTECTION_SIGNATURE && base != PROTECTION_INTERNAL {
            return Err(invalid(format!(
                "<permission> {name} has signature flags on another base"
            )));
        }
        out.push(Definition {
            name,
            package: manifest.package.clone(),
            protection_level: level,
            described: Described::read(attributes, manifest.package == "android", base)?,
        });
    }
    Ok(out)
}

/// A permission a package requests, after the r1 parse filters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Requested {
    pub(crate) name: String,
    pub(crate) flags: i32,
    /// Added by `convertCompatPermissions` or `convertSplitPermissions`.
    pub(crate) implicit: bool,
}

/// `CompatibilityPermissionInfo.COMPAT_PERMS`, in r1 order.
const COMPAT_PERMISSIONS: [(&str, i32); 3] = [
    (permission_names::POST_NOTIFICATIONS, 33),
    (permission_names::WRITE_EXTERNAL_STORAGE, 4),
    (permission_names::READ_PHONE_STATE, 4),
];

/// The requested permissions of a manifest with the given target SDK.
pub(crate) fn requested(
    manifest: &Manifest,
    target_sdk: i32,
    features: Option<&SystemFeatures>,
    splits: impl FnOnce() -> io::Result<Vec<SplitPermission>>,
) -> io::Result<Vec<Requested>> {
    let has = |feature: &str| -> io::Result<bool> {
        Ok(features
            .ok_or_else(|| unsupported(format!("unavailable feature {feature}")))?
            .has(feature, 0))
    };
    let mut out: Vec<Requested> = Vec::new();
    for (tag, attributes) in &manifest.declared.uses_permissions {
        if unknown_feature_flag(attributes) {
            continue;
        }
        let Some(name) = string(attributes, NAME, tag)? else {
            continue;
        };
        let min = int(attributes, MIN_SDK, tag)?.unwrap_or(i32::MIN);
        let max = int(attributes, MAX_SDK, tag)?.unwrap_or(i32::MAX);
        if DEVICE_SDK < min || DEVICE_SDK > max {
            continue;
        }
        if let Some(feature) = string(attributes, REQUIRED_FEATURE, tag)? {
            if !has(&feature)? {
                continue;
            }
        }
        if let Some(feature) = string(attributes, REQUIRED_NOT_FEATURE, tag)? {
            if has(&feature)? {
                continue;
            }
        }
        let flags = int(attributes, USES_PERMISSION_FLAGS, tag)?.unwrap_or(0);
        match out.iter().find(|r| r.name == name) {
            Some(previous) if previous.flags != flags => {
                return Err(invalid(format!(
                    "conflicting uses-permission flags for {name}"
                )));
            }
            Some(_) => {}
            None => out.push(Requested {
                name,
                flags,
                implicit: false,
            }),
        }
    }
    let implicit = |out: &mut Vec<Requested>, name: &str| {
        if !out.iter().any(|r| r.name == name) {
            out.push(Requested {
                name: name.to_owned(),
                flags: 0,
                implicit: true,
            });
        }
    };
    for (name, sdk) in COMPAT_PERMISSIONS {
        if target_sdk >= sdk {
            break;
        }
        implicit(&mut out, name);
    }
    if out.is_empty() {
        return Ok(out);
    }
    for split in splits()? {
        if target_sdk >= split.target_sdk || !out.iter().any(|r| r.name == split.split) {
            continue;
        }
        for name in &split.new {
            implicit(&mut out, name);
        }
    }
    Ok(out)
}

/// Declare a private service with one filter, for the tests of its owner.
#[cfg(test)]
pub(crate) fn test_service(manifest: &mut Manifest, class: &str, action: &str) {
    manifest.services += 1;
    manifest.declared.service_names.push(class.into());
    (manifest.declared.private_services).push(test_component(class, action));
}

/// The permission that who binds this service needs.
#[cfg(test)]
pub(crate) fn test_guard(manifest: &mut Manifest, class: &str, permission: Option<&str>) {
    let Some(permission) = permission else { return };
    let service = (manifest.declared.private_services.iter_mut())
        .find(|service| {
            (service.attributes.iter())
                .any(|a| a.name == "name" && a.value == Value::Str(class.into()))
        })
        .expect("a service of the test");
    service.attributes.push(Attribute {
        namespace: Some("http://schemas.android.com/apk/res/android".into()),
        name: "permission".into(),
        resource_id: None,
        value: Value::Str(permission.into()),
    });
}

#[cfg(test)]
pub(crate) fn test_private_provider(manifest: &mut Manifest, authority: &str) {
    let attr = |name: &str, value: &str| Attribute {
        namespace: Some("http://schemas.android.com/apk/res/android".into()),
        name: name.into(),
        resource_id: None,
        value: Value::Str(value.into()),
    };
    manifest.providers += 1;
    manifest.declared.private_providers.push(super::manifest::ProviderDeclaration {
        attributes: vec![attr("name", ".PrivateProvider"), attr("authorities", authority)],
        ..Default::default()
    });
}

/// A provider for other apps or with URI grants, in the process it names.
#[cfg(test)]
pub(crate) fn test_provider(
    manifest: &mut Manifest,
    class: &str,
    authority: &str,
    exported: bool,
    process: Option<&str>,
) {
    let mut attributes = Vec::new();
    let mut add = |name: &str, value| {
        attributes.push(Attribute {
            namespace: Some("http://schemas.android.com/apk/res/android".into()),
            name: name.into(),
            resource_id: None,
            value,
        });
    };
    add("name", Value::Str(class.into()));
    add("authorities", Value::Str(authority.into()));
    add("exported", Value::Bool(exported));
    add("grantUriPermissions", Value::Bool(!exported));
    if let Some(process) = process {
        manifest.processes.push(process.into());
        add("process", Value::Str(process.into()));
    }
    manifest.providers += 1;
    (manifest.declared.private_providers).push(super::manifest::ProviderDeclaration {
        attributes,
        ..Default::default()
    });
}

/// Put the last service in a process of its own.
#[cfg(test)]
pub(crate) fn test_process(manifest: &mut Manifest, process: &str) {
    manifest.processes.push(process.into());
    let service = manifest.declared.private_services.last_mut().unwrap();
    service.attributes.push(Attribute {
        namespace: Some("http://schemas.android.com/apk/res/android".into()),
        name: "process".into(),
        resource_id: None,
        value: Value::Str(process.into()),
    });
}

/// Whether the last service is for other apps, and the permission it asks.
#[cfg(test)]
pub(crate) fn test_exported(manifest: &mut Manifest, exported: bool, permission: Option<&str>) {
    let service = manifest.declared.private_services.last_mut().unwrap();
    let mut add = |name: &str, value| {
        service.attributes.push(Attribute {
            namespace: Some("http://schemas.android.com/apk/res/android".into()),
            name: name.into(),
            resource_id: None,
            value,
        });
    };
    add("exported", Value::Bool(exported));
    if let Some(permission) = permission {
        add("permission", Value::Str(permission.into()));
    }
}

/// The same for a receiver.
#[cfg(test)]
pub(crate) fn test_receiver(manifest: &mut Manifest, class: &str, action: &str) {
    manifest.receivers += 1;
    (manifest.declared.private_receivers).push(test_component(class, action));
}

#[cfg(test)]
fn test_component(class: &str, action: &str) -> super::manifest::ServiceDeclaration {
    use super::manifest::{ServiceDeclaration, ServiceFilter};
    ServiceDeclaration {
        attributes: vec![Attribute {
            namespace: Some("http://schemas.android.com/apk/res/android".into()),
            name: "name".into(),
            resource_id: None,
            value: Value::Str(class.into()),
        }],
        metadata: Vec::new(),
        filters: vec![ServiceFilter {
            actions: vec![action.into()],
            ..Default::default()
        }],
    }
}

/// A manifest with permission requests and declarations, for the tests of
/// the authorities that consume them.
#[cfg(test)]
pub(crate) fn test_manifest(
    package: &str,
    target_sdk: i32,
    uses: &[&str],
    defined: &[(&str, i32)],
) -> Manifest {
    let attribute = |name: &str, value: Value| Attribute {
        namespace: Some("http://schemas.android.com/apk/res/android".into()),
        name: name.into(),
        resource_id: None,
        value,
    };
    let mut manifest = Manifest {
        package: package.into(),
        target_sdk: Some(target_sdk.to_string()),
        ..Manifest::default()
    };
    manifest.declared.uses_permissions = uses
        .iter()
        .map(|name| {
            (
                "uses-permission".to_owned(),
                vec![attribute("name", Value::Str((*name).into()))],
            )
        })
        .collect();
    manifest.declared.permissions = defined
        .iter()
        .map(|(name, level)| {
            vec![
                attribute("name", Value::Str((*name).into())),
                attribute("protectionLevel", Value::Int((*level).into())),
            ]
        })
        .collect();
    manifest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subsystems::android::package::system_config::{Collector, DeviceState};

    fn attribute(name: &str, value: Value) -> Attribute {
        Attribute {
            namespace: Some("http://schemas.android.com/apk/res/android".into()),
            name: name.into(),
            resource_id: None,
            value,
        }
    }

    fn manifest(uses: Vec<(&str, Vec<Attribute>)>, permissions: Vec<Vec<Attribute>>) -> Manifest {
        let mut manifest = Manifest {
            package: "dev.app".into(),
            ..Manifest::default()
        };
        manifest.declared.uses_permissions = uses
            .into_iter()
            .map(|(tag, attributes)| (tag.to_owned(), attributes))
            .collect();
        manifest.declared.permissions = permissions;
        manifest
    }

    fn named(name: &str) -> Attribute {
        attribute("name", Value::Str(name.into()))
    }

    #[test]
    fn unknown_manifest_flags_skip_definitions_and_requests_before_validation() {
        let mut foreign = attribute("featureFlag", Value::Str("dev.flag".into()));
        foreign.namespace = None;
        let hidden = |name: &str| attribute("featureFlag", Value::Str(name.into()));
        let m = manifest(
            vec![
                ("uses-permission", vec![named("dev.HIDDEN"), hidden("flag")]),
                (
                    "uses-permission-sdk-23",
                    vec![named("dev.NEGATED"), hidden("!flag")],
                ),
                (
                    "uses-permission",
                    vec![named("dev.VISIBLE"), foreign.clone()],
                ),
            ],
            vec![
                vec![hidden("flag")],
                vec![named("dev.NEGATED"), hidden("!flag")],
                vec![named("dev.VISIBLE"), foreign],
            ],
        );
        let defs = definitions(&m).unwrap();
        assert_eq!(defs.len(), 1);
        assert_eq!(defs[0].name, "dev.VISIBLE");
        let requests = requested(&m, 35, None, || Ok(vec![])).unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].name, "dev.VISIBLE");
    }

    #[test]
    fn requests_follow_the_parser_filters() {
        let manifest = manifest(
            vec![
                ("uses-permission", vec![named("a.KEEP")]),
                ("uses-permission", vec![named("a.KEEP")]),
                (
                    "uses-permission",
                    vec![named("a.OLD"), attribute("maxSdkVersion", Value::Int(28))],
                ),
                (
                    "uses-permission-sdk-23",
                    vec![
                        named("a.FEATURE"),
                        attribute("requiredFeature", Value::Str("f.x".into())),
                    ],
                ),
                (
                    "uses-permission",
                    vec![
                        named("a.NOT_FEATURE"),
                        attribute("requiredNotFeature", Value::Str("f.x".into())),
                    ],
                ),
                (
                    "uses-permission",
                    vec![named("android.permission.WRITE_EXTERNAL_STORAGE")],
                ),
            ],
            vec![],
        );
        let config = Collector::new(false).finish(&DeviceState::default());
        let splits = [SplitPermission {
            split: "android.permission.WRITE_EXTERNAL_STORAGE".into(),
            new: vec!["android.permission.READ_EXTERNAL_STORAGE".into()],
            target_sdk: 10001,
        }];
        assert_eq!(
            requested(&manifest, 35, None, || panic!(
                "check features before splits"
            ))
            .unwrap_err()
            .kind(),
            ErrorKind::Unsupported
        );
        let names = |target: i32| -> Vec<(String, bool)> {
            requested(&manifest, target, Some(&config.features), || {
                Ok(splits.to_vec())
            })
            .unwrap()
            .into_iter()
            .map(|r| (r.name, r.implicit))
            .collect()
        };
        let explicit = [
            ("a.KEEP".to_owned(), false),
            ("a.NOT_FEATURE".to_owned(), false),
            (
                "android.permission.WRITE_EXTERNAL_STORAGE".to_owned(),
                false,
            ),
        ];
        let mut at_35 = explicit.to_vec();
        at_35.push(("android.permission.READ_EXTERNAL_STORAGE".into(), true));
        assert_eq!(names(35), at_35);
        let mut at_30 = explicit.to_vec();
        at_30.push(("android.permission.POST_NOTIFICATIONS".into(), true));
        at_30.push(("android.permission.READ_EXTERNAL_STORAGE".into(), true));
        assert_eq!(names(30), at_30);
        assert_eq!(names(10001), explicit);
    }

    #[test]
    fn conflicting_flags_and_references_are_refused() {
        let conflict = manifest(
            vec![
                ("uses-permission", vec![named("a.X")]),
                (
                    "uses-permission",
                    vec![
                        named("a.X"),
                        attribute("usesPermissionFlags", Value::Int(0x10000)),
                    ],
                ),
            ],
            vec![],
        );
        let features = SystemFeatures::default();
        assert_eq!(
            requested(&conflict, 35, Some(&features), || Ok(vec![]))
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidData
        );
        let reference = manifest(
            vec![(
                "uses-permission",
                vec![attribute("name", Value::Reference(1))],
            )],
            vec![],
        );
        assert_eq!(
            requested(&reference, 35, Some(&features), || Ok(vec![]))
                .unwrap_err()
                .kind(),
            ErrorKind::Unsupported
        );
    }

    #[test]
    fn a_definition_keeps_what_describes_it() {
        let whole = vec![
            named("a.P"),
            attribute("protectionLevel", Value::Int(1)),
            attribute("label", Value::Reference(0x0104_0001)),
            attribute("description", Value::Reference(0x0104_0002)),
            attribute("permissionGroup", Value::Str("a.G".into())),
            attribute("permissionFlags", Value::Int(0b0110)),
            attribute("backgroundPermission", Value::Str("a.B".into())),
        ];
        let read = |package: &str, attributes: &[Attribute]| {
            let mut m = manifest(vec![], vec![attributes.to_vec()]);
            m.package = package.into();
            definitions(&m).unwrap().remove(0).described
        };
        let system = read("android", &whole);
        assert_eq!((system.label_res, system.description_res), (0x0104_0001, 0x0104_0002));
        assert_eq!(system.group.as_deref(), Some("a.G"));
        assert_eq!((system.background.as_deref(), system.flags), (Some("a.B"), 0b0110));
        // Neither a background permission nor a restriction is for an app.
        let app = read("dev.app", &whole);
        assert_eq!((app.background, app.flags, app.unknown), (None, 0b0010, None));
        let mut literal = vec![named("a.P"), attribute("label", Value::Str("Text".into()))];
        assert_eq!(read("dev.app", &literal).label.as_deref(), Some("Text"));
        let mut mistaken = attribute("android.label", Value::Str("Text".into()));
        mistaken.namespace = None;
        literal.push(mistaken);
        assert_eq!(read("dev.app", &literal).unknown, None);
        literal.push(attribute("request", Value::Reference(1)));
        assert_eq!(read("dev.app", &literal).unknown.as_deref(), Some("request"));
    }

    #[test]
    fn definitions_are_fixed_and_validated() {
        let level = |value: i32| {
            vec![
                named("dev.app.P"),
                attribute("protectionLevel", Value::Int(value.into())),
            ]
        };
        let defined =
            definitions(&manifest(vec![], vec![level(3), vec![named("dev.app.N")]])).unwrap();
        assert_eq!(
            defined[0].protection_level,
            PROTECTION_SIGNATURE | PROTECTION_FLAG_PRIVILEGED
        );
        assert_eq!(defined[1].protection_level, PROTECTION_NORMAL);
        assert_eq!(defined[1].package, "dev.app");
        let bad = definitions(&manifest(
            vec![],
            vec![level(PROTECTION_DANGEROUS | PROTECTION_FLAG_PRIVILEGED)],
        ));
        assert_eq!(bad.unwrap_err().kind(), ErrorKind::InvalidData);
        let old = vec![
            named("dev.app.O"),
            attribute("maxSdkVersion", Value::Int(30)),
        ];
        assert!(
            definitions(&manifest(vec![], vec![old]))
                .unwrap()
                .is_empty()
        );
    }
}
