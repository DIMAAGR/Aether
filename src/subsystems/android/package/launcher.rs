//! ParsedActivityUtils and PackageInfoUtils for direct and aliased launchers.
use super::*;
use crate::android::package::parcel_info::{ActivityInfo, ComponentInfo};

use crate::android::package::manifest::{EXPORTED, TARGET_ACTIVITY};
pub(super) use crate::core::constants::android::manifest::VISIBLE_TO_INSTANT_APPS;
use crate::core::constants::android::manifest::{
    self as attrs, ALLOW_TASK_REPARENTING, CLEAR_TASK_ON_LAUNCH, CONFIG_CHANGES, DOCUMENT_MODE,
    EXCLUDE_FROM_RECENTS, FINISH_ON_TASK_LAUNCH, LAUNCH_MODE, NO_HISTORY, PARENT_ACTIVITY,
    SCREEN_ORIENTATION, SHOW_ON_LOCK_SCREEN, SOFT_INPUT_MODE, TURN_SCREEN_ON,
};
use crate::core::constants::android::manifest::{
    AUTO_REMOVE, COLOR_MODE, DIRECT_BOOT_AWARE, INHERIT_SHOW_WHEN_LOCKED, MAX_ASPECT_RATIO,
    MAX_RECENTS, MIN_ASPECT_RATIO, PERSISTABLE_MODE, PICTURE_IN_PICTURE, RECREATE_ON,
    ROTATION_ANIMATION, UI_OPTIONS,
};

/// Attributes that are only a bit of `ActivityInfo.flags`, false by default.
const FLAGS: [(AndroidAttr, i32); 21] = [
    (attrs::MULTIPROCESS, 0x0001),
    (FINISH_ON_TASK_LAUNCH, 0x0002),
    (CLEAR_TASK_ON_LAUNCH, 0x0004),
    (attrs::ALWAYS_RETAIN_TASK_STATE, 0x0008),
    (attrs::STATE_NOT_NEEDED, 0x0010),
    (EXCLUDE_FROM_RECENTS, 0x0020),
    (NO_HISTORY, FLAG_NO_HISTORY),
    (attrs::FINISH_ON_CLOSE_SYSTEM_DIALOGS, 0x0100),
    // FLAG_SHOW_FOR_ALL_USERS, by either name.
    (SHOW_ON_LOCK_SCREEN, 0x0400),
    (attrs::SHOW_FOR_ALL_USERS, 0x0400),
    (attrs::IMMERSIVE, 0x0800),
    (attrs::RELINQUISH_TASK_IDENTITY, 0x1000),
    (AUTO_REMOVE, 0x2000),
    (attrs::RESUME_WHILE_PAUSING, 0x4000),
    (VISIBLE_TO_INSTANT_APPS, 0x0010_0000),
    (PICTURE_IN_PICTURE, 0x0040_0000),
    (attrs::SHOW_WHEN_LOCKED, 0x0080_0000),
    (TURN_SCREEN_ON, 0x0100_0000),
    (attrs::PREFER_MINIMAL_POST_PROCESSING, 0x0200_0000),
    (attrs::ALLOW_UNTRUSTED_ACTIVITY_EMBEDDING, 0x1000_0000),
    (attrs::ALLOW_EMBEDDED, i32::MIN),
];

/// What `project` reads of a direct activity besides `FLAGS`.
const ACTIVITY: &[AndroidAttr] = &[
    NAME,
    KNOWN_EMBEDDING_CERTS,
    ENABLED,
    EXPORTED,
    LABEL,
    ICON,
    ROUND_ICON,
    LAUNCH_MODE,
    DOCUMENT_MODE,
    SOFT_INPUT_MODE,
    THEME,
    HARDWARE_ACCELERATED,
    CONFIG_CHANGES,
    RECREATE_ON,
    PARENT_ACTIVITY,
    PROCESS,
    SCREEN_ORIENTATION,
    TASK_AFFINITY,
    ALLOW_TASK_REPARENTING,
    MAX_RECENTS,
    DIRECT_BOOT_AWARE,
    PERMISSION,
    RESIZEABLE_ACTIVITY,
    ON_BACK_INVOKED,
    UI_OPTIONS,
    PERSISTABLE_MODE,
    COLOR_MODE,
    ROTATION_ANIMATION,
    INHERIT_SHOW_WHEN_LOCKED,
    MAX_ASPECT_RATIO,
    MIN_ASPECT_RATIO,
];
/// The rest of `AndroidManifestActivity` in r1 that changes an answer, with
/// no model here yet.
const ACTIVITY_REFUSED: [AndroidAttr; 11] = [
    attrs::DESCRIPTION,
    attrs::BANNER,
    attrs::LOGO,
    attrs::SYSTEM_USER_ONLY,
    attrs::LOCK_TASK_MODE,
    attrs::ENABLE_VR_MODE,
    attrs::SPLIT_NAME,
    attrs::FORCE_QUERYABLE,
    attrs::ATTRIBUTION_TAGS,
    attrs::REQUIRED_DISPLAY_CATEGORY,
    attrs::REQUIRE_CONTENT_URI_PERMISSION_FROM_CALLER,
];
/// `ActivityInfo.FLAG_NO_HISTORY`.
pub(crate) const FLAG_NO_HISTORY: i32 = 0x0080;
/// Keys that change ActivityInfo itself, not only its Bundle.
const PARSER_METADATA: [&str; 5] = [
    "android.can_display_on_remote_devices",
    "android.supports_size_changes",
    "android.max_aspect",
    "android.min_aspect",
    "android.activity_window_layout_affinity",
];

#[path = "launcher/eligibility.rs"]
mod eligibility;
use eligibility::{check_activity, check_asked};
pub(super) use eligibility::{check_attributes, label};

/// What `AndroidManifestActivityAlias` has of an alias. The parser never
/// asks for anything else there, `launchMode` among them: the target decides.
fn check_alias(element: &Element<'_>, permission: bool) -> io::Result<()> {
    const READ: [AndroidAttr; 7] = [
        NAME,
        ENABLED,
        EXPORTED,
        TARGET_ACTIVITY,
        ICON,
        ROUND_ICON,
        LABEL,
    ];
    // They would change an answer, and have no model here yet.
    const REFUSED: [AndroidAttr; 7] = [
        attrs::DESCRIPTION,
        attrs::BANNER,
        attrs::LOGO,
        PARENT_ACTIVITY,
        attrs::ATTRIBUTION_TAGS,
        attrs::ALLOW_UNTRUSTED_ACTIVITY_EMBEDDING,
        KNOWN_EMBEDDING_CERTS,
    ];
    let (mut supported, mut refused) = (READ.to_vec(), REFUSED.to_vec());
    if permission {
        supported.push(PERMISSION);
    } else {
        refused.push(PERMISSION);
    }
    check_asked(element, &supported, &refused)
}

pub(crate) fn launcher_info(
    manifest: &Manifest,
    app: &ApplicationInfo,
    low_ram: bool,
) -> io::Result<ActivityInfo> {
    project(manifest, app, low_ram, None, 0)
}

/// Launcher pair or an explicit direct activity. User 0 has CE access.
/// The supported activity attributes exclude directBootAware overrides.
pub(crate) fn activity_info(
    manifest: &Manifest,
    app: &ApplicationInfo,
    low_ram: bool,
    class: &str,
    flags: i64,
) -> io::Result<Option<ActivityInfo>> {
    if app.private_flags & PRIVATE_FLAG_DIRECT_BOOT_AWARE != 0 {
        return Err(unsupported("direct boot aware application"));
    }
    let info = project(manifest, app, low_ram, Some(class), flags)?;
    let boot = flags & (MATCH_DIRECT_BOOT_UNAWARE | MATCH_DIRECT_BOOT_AWARE);
    Ok((boot != MATCH_DIRECT_BOOT_AWARE).then_some(info))
}

fn project(
    manifest: &Manifest,
    app: &ApplicationInfo,
    low_ram: bool,
    requested: Option<&str>,
    flags: i64,
) -> io::Result<ActivityInfo> {
    let name = manifest
        .launcher_activity
        .as_deref()
        .ok_or_else(|| invalid("missing launcher"))?;
    let unique = |class: &str| {
        let mut matches = manifest
            .activity_declarations
            .iter()
            .enumerate()
            .filter(|(_, a)| a.name == class);
        let entry = matches.next().ok_or_else(|| invalid("missing activity"))?;
        if matches.next().is_some() || !entry.1.enabled {
            return Err(invalid("ambiguous or disabled activity"));
        }
        Ok(entry)
    };
    let (launcher_index, launcher) = unique(name)?;
    // Android 15 r1 ParsingMainComponentUtils: components with an intent-filter
    // default android:exported to true when targetSdkVersion < 31 (S) and
    // require an explicit declaration on targetSdkVersion >= 31. Launcher
    // activities and launcher aliases always carry MAIN + LAUNCHER.
    let default_exported = app.target_sdk_version < 31;
    let mut component = launcher_index;
    let (attributes, target_activity, alias, direct_index) = match (
        &manifest.declared.launcher,
        &manifest.declared.launcher_alias,
    ) {
        (Some(attrs), None) if !launcher.is_alias => (attrs, None, None, launcher_index),
        (None, Some((alias, target))) if launcher.is_alias => {
            let entry = Element {
                tag: "activity-alias",
                attributes: alias,
            };
            check_alias(&entry, false)?;
            let dest = class_name(&manifest.package, entry.string(TARGET_ACTIVITY)?)
                .ok_or_else(|| invalid("missing alias target"))?;
            let (index, direct) = unique(&dest)?;
            if direct.is_alias
                || launcher.target_activity.as_ref() != Some(&dest)
                || class_name(&manifest.package, entry.string(NAME)?).as_deref() != Some(name)
                || !entry.bool(true, ENABLED)?
                || !entry.bool(default_exported, EXPORTED)?
            {
                return Err(invalid("unavailable launcher alias"));
            }
            (target, Some(dest), Some(entry), index)
        }
        _ => {
            return Err(unsupported(
                "launcher with an unsupported filter, child or target",
            ));
        }
    };
    let element = Element {
        tag: "activity",
        attributes,
    };
    check_activity(&element)?;
    // ParsedActivityImpl.makeAlias inherits launch policy, not exported,
    // enabled or permission. A private target remains private.
    if app.item.package_name.as_deref() != Some(manifest.package.as_str())
        || class_name(&manifest.package, element.string(NAME)?).as_deref()
            != Some(target_activity.as_deref().unwrap_or(name))
        || !app.enabled
        || !element.bool(true, ENABLED)?
        || (!element.bool(default_exported, EXPORTED)? && target_activity.is_none())
    {
        return Err(invalid("unavailable launcher or mismatched application"));
    }
    // The alias overrides what it declares. The rest comes from its target.
    let (alias_icon, alias_label) = match &alias {
        Some(entry) => (entry.resource(ICON)?, label(entry)?),
        None => (0, (0, None)),
    };
    // The launcher's target has already been checked in this manifest.
    // Look up any other explicit class once, after validating the launcher.
    let (name, target_activity, alias_icon, alias_label, exported, element) = match requested {
        Some(class) if class != name && target_activity.as_deref() != Some(class) => {
            let (index, entry) = unique(class)?;
            if entry.is_alias {
                return alias_info(manifest, app, low_ram, index, flags);
            }
            let (_, attributes) = manifest
                .declared
                .explicit_activities
                .iter()
                .find(|(i, _)| *i == index)
                .ok_or_else(|| unsupported("unsupported activity children"))?;
            let leaf = Element {
                tag: "activity",
                attributes,
            };
            check_activity(&leaf)?;
            component = index;
            if !leaf.bool(true, ENABLED)?
                || class_name(&manifest.package, leaf.string(NAME)?).as_deref() != Some(class)
            {
                return Err(invalid("unavailable direct activity"));
            }
            let default_exported = manifest
                .target_sdk
                .as_deref()
                .and_then(|s| s.parse::<i32>().ok())
                .is_some_and(|sdk| sdk < 31)
                && manifest
                    .declared
                    .activity_filters
                    .iter()
                    .any(|f| f.activity == index);
            (
                class,
                None,
                0,
                (0, None),
                leaf.bool(default_exported, EXPORTED)?,
                leaf,
            )
        }
        Some(class) if class != name => {
            component = direct_index;
            let exported = element.bool(false, EXPORTED)?;
            (class, None, 0, (0, None), exported, element)
        }
        _ => (
            name,
            target_activity,
            alias_icon,
            alias_label,
            true,
            element,
        ),
    };
    let icon = match alias_icon {
        0 => element.resource(ICON)?,
        icon => icon,
    };
    let (label_res, non_localized_label) = match alias_label {
        (0, None) => label(&element)?,
        label => label,
    };
    let declared_metadata = manifest
        .declared
        .activity_metadata
        .get(component)
        .ok_or_else(|| invalid("activity metadata inventory"))?;
    if declared_metadata.iter().any(|attributes| {
        matches!(find(attributes, NAME), Some(Value::Str(key)) if PARSER_METADATA.contains(&key.as_str()))
    }) {
        return Err(unsupported("metadata that changes the activity"));
    }
    let metadata = if flags & GET_META_DATA != 0 {
        app_metadata::bundle(declared_metadata)?
    } else {
        None
    };
    // ComponentParseUtils.buildTaskAffinityName.
    let task_affinity = match element.string(TASK_AFFINITY)? {
        None => app.task_affinity.clone(),
        Some(name) if name.is_empty() => None,
        Some(name) => Some(compound_name(&manifest.package, &name, "taskAffinity")?),
    };
    let screen_orientation = element.int(-1, SCREEN_ORIENTATION)?;
    if !(-1..=14).contains(&screen_orientation) {
        return Err(invalid("screenOrientation"));
    }
    let launch_mode = element.int(0, LAUNCH_MODE)?;
    // singleInstancePerTask, 4, may live in more than one task.
    if !matches!(launch_mode, 0..=3) {
        return Err(unsupported("launchMode"));
    }
    let document_launch_mode = element.int(0, DOCUMENT_MODE)?;
    if !(0..=3).contains(&document_launch_mode) {
        return Err(invalid("documentLaunchMode"));
    }
    // getActivityResizeMode: the attribute comes before the application.
    let resize_mode = if element.value(RESIZEABLE_ACTIVITY).is_some() {
        2 * i32::from(element.bool(false, RESIZEABLE_ACTIVITY)?)
    } else if app.private_flags & PRIVATE_FLAG_RESIZEABLE_VIA_SDK_VERSION != 0 {
        1
    } else if app.private_flags & PRIVATE_FLAG_RESIZEABLE != 0 {
        2
    } else if app.private_flags & PRIVATE_FLAG_UNRESIZEABLE != 0 {
        0
    } else {
        return Err(unsupported("legacy launcher resize policy"));
    };
    let mut flags = 0x10000; // FLAG_CAN_DISPLAY_ON_REMOTE_DEVICES without metadata overrides
    if element.bool(
        app.flags & FLAG_HARDWARE_ACCELERATED != 0,
        HARDWARE_ACCELERATED,
    )? {
        flags |= 0x0200;
    }
    if element.bool(
        app.flags & FLAG_ALLOW_TASK_REPARENTING != 0,
        ALLOW_TASK_REPARENTING,
    )? {
        flags |= 0x0040;
    }
    for (attribute, flag) in FLAGS {
        if element.bool(false, attribute)? {
            flags |= flag;
        }
    }
    let mut private_flags = 1 << 1; // PRIVATE_FLAG_HOME_TRANSITION_SOUND
    if element.bool(false, INHERIT_SHOW_WHEN_LOCKED)? {
        private_flags |= 1; // FLAG_INHERIT_SHOW_WHEN_LOCKED
    }
    // setMaxAspectRatio and setMinAspectRatio do nothing for a window that
    // can be resized. The others have no model here.
    let bounded = [MAX_ASPECT_RATIO, MIN_ASPECT_RATIO].map(|a| element.value(a).is_some());
    if resize_mode == 0 && bounded.contains(&true) {
        return Err(unsupported("aspect ratio of an unresizeable activity"));
    }
    if element.value(ON_BACK_INVOKED).is_some() {
        // PRIVATE_FLAG_ENABLE and DISABLE_ON_BACK_INVOKED_CALLBACK.
        private_flags |= if element.bool(false, ON_BACK_INVOKED)? {
            1 << 2
        } else {
            1 << 3
        };
    }
    Ok(ActivityInfo {
        component: ComponentInfo {
            item: ItemInfo {
                name: Some(name.to_owned()),
                icon,
                label_res,
                non_localized_label,
                metadata,
                package_name: Some(manifest.package.clone()),
                show_user_icon: USER_NULL,
                ..ItemInfo::default()
            },
            application: app.clone(),
            process_name: component_process(manifest, app, &element)?,
            attribution_tags: Some(Vec::new()),
            enabled: true,
            exported,
            direct_boot_aware: element.bool(false, DIRECT_BOOT_AWARE)?,
            ..ComponentInfo::default()
        },
        theme: element.resource(THEME)?,
        launch_mode,
        document_launch_mode,
        permission: if target_activity.is_none() {
            element
                .string(PERMISSION)?
                .or_else(|| app.permission.clone())
        } else {
            None
        },
        target_activity,
        task_affinity,
        flags,
        private_flags,
        screen_orientation,
        parent_activity_name: class_name(&manifest.package, element.string(PARENT_ACTIVITY)?),
        soft_input_mode: element.int(0, SOFT_INPUT_MODE)?,
        // getActivityConfigChanges: CONFIG_MCC and CONFIG_MNC unless asked for.
        config_changes: element.int(0, CONFIG_CHANGES)? | (!element.int(0, RECREATE_ON)? & 3),
        ui_options: element.int(app.ui_options, UI_OPTIONS)?,
        persistable_mode: element.int(0, PERSISTABLE_MODE)?,
        color_mode: element.int(0, COLOR_MODE)?,
        max_recents: element.int((if low_ram { 36 } else { 48 }) / 6, MAX_RECENTS)?,
        resize_mode,
        rotation_animation: element.int(-1, ROTATION_ANIMATION)?,
        known_embedding_certs: Some(embedding_certs(manifest, &element)?),
        ..ActivityInfo::default()
    })
}

/// `ParsingUtils.parseKnownActivityEmbeddingCerts`, in the upper case that
/// `ActivityInfo` keeps. Aether embeds no activity in another app: the list
/// is what the app declared, and gives nobody anything.
fn embedding_certs(manifest: &Manifest, element: &Element<'_>) -> io::Result<Vec<String>> {
    let certs = match element.value(KNOWN_EMBEDDING_CERTS) {
        None => return Ok(Vec::new()),
        Some(Value::Str(one)) if !one.is_empty() => vec![one.clone()],
        Some(Value::Reference(id)) => (manifest.declared.embedding_certs.iter())
            .find(|(known, _)| known == id)
            .map(|(_, certs)| certs.clone())
            .unwrap_or_default(),
        Some(_) => Vec::new(),
    };
    if certs.is_empty() {
        return Err(invalid("knownActivityEmbeddingCerts"));
    }
    let mut certs: Vec<_> = certs.iter().map(|one| one.to_uppercase()).collect();
    certs.sort_unstable();
    certs.dedup();
    Ok(certs)
}

/// `ParsedActivityUtils.parseActivityAlias`: a name of its own, with its own
/// export policy and permission, for an Activity declared in this package.
fn alias_info(
    manifest: &Manifest,
    app: &ApplicationInfo,
    low_ram: bool,
    index: usize,
    flags: i64,
) -> io::Result<ActivityInfo> {
    let (_, attributes) = (manifest.declared.aliases.iter())
        .find(|(at, _)| *at == index)
        .ok_or_else(|| unsupported("unsupported alias children"))?;
    let entry = Element {
        tag: "activity-alias",
        attributes,
    };
    check_alias(&entry, true)?;
    let name = class_name(&manifest.package, entry.string(NAME)?)
        .filter(|name| *name == manifest.activity_declarations[index].name)
        .ok_or_else(|| invalid("alias name"))?;
    let target = class_name(&manifest.package, entry.string(TARGET_ACTIVITY)?)
        .ok_or_else(|| invalid("missing alias target"))?;
    let direct = |a: &&crate::android::package::manifest::ActivityDeclaration| a.name == target;
    let found = manifest.activity_declarations.iter().find(direct);
    if !entry.bool(true, ENABLED)? || found.is_none_or(|a| a.is_alias) {
        return Err(invalid("unavailable alias"));
    }
    let filtered = (manifest.declared.activity_filters.iter()).any(|f| f.activity == index);
    let exported = entry.bool(app.target_sdk_version < 31 && filtered, EXPORTED)?;
    let mut info = project(manifest, app, low_ram, Some(&target), flags)?;
    let item = &mut info.component.item;
    item.name = Some(name);
    match entry.resource(ICON)? {
        0 => {}
        icon => item.icon = icon,
    }
    match label(&entry)? {
        (0, None) => {}
        label => (item.label_res, item.non_localized_label) = label,
    }
    item.metadata = match (flags & GET_META_DATA != 0)
        .then(|| manifest.declared.activity_metadata.get(index))
        .flatten()
    {
        Some(own) => app_metadata::bundle(own)?,
        None => None,
    };
    info.component.exported = exported;
    info.permission = entry.string(PERMISSION)?.filter(|name| !name.is_empty());
    info.target_activity = Some(target);
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subsystems::android::package::axml::Attribute;

    fn bool_attr(name: &'static str, resource_id: u32, value: bool) -> Attribute {
        Attribute {
            name: name.into(),
            namespace: Some("http://schemas.android.com/apk/res/android".into()),
            resource_id: Some(resource_id),
            value: Value::Bool(value),
        }
    }

    #[test]
    fn an_activity_is_read_only_for_what_android_reads_there() {
        let check = |name: &'static str, id: u32, times: usize| {
            let attributes = vec![bool_attr(name, id, true); times];
            let element = Element {
                tag: "activity",
                attributes: &attributes,
            };
            check_activity(&element).map_err(|e| e.to_string())
        };
        assert!(check("targetActivity", 0x0101_0202, 1).is_ok());
        assert!(check("fromTheFuture", 0x0101_0999, 1).is_ok());
        for times in [1, 2] {
            assert!(check("fitsSystemWindows", 0x0101_00dd, times).is_ok());
        }
        assert!(check("immersive", 0x0101_02c0, 1).is_ok());
        assert!(check("immersive", 0x0101_02c0, 2).is_err());
        assert!(
            check("logo", 0x0101_02be, 1)
                .unwrap_err()
                .contains("android:logo")
        );
        for (index, (a, _)) in FLAGS.iter().enumerate() {
            assert!(FLAGS[index + 1..].iter().all(|(b, _)| a.id != b.id));
            assert!(
                ACTIVITY
                    .iter()
                    .chain(&ACTIVITY_REFUSED)
                    .all(|b| a.id != b.id)
            );
        }
        // Where the whole list of r1 is not known here, what is odd is refused.
        let odd = [bool_attr("noSuchAttr", 0x0101_ffff, true)];
        let odd = Element {
            tag: "service",
            attributes: &odd,
        };
        assert!(check_attributes(&odd, ACTIVITY).is_err());
    }

    #[test]
    fn an_alias_is_read_only_for_what_android_reads_there() {
        let check = |attributes: &[Attribute], permission| {
            let entry = Element {
                tag: "activity-alias",
                attributes,
            };
            check_alias(&entry, permission).map_err(|e| e.to_string())
        };
        let exported = bool_attr("exported", 0x0101_0010, true);
        let launch_mode = bool_attr("launchMode", 0x0101_001d, true);
        let guard = bool_attr("permission", 0x0101_0006, true);
        assert!(check(&[exported.clone(), launch_mode], false).is_ok());
        assert!(check(std::slice::from_ref(&guard), true).is_ok());
        assert!(check(&[guard], false).is_err());
        assert!(check(&[exported.clone(), exported], false).is_err());
        let logo = check(&[bool_attr("logo", 0x0101_02be, true)], false);
        assert!(logo.unwrap_err().contains("android:logo"));
    }

    #[test]
    fn launcher_exported_default_follows_target_sdk_31_rule() {
        let mut manifest = Manifest::default();
        manifest.package = "dev.aether.legacy".into();
        manifest.launcher_activity = Some("dev.aether.legacy.MainActivity".into());
        manifest.activity_declarations.push(
            crate::subsystems::android::package::manifest::ActivityDeclaration {
                name: "dev.aether.legacy.MainActivity".into(),
                enabled: true,
                is_alias: false,
                target_activity: None,
            },
        );
        manifest.declared.activity_metadata.push(Vec::new());
        let name_attr = Attribute {
            name: "name".into(),
            namespace: Some("http://schemas.android.com/apk/res/android".into()),
            resource_id: Some(NAME.id),
            value: Value::Str(".MainActivity".into()),
        };
        manifest.declared.launcher = Some(vec![name_attr.clone()]);

        let mut app = ApplicationInfo {
            item: ItemInfo {
                package_name: Some("dev.aether.legacy".into()),
                ..ItemInfo::default()
            },
            enabled: true,
            target_sdk_version: 30,
            private_flags: PRIVATE_FLAG_RESIZEABLE_VIA_SDK_VERSION,
            ..ApplicationInfo::default()
        };

        // targetSdk 30 with omitted android:exported defaults to exported=true.
        let info = launcher_info(&manifest, &app, false).unwrap();
        assert!(info.component.exported);

        // targetSdk 31 with omitted android:exported must still be refused.
        app.target_sdk_version = 31;
        assert!(launcher_info(&manifest, &app, false).is_err());

        // Explicit android:exported="false" is refused even on targetSdk 30.
        app.target_sdk_version = 30;
        manifest.declared.launcher =
            Some(vec![name_attr, bool_attr("exported", EXPORTED.id, false)]);
        assert!(launcher_info(&manifest, &app, false).is_err());
    }

    #[test]
    fn embedding_certs_are_what_the_app_declared() {
        let mut manifest = Manifest::default();
        let read = |manifest: &Manifest, value: Option<Value>| {
            let attributes: Vec<_> = (value.into_iter())
                .map(|value| Attribute {
                    name: "knownActivityEmbeddingCerts".into(),
                    namespace: Some("http://schemas.android.com/apk/res/android".into()),
                    resource_id: Some(KNOWN_EMBEDDING_CERTS.id),
                    value,
                })
                .collect();
            let element = Element {
                tag: "activity",
                attributes: &attributes,
            };
            embedding_certs(manifest, &element).ok()
        };
        let list = Some(Value::Reference(0x7f03_0004));
        assert_eq!(read(&manifest, None), Some(vec![]));
        assert_eq!(
            read(&manifest, Some(Value::Str("ab12".into()))),
            Some(vec!["AB12".into()])
        );
        assert_eq!(read(&manifest, Some(Value::Str(String::new()))), None);
        assert_eq!(
            read(&manifest, list.clone()),
            None,
            "a list that could not be read"
        );
        manifest.declared.embedding_certs =
            vec![(0x7f03_0004, vec!["cd".into(), "ab".into(), "CD".into()])];
        assert_eq!(read(&manifest, list), Some(vec!["AB".into(), "CD".into()]));
    }
}
