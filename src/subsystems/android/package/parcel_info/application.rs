//! Application and component bodies. A shared application reference is only
//! valid inside the list or package that owns the first marker.
use super::{ItemInfo, primitives::Out};
use crate::subsystems::android::binder::wire::Writer;
#[cfg(test)]
use {
    super::primitives::{In, bad, unsupported},
    crate::subsystems::android::binder::wire::Reader,
    std::io,
};

/// Android 15 r1 `SharedLibraryInfo` for a verified builtin platform JAR
/// (`TYPE_BUILTIN = 0`, `VERSION_UNDEFINED = -1`). Parcel layout matches
/// `SharedLibraryInfo.writeToParcel` in the pinned `framework.jar`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SharedLibraryInfo {
    pub(crate) path: String,
    pub(crate) name: String,
}

impl SharedLibraryInfo {
    pub(crate) fn builtin(name: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            name: name.into(),
        }
    }

    #[cfg(test)]
    fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        let path = r.s8()?.ok_or_else(bad)?;
        if r.s8()?.is_some() {
            return Err(unsupported());
        }
        if r.int()? != 0 {
            return Err(unsupported());
        }
        let name = r.s8()?.ok_or_else(bad)?;
        if r.long()? != -1 || r.int()? != 0 {
            return Err(unsupported());
        }
        r.absent()?; // mDeclaringPackage (null VersionedPackage)
        r.absent()?; // mDependentPackages
        r.absent()?; // mDependencies
        if r.flag()? {
            return Err(unsupported());
        }
        if r.int()? != 0 {
            return Err(unsupported());
        } // mOptionalDependentPackages (empty ArrayList)
        Ok(Self { path, name })
    }

    fn write(&self, w: &mut Out<'_>) {
        w.s8(Some(&self.path)); // mPath
        w.s8(None); // mPackageName
        w.int(0); // mCodePaths absent (getAllCodePaths uses mPath)
        w.s8(Some(&self.name)); // mName
        w.long(-1); // mVersion = VERSION_UNDEFINED
        w.int(0); // mType = TYPE_BUILTIN
        w.absent(); // mDeclaringPackage (null)
        w.absent(); // mDependentPackages (null)
        w.absent(); // mDependencies (null)
        w.flag(false); // mIsNative
        w.int(0); // mOptionalDependentPackages (empty ArrayList, canonical r1 round-trip)
    }
}

/// Android 15 r1 `ApplicationInfo`, field for field in parcel order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ApplicationInfo {
    pub(crate) item: ItemInfo,
    pub(crate) task_affinity: Option<String>,
    pub(crate) permission: Option<String>,
    pub(crate) process_name: Option<String>,
    pub(crate) class_name: Option<String>,
    pub(crate) theme: i32,
    pub(crate) flags: i32,
    pub(crate) private_flags: i32,
    pub(crate) private_flags_ext: i32,
    pub(crate) requires_smallest_width_dp: i32,
    pub(crate) compatible_width_limit_dp: i32,
    pub(crate) largest_width_limit_dp: i32,
    pub(crate) storage_uuid: Option<(i64, i64)>,
    pub(crate) scan_source_dir: Option<String>,
    pub(crate) scan_public_source_dir: Option<String>,
    pub(crate) source_dir: Option<String>,
    pub(crate) public_source_dir: Option<String>,
    pub(crate) split_names: Option<Vec<String>>,
    pub(crate) split_source_dirs: Option<Vec<String>>,
    pub(crate) split_public_source_dirs: Option<Vec<String>>,
    pub(crate) native_library_dir: Option<String>,
    pub(crate) secondary_native_library_dir: Option<String>,
    pub(crate) native_library_root_dir: Option<String>,
    pub(crate) native_library_root_requires_isa: bool,
    pub(crate) primary_cpu_abi: Option<String>,
    pub(crate) secondary_cpu_abi: Option<String>,
    pub(crate) resource_dirs: Option<Vec<String>>,
    pub(crate) overlay_paths: Option<Vec<String>>,
    pub(crate) se_info: Option<String>,
    pub(crate) se_info_user: Option<String>,
    pub(crate) shared_library_files: Option<Vec<String>>,
    pub(crate) shared_library_infos: Option<Vec<SharedLibraryInfo>>,
    pub(crate) data_dir: Option<String>,
    pub(crate) device_protected_data_dir: Option<String>,
    pub(crate) credential_protected_data_dir: Option<String>,
    pub(crate) uid: i32,
    pub(crate) min_sdk_version: i32,
    pub(crate) target_sdk_version: i32,
    pub(crate) long_version_code: i64,
    pub(crate) enabled: bool,
    pub(crate) enabled_setting: i32,
    pub(crate) install_location: i32,
    pub(crate) manage_space_activity_name: Option<String>,
    pub(crate) backup_agent_name: Option<String>,
    pub(crate) description_res: i32,
    pub(crate) ui_options: i32,
    pub(crate) full_backup_content: i32,
    pub(crate) data_extraction_rules_res: i32,
    pub(crate) cross_profile: bool,
    pub(crate) network_security_config_res: i32,
    pub(crate) category: i32,
    pub(crate) target_sandbox_version: i32,
    pub(crate) class_loader_name: Option<String>,
    pub(crate) split_class_loader_names: Option<Vec<String>>,
    pub(crate) compile_sdk_version: i32,
    pub(crate) compile_sdk_version_codename: Option<String>,
    pub(crate) app_component_factory: Option<String>,
    pub(crate) icon_res: i32,
    pub(crate) round_icon_res: i32,
    pub(crate) hidden_api_policy: i32,
    pub(crate) hidden_until_installed: bool,
    pub(crate) zygote_preload_name: Option<String>,
    pub(crate) gwp_asan_mode: i32,
    pub(crate) memtag_mode: i32,
    pub(crate) native_heap_zero_initialized: i32,
    /// `Parcelling.BuiltIn.ForBoolean`: 1 null, 0 false, -1 true.
    pub(crate) request_raw_external_storage_access: i32,
    /// `SystemClock.uptimeMillis` when the object was built; it
    /// differs between two answers for the same package.
    pub(crate) create_timestamp: i64,
    pub(crate) class_names_by_process: Vec<(Option<String>, Option<String>)>,
    pub(crate) locale_config_res: i32,
    pub(crate) allow_cross_uid_activity_switch_from_below: bool,
    pub(crate) known_activity_embedding_certs: Option<Vec<Option<String>>>,
}

impl ApplicationInfo {
    /// `ApplicationInfo.writeToParcel` inside a larger parcel.
    #[cfg(test)]
    pub(crate) fn read_from(reader: &mut Reader<'_>) -> io::Result<Self> {
        Self::read(&mut In(reader))
    }

    pub(crate) fn write_to(&self, writer: &mut Writer) {
        self.write(&mut Out(writer));
    }

    #[cfg(test)]
    pub(super) fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        // maybeWriteSquashed: 0 is a first, unsquashed write.
        if r.int()? != 0 {
            return Err(unsupported());
        }
        let item = ItemInfo::read(r)?;
        let (task_affinity, permission, process_name, class_name) =
            (r.s8()?, r.s8()?, r.s8()?, r.s8()?);
        let ints = [
            r.int()?,
            r.int()?,
            r.int()?,
            r.int()?,
            r.int()?,
            r.int()?,
            r.int()?,
        ];
        let storage_uuid = match r.int()? {
            0 => None,
            1 => Some((r.long()?, r.long()?)),
            _ => return Err(bad()),
        };
        let scan_source_dir = r.s8()?;
        let scan_public_source_dir = r.s8()?;
        let source_dir = r.s8()?;
        let public_source_dir = r.s8()?;
        let split_names = r.s8_array()?;
        let split_source_dirs = r.s8_array()?;
        let split_public_source_dirs = r.s8_array()?;
        r.absent()?; // splitDependencies
        let native_library_dir = r.s8()?;
        let secondary_native_library_dir = r.s8()?;
        let native_library_root_dir = r.s8()?;
        let native_library_root_requires_isa = r.flag()?;
        let primary_cpu_abi = r.s8()?;
        let secondary_cpu_abi = r.s8()?;
        let resource_dirs = r.s8_array()?;
        let overlay_paths = r.s8_array()?;
        let se_info = r.s8()?;
        let se_info_user = r.s8()?;
        let shared_library_files = r.s8_array()?;
        let shared_library_infos = match r.count()? {
            None => None,
            Some(n) => {
                let mut list = Vec::with_capacity(n);
                for _ in 0..n {
                    if r.int()? != 1 {
                        return Err(bad());
                    }
                    list.push(SharedLibraryInfo::read(r)?);
                }
                Some(list)
            }
        };
        r.absent()?; // optionalSharedLibraryInfos
        let data_dir = r.s8()?;
        let device_protected_data_dir = r.s8()?;
        let credential_protected_data_dir = r.s8()?;
        let (uid, min_sdk_version, target_sdk_version) = (r.int()?, r.int()?, r.int()?);
        let long_version_code = r.long()?;
        let enabled = r.flag()?;
        let (enabled_setting, install_location) = (r.int()?, r.int()?);
        let manage_space_activity_name = r.s8()?;
        let backup_agent_name = r.s8()?;
        let (description_res, ui_options, full_backup_content, data_extraction_rules_res) =
            (r.int()?, r.int()?, r.int()?, r.int()?);
        let cross_profile = r.flag()?;
        let (network_security_config_res, category, target_sandbox_version) =
            (r.int()?, r.int()?, r.int()?);
        let class_loader_name = r.s8()?;
        let split_class_loader_names = r.s8_array()?;
        let compile_sdk_version = r.int()?;
        let compile_sdk_version_codename = r.s8()?;
        let app_component_factory = r.s8()?;
        let (icon_res, round_icon_res, hidden_api_policy) = (r.int()?, r.int()?, r.int()?);
        let hidden_until_installed = r.flag()?;
        let zygote_preload_name = r.s8()?;
        let (gwp_asan_mode, memtag_mode, native_heap_zero_initialized) =
            (r.int()?, r.int()?, r.int()?);
        let request_raw_external_storage_access = r.int()?;
        if !(-1..=1).contains(&request_raw_external_storage_access) {
            return Err(bad());
        }
        let create_timestamp = r.long()?;
        let processes = r.count()?.ok_or_else(bad)?;
        let class_names_by_process = (0..processes)
            .map(|_| Ok((r.s16()?, r.s16()?)))
            .collect::<io::Result<_>>()?;
        let locale_config_res = r.int()?;
        let allow_cross_uid_activity_switch_from_below = r.flag()?;
        let known_activity_embedding_certs = match r.count()? {
            None => None,
            Some(n) => Some((0..n).map(|_| r.s16()).collect::<io::Result<_>>()?),
        };
        let [
            theme,
            flags,
            private_flags,
            private_flags_ext,
            requires_smallest_width_dp,
            compatible_width_limit_dp,
            largest_width_limit_dp,
        ] = ints;
        Ok(Self {
            item,
            task_affinity,
            permission,
            process_name,
            class_name,
            theme,
            flags,
            private_flags,
            private_flags_ext,
            requires_smallest_width_dp,
            compatible_width_limit_dp,
            largest_width_limit_dp,
            storage_uuid,
            scan_source_dir,
            scan_public_source_dir,
            source_dir,
            public_source_dir,
            split_names,
            split_source_dirs,
            split_public_source_dirs,
            native_library_dir,
            secondary_native_library_dir,
            native_library_root_dir,
            native_library_root_requires_isa,
            primary_cpu_abi,
            secondary_cpu_abi,
            resource_dirs,
            overlay_paths,
            se_info,
            se_info_user,
            shared_library_files,
            shared_library_infos,
            data_dir,
            device_protected_data_dir,
            credential_protected_data_dir,
            uid,
            min_sdk_version,
            target_sdk_version,
            long_version_code,
            enabled,
            enabled_setting,
            install_location,
            manage_space_activity_name,
            backup_agent_name,
            description_res,
            ui_options,
            full_backup_content,
            data_extraction_rules_res,
            cross_profile,
            network_security_config_res,
            category,
            target_sandbox_version,
            class_loader_name,
            split_class_loader_names,
            compile_sdk_version,
            compile_sdk_version_codename,
            app_component_factory,
            icon_res,
            round_icon_res,
            hidden_api_policy,
            hidden_until_installed,
            zygote_preload_name,
            gwp_asan_mode,
            memtag_mode,
            native_heap_zero_initialized,
            request_raw_external_storage_access,
            create_timestamp,
            class_names_by_process,
            locale_config_res,
            allow_cross_uid_activity_switch_from_below,
            known_activity_embedding_certs,
        })
    }

    pub(super) fn write(&self, w: &mut Out<'_>) {
        w.int(0); // first, unsquashed write
        self.item.write(w);
        for s in [
            &self.task_affinity,
            &self.permission,
            &self.process_name,
            &self.class_name,
        ] {
            w.s8(s.as_deref());
        }
        for n in [
            self.theme,
            self.flags,
            self.private_flags,
            self.private_flags_ext,
            self.requires_smallest_width_dp,
            self.compatible_width_limit_dp,
            self.largest_width_limit_dp,
        ] {
            w.int(n);
        }
        match self.storage_uuid {
            Some((most, least)) => {
                w.int(1);
                w.long(most);
                w.long(least);
            }
            None => w.int(0),
        }
        for s in [
            &self.scan_source_dir,
            &self.scan_public_source_dir,
            &self.source_dir,
            &self.public_source_dir,
        ] {
            w.s8(s.as_deref());
        }
        w.s8_array(self.split_names.as_deref());
        w.s8_array(self.split_source_dirs.as_deref());
        w.s8_array(self.split_public_source_dirs.as_deref());
        w.absent();
        w.s8(self.native_library_dir.as_deref());
        w.s8(self.secondary_native_library_dir.as_deref());
        w.s8(self.native_library_root_dir.as_deref());
        w.flag(self.native_library_root_requires_isa);
        w.s8(self.primary_cpu_abi.as_deref());
        w.s8(self.secondary_cpu_abi.as_deref());
        w.s8_array(self.resource_dirs.as_deref());
        w.s8_array(self.overlay_paths.as_deref());
        w.s8(self.se_info.as_deref());
        w.s8(self.se_info_user.as_deref());
        w.s8_array(self.shared_library_files.as_deref());
        w.typed(self.shared_library_infos.as_deref(), |w, item| {
            item.write(w)
        });
        w.absent();
        w.s8(self.data_dir.as_deref());
        w.s8(self.device_protected_data_dir.as_deref());
        w.s8(self.credential_protected_data_dir.as_deref());
        w.int(self.uid);
        w.int(self.min_sdk_version);
        w.int(self.target_sdk_version);
        w.long(self.long_version_code);
        w.flag(self.enabled);
        w.int(self.enabled_setting);
        w.int(self.install_location);
        w.s8(self.manage_space_activity_name.as_deref());
        w.s8(self.backup_agent_name.as_deref());
        for n in [
            self.description_res,
            self.ui_options,
            self.full_backup_content,
            self.data_extraction_rules_res,
        ] {
            w.int(n);
        }
        w.flag(self.cross_profile);
        w.int(self.network_security_config_res);
        w.int(self.category);
        w.int(self.target_sandbox_version);
        w.s8(self.class_loader_name.as_deref());
        w.s8_array(self.split_class_loader_names.as_deref());
        w.int(self.compile_sdk_version);
        w.s8(self.compile_sdk_version_codename.as_deref());
        w.s8(self.app_component_factory.as_deref());
        w.int(self.icon_res);
        w.int(self.round_icon_res);
        w.int(self.hidden_api_policy);
        w.flag(self.hidden_until_installed);
        w.s8(self.zygote_preload_name.as_deref());
        w.int(self.gwp_asan_mode);
        w.int(self.memtag_mode);
        w.int(self.native_heap_zero_initialized);
        w.int(self.request_raw_external_storage_access);
        w.long(self.create_timestamp);
        w.int(self.class_names_by_process.len() as i32);
        for (process, class) in &self.class_names_by_process {
            w.s16(process.as_deref());
            w.s16(class.as_deref());
        }
        w.int(self.locale_config_res);
        w.flag(self.allow_cross_uid_activity_switch_from_below);
        match &self.known_activity_embedding_certs {
            None => w.int(-1),
            Some(certs) => {
                w.int(certs.len() as i32);
                for cert in certs {
                    w.s16(cert.as_deref());
                }
            }
        }
    }
}

/// Android 15 r1 `ComponentInfo`: `PackageItemInfo`, the embedded
/// `ApplicationInfo`, then the component fields.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ComponentInfo {
    pub(crate) item: ItemInfo,
    pub(crate) application: ApplicationInfo,
    pub(crate) process_name: Option<String>,
    pub(crate) split_name: Option<String>,
    pub(crate) attribution_tags: Option<Vec<String>>,
    pub(crate) description_res: i32,
    pub(crate) enabled: bool,
    pub(crate) exported: bool,
    pub(crate) direct_boot_aware: bool,
}

impl ComponentInfo {
    #[cfg(test)]
    pub(super) fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        Self::read_squashed(r, &mut None)
    }

    #[cfg(test)]
    pub(super) fn read_squashed(
        r: &mut In<'_, '_>,
        first: &mut Option<(usize, ApplicationInfo)>,
    ) -> io::Result<Self> {
        let item = ItemInfo::read(r)?;
        let position = r.0.position() as usize;
        let application = match first {
            Some((start, application)) => {
                if r.int()? as usize != position - *start {
                    return Err(bad());
                }
                application.clone()
            }
            None => {
                let application = ApplicationInfo::read(r)?;
                *first = Some((position, application.clone()));
                application
            }
        };
        Ok(Self {
            item,
            application,
            process_name: r.s8()?,
            split_name: r.s8()?,
            attribution_tags: r.s8_array()?,
            description_res: r.int()?,
            enabled: r.flag()?,
            exported: r.flag()?,
            direct_boot_aware: r.flag()?,
        })
    }

    /// `Parcel.maybeWriteSquashed` between `allowSquashing` and its restore:
    /// a repeated application is the distance back to its first marker.
    /// The caller guarantees that every entry has the same application.
    pub(super) fn write_squashed(&self, w: &mut Out<'_>, first: &mut Option<usize>) {
        self.item.write(w);
        let position = w.0.bytes.len();
        match *first {
            Some(start) => w.int((position - start) as i32),
            None => {
                *first = Some(position);
                self.application.write(w);
            }
        }
        w.s8(self.process_name.as_deref());
        w.s8(self.split_name.as_deref());
        w.s8_array(self.attribution_tags.as_deref());
        w.int(self.description_res);
        w.flag(self.enabled);
        w.flag(self.exported);
        w.flag(self.direct_boot_aware);
    }
}

/// Android 15 r1 `ActivityInfo`. A window layout is refused as unsupported.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ActivityInfo {
    pub(crate) component: ComponentInfo,
    pub(crate) theme: i32,
    pub(crate) launch_mode: i32,
    pub(crate) document_launch_mode: i32,
    pub(crate) permission: Option<String>,
    pub(crate) task_affinity: Option<String>,
    pub(crate) target_activity: Option<String>,
    pub(crate) launch_token: Option<String>,
    pub(crate) flags: i32,
    pub(crate) private_flags: i32,
    pub(crate) screen_orientation: i32,
    pub(crate) config_changes: i32,
    pub(crate) soft_input_mode: i32,
    pub(crate) ui_options: i32,
    pub(crate) parent_activity_name: Option<String>,
    pub(crate) persistable_mode: i32,
    pub(crate) max_recents: i32,
    pub(crate) lock_task_launch_mode: i32,
    pub(crate) resize_mode: i32,
    pub(crate) requested_vr_component: Option<String>,
    pub(crate) rotation_animation: i32,
    pub(crate) color_mode: i32,
    pub(crate) max_aspect_ratio: f32,
    pub(crate) min_aspect_ratio: f32,
    pub(crate) supports_size_changes: bool,
    /// `mKnownActivityEmbeddingCerts`: `None` is written as -1.
    pub(crate) known_embedding_certs: Option<Vec<String>>,
    pub(crate) required_display_category: Option<String>,
    pub(crate) require_content_uri_permission_from_caller: i32,
}

impl ActivityInfo {
    #[cfg(test)]
    fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        let float = |r: &mut In<'_, '_>| r.int().map(|bits| f32::from_bits(bits as u32));
        let mut info = Self {
            component: ComponentInfo::read(r)?,
            theme: r.int()?,
            launch_mode: r.int()?,
            document_launch_mode: r.int()?,
            permission: r.s8()?,
            task_affinity: r.s8()?,
            target_activity: r.s8()?,
            launch_token: r.s8()?,
            flags: r.int()?,
            private_flags: r.int()?,
            screen_orientation: r.int()?,
            config_changes: r.int()?,
            soft_input_mode: r.int()?,
            ui_options: r.int()?,
            parent_activity_name: r.s8()?,
            persistable_mode: r.int()?,
            max_recents: r.int()?,
            lock_task_launch_mode: r.int()?,
            ..Self::default()
        };
        if r.flag()? {
            return Err(unsupported()); // windowLayout
        }
        info.resize_mode = r.int()?;
        info.requested_vr_component = r.s8()?;
        info.rotation_animation = r.int()?;
        info.color_mode = r.int()?;
        info.max_aspect_ratio = float(r)?;
        info.min_aspect_ratio = float(r)?;
        info.supports_size_changes = r.flag()?;
        info.known_embedding_certs = match r.count()? {
            None => None,
            Some(n) => Some(
                (0..n)
                    .map(|_| r.s16()?.ok_or_else(bad))
                    .collect::<io::Result<_>>()?,
            ),
        };
        info.required_display_category = r.s8()?;
        info.require_content_uri_permission_from_caller = r.int()?;
        Ok(info)
    }

    fn write(&self, w: &mut Out<'_>) {
        self.write_squashed(w, &mut None);
    }

    pub(super) fn write_squashed(&self, w: &mut Out<'_>, first: &mut Option<usize>) {
        self.component.write_squashed(w, first);
        w.int(self.theme);
        w.int(self.launch_mode);
        w.int(self.document_launch_mode);
        w.s8(self.permission.as_deref());
        w.s8(self.task_affinity.as_deref());
        w.s8(self.target_activity.as_deref());
        w.s8(self.launch_token.as_deref());
        w.int(self.flags);
        w.int(self.private_flags);
        w.int(self.screen_orientation);
        w.int(self.config_changes);
        w.int(self.soft_input_mode);
        w.int(self.ui_options);
        w.s8(self.parent_activity_name.as_deref());
        w.int(self.persistable_mode);
        w.int(self.max_recents);
        w.int(self.lock_task_launch_mode);
        w.int(0); // no windowLayout
        w.int(self.resize_mode);
        w.s8(self.requested_vr_component.as_deref());
        w.int(self.rotation_animation);
        w.int(self.color_mode);
        w.int(self.max_aspect_ratio.to_bits() as i32);
        w.int(self.min_aspect_ratio.to_bits() as i32);
        w.flag(self.supports_size_changes);
        match &self.known_embedding_certs {
            None => w.int(-1),
            Some(certs) => {
                w.int(certs.len() as i32);
                for cert in certs {
                    w.s16(Some(cert));
                }
            }
        }
        w.s8(self.required_display_category.as_deref());
        w.int(self.require_content_uri_permission_from_caller);
    }

    /// `ActivityInfo.writeToParcel` inside a larger parcel.
    #[cfg(test)]
    pub(crate) fn read_from(reader: &mut Reader<'_>) -> io::Result<Self> {
        Self::read(&mut In(reader))
    }

    pub(crate) fn write_to(&self, writer: &mut Writer) {
        self.write(&mut Out(writer));
    }
}

/// Android 15 r1 `ServiceInfo`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ServiceInfo {
    pub(crate) component: ComponentInfo,
    pub(crate) permission: Option<String>,
    pub(crate) flags: i32,
    pub(crate) foreground_service_type: i32,
}

impl ServiceInfo {
    #[cfg(test)]
    pub(super) fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        Ok(Self {
            component: ComponentInfo::read(r)?,
            permission: r.s8()?,
            flags: r.int()?,
            foreground_service_type: r.int()?,
        })
    }

    pub(super) fn write(&self, w: &mut Out<'_>) {
        self.write_squashed(w, &mut None);
    }

    pub(super) fn write_squashed(&self, w: &mut Out<'_>, first: &mut Option<usize>) {
        self.component.write_squashed(w, first);
        w.s8(self.permission.as_deref());
        w.int(self.flags);
        w.int(self.foreground_service_type);
    }

    pub(crate) fn write_to(&self, writer: &mut Writer) {
        self.write(&mut Out(writer));
    }
}
