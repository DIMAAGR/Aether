//! Private providers in the admitted process. This query neither starts a
//! provider nor publishes an IContentProvider endpoint.
use super::super::parcel_info::{ComponentInfo, ProviderInfo};
use super::*;
use crate::android::package::manifest::ProviderDeclaration;

const AUTHORITIES: AndroidAttr = attr("authorities", 0x0101_0018);
const EXPORTED: AndroidAttr = attr("exported", 0x0101_0010);
const GRANT_URI_PERMISSIONS: AndroidAttr = attr("grantUriPermissions", 0x0101_001b);
pub(crate) const GET_URI_PERMISSION_PATTERNS: i64 = 0x800;

pub(crate) fn provider_info(
    manifest: &Manifest,
    app: ApplicationInfo,
    class: &str,
    flags: i64,
) -> io::Result<Option<ProviderInfo>> {
    let mut matches = declarations(manifest)?
        .iter()
        .filter(|declaration| declared_name(manifest, declaration).as_deref() == Some(class));
    match (matches.next(), matches.next()) {
        (Some(declaration), None) => project(manifest, app, declaration, flags),
        _ => Err(unsupported("provider absent or declared twice")),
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
        if provider.string(AUTHORITIES)?.as_deref() == Some(authority) {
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
        if providers[..i].iter().any(|other| {
            other.authority == provider.authority
                || other.component.item.name == provider.component.item.name
        }) {
            return Err(unsupported("repeated provider class or authority"));
        }
    }
    providers.retain(|provider| provider.component.process_name.as_deref() == process);
    // ComponentResolverBase.queryProviders walks an ArrayMap keyed by
    // ComponentName from its last entry. initOrder is refused by the
    // profile, so sProviderInitOrderSorter keeps that order.
    let package = java_hash(&manifest.package);
    providers.sort_by_key(|provider| {
        let class = provider.component.item.name.as_deref().unwrap_or_default();
        std::cmp::Reverse(package.wrapping_add(java_hash(class)))
    });
    Ok(providers)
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
    // Declaring grants is not a grant: this session has no URI permission
    // owner and publishes no endpoint to another process.
    let grants = provider.value(GRANT_URI_PERMISSIONS).is_some();
    let grant_uri_permissions = provider.bool(false, GRANT_URI_PERMISSIONS)?;
    let enabled = provider.bool(true, ENABLED)?;
    let states = provider.value(ENABLED).is_some();
    let placed = provider.value(PROCESS).is_some();
    if declaration.other_children
        || provider.attributes.len()
            != 3 + usize::from(grants) + usize::from(states) + usize::from(placed)
        || provider.value(EXPORTED).is_none()
        || provider.bool(true, EXPORTED)?
        || name.is_none()
        || authority.is_empty()
        || authority.contains([';', '\0'])
        || authority == "settings"
        || !app.enabled
        || app.permission.is_some()
        || app.item.package_name.as_deref() != Some(&manifest.package)
        || app.private_flags & PRIVATE_FLAG_DIRECT_BOOT_AWARE != 0
    {
        return Err(unsupported(format!(
            "provider outside the private profile: {}",
            name.as_deref().unwrap_or("unnamed")
        )));
    }
    if flags & (MATCH_DIRECT_BOOT_AWARE | MATCH_DIRECT_BOOT_UNAWARE) == MATCH_DIRECT_BOOT_AWARE
        || (!manifest.component_enabled(name.as_deref().unwrap_or_default(), enabled)
            && flags & MATCH_DISABLED_COMPONENTS == 0)
    {
        return Ok(None);
    }
    let mut metadata = None;
    if flags & GET_META_DATA != 0 {
        metadata = app_metadata::bundle(&declaration.metadata)?;
    }
    Ok(Some(ProviderInfo {
        component: ComponentInfo {
            item: ItemInfo {
                name,
                package_name: app.item.package_name.clone(),
                show_user_icon: USER_NULL,
                metadata,
                ..Default::default()
            },
            process_name: component_process(manifest, &app, &provider)?,
            attribution_tags: Some(Vec::new()),
            enabled,
            application: app,
            ..Default::default()
        },
        authority: Some(authority),
        grant_uri_permissions,
        uri_permission_patterns: (flags & GET_URI_PERMISSION_PATTERNS != 0).then_some(()),
        path_permissions: Some(()),
        ..Default::default()
    }))
}
