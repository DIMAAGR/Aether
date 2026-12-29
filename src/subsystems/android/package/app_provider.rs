//! The providers of a package, as `PackageInfoUtils.generateProviderInfo`
//! answers them. Nothing runs from here.
use super::super::parcel_info::{ComponentInfo, PathPattern, PathPermission, ProviderInfo};
use super::app_service::{DIRECT_BOOT_AWARE, foreign_with_libraries, matches};
use super::launcher::{VISIBLE_TO_INSTANT_APPS, check_attributes, label};
use super::*;
use crate::android::package::{
    axml::Attribute,
    manifest::{EXPORTED, ProviderDeclaration},
};

const AUTHORITIES: AndroidAttr = attr("authorities", 0x0101_0018);
const GRANT_URI_PERMISSIONS: AndroidAttr = attr("grantUriPermissions", 0x0101_001b);
const READ_PERMISSION: AndroidAttr = attr("readPermission", 0x0101_0007);
const WRITE_PERMISSION: AndroidAttr = attr("writePermission", 0x0101_0008);
const MULTIPROCESS: AndroidAttr = attr("multiprocess", 0x0101_0013);
const SYNCABLE: AndroidAttr = attr("syncable", 0x0101_0019);
const INIT_ORDER: AndroidAttr = attr("initOrder", 0x0101_001a);
const PATHS: [(AndroidAttr, i32); 3] = [
    (attr("path", 0x0101_002a), PathPattern::LITERAL),
    (attr("pathPrefix", 0x0101_002b), PathPattern::PREFIX),
    (attr("pathPattern", 0x0101_002c), PathPattern::SIMPLE_GLOB),
];
pub(crate) const GET_URI_PERMISSION_PATTERNS: i64 = 0x800;

pub(crate) fn provider_info(
    manifest: &Manifest,
    app: ApplicationInfo,
    class: &str,
    flags: i64,
) -> io::Result<Option<ProviderInfo>> {
    let mut matches = declarations(manifest)?
        .iter()
        .filter(|declaration| {
            let provider = Element {
                tag: "provider",
                attributes: &declaration.attributes,
            };
            matches!(provider.is_class(&manifest.package, class), Ok(true))
        });
    match (matches.next(), matches.next()) {
        (Some(declaration), None) => project(manifest, app, declaration, flags),
        _ => Err(unsupported("provider absent or declared twice")),
    }
}

impl Manifest {
    /// `provider_info` of every declaration, in one pass over them. The
    /// names are those that `provider_classes` read from this manifest.
    pub(crate) fn provider_infos(
        &self,
        classes: &[String],
        app: &ApplicationInfo,
        flags: i64,
    ) -> io::Result<Vec<ProviderInfo>> {
        let mut found = Vec::new();
        for (declaration, class) in declarations(self)?.iter().zip(classes) {
            if classes.iter().filter(|other| *other == class).count() != 1 {
                return Err(unsupported("provider absent or declared twice"));
            }
            found.extend(project(self, app.clone(), declaration, flags)?);
        }
        Ok(found)
    }
}

/// Every declared provider class, in manifest order.
pub(crate) fn provider_classes(manifest: &Manifest) -> io::Result<Vec<String>> {
    declarations(manifest)?
        .iter()
        .map(|declaration| {
            declared_name(manifest, declaration).ok_or_else(|| invalid("provider name"))
        })
        .collect()
}

/// The class of the provider that declares `authority`.
pub(crate) fn provider_class(manifest: &Manifest, authority: &str) -> io::Result<Option<String>> {
    for declaration in declarations(manifest)? {
        let provider = Element {
            tag: "provider",
            attributes: &declaration.attributes,
        };
        if (provider.text(AUTHORITIES)?).is_some_and(|own| shares(own, authority)) {
            return Ok(declared_name(manifest, declaration));
        }
    }
    Ok(None)
}

/// The process receives its own providers, without GET_META_DATA. Only
/// query flags can request metadata separately after installation. One
/// declaration outside the profile refuses the binding, never the entry.
#[cfg(any(test, feature = "keystore"))]
pub(crate) fn binding_providers(
    manifest: &Manifest,
    app: &ApplicationInfo,
) -> io::Result<Vec<ProviderInfo>> {
    process_providers(manifest, app, app.process_name.as_deref())
}

/// The same for one of the processes of the app.
pub(crate) fn process_providers(
    manifest: &Manifest,
    app: &ApplicationInfo,
    process: Option<&str>,
) -> io::Result<Vec<ProviderInfo>> {
    use crate::android::binder::bundle::java_hash;
    let mut providers = declarations(manifest)?
        .iter()
        .filter_map(|declaration| {
            project(
                manifest,
                app.clone(),
                declaration,
                GET_URI_PERMISSION_PATTERNS,
            )
            .transpose()
        })
        .collect::<io::Result<Vec<_>>>()?;
    for (i, provider) in providers.iter().enumerate() {
        // Conflicts are package-wide, even for providers in another process.
        let authority = provider.authority.as_deref().unwrap_or_default();
        if providers[..i].iter().any(|other| {
            shares(other.authority.as_deref().unwrap_or_default(), authority)
                || other.component.item.name == provider.component.item.name
        }) {
            return Err(unsupported("repeated provider class or authority"));
        }
    }
    providers.retain(|provider| provider.component.process_name.as_deref() == process);
    // ComponentResolverBase.queryProviders walks an ArrayMap keyed by
    // ComponentName from its last entry. sProviderInitOrderSorter then puts
    // the highest order first.
    let package = java_hash(&manifest.package);
    providers.sort_by_key(|provider| {
        let class = provider.component.item.name.as_deref().unwrap_or_default();
        std::cmp::Reverse(package.wrapping_add(java_hash(class)))
    });
    providers.sort_by_key(|provider| std::cmp::Reverse(provider.init_order));
    Ok(providers)
}

/// The provider of `authority` in an app of another session, whose UID here
/// is `uid`.
pub(crate) fn offered_provider_with_libraries(
    manifest: &Manifest,
    uid: u32,
    authority: &str,
    libraries: Option<&AbsentOptionalLibraries>,
) -> io::Result<Option<ProviderInfo>> {
    match provider_class(manifest, authority)? {
        Some(class) => provider_info(
            manifest,
            foreign_with_libraries(manifest, uid, libraries)?,
            &class,
            0,
        ),
        None => Ok(None),
    }
}

/// Whether two lists of authorities have one in common.
fn shares(one: &str, other: &str) -> bool {
    one.split(';').any(|a| other.split(';').any(|b| a == b))
}

fn declarations(manifest: &Manifest) -> io::Result<&[ProviderDeclaration]> {
    let declared = &manifest.declared.private_providers;
    if declared.len() != manifest.providers {
        return Err(unsupported("incomplete provider inventory"));
    }
    Ok(declared)
}

fn declared_name(manifest: &Manifest, declaration: &ProviderDeclaration) -> Option<String> {
    let provider = Element {
        tag: "provider",
        attributes: &declaration.attributes,
    };
    class_name(&manifest.package, provider.string(NAME).ok()?)
}

fn project(
    manifest: &Manifest,
    app: ApplicationInfo,
    declaration: &ProviderDeclaration,
    flags: i64,
) -> io::Result<Option<ProviderInfo>> {
    let provider = Element {
        tag: "provider",
        attributes: &declaration.attributes,
    };
    let name = class_name(&manifest.package, provider.string(NAME)?);
    let authority = provider
        .string(AUTHORITIES)?
        .ok_or_else(|| invalid("provider authority"))?;
    let class = name.as_deref().unwrap_or_default();
    if declaration.other_children
        || class.is_empty()
        || authority
            .split(';')
            .any(|name| name.is_empty() || name == "settings")
        || authority.contains('\0')
        || !app.enabled
        || app.item.package_name.as_deref() != Some(&manifest.package)
        || app.private_flags & PRIVATE_FLAG_DIRECT_BOOT_AWARE != 0
    {
        return Err(unsupported(format!(
            "provider outside the profile: {class}"
        )));
    }
    check_attributes(
        &provider,
        &[
            NAME,
            AUTHORITIES,
            EXPORTED,
            GRANT_URI_PERMISSIONS,
            ENABLED,
            PROCESS,
            PERMISSION,
            READ_PERMISSION,
            WRITE_PERMISSION,
            MULTIPROCESS,
            SYNCABLE,
            INIT_ORDER,
            DIRECT_BOOT_AWARE,
            VISIBLE_TO_INSTANT_APPS,
            LABEL,
            ICON,
            ROUND_ICON,
        ],
    )?;
    let enabled = provider.bool(true, ENABLED)?;
    let direct_boot_aware = provider.bool(false, DIRECT_BOOT_AWARE)?;
    if !matches(
        manifest.component_enabled(class, enabled),
        direct_boot_aware,
        flags,
    ) {
        return Ok(None);
    }
    let common = provider
        .string(PERMISSION)?
        .or_else(|| app.permission.clone());
    // An empty name asks for nothing.
    let asks = |own| -> io::Result<_> {
        Ok((provider.string(own)?.or_else(|| common.clone())).filter(|name| !name.is_empty()))
    };
    let patterns = declaration
        .grants
        .iter()
        .map(|attributes| pattern("grant-uri-permission", attributes, &[]))
        .collect::<io::Result<Vec<_>>>()?;
    // `ParsedProviderUtils`: with paths declared, only those are granted.
    let grant_uri_permissions =
        provider.bool(false, GRANT_URI_PERMISSIONS)? || !patterns.is_empty();
    let mut metadata = None;
    if flags & GET_META_DATA != 0 {
        metadata = app_metadata::bundle(&declaration.metadata)?;
    }
    let (label_res, non_localized_label) = label(&provider)?;
    Ok(Some(ProviderInfo {
        read_permission: asks(READ_PERMISSION)?,
        write_permission: asks(WRITE_PERMISSION)?,
        multiprocess: provider.bool(false, MULTIPROCESS)?,
        init_order: provider.int(0, INIT_ORDER)?,
        syncable: provider.bool(false, SYNCABLE)?,
        component: ComponentInfo {
            item: ItemInfo {
                name,
                package_name: app.item.package_name.clone(),
                icon: provider.resource(ICON)?,
                label_res,
                non_localized_label,
                show_user_icon: USER_NULL,
                metadata,
                ..Default::default()
            },
            process_name: component_process(manifest, &app, &provider)?,
            attribution_tags: Some(Vec::new()),
            enabled,
            // The default for a target after SDK 16.
            exported: provider.bool(false, EXPORTED)?,
            direct_boot_aware,
            application: app,
            ..Default::default()
        },
        authority: Some(authority),
        grant_uri_permissions,
        flags: if provider.bool(false, VISIBLE_TO_INSTANT_APPS)? {
            1 << 20 // ProviderInfo.FLAG_VISIBLE_TO_INSTANT_APP
        } else {
            0
        },
        uri_permission_patterns: (flags & GET_URI_PERMISSION_PATTERNS != 0).then_some(patterns),
        path_permissions: Some(
            (declaration.paths.iter())
                .map(|attributes| path_permission(attributes))
                .collect::<io::Result<Vec<_>>>()?,
        ),
        ..Default::default()
    }))
}

/// The one path that a child of a provider names. `others` may stand beside.
fn pattern(
    tag: &'static str,
    attributes: &[Attribute],
    others: &[AndroidAttr],
) -> io::Result<PathPattern> {
    let element = Element { tag, attributes };
    let kinds = PATHS.map(|(name, _)| name);
    check_attributes(&element, &[&kinds[..], others].concat())?;
    let mut found = PATHS.iter().filter_map(|&(name, kind)| {
        element
            .string(name)
            .map(|path| path.map(|path| PathPattern { path, kind }))
            .transpose()
    });
    match (found.next(), found.next()) {
        (Some(pattern), None) => pattern,
        _ => Err(unsupported("provider path"))?,
    }
}

fn path_permission(attributes: &[Attribute]) -> io::Result<PathPermission> {
    let element = Element {
        tag: "path-permission",
        attributes,
    };
    let common = element.string(PERMISSION)?;
    let read = element.string(READ_PERMISSION)?.or_else(|| common.clone());
    let write = element.string(WRITE_PERMISSION)?.or(common);
    if read.is_none() && write.is_none() {
        // r1 skips such a path with a warning.
        return Err(unsupported("path without a permission"));
    }
    Ok(PathPermission {
        pattern: pattern(
            "path-permission",
            attributes,
            &[PERMISSION, READ_PERMISSION, WRITE_PERMISSION],
        )?,
        read,
        write,
    })
}
