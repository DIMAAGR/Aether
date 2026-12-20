//! ParsedActivityUtils and PackageInfoUtils for the direct launcher.
use super::*;
use crate::android::package::parcel_info::{ActivityInfo, ComponentInfo};

const EXPORTED: AndroidAttr = attr("exported", 0x0101_0010);
const DOCUMENT_MODE: AndroidAttr = attr("documentLaunchMode", 0x0101_0445);

pub(crate) fn launcher_info(
    manifest: &Manifest,
    app: &ApplicationInfo,
    low_ram: bool,
) -> io::Result<ActivityInfo> {
    let name = manifest
        .launcher_activity
        .as_deref()
        .ok_or_else(|| invalid("missing launcher"))?;
    let attributes = manifest
        .declared
        .launcher
        .as_deref()
        .ok_or_else(|| unsupported("requires one direct launcher with a plain filter"))?;
    let element = Element {
        tag: "activity",
        attributes,
    };
    let supported = [
        NAME,
        ENABLED,
        EXPORTED,
        DOCUMENT_MODE,
        THEME,
        HARDWARE_ACCELERATED,
    ];
    if supported
        .iter()
        .filter(|&&a| element.value(a).is_some())
        .count()
        != attributes.len()
    {
        return Err(unsupported("unknown or duplicate launcher attribute"));
    }
    if app.item.package_name.as_deref() != Some(manifest.package.as_str())
        || class_name(&manifest.package, element.string(NAME)?).as_deref() != Some(name)
        || manifest
            .activity_declarations
            .iter()
            .filter(|a| a.name == name)
            .count()
            != 1
        || !app.enabled
        || !element.bool(true, ENABLED)?
        || !element.bool(false, EXPORTED)?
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
        permission: app.permission.clone(),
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
