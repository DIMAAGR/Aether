use super::*;

pub(in super::super) fn parse(bytes: &[u8]) -> Result<Manifest, String> {
    parse_as(bytes, false, None)
}

/// The `framework-res.apk` manifest: the one package whose name, `android`,
/// has no separator. r1 `ParsingPackageUtils.parseBaseApk` exempts exactly
/// that name; an admitted app never gets this exemption.
#[cfg(any(test, feature = "keystore"))]
pub(in super::super) fn parse_platform(bytes: &[u8]) -> Result<Manifest, String> {
    let manifest = parse_as(bytes, true, None)?;
    if manifest.package != "android" {
        return Err(format!(
            "`{}` is not the platform package",
            manifest.package
        ));
    }
    Ok(manifest)
}

/// Capture the single provider only for the image package that needs it.
pub(in super::super) fn with_provider(bytes: &[u8]) -> Result<(Manifest, Vec<Attribute>), String> {
    let mut provider = Vec::new();
    let manifest = parse_as(bytes, false, Some(&mut provider))?;
    if manifest.providers != 1 {
        return Err("esperado um único provedor".into());
    }
    Ok((manifest, provider))
}

/// Only earlier plain activities are eligible. The package authority
/// checks uniqueness against the complete inventory before use.
fn alias_pair(
    package: Option<&str>,
    alias: Option<&[Attribute]>,
    targets: &[&[Attribute]],
) -> Option<(Vec<Attribute>, Vec<Attribute>)> {
    let package = package?;
    let alias = alias?;
    let name = qualify(package, &string(alias, TARGET_ACTIVITY)?);
    let target = targets.iter().find(
        |attrs| matches!(find(attrs, NAME), Some(Value::Str(raw)) if qualify(package,raw) == name),
    )?;
    Some((alias.to_vec(), target.to_vec()))
}

fn parse_as(
    bytes: &[u8],
    platform: bool,
    mut provider: Option<&mut Vec<Attribute>>,
) -> Result<Manifest, String> {
    let capture_provider = provider.is_some();
    let events = axml::parse(bytes)?;
    let mut manifest = Manifest::default();
    let mut package = None;
    let mut stack: Vec<String> = Vec::new();
    let mut activity: Option<ActivityDeclaration> = None;
    let mut activity_search = SearchMetadata::empty();
    let mut activity_metadata = Vec::new();
    let mut activity_is_launcher = false;
    let mut launcher_attrs = None;
    let mut explicit_attrs = None;
    let mut filtered = false;
    let mut activity_exported = false;
    // Borrow candidates from the parsed AXML only until launcher selection.
    let mut targets: Vec<&[Attribute]> = Vec::new();
    let mut explicit_action = false;
    let mut filter_data = false;
    let mut filter_ranked = false;
    let mut filter = (false, false);
    let mut described = false;

    for event in &events {
        match event {
            Event::Start { name, attributes } => {
                if stack.len() >= MAX_DEPTH {
                    return Err(format!("XML com mais de {MAX_DEPTH} níveis"));
                }
                let parent = stack.last().map(String::as_str);
                // ParsedMainComponentUtils reads this on each concrete component.
                // An alias uses NOT_SET and cannot independently set the bit.
                if stack.len() == 2
                    && parent == Some("application")
                    && matches!(
                        name.as_str(),
                        "activity" | "receiver" | "service" | "provider"
                    )
                {
                    match find(attributes, DIRECT_BOOT_AWARE) {
                        Some(Value::Bool(value)) => {
                            manifest.declared.partially_direct_boot_aware |= value
                        }
                        Some(Value::Int(value)) => {
                            manifest.declared.partially_direct_boot_aware |= *value != 0
                        }
                        Some(_) => manifest
                            .declared
                            .unmodelled
                            .push(format!("<{name}> android:directBootAware")),
                        None => {}
                    }
                }
                if stack.get(2).is_some_and(|s| s == "provider") && !capture_provider {
                    if stack.len() == 3 && name == "intent-filter" {
                        manifest.declared.provider_filter = true;
                    }
                    if let Some(declaration) = manifest.declared.private_providers.last_mut() {
                        let list = match name.as_str() {
                            _ if stack.len() != 3 => None,
                            "meta-data" => Some(&mut declaration.metadata),
                            "grant-uri-permission" => Some(&mut declaration.grants),
                            "path-permission" => Some(&mut declaration.paths),
                            _ => None,
                        };
                        let filter = name == "intent-filter"
                            || stack.get(3).is_some_and(|tag| tag == "intent-filter");
                        if let Some(list) = list {
                            list.push(attributes.clone());
                        } else if !filter {
                            declaration.other_children = true;
                        }
                    }
                }
                if stack.len() == 3
                    && let Some(service) = parent.and_then(|tag| manifest.declared.last_of(tag))
                {
                    match name.as_str() {
                        "meta-data" => service.metadata.push(attributes.clone()),
                        "intent-filter" => {
                            service.filters.push(ServiceFilter::new(attributes));
                        }
                        _ => {}
                    }
                }
                if stack.len() == 4
                    && parent == Some("intent-filter")
                    && let Some(filter) = (manifest.declared.last_of(&stack[2]))
                        .and_then(|service| service.filters.last_mut())
                {
                    match name.as_str() {
                        "action" => filter.actions.extend(string(attributes, NAME)),
                        "category" => filter.categories.extend(string(attributes, NAME)),
                        _ => filter.data = true,
                    }
                }
                if activity.is_some() {
                    // Intent filters do not change ActivityInfo, and makeAlias
                    // does not inherit them. No URI matching or implicit routing.
                    let simple = match (stack.len(), parent, name.as_str()) {
                        (3, Some("activity" | "activity-alias"), "intent-filter") => {
                            explicit_action = false;
                            filter_data = false;
                            // A label or icon describes the match. Priority and
                            // order rank the matches of this filter alone, and an
                            // explicit launch reads no filter.
                            filter_ranked = attributes.iter().any(|a| {
                                matches!(a.name.as_str(), "priority" | "order")
                                    || matches!(a.resource_id, Some(0x0101_001c))
                            });
                            true
                        }
                        (3, Some("activity" | "activity-alias"), "meta-data") => {
                            activity_metadata.push(attributes.clone());
                            true
                        }
                        (4, Some("intent-filter"), "action" | "category") => {
                            explicit_action |= name == "action";
                            attributes.len() == 1 && string(attributes, NAME).is_some()
                        }
                        (4, Some("intent-filter"), "data") => {
                            // Data declarations do not participate in an explicit
                            // same-UID launch. URI grants and matching stay separate.
                            filter_data = true;
                            !attributes.is_empty()
                        }
                        _ => false,
                    };
                    if !simple {
                        explicit_attrs = None;
                        launcher_attrs = None;
                    }
                }
                if stack.get(1).is_some_and(|tag| tag == "queries") {
                    let inside = &stack[2..];
                    manifest.declared.queries.read(inside, name, attributes)?;
                }
                match (parent, name.as_str()) {
                    (None, "manifest") => {
                        manifest.declared.manifest = attributes.clone();
                        package = plain(attributes, "package");
                        manifest.split = plain(attributes, "split");
                        manifest.version_code = int(attributes, VERSION_CODE);
                        manifest.version_name = string(attributes, VERSION_NAME);
                        manifest.shared_user_id = string(attributes, SHARED_USER_ID);
                    }
                    (Some("manifest"), "uses-permission") => {
                        if let Some(permission) = string(attributes, NAME) {
                            manifest.permissions.push(permission);
                        }
                        manifest
                            .declared
                            .uses_permissions
                            .push((name.clone(), attributes.clone()));
                    }
                    (Some("manifest"), "uses-permission-sdk-23" | "uses-permission-sdk-m") => {
                        manifest
                            .declared
                            .uses_permissions
                            .push((name.clone(), attributes.clone()));
                    }
                    (Some("manifest"), "uses-configuration") if stack.len() == 1 => {
                        manifest
                            .declared
                            .uses_configurations
                            .push(attributes.clone());
                    }
                    (Some("manifest"), "uses-feature") if stack.len() == 1 => {
                        manifest.declared.uses_features.push(attributes.clone());
                    }
                    (Some("manifest"), "feature-group") if stack.len() == 1 => {
                        manifest
                            .declared
                            .feature_groups
                            .push(FeatureGroupDeclaration::default());
                    }
                    (Some("feature-group"), "uses-feature") if stack.len() == 2 => {
                        if let Some(group) = manifest.declared.feature_groups.last_mut() {
                            group.features.push(attributes.clone());
                        }
                    }
                    (Some("feature-group"), _) if stack.len() == 2 => {
                        if let Some(group) = manifest.declared.feature_groups.last_mut() {
                            group.other_child = true;
                        }
                    }
                    (Some("uses-configuration" | "uses-feature"), _) => {
                        manifest.declared.config_unmodelled = true;
                    }
                    (Some("manifest"), "original-package" | "adopt-permissions")
                        if stack.len() == 1 =>
                    {
                        manifest.declared.has_migration = true;
                    }
                    (Some("manifest"), "permission-tree") => {
                        manifest.declared.permission_trees.push(attributes.clone());
                    }
                    (Some("manifest"), "permission") => {
                        manifest.declared.permissions.push(attributes.clone());
                    }
                    (
                        Some(
                            "uses-permission" | "uses-permission-sdk-23" | "uses-permission-sdk-m",
                        ),
                        child,
                    ) if stack.len() == 2 => {
                        manifest
                            .declared
                            .unmodelled
                            .push(format!("<uses-permission>/<{child}>"));
                    }
                    (
                        Some("service" | "provider" | "activity" | "activity-alias" | "receiver"),
                        "property",
                    ) if stack.len() == 3 => {
                        manifest.declared.component_properties = true;
                    }
                    (Some("manifest"), "application") => {
                        if manifest.declared.application.is_some() {
                            return Err("mais de um <application>".into());
                        }
                        manifest.declared.application = Some(attributes.clone());
                        manifest.declared.search = Some(SearchDeclarations {
                            application: SearchMetadata::empty(),
                            activities: Vec::new(),
                        });
                        manifest.processes.extend(process(attributes));
                    }
                    (Some("manifest"), "supports-screens") => {
                        manifest.declared.supports_screens = Some(attributes.clone());
                    }
                    (Some("application"), "meta-data") if stack.len() == 2 => {
                        manifest
                            .declared
                            .application_metadata
                            .push(attributes.clone());
                        manifest
                            .declared
                            .search
                            .as_mut()
                            .ok_or("metadata sem aplicação")?
                            .application
                            .observe(attributes);
                    }
                    (Some("application"), "uses-library") if stack.len() == 2 => {
                        manifest
                            .declared
                            .requested_java_libraries
                            .push(attributes.clone());
                    }
                    (Some("application"), "uses-native-library") if stack.len() == 2 => {
                        manifest.declared.native_libraries.push(attributes.clone());
                    }
                    (Some("application"), "library") if stack.len() == 2 => {
                        manifest
                            .declared
                            .provided_java_libraries
                            .push(attributes.clone());
                    }
                    (Some("application"), "processes") if stack.len() == 2 => {
                        manifest.declared.has_processes = true;
                    }
                    (Some("application"), "property") if stack.len() == 2 => {
                        manifest
                            .declared
                            .application_properties
                            .push(attributes.clone());
                    }
                    (Some("uses-library" | "library"), child) if stack.len() == 3 => {
                        manifest
                            .declared
                            .unmodelled
                            .push(format!("<shared-library>/<{child}>"));
                    }
                    (Some("application"), "profileable") if stack.len() == 2 => {
                        manifest.declared.profileable.push(attributes.clone());
                    }
                    (Some(parent @ ("manifest" | "application")), child)
                        if stack.len() == 1 + usize::from(parent == "application")
                            && UNMODELLED.contains(&(parent, child)) =>
                    {
                        manifest
                            .declared
                            .unmodelled
                            .push(format!("<{parent}>/<{child}>"));
                    }
                    (Some("application"), "service" | "provider" | "receiver")
                        if stack.len() == 2 =>
                    {
                        manifest.processes.extend(process(attributes));
                        match name.as_str() {
                            "service" => {
                                manifest.services += 1;
                                manifest.declared.private_services.push(ServiceDeclaration {
                                    attributes: attributes.clone(),
                                    ..Default::default()
                                });
                                let mut names = attributes
                                    .iter()
                                    .filter_map(|a| find(std::slice::from_ref(a), NAME));
                                if let (Some(Value::Str(name)), None) = (names.next(), names.next())
                                    && !name.is_empty()
                                {
                                    manifest.declared.service_names.push(name.clone());
                                }
                            }
                            "provider" => {
                                manifest.providers += 1;
                                if !capture_provider {
                                    manifest
                                        .declared
                                        .private_providers
                                        .push(ProviderDeclaration {
                                            attributes: attributes.clone(),
                                            ..Default::default()
                                        });
                                }
                                if let Some(out) = provider.take() {
                                    out.clone_from(attributes);
                                }
                            }
                            _ => {
                                manifest.receivers += 1;
                                (manifest.declared.private_receivers).push(ServiceDeclaration {
                                    attributes: attributes.clone(),
                                    ..Default::default()
                                });
                            }
                        }
                    }
                    (Some("provider"), _) if capture_provider && stack.len() == 3 => {
                        return Err("filho de provider não suportado".into());
                    }
                    (None, other) => return Err(format!("raiz `{other}`; esperado `manifest`")),
                    (Some("manifest"), "uses-sdk") => {
                        manifest.min_sdk = sdk(attributes, MIN_SDK);
                        manifest.target_sdk = sdk(attributes, TARGET_SDK);
                    }
                    (Some("application"), "activity" | "activity-alias") if stack.len() == 2 => {
                        let name_attr = string(attributes, NAME)
                            .ok_or_else(|| format!("<{name}> sem android:name"))?;
                        manifest.processes.extend(process(attributes));
                        activity = Some(ActivityDeclaration {
                            name: name_attr,
                            is_alias: name == "activity-alias",
                            enabled: !matches!(find(attributes, ENABLED), Some(Value::Bool(false))),
                            target_activity: string(attributes, TARGET_ACTIVITY),
                        });
                        activity_search = SearchMetadata::empty();
                        activity_metadata = Vec::new();
                        activity_is_launcher = false;
                        launcher_attrs = Some(attributes);
                        explicit_attrs = Some(attributes);
                        filtered = false;
                        // Read only for a filter, which exports by default.
                        activity_exported = !matches!(
                            find(attributes, EXPORTED),
                            Some(Value::Bool(false) | Value::Int(0))
                        );
                    }
                    (Some("activity" | "activity-alias"), "meta-data") if stack.len() == 3 => {
                        activity_search.observe(attributes);
                    }
                    (Some("activity" | "activity-alias"), "intent-filter") if stack.len() == 3 => {
                        let auto = AndroidAttr {
                            name: "autoVerify",
                            id: 0x0101_04ee,
                        };
                        manifest.declared.auto_verify |= !matches!(
                            find(attributes, auto),
                            None | Some(Value::Bool(false) | Value::Int(0))
                        );
                        filter = (false, false);
                        const PRIORITY: u32 = 0x0101_001c;
                        manifest.declared.activity_filters.push(
                            super::super::intent_filter::ActivityFilter {
                                activity: manifest.activity_declarations.len(),
                                exported: activity_exported,
                                narrowed: (attributes.iter())
                                    .any(|a| a.resource_id == Some(PRIORITY)),
                                ..Default::default()
                            },
                        );
                        described = attributes
                            .iter()
                            .any(|a| find(std::slice::from_ref(a), auto).is_none());
                    }
                    (Some("intent-filter"), "action") if stack.len() == 4 => {
                        let action = string(attributes, NAME);
                        if activity.is_some()
                            && let Some(filter) = manifest.declared.activity_filters.last_mut()
                        {
                            filter.actions.extend(action.clone());
                        }
                        filter.0 |= action.as_deref() == Some(ACTION_MAIN);
                        if activity.is_some()
                            && !manifest.declared.activity_actions.contains(&action)
                        {
                            manifest.declared.activity_actions.push(action);
                        }
                    }
                    (Some("intent-filter"), "category") if stack.len() == 4 => {
                        let category = string(attributes, NAME);
                        if activity.is_some()
                            && let Some(filter) = manifest.declared.activity_filters.last_mut()
                        {
                            filter.categories.extend(category.clone());
                        }
                        filter.1 |= category.as_deref() == Some(CATEGORY_LAUNCHER);
                        manifest.declared.info_category |=
                            category.as_deref() == Some(CATEGORY_INFO);
                    }
                    (Some("intent-filter"), "data") if stack.len() == 4 && activity.is_some() => {
                        if let Some(filter) = manifest.declared.activity_filters.last_mut() {
                            filter.add_data(attributes);
                        }
                    }
                    _ => {}
                }
                stack.push(name.clone());
            }
            Event::End { name } => {
                if stack.pop().as_deref() != Some(name.as_str()) {
                    return Err(format!("fechamento de `{name}` fora de ordem"));
                }
                if name == "intent-filter"
                    && stack.len() == 3
                    && matches!(stack[2].as_str(), "activity" | "activity-alias")
                {
                    // r1 warns of a filter without actions and goes on as if it
                    // was not there (ParsedMainComponentUtils).
                    filtered |= explicit_action;
                    if !explicit_action {
                        manifest.declared.activity_filters.pop();
                    }
                }
                match name.as_str() {
                    "intent-filter" if stack.len() == 3 && filter == (true, true) => {
                        activity_is_launcher = true;
                        manifest.declared.launcher_filter_described |= described;
                        // MAIN without data does not match a filter with it.
                        if filter_data || filter_ranked {
                            launcher_attrs = None;
                        }
                    }
                    "activity" | "activity-alias" if stack.len() == 2 => {
                        if let Some(declaration) = activity.take() {
                            manifest.declared.launchers +=
                                usize::from(activity_is_launcher && declaration.enabled);
                            // getLaunchIntentForPackage takes the first of equal
                            // matches. Another entry is a component of its own.
                            let selected = activity_is_launcher
                                && declaration.enabled
                                && manifest.launcher_activity.is_none();
                            if selected {
                                manifest.launcher_activity = Some(declaration.name.clone());
                                if declaration.is_alias {
                                    manifest.declared.launcher_alias = alias_pair(
                                        package.as_deref(),
                                        launcher_attrs.map(Vec::as_slice),
                                        &targets,
                                    );
                                } else {
                                    manifest.declared.launcher = launcher_attrs.cloned();
                                }
                            }
                            let legacy_filtered = filtered
                                && manifest
                                    .target_sdk
                                    .as_deref()
                                    .and_then(|s| s.parse::<i32>().ok())
                                    .is_some_and(|sdk| sdk < 31);
                            if !selected
                                && let Some(attrs) = explicit_attrs
                                // Without filters it is private by default. Prior to API 31,
                                // an activity with intent-filters and omitted exported is legal.
                                && match find(attrs, EXPORTED) {
                                    Some(Value::Bool(_)) => true,
                                    None => !filtered || legacy_filtered,
                                    _ => false,
                                }
                            {
                                let kept = match declaration.is_alias {
                                    true => &mut manifest.declared.aliases,
                                    false => &mut manifest.declared.explicit_activities,
                                };
                                kept.push((manifest.activity_declarations.len(), attrs.clone()));
                            }
                            if !declaration.is_alias
                                && let Some(attrs) = launcher_attrs
                                && manifest.launcher_activity.is_none()
                            {
                                targets.push(attrs);
                            }
                            manifest.activity_declarations.push(declaration);
                            manifest
                                .declared
                                .activity_metadata
                                .push(std::mem::take(&mut activity_metadata));
                            manifest
                                .declared
                                .search
                                .as_mut()
                                .ok_or("atividade sem aplicação")?
                                .activities
                                .push(std::mem::replace(
                                    &mut activity_search,
                                    SearchMetadata::empty(),
                                ));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    if !stack.is_empty() {
        return Err("elementos sem fechamento".into());
    }

    manifest.package = package.ok_or("manifesto sem atributo `package`")?;
    if !(platform && manifest.package == "android") && !is_package_name(&manifest.package) {
        return Err(format!("nome de pacote inválido `{}`", manifest.package));
    }
    manifest.launcher_activity = manifest
        .launcher_activity
        .map(|name| qualify(&manifest.package, &name));
    for service in &mut manifest.declared.service_names {
        *service = qualify(&manifest.package, service);
    }
    for activity in &mut manifest.activity_declarations {
        activity.name = qualify(&manifest.package, &activity.name);
        activity.target_activity = activity
            .target_activity
            .take()
            .map(|name| qualify(&manifest.package, &name));
    }
    manifest.activities = manifest.activity_declarations.len();
    Ok(manifest)
}
