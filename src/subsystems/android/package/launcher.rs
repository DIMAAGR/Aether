//! ParsedActivityUtils and PackageInfoUtils for direct and aliased launchers.
use super::*;
use crate::android::package::parcel_info::{ActivityInfo, ComponentInfo};

const EXPORTED: AndroidAttr = attr("exported", 0x0101_0010);
const DOCUMENT_MODE: AndroidAttr = attr("documentLaunchMode", 0x0101_0445);

fn check_attributes(element: &Element<'_>, supported: &[AndroidAttr]) -> io::Result<()> {
    if supported
        .iter()
        .filter(|&&a| element.value(a).is_some())
        .count()
        != element.attributes.len()
    {
        return Err(unsupported("unknown or duplicate launcher attribute"));
    }
    Ok(())
}

pub(crate) fn launcher_info(
    manifest: &Manifest,
    app: &ApplicationInfo,
    low_ram: bool,
) -> io::Result<ActivityInfo> {
    let name = manifest
        .launcher_activity
        .as_deref()
        .ok_or_else(|| invalid("missing launcher"))?;
    let unique = |class: &str| {
        let mut matches = manifest
            .activity_declarations
            .iter()
            .filter(|a| a.name == class);
        let entry = matches.next().ok_or_else(|| invalid("missing activity"))?;
        if matches.next().is_some() || !entry.enabled {
            return Err(invalid("ambiguous or disabled activity"));
        }
        Ok(entry)
    };
    let launcher = unique(name)?;
    let (attributes, target_activity, icon) = match (
        &manifest.declared.launcher,
        &manifest.declared.launcher_alias,
    ) {
        (Some(attrs), None) if !launcher.is_alias => (attrs, None, 0),
        (None, Some((alias, target))) if launcher.is_alias => {
            use crate::android::package::manifest::TARGET_ACTIVITY;
            let entry = Element {
                tag: "activity-alias",
                attributes: alias,
            };
            check_attributes(
                &entry,
                &[NAME, ENABLED, EXPORTED, TARGET_ACTIVITY, ICON, ROUND_ICON],
            )?;
            let dest = class_name(&manifest.package, entry.string(TARGET_ACTIVITY)?)
                .ok_or_else(|| invalid("missing alias target"))?;
            if unique(&dest)?.is_alias
                || launcher.target_activity.as_ref() != Some(&dest)
                || class_name(&manifest.package, entry.string(NAME)?).as_deref() != Some(name)
                || !entry.bool(true, ENABLED)?
                || !entry.bool(false, EXPORTED)?
            {
                return Err(invalid("unavailable launcher alias"));
            }
            (target, Some(dest), entry.resource(ICON)?)
        }
        _ => {
            return Err(unsupported(
                "requires one launcher with a supported filter and target",
            ));
        }
    };
    let element = Element {
        tag: "activity",
        attributes,
    };
    check_attributes(
        &element,
        &[
            NAME,
            ENABLED,
            EXPORTED,
            DOCUMENT_MODE,
            THEME,
            HARDWARE_ACCELERATED,
        ],
    )?;
    // ParsedActivityImpl.makeAlias inherits launch policy, not exported,
    // enabled or permission. A private target remains private.
    if app.item.package_name.as_deref() != Some(manifest.package.as_str())
        || class_name(&manifest.package, element.string(NAME)?).as_deref()
            != Some(target_activity.as_deref().unwrap_or(name))
        || !app.enabled
        || !element.bool(true, ENABLED)?
        || (!element.bool(false, EXPORTED)? && target_activity.is_none())
    {
        return Err(invalid("unavailable launcher or mismatched application"));
    }
    let document_launch_mode = element.int(0, DOCUMENT_MODE)?;
    if !(0..=3).contains(&document_launch_mode) {
        return Err(invalid("documentLaunchMode"));
    }
    let resize_mode = if app.private_flags & PRIVATE_FLAG_RESIZEABLE_VIA_SDK_VERSION != 0 {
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
    if app.flags & FLAG_ALLOW_TASK_REPARENTING != 0 {
        flags |= 0x0040;
    }
    Ok(ActivityInfo {
        component: ComponentInfo {
            item: ItemInfo {
                name: Some(name.to_owned()),
                icon,
                package_name: Some(manifest.package.clone()),
                show_user_icon: USER_NULL,
                ..ItemInfo::default()
            },
            application: app.clone(),
            process_name: app.process_name.clone(),
            attribution_tags: Some(Vec::new()),
            enabled: true,
            exported: true,
            ..ComponentInfo::default()
        },
        theme: element.resource(THEME)?,
        document_launch_mode,
        permission: if target_activity.is_none() {
            app.permission.clone()
        } else {
            None
        },
        target_activity,
        task_affinity: app.task_affinity.clone(),
        flags,
        private_flags: 1 << 1, // PRIVATE_FLAG_HOME_TRANSITION_SOUND
        screen_orientation: -1,
        config_changes: 1 | 2, // CONFIG_MCC | CONFIG_MNC
        ui_options: app.ui_options,
        max_recents: (if low_ram { 36 } else { 48 }) / 6,
        resize_mode,
        rotation_animation: -1,
        known_embedding_certs: Some(Vec::new()),
        ..ActivityInfo::default()
    })
}
