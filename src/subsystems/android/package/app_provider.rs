//! A single private provider in the admitted process. This query neither
//! starts a provider nor publishes an IContentProvider endpoint.
use super::super::parcel_info::{ComponentInfo, ProviderInfo};
use super::*;

const AUTHORITIES: AndroidAttr = attr("authorities", 0x0101_0018);
const EXPORTED: AndroidAttr = attr("exported", 0x0101_0010);
const VALUE: AndroidAttr = attr("value", 0x0101_0024);
pub(crate) const GET_URI_PERMISSION_PATTERNS: i64 = 0x800;

pub(crate) fn provider_info(
    manifest: &Manifest,
    app: ApplicationInfo,
    class: &str,
    flags: i64,
) -> io::Result<Option<ProviderInfo>> {
    project(manifest, app, Some(class), flags)
}

/// The process receives its own provider, without GET_META_DATA. Only
/// query flags can request metadata separately after installation.
#[cfg(any(test, feature = "keystore"))]
pub(crate) fn binding_provider(
    manifest: &Manifest,
    app: &ApplicationInfo,
) -> io::Result<Option<Box<ProviderInfo>>> {
    if manifest.providers == 0 {
        return Ok(None);
    }
    project(manifest, app.clone(), None, GET_URI_PERMISSION_PATTERNS).map(|p| p.map(Box::new))
}

fn project(
    manifest: &Manifest,
    app: ApplicationInfo,
    class: Option<&str>,
    flags: i64,
) -> io::Result<Option<ProviderInfo>> {
    let declaration = manifest
        .declared
        .private_provider
        .as_ref()
        .ok_or_else(|| unsupported("requires a single simple provider"))?;
    let provider = Element {
        tag: "provider",
        attributes: &declaration.attributes,
    };
    let name = class_name(&manifest.package, provider.string(NAME)?);
    let authority = provider
        .string(AUTHORITIES)?
        .ok_or_else(|| invalid("provider authority"))?;
    if manifest.providers != 1
        || provider.attributes.len() != 3
        || provider.value(EXPORTED).is_none()
        || provider.bool(true, EXPORTED)?
        || name.is_none()
        || class.is_some_and(|requested| name.as_deref() != Some(requested))
        || authority.is_empty()
        || authority.contains([';', '\0'])
        || authority == "settings"
        || !app.enabled
        || app.permission.is_some()
        || app.item.package_name.as_deref() != Some(&manifest.package)
        || app.private_flags & PRIVATE_FLAG_DIRECT_BOOT_AWARE != 0
    {
        return Err(unsupported("private provider profile"));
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
        uri_permission_patterns: (flags & GET_URI_PERMISSION_PATTERNS != 0).then_some(()),
        path_permissions: Some(()),
        ..Default::default()
    }))
}
