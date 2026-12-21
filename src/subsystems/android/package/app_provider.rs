//! Private providers in the admitted process. This query neither starts a
//! provider nor publishes an IContentProvider endpoint.
use super::super::parcel_info::{ComponentInfo, ProviderInfo};
use super::*;
use crate::android::package::manifest::ProviderDeclaration;

const AUTHORITIES: AndroidAttr = attr("authorities", 0x0101_0018);
const EXPORTED: AndroidAttr = attr("exported", 0x0101_0010);
const VALUE: AndroidAttr = attr("value", 0x0101_0024);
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

/// The process receives its own providers, without GET_META_DATA. Only
/// query flags can request metadata separately after installation. One
/// declaration outside the profile refuses the binding, never the entry.
#[cfg(any(test, feature = "keystore"))]
pub(crate) fn binding_providers(
    manifest: &Manifest,
    app: &ApplicationInfo,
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
    if declaration.other_children
        || provider.attributes.len() != 3 + usize::from(grants)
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
    if flags & (MATCH_DIRECT_BOOT_AWARE | MATCH_DIRECT_BOOT_UNAWARE) == MATCH_DIRECT_BOOT_AWARE {
        return Ok(None);
    }
    let mut metadata = Vec::new();
    if flags & GET_META_DATA != 0 {
        if declaration.metadata.len() > crate::android::binder::bundle::MAX_ENTRIES as usize {
            return Err(unsupported("provider metadata limit"));
        }
        for attributes in &declaration.metadata {
            let item = Element {
                tag: "meta-data",
                attributes,
            };
            let key = item.string(NAME)?.ok_or_else(|| invalid("metadata name"))?;
            let value = item
                .string(VALUE)?
                .ok_or_else(|| unsupported("metadata value"))?;
            if attributes.len() != 2
                || key.is_empty()
                || metadata.iter().any(|(other, _)| other == &key)
            {
                return Err(unsupported("provider metadata"));
            }
            metadata.push((key, value));
        }
    }
    Ok(Some(ProviderInfo {
        component: ComponentInfo {
            item: ItemInfo {
                name,
                package_name: app.item.package_name.clone(),
                show_user_icon: USER_NULL,
                metadata: (!metadata.is_empty()).then(|| metadata.into_boxed_slice()),
                ..Default::default()
            },
            process_name: app.process_name.clone(),
            attribution_tags: Some(Vec::new()),
            enabled: true,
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
