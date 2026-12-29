use super::*;

pub(super) fn parse_with_libraries(
    manifest: &Manifest,
    libraries: Option<&AbsentOptionalLibraries>,
) -> io::Result<Parsed> {
    // Admission takes no app with one. The platform has the UID of the system.
    if manifest.shared_user_id.is_some() && manifest.package != "android" {
        return Err(unsupported("sharedUserId is not modelled"));
    }
    parse_declarations_with_libraries(manifest, libraries)
}

pub(super) fn parse_declarations(manifest: &Manifest) -> io::Result<Parsed> {
    parse_declarations_with_libraries(manifest, None)
}

fn parse_declarations_with_libraries(
    manifest: &Manifest,
    libraries: Option<&AbsentOptionalLibraries>,
) -> io::Result<Parsed> {
    let resolved_libraries = if let Some(libraries) = libraries {
        libraries.check(manifest)?;
        libraries.resolved().to_vec()
    } else if manifest.has_requested_java_libraries() {
        return Err(unsupported("Java shared-library resolution missing"));
    } else {
        Vec::new()
    };
    if !manifest.declared.provided_java_libraries.is_empty() {
        // Validate every `<library android:name="..." />` declaration on the
        // provider package (Android 15 r1 ParsingPackageUtils); declaring a
        // dynamic shared library does not alter the provider's ApplicationInfo.
        manifest.provided_java_library_names()?;
    }
    if manifest.declared.has_migration {
        return Err(unsupported("application migration"));
    }
    if manifest.declared.has_processes {
        return Err(unsupported("application <processes>"));
    }
    super::super::authority::check_properties(manifest)?;
    let package = manifest.package.as_str();
    let declared = &manifest.declared;
    let base = parse_base(manifest)?;
    let long_version_code = base.version();
    let Base {
        root,
        app,
        screens,
        min_sdk,
        target_sdk,
        flags,
        private,
        profileable,
        backup_agent_name,
        version_code,
        version_code_major,
    } = base;
    let mut ext = 0;
    // ParsingPackageUtils.parseBaseApplication: the label is a literal or a
    // resource; a literal fills nonLocalizedLabel.
    let (label_res, non_localized_label) = match app.value(LABEL) {
        None => (0, None),
        Some(Value::Reference(id)) => (*id as i32, None),
        Some(Value::Str(label)) => (0, Some(label.clone())),
        Some(_) => return Err(unsupported("android:label of another type")),
    };
    let mut full_backup_content = 0;
    if flags & FLAG_ALLOW_BACKUP != 0 {
        // "false" is -1, "true" is 0, otherwise the resource.
        full_backup_content = match app.value(FULL_BACKUP_CONTENT) {
            None => 0,
            Some(Value::Reference(id)) => *id as i32,
            Some(Value::Bool(value)) => i32::from(*value) - 1,
            Some(_) => return Err(unsupported("android:fullBackupContent of another type")),
        };
    }
    let task_affinity = match app.string(TASK_AFFINITY)? {
        None => Some(package.to_owned()),
        Some(name) if name.is_empty() => None,
        Some(name) => Some(compound_name(package, &name, "taskAffinity")?),
    };
    let process_name = match app.string(PROCESS)? {
        None => package.to_owned(),
        Some(name) if name.is_empty() => package.to_owned(),
        Some(name) => compound_name(package, &name, "process")?,
    };
    if app.bool(false, CANT_SAVE_STATE)? && process_name != package {
        return Err(invalid(
            "cantSaveState applications can not use custom processes",
        ));
    }
    let class_loader_name = app.string(CLASS_LOADER)?;
    if class_loader_name.as_deref().is_some_and(|name| {
        !matches!(
            name,
            "dalvik.system.PathClassLoader" | "dalvik.system.DelegateLastClassLoader"
        )
    }) {
        return Err(invalid("invalid class loader name"));
    }
    let native_heap_zero_initialized = match app.value(NATIVE_HEAP_ZERO_INIT) {
        None => 0,
        Some(_) => i32::from(app.bool(false, NATIVE_HEAP_ZERO_INIT)?),
    };
    // Parcelling.BuiltIn.ForBoolean: 1 for null, 0 false, -1 true.
    let request_raw_external_storage_access = match app.value(RAW_EXTERNAL_STORAGE) {
        None => 1,
        Some(_) => -i32::from(app.bool(false, RAW_EXTERNAL_STORAGE)?),
    };

    // The hidden API allowlist of SystemConfig holds only system packages.
    for (on, bit) in [
        (profileable, PRIVATE_FLAG_EXT_PROFILEABLE),
        (
            app.bool(false, ATTRIBUTIONS_USER_VISIBLE)?,
            PRIVATE_FLAG_EXT_ATTRIBUTIONS_USER_VISIBLE,
        ),
        (
            app.bool(false, ON_BACK_INVOKED)?,
            PRIVATE_FLAG_EXT_ON_BACK_INVOKED,
        ),
    ] {
        set(&mut ext, on, bit);
    }

    let icon_res = app.resource(ICON)?;
    let class = class_name(package, app.string(NAME)?);
    let info = ApplicationInfo {
        item: ItemInfo {
            name: class.clone(),
            package_name: Some(package.to_owned()),
            label_res,
            non_localized_label,
            icon: icon_res,
            logo: app.resource(LOGO)?,
            banner: app.resource(BANNER)?,
            show_user_icon: USER_NULL,
            archived: false,
            metadata: None,
        },
        task_affinity,
        permission: app.string(PERMISSION)?,
        process_name: Some(process_name),
        class_name: class,
        theme: app.resource(THEME)?,
        flags,
        private_flags: private,
        private_flags_ext: ext,
        requires_smallest_width_dp: screens.int(0, REQUIRES_SMALLEST_WIDTH)?,
        compatible_width_limit_dp: screens.int(0, COMPATIBLE_WIDTH_LIMIT)?,
        largest_width_limit_dp: screens.int(0, LARGEST_WIDTH_LIMIT)?,
        storage_uuid: Some(UUID_DEFAULT),
        native_library_root_requires_isa: true,
        min_sdk_version: min_sdk,
        target_sdk_version: target_sdk,
        enabled: app.bool(true, ENABLED)?,
        install_location: root.int(-1, INSTALL_LOCATION)?,
        manage_space_activity_name: class_name(package, app.string(MANAGE_SPACE_ACTIVITY)?),
        backup_agent_name,
        description_res: app.resource(DESCRIPTION)?,
        ui_options: app.int(0, UI_OPTIONS)?,
        full_backup_content,
        data_extraction_rules_res: app.resource(DATA_EXTRACTION_RULES)?,
        cross_profile: app.bool(false, CROSS_PROFILE)?,
        network_security_config_res: app.resource(NETWORK_SECURITY_CONFIG)?,
        category: app.int(CATEGORY_UNDEFINED, APP_CATEGORY)?,
        target_sandbox_version: root.int(1, TARGET_SANDBOX)?,
        class_loader_name,
        compile_sdk_version: root.int(0, COMPILE_SDK)?,
        compile_sdk_version_codename: root.string(COMPILE_SDK_CODENAME)?,
        app_component_factory: class_name(package, app.string(APP_COMPONENT_FACTORY)?),
        icon_res,
        round_icon_res: app.resource(ROUND_ICON)?,
        hidden_api_policy: HIDDEN_API_DEFAULT,
        zygote_preload_name: app.string(ZYGOTE_PRELOAD_NAME)?,
        gwp_asan_mode: app.int(-1, GWP_ASAN_MODE)?,
        memtag_mode: app.int(-1, MEMTAG_MODE)?,
        native_heap_zero_initialized,
        request_raw_external_storage_access,
        locale_config_res: app.resource(LOCALE_CONFIG)?,
        allow_cross_uid_activity_switch_from_below: app.bool(true, CROSS_UID_SWITCH_FROM_BELOW)?,
        ..ApplicationInfo::default()
    };
    Ok(Parsed {
        version_name: root.string(VERSION_NAME)?,
        compile_sdk: info.compile_sdk_version,
        compile_sdk_codename: info.compile_sdk_version_codename.clone(),
        install_location: info.install_location,
        application_metadata: declared.application_metadata.clone(),
        resolved_libraries,
        version_code,
        version_code_major,
        info: ApplicationInfo {
            long_version_code,
            ..info
        },
    })
}
