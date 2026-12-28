//! Android 15 r1 `ApplicationInfo` and `PackageInfo` as `writeToParcel`
//! lays them out (AET-169 G5). Reading and writing are exact inverses, so a
//! reply built by the package authority can be compared byte for byte with
//! the one the reference SystemServer gave for the same data.
//!
//! Only the shapes the reference produced for an admitted app are accepted:
//! component arrays, signatures, non-string metadata, shared libraries and
//! squashed back references are refused as unsupported rather than skipped.
#![cfg_attr(
    not(any(test, feature = "keystore")),
    expect(
        dead_code,
        reason = "composed by the QuickCore regime (AET-169 G12); remove when it lands"
    )
)]
use super::{axml::Value, manifest::ServiceFilter};
#[cfg(test)]
use crate::subsystems::android::binder::wire::Reader;
use crate::subsystems::android::binder::{bundle, wire::Writer};
#[cfg(test)]
use std::io::{self, ErrorKind};

#[cfg(test)]
fn bad() -> io::Error {
    ErrorKind::InvalidData.into()
}
#[cfg(test)]
fn unsupported() -> io::Error {
    ErrorKind::Unsupported.into()
}

#[cfg(test)]
struct In<'r, 'a>(&'r mut Reader<'a>);

#[cfg(test)]
impl In<'_, '_> {
    fn int(&mut self) -> io::Result<i32> {
        self.0.i32()
    }
    fn long(&mut self) -> io::Result<i64> {
        self.0.i64()
    }
    fn flag(&mut self) -> io::Result<bool> {
        match self.int()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(bad()),
        }
    }
    /// `Parcel.writeString8`: length, bytes, NUL, padded.
    fn s8(&mut self) -> io::Result<Option<String>> {
        let n = self.int()?;
        if n == -1 {
            return Ok(None);
        }
        let n = usize::try_from(n).map_err(|_| bad())?;
        let bytes = self.0.take(n.checked_add(1).ok_or_else(bad)?)?;
        if bytes[n] != 0 || bytes[..n].contains(&0) {
            return Err(bad());
        }
        String::from_utf8(bytes[..n].to_vec())
            .map(Some)
            .map_err(|_| bad())
    }
    fn count(&mut self) -> io::Result<Option<usize>> {
        match self.int()? {
            -1 => Ok(None),
            n @ 0..=1024 => Ok(Some(n as usize)),
            _ => Err(bad()),
        }
    }
    fn s8_array(&mut self) -> io::Result<Option<Vec<String>>> {
        let Some(n) = self.count()? else {
            return Ok(None);
        };
        (0..n)
            .map(|_| self.s8()?.ok_or_else(bad))
            .collect::<io::Result<_>>()
            .map(Some)
    }
    fn int_array(&mut self) -> io::Result<Option<Vec<i32>>> {
        let Some(n) = self.count()? else {
            return Ok(None);
        };
        (0..n)
            .map(|_| self.int())
            .collect::<io::Result<_>>()
            .map(Some)
    }
    #[cfg(test)]
    fn typed_array<T>(
        &mut self,
        read: impl Fn(&mut Self) -> io::Result<T>,
    ) -> io::Result<Option<Vec<T>>> {
        let Some(n) = self.count()? else {
            return Ok(None);
        };
        (0..n)
            .map(|_| match self.int()? {
                1 => read(self),
                _ => Err(bad()),
            })
            .collect::<io::Result<_>>()
            .map(Some)
    }
    fn s16(&mut self) -> io::Result<Option<String>> {
        self.0.nullable_string()
    }
    /// A null typed array, list, sparse array or bundle.
    fn absent(&mut self) -> io::Result<()> {
        match self.int()? {
            -1 => Ok(()),
            _ => Err(unsupported()),
        }
    }
}

struct Out<'a>(&'a mut Writer);

impl Out<'_> {
    fn int(&mut self, value: i32) {
        self.0.i32(value);
    }
    fn long(&mut self, value: i64) {
        self.0.i64(value);
    }
    fn flag(&mut self, value: bool) {
        self.int(i32::from(value));
    }
    fn s8(&mut self, value: Option<&str>) {
        let Some(value) = value else {
            self.int(-1);
            return;
        };
        self.int(value.len() as i32);
        let bytes = &mut self.0.bytes;
        bytes.extend_from_slice(value.as_bytes());
        bytes.push(0);
        bytes.resize(bytes.len().next_multiple_of(4), 0);
    }
    fn s8_array(&mut self, value: Option<&[String]>) {
        let Some(items) = value else {
            self.int(-1);
            return;
        };
        self.int(items.len() as i32);
        for item in items {
            self.s8(Some(item));
        }
    }
    fn int_array(&mut self, value: Option<&[i32]>) {
        let Some(items) = value else {
            self.int(-1);
            return;
        };
        self.int(items.len() as i32);
        for item in items {
            self.int(*item);
        }
    }
    fn typed_array<T>(&mut self, value: Option<&[T]>, write: impl Fn(&mut Self, &T)) {
        let Some(items) = value else {
            self.int(-1);
            return;
        };
        self.int(items.len() as i32);
        for item in items {
            self.int(1);
            write(self, item);
        }
    }
    fn s16(&mut self, value: Option<&str>) {
        match value {
            Some(value) => {
                self.0.string(value);
            }
            None => self.int(-1),
        }
    }
    fn absent(&mut self) {
        self.int(-1);
    }
    fn byte_array(&mut self, value: &[u8]) {
        self.int(value.len() as i32);
        let bytes = &mut self.0.bytes;
        bytes.extend_from_slice(value);
        bytes.resize(bytes.len().next_multiple_of(4), 0);
    }
    /// `Parcel.writeTypedArray` without null entries.
    fn typed<T>(&mut self, items: Option<&[T]>, mut write: impl FnMut(&mut Self, &T)) {
        let Some(items) = items else {
            return self.absent();
        };
        self.int(items.len() as i32);
        for item in items {
            self.int(1);
            write(self, item);
        }
    }
}

/// A value `ParsingPackageUtils.parseMetaData` puts in the metadata Bundle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MetaValue {
    String(String),
    Integer(i32),
    Boolean(bool),
    /// The bits of a float.
    Float(u32),
}

#[cfg(test)]
impl From<&str> for MetaValue {
    fn from(text: &str) -> Self {
        Self::String(text.into())
    }
}

/// The metadata Bundle, `None` when the parcel carries a null one.
pub(crate) type MetaData = Option<Box<[(String, MetaValue)]>>;

/// `PackageItemInfo` fields carried by every package item.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ItemInfo {
    pub(crate) name: Option<String>,
    pub(crate) package_name: Option<String>,
    pub(crate) label_res: i32,
    /// `TextUtils.writeToParcel` of a plain (unstyled) CharSequence.
    pub(crate) non_localized_label: Option<String>,
    pub(crate) icon: i32,
    pub(crate) logo: i32,
    pub(crate) banner: i32,
    pub(crate) show_user_icon: i32,
    pub(crate) archived: bool,
    pub(crate) metadata: MetaData,
}

impl ItemInfo {
    #[cfg(test)]
    fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        let name = r.s8()?;
        let package_name = r.s8()?;
        let label_res = r.int()?;
        // Kind 1 is a plain string; styled text carries spans.
        if r.int()? != 1 {
            return Err(unsupported());
        }
        let non_localized_label = r.s8()?;
        let (icon, logo) = (r.int()?, r.int()?);
        let metadata = bundle::read(r.0)?
            .map(|items| {
                items
                    .into_iter()
                    .map(|(key, value)| match value {
                        bundle::Value::String(s) => Ok((key, MetaValue::String(s))),
                        bundle::Value::Integer(n) => Ok((key, MetaValue::Integer(n))),
                        bundle::Value::Boolean(b) => Ok((key, MetaValue::Boolean(b))),
                        bundle::Value::Float(f) => Ok((key, MetaValue::Float(f.to_bits()))),
                        _ => Err(unsupported()),
                    })
                    .collect::<io::Result<Box<[_]>>>()
            })
            .transpose()?;
        Ok(Self {
            name,
            package_name,
            label_res,
            non_localized_label,
            icon,
            logo,
            banner: r.int()?,
            show_user_icon: r.int()?,
            archived: r.flag()?,
            metadata,
        })
    }

    fn write(&self, w: &mut Out<'_>) {
        w.s8(self.name.as_deref());
        w.s8(self.package_name.as_deref());
        w.int(self.label_res);
        w.int(1);
        w.s8(self.non_localized_label.as_deref());
        w.int(self.icon);
        w.int(self.logo);
        if let Some(items) = &self.metadata {
            let values: Vec<Vec<u16>> = items
                .iter()
                .map(|(_, value)| match value {
                    MetaValue::String(s) => s.encode_utf16().collect(),
                    _ => Vec::new(),
                })
                .collect();
            let entries = items
                .iter()
                .zip(&values)
                .map(|((key, value), text)| {
                    let reply = match value {
                        MetaValue::String(_) => bundle::Reply::String(Some(text)),
                        MetaValue::Integer(n) => bundle::Reply::Integer(*n),
                        MetaValue::Boolean(b) => bundle::Reply::Boolean(*b),
                        MetaValue::Float(bits) => bundle::Reply::Float(f32::from_bits(*bits)),
                    };
                    (key.as_str(), reply)
                })
                .collect();
            bundle::write(w.0, entries);
        } else {
            w.absent();
        }
        w.int(self.banner);
        w.int(self.show_user_icon);
        w.flag(self.archived);
    }
}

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
    fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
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

    fn write(&self, w: &mut Out<'_>) {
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
        w.typed_array(self.shared_library_infos.as_deref(), |w, item| item.write(w));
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

/// Android 15 r1 `PackageInfo` without component arrays or signatures.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PackageInfo {
    pub(crate) package_name: Option<String>,
    pub(crate) split_names: Option<Vec<String>>,
    pub(crate) version_code: i32,
    pub(crate) version_code_major: i32,
    pub(crate) version_name: Option<String>,
    pub(crate) base_revision_code: i32,
    pub(crate) split_revision_codes: Option<Vec<i32>>,
    pub(crate) shared_user_id: Option<String>,
    pub(crate) shared_user_label: i32,
    pub(crate) application_info: Option<ApplicationInfo>,
    pub(crate) first_install_time: i64,
    pub(crate) last_update_time: i64,
    pub(crate) gids: Option<Vec<i32>>,
    pub(crate) requested_permissions: Option<Vec<String>>,
    pub(crate) requested_permissions_flags: Option<Vec<i32>>,
    pub(crate) install_location: i32,
    pub(crate) is_stub: bool,
    pub(crate) core_app: bool,
    pub(crate) required_for_all_users: bool,
    pub(crate) restricted_account_type: Option<String>,
    pub(crate) required_account_type: Option<String>,
    pub(crate) overlay_target: Option<String>,
    pub(crate) overlay_category: Option<String>,
    pub(crate) overlay_priority: i32,
    pub(crate) overlay_is_static: bool,
    pub(crate) compile_sdk_version: i32,
    pub(crate) compile_sdk_version_codename: Option<String>,
    pub(crate) is_apex: bool,
    pub(crate) is_active_apex: bool,
    pub(crate) archive_time_millis: i64,
    pub(crate) apex_package_name: Option<String>,
    pub(crate) activities: Option<Vec<ActivityInfo>>,
    pub(crate) receivers: Option<Vec<ActivityInfo>>,
    pub(crate) services: Option<Vec<ServiceInfo>>,
    pub(crate) providers: Option<Vec<ProviderInfo>>,
    pub(crate) permissions: Option<Vec<PermissionInfo>>,
    /// The certificate in the deprecated `signatures`.
    pub(crate) signature: Option<Vec<u8>>,
    pub(crate) config_preferences: Option<Vec<ConfigurationInfo>>,
    pub(crate) req_features: Option<Vec<FeatureInfo>>,
    pub(crate) feature_groups: Option<Vec<FeatureGroupInfo>>,
    pub(crate) signing: Option<SigningInfo>,
}

/// Android 15 r1 `ConfigurationInfo`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ConfigurationInfo {
    pub(crate) req_touch_screen: i32,
    pub(crate) req_keyboard_type: i32,
    pub(crate) req_navigation: i32,
    pub(crate) req_input_features: i32,
    pub(crate) req_gl_es_version: i32,
}

impl ConfigurationInfo {
    #[cfg(test)]
    fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        Ok(Self {
            req_touch_screen: r.int()?,
            req_keyboard_type: r.int()?,
            req_navigation: r.int()?,
            req_input_features: r.int()?,
            req_gl_es_version: r.int()?,
        })
    }

    fn write(&self, w: &mut Out<'_>) {
        w.int(self.req_touch_screen);
        w.int(self.req_keyboard_type);
        w.int(self.req_navigation);
        w.int(self.req_input_features);
        w.int(self.req_gl_es_version);
    }
}

/// Android 15 r1 `FeatureInfo`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FeatureInfo {
    pub(crate) name: Option<String>,
    pub(crate) version: i32,
    pub(crate) req_gl_es_version: i32,
    pub(crate) flags: i32,
}

impl FeatureInfo {
    #[cfg(test)]
    fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        Ok(Self {
            name: r.s8()?,
            version: r.int()?,
            req_gl_es_version: r.int()?,
            flags: r.int()?,
        })
    }

    pub(crate) fn write_to(&self, reply: &mut Writer) {
        self.write(&mut Out(reply));
    }

    fn write(&self, w: &mut Out<'_>) {
        w.s8(self.name.as_deref());
        w.int(self.version);
        w.int(self.req_gl_es_version);
        w.int(self.flags);
    }
}

/// Android 15 r1 `FeatureGroupInfo`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FeatureGroupInfo {
    pub(crate) features: Option<Vec<FeatureInfo>>,
}

impl FeatureGroupInfo {
    #[cfg(test)]
    fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        Ok(Self {
            features: r.typed_array(FeatureInfo::read)?,
        })
    }

    fn write(&self, w: &mut Out<'_>) {
        w.typed(self.features.as_deref(), |w, f| f.write(w));
    }
}

/// Android 15 r1 `PermissionInfo` of a declaration with a name and a
/// protection level alone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PermissionInfo {
    pub(crate) item: ItemInfo,
    pub(crate) protection_level: i32,
    pub(crate) flags: i32,
    pub(crate) group: Option<String>,
    pub(crate) background: Option<String>,
    pub(crate) description_res: i32,
}

impl PermissionInfo {
    /// `PackageInfoUtils.generatePermissionInfo`. The certificates that a few
    /// permissions of the platform know are hidden there and left out here.
    pub(crate) fn of(definition: super::permission_decl::Definition) -> Self {
        let described = definition.described;
        Self {
            item: ItemInfo {
                name: Some(definition.name),
                package_name: Some(definition.package),
                label_res: described.label_res,
                non_localized_label: described.label,
                ..Default::default()
            },
            protection_level: definition.protection_level,
            flags: described.flags,
            group: described.group,
            background: described.background,
            description_res: described.description_res,
        }
    }

    /// Matches Android 15 r1 `PermissionInfo.writeToParcel` (calling
    /// `PackageItemInfo.writeToParcel` first, then `protectionLevel`, `flags`,
    /// `group`, `backgroundPermission`, `descriptionRes`, `requestRes`,
    /// `nonLocalizedDescription`, and `knownCerts`).
    pub(crate) fn write_to(&self, reply: &mut Writer) {
        let mut w = Out(reply);
        self.item.write(&mut w);
        w.int(self.protection_level);
        w.int(self.flags);
        w.s8(self.group.as_deref());
        w.s8(self.background.as_deref());
        w.int(self.description_res);
        w.int(0); // requestRes
        w.int(1); // TextUtils.writeToParcel(null): plain CharSequence
        w.s8(None); // nonLocalizedDescription
        w.int(-1); // Parcelling.BuiltIn.ForStringSet.parcel(null): knownCerts
    }
}

/// Android 15 r1 `SigningDetails` of one signer without rotation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SigningInfo {
    pub(crate) scheme: i32,
    pub(crate) certificate: Vec<u8>,
    /// From the oldest certificate to the current one, with the capabilities
    /// of each. Empty without rotation.
    pub(crate) past: Vec<(Vec<u8>, i32)>,
}

impl SigningInfo {
    /// The one that the deprecated questions still use, from before rotation.
    pub(crate) fn oldest(&self) -> &[u8] {
        self.past.first().map_or(&self.certificate, |(cert, _)| cert)
    }
}

impl PackageInfo {
    #[cfg(test)]
    fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        let package_name = r.s8()?;
        let split_names = r.s8_array()?;
        let (version_code, version_code_major) = (r.int()?, r.int()?);
        let version_name = r.s8()?;
        let base_revision_code = r.int()?;
        let split_revision_codes = r.int_array()?;
        let shared_user_id = r.s8()?;
        let shared_user_label = r.int()?;
        let application_info = if r.flag()? {
            Some(ApplicationInfo::read(r)?)
        } else {
            None
        };
        let (first_install_time, last_update_time) = (r.long()?, r.long()?);
        let gids = r.int_array()?;
        // activities, receivers, services, providers, instrumentation, permissions
        for _ in 0..6 {
            r.absent()?;
        }
        let requested_permissions = r.s8_array()?;
        let requested_permissions_flags = r.int_array()?;
        // signatures
        r.absent()?;
        let config_preferences = r.typed_array(ConfigurationInfo::read)?;
        let req_features = r.typed_array(FeatureInfo::read)?;
        let feature_groups = r.typed_array(FeatureGroupInfo::read)?;
        // attributions
        r.absent()?;
        let install_location = r.int()?;
        let (is_stub, core_app, required_for_all_users) = (r.flag()?, r.flag()?, r.flag()?);
        let restricted_account_type = r.s8()?;
        let required_account_type = r.s8()?;
        let overlay_target = r.s8()?;
        let overlay_category = r.s8()?;
        let overlay_priority = r.int()?;
        let overlay_is_static = r.flag()?;
        let compile_sdk_version = r.int()?;
        let compile_sdk_version_codename = r.s8()?;
        if r.flag()? {
            return Err(unsupported()); // signingInfo
        }
        let (is_apex, is_active_apex) = (r.flag()?, r.flag()?);
        let archive_time_millis = r.long()?;
        let apex_package_name = if r.flag()? { r.s8()? } else { None };
        Ok(Self {
            package_name,
            split_names,
            version_code,
            version_code_major,
            version_name,
            base_revision_code,
            split_revision_codes,
            shared_user_id,
            shared_user_label,
            application_info,
            first_install_time,
            last_update_time,
            gids,
            requested_permissions,
            requested_permissions_flags,
            install_location,
            is_stub,
            core_app,
            required_for_all_users,
            restricted_account_type,
            required_account_type,
            overlay_target,
            overlay_category,
            overlay_priority,
            overlay_is_static,
            compile_sdk_version,
            compile_sdk_version_codename,
            config_preferences,
            req_features,
            feature_groups,
            is_apex,
            is_active_apex,
            archive_time_millis,
            apex_package_name,
            ..Self::default()
        })
    }

    /// The components share the application, which the parcel holds once.
    pub(crate) fn write_to(&self, writer: &mut Writer) {
        self.write(&mut Out(writer));
    }

    fn write(&self, w: &mut Out<'_>) {
        let mut application = None;
        w.s8(self.package_name.as_deref());
        w.s8_array(self.split_names.as_deref());
        w.int(self.version_code);
        w.int(self.version_code_major);
        w.s8(self.version_name.as_deref());
        w.int(self.base_revision_code);
        w.int_array(self.split_revision_codes.as_deref());
        w.s8(self.shared_user_id.as_deref());
        w.int(self.shared_user_label);
        match &self.application_info {
            Some(info) => {
                w.int(1);
                application = Some(w.0.bytes.len());
                info.write(w);
            }
            None => w.int(0),
        }
        w.long(self.first_install_time);
        w.long(self.last_update_time);
        w.int_array(self.gids.as_deref());
        w.typed(self.activities.as_deref(), |w, info| {
            info.write_squashed(w, &mut application);
        });
        w.typed(self.receivers.as_deref(), |w, info| {
            info.write_squashed(w, &mut application);
        });
        w.typed(self.services.as_deref(), |w, info| {
            info.write_squashed(w, &mut application);
        });
        w.typed(self.providers.as_deref(), |w, info| {
            info.write_squashed(w, &mut application);
        });
        w.absent(); // instrumentation
        w.typed(self.permissions.as_deref(), |w, info| {
            info.item.write(w);
            w.int(info.protection_level);
            w.int(info.flags);
            // Group, background permission, description, request detail.
            w.s8(None);
            w.s8(None);
            w.int(0);
            w.int(0);
            // A null CharSequence and no known certificates.
            w.int(1);
            w.s8(None);
            w.int(0);
        });
        w.s8_array(self.requested_permissions.as_deref());
        w.int_array(self.requested_permissions_flags.as_deref());
        let signature = self.signature.as_ref().map(std::slice::from_ref);
        w.typed(signature, |w, certificate| w.byte_array(certificate));
        w.typed(self.config_preferences.as_deref(), |w, c| c.write(w));
        w.typed(self.req_features.as_deref(), |w, f| f.write(w));
        w.typed(self.feature_groups.as_deref(), |w, g| g.write(w));
        w.absent(); // attributions
        w.int(self.install_location);
        w.flag(self.is_stub);
        w.flag(self.core_app);
        w.flag(self.required_for_all_users);
        w.s8(self.restricted_account_type.as_deref());
        w.s8(self.required_account_type.as_deref());
        w.s8(self.overlay_target.as_deref());
        w.s8(self.overlay_category.as_deref());
        w.int(self.overlay_priority);
        w.flag(self.overlay_is_static);
        w.int(self.compile_sdk_version);
        w.s8(self.compile_sdk_version_codename.as_deref());
        match &self.signing {
            Some(signing) => {
                w.int(1);
                w.int(0); // not SigningDetails.UNKNOWN
                w.int(1);
                w.int(1);
                w.byte_array(&signing.certificate);
                w.int(signing.scheme);
                w.absent(); // public keys, which r1 serializes in Java
                // `Signature` puts no capability in a parcel.
                let past = (!signing.past.is_empty()).then_some(signing.past.as_slice());
                w.typed(past, |w, (cert, _)| w.byte_array(cert));
            }
            None => w.int(0),
        }
        w.flag(self.is_apex);
        w.flag(self.is_active_apex);
        w.long(self.archive_time_millis);
        match &self.apex_package_name {
            Some(name) => {
                w.int(1);
                w.s8(Some(name));
            }
            None => w.int(0),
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
    fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        Self::read_squashed(r, &mut None)
    }

    #[cfg(test)]
    fn read_squashed(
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
    fn write_squashed(&self, w: &mut Out<'_>, first: &mut Option<usize>) {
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

    fn write_squashed(&self, w: &mut Out<'_>, first: &mut Option<usize>) {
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

    pub(super) fn resolve_info(&self, matched: &Matched<'_>, writer: &mut Writer) {
        resolve_info(1, |writer| self.write_to(writer), matched, writer);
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
    fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        Ok(Self {
            component: ComponentInfo::read(r)?,
            permission: r.s8()?,
            flags: r.int()?,
            foreground_service_type: r.int()?,
        })
    }

    fn write(&self, w: &mut Out<'_>) {
        self.write_squashed(w, &mut None);
    }

    fn write_squashed(&self, w: &mut Out<'_>, first: &mut Option<usize>) {
        self.component.write_squashed(w, first);
        w.s8(self.permission.as_deref());
        w.int(self.flags);
        w.int(self.foreground_service_type);
    }

    pub(crate) fn write_to(&self, writer: &mut Writer) {
        self.write(&mut Out(writer));
    }

    pub(super) fn resolve_info(&self, matched: &Matched<'_>, writer: &mut Writer) {
        resolve_info(2, |writer| self.write_to(writer), matched, writer);
    }
}

/// How an Intent found a component: `ResolveInfo.match`, and the filter with
/// what the answer copies from it. A named component has neither.
#[derive(Default)]
pub(super) struct Matched<'a> {
    pub(super) code: i32,
    pub(super) filter: Option<&'a ServiceFilter>,
    /// `GET_RESOLVED_FILTER`.
    pub(super) whole: bool,
}

impl<'a> Matched<'a> {
    /// MATCH_CATEGORY_EMPTY with the normal adjustment, or none when the
    /// Intent names its component.
    pub(super) fn new(filter: Option<&'a ServiceFilter>, whole: bool) -> Self {
        Self {
            code: if filter.is_some() { 0x0010_8000 } else { 0 },
            filter,
            whole,
        }
    }
}

/// `IntentFilter.writeToParcel` of a filter without data.
fn write_filter(filter: &ServiceFilter, writer: &mut Writer) {
    let list = |values: &[String], writer: &mut Writer| {
        writer.i32(values.len() as i32);
        for value in values {
            writer.string(value);
        }
    };
    list(&filter.actions, writer);
    writer.i32(i32::from(!filter.categories.is_empty()));
    if !filter.categories.is_empty() {
        let mut categories: Vec<String> = Vec::new();
        for category in &filter.categories {
            if !categories.contains(category) {
                categories.push(category.clone());
            }
        }
        list(&categories, writer);
    }
    // Schemes, static types, types, groups, specific parts, authorities, paths.
    for _ in 0..7 {
        writer.i32(0);
    }
    // Partial types twice, verification and instant apps, then the order.
    writer.i32(filter.priority).i32(0).i32(0).i32(0).i32(0);
    // Neither extras nor relative groups.
    writer.i32(filter.order).i32(0).i32(0);
}

/// `ResolveInfo` of an activity or receiver (1) or of a service (2).
fn resolve_info(
    kind: i32,
    info: impl FnOnce(&mut Writer),
    matched: &Matched<'_>,
    writer: &mut Writer,
) {
    let filter = matched.filter;
    writer.i32(kind);
    info(writer);
    match filter.filter(|_| matched.whole) {
        Some(filter) => {
            writer.i32(1);
            write_filter(filter, writer);
        }
        None => {
            writer.i32(0);
        }
    }
    // Priority and no preferred order, then the match and no specific index.
    writer.i32(filter.map_or(0, |f| f.priority)).i32(0);
    writer.i32(matched.code).i32(-1);
    // The label as a resource or a plain CharSequence, icon and package.
    let (resource, text) = match filter.and_then(|f| f.label.as_ref()) {
        Some(Value::Reference(id)) => (*id, None),
        Some(Value::Str(text)) => (0, Some(text.as_str())),
        _ => (0, None),
    };
    writer.i32(resource as i32).i32(1).string8(text);
    writer.i32(filter.map_or(0, |f| f.icon) as i32).string8(None);
    // UserHandle.USER_CURRENT, system, noResourceId, iconResourceId,
    // handleAllWebDataURI, auto resolution, instant app and the user.
    writer.i32(-2);
    for _ in 0..7 {
        writer.i32(0);
    }
}

pub(crate) fn service_reply(info: Option<&ServiceInfo>) -> Vec<u8> {
    reply_with(|w| match info {
        Some(info) => {
            w.int(1);
            info.write(w);
        }
        None => w.int(0),
    })
}

#[cfg(test)]
pub(crate) fn read_service_reply(bytes: &[u8]) -> io::Result<Option<ServiceInfo>> {
    reply_of(bytes, ServiceInfo::read)
}

/// `PatternMatcher` without a parsed pattern, which only the advanced glob
/// has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PathPattern {
    pub(crate) path: String,
    pub(crate) kind: i32,
}

impl PathPattern {
    pub(crate) const LITERAL: i32 = 0;
    pub(crate) const PREFIX: i32 = 1;
    pub(crate) const SIMPLE_GLOB: i32 = 2;

    /// `PatternMatcher.match`.
    pub(crate) fn accepts(&self, path: &str) -> bool {
        match self.kind {
            Self::LITERAL => path == self.path,
            Self::PREFIX => path.starts_with(&self.path),
            _ => {
                let (pattern, path): (Vec<_>, Vec<_>) =
                    (self.path.chars().collect(), path.chars().collect());
                glob(&pattern, &path)
            }
        }
    }

    #[cfg(test)]
    fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        let pattern = Self {
            path: r.s16()?.ok_or_else(bad)?,
            kind: r.int()?,
        };
        r.absent()?;
        Ok(pattern)
    }

    fn write(&self, w: &mut Out<'_>) {
        w.s16(Some(&self.path));
        w.int(self.kind);
        w.absent();
    }
}

/// `PatternMatcher.PATTERN_SIMPLE_GLOB`: `*` repeats the character before
/// it, `.*` takes anything and a backslash keeps the next one as it is.
fn glob(pattern: &[char], text: &[char]) -> bool {
    let (one, rest, any) = match pattern {
        [] => return text.is_empty(),
        ['\\', next, rest @ ..] => (*next, rest, false),
        ['.', rest @ ..] => ('.', rest, true),
        [next, rest @ ..] => (*next, rest, false),
    };
    let same = |found: &char| any || *found == one;
    if let ['*', rest @ ..] = rest {
        let run = text.iter().take_while(|found| same(found)).count();
        return (0..=run).any(|taken| glob(rest, &text[taken..]));
    }
    text.first().is_some_and(same) && glob(rest, &text[1..])
}

/// `PathPermission`: what a part of a provider asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PathPermission {
    pub(crate) pattern: PathPattern,
    pub(crate) read: Option<String>,
    pub(crate) write: Option<String>,
}

/// Android 15 r1 `ProviderInfo`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ProviderInfo {
    pub(crate) component: ComponentInfo,
    pub(crate) authority: Option<String>,
    pub(crate) read_permission: Option<String>,
    pub(crate) write_permission: Option<String>,
    pub(crate) grant_uri_permissions: bool,
    pub(crate) force_uri_permissions: bool,
    /// Null, not empty, when nobody asked for them.
    pub(crate) uri_permission_patterns: Option<Vec<PathPattern>>,
    pub(crate) path_permissions: Option<Vec<PathPermission>>,
    pub(crate) multiprocess: bool,
    pub(crate) init_order: i32,
    pub(crate) flags: i32,
    pub(crate) syncable: bool,
}

impl ProviderInfo {
    #[cfg(test)]
    fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        let component = ComponentInfo::read(r)?;
        Self::read_tail(r, component)
    }

    #[cfg(test)]
    fn read_tail(r: &mut In<'_, '_>, component: ComponentInfo) -> io::Result<Self> {
        let authority = r.s8()?;
        let read_permission = r.s8()?;
        let write_permission = r.s8()?;
        let grant_uri_permissions = r.flag()?;
        let force_uri_permissions = r.flag()?;
        let uri_permission_patterns = r.typed_array(PathPattern::read)?;
        let path_permissions = r.typed_array(|r| {
            Ok(PathPermission {
                pattern: PathPattern::read(r)?,
                read: r.s16()?,
                write: r.s16()?,
            })
        })?;
        Ok(Self {
            component,
            authority,
            read_permission,
            write_permission,
            grant_uri_permissions,
            force_uri_permissions,
            uri_permission_patterns,
            path_permissions,
            multiprocess: r.flag()?,
            init_order: r.int()?,
            flags: r.int()?,
            syncable: r.flag()?,
        })
    }

    fn write(&self, w: &mut Out<'_>) {
        self.write_squashed(w, &mut None);
    }

    fn write_squashed(&self, w: &mut Out<'_>, first: &mut Option<usize>) {
        self.component.write_squashed(w, first);
        w.s8(self.authority.as_deref());
        w.s8(self.read_permission.as_deref());
        w.s8(self.write_permission.as_deref());
        w.flag(self.grant_uri_permissions);
        w.flag(self.force_uri_permissions);
        w.typed_array(self.uri_permission_patterns.as_deref(), |w, pattern| {
            pattern.write(w);
        });
        w.typed_array(self.path_permissions.as_deref(), |w, permission| {
            permission.pattern.write(w);
            w.s16(permission.read.as_deref());
            w.s16(permission.write.as_deref());
        });
        w.flag(self.multiprocess);
        w.int(self.init_order);
        w.int(self.flags);
        w.flag(self.syncable);
    }

    /// `ProviderInfoList.writeToParcel`, a typed list that allows squashing.
    pub(crate) fn write_list(providers: &[Self], writer: &mut Writer) {
        let mut w = Out(writer);
        let mut first = None;
        w.int(providers.len() as i32);
        for provider in providers {
            w.int(1);
            provider.write_squashed(&mut w, &mut first);
        }
    }

    #[cfg(test)]
    pub(crate) fn read_list(reader: &mut Reader<'_>) -> io::Result<Vec<Self>> {
        let mut r = In(reader);
        let mut first = None;
        (0..r.int()?)
            .map(|_| {
                if r.int()? != 1 {
                    return Err(bad());
                }
                let component = ComponentInfo::read_squashed(&mut r, &mut first)?;
                Self::read_tail(&mut r, component)
            })
            .collect()
    }

    /// `ProviderInfo.writeToParcel` inside a larger parcel.
    #[cfg(test)]
    pub(crate) fn read_from(reader: &mut Reader<'_>) -> io::Result<Self> {
        Self::read(&mut In(reader))
    }

    pub(crate) fn write_to(&self, writer: &mut Writer) {
        self.write(&mut Out(writer));
    }
}

/// An AIDL reply carrying `@nullable` typed results: status, then presence.
#[cfg(test)]
fn reply_of<T>(
    bytes: &[u8],
    read: impl FnOnce(&mut In<'_, '_>) -> io::Result<T>,
) -> io::Result<Option<T>> {
    let mut reader = Reader::new(bytes);
    let mut r = In(&mut reader);
    if r.int()? != 0 {
        return Err(unsupported()); // an exception reply
    }
    let value = if r.flag()? { Some(read(&mut r)?) } else { None };
    if !r.0.is_empty() {
        return Err(bad());
    }
    Ok(value)
}

fn reply_with(write: impl FnOnce(&mut Out<'_>)) -> Vec<u8> {
    let mut writer = Writer::default();
    let mut out = Out(&mut writer);
    out.int(0); // no exception
    write(&mut out);
    writer.bytes
}

#[cfg(test)]
pub(crate) fn read_application_reply(bytes: &[u8]) -> io::Result<Option<ApplicationInfo>> {
    reply_of(bytes, ApplicationInfo::read)
}

pub(crate) fn application_reply(info: Option<&ApplicationInfo>) -> Vec<u8> {
    reply_with(|w| match info {
        Some(info) => {
            w.int(1);
            info.write(w);
        }
        None => w.int(0),
    })
}

#[cfg(test)]
pub(crate) fn read_package_reply(bytes: &[u8]) -> io::Result<Option<PackageInfo>> {
    reply_of(bytes, PackageInfo::read)
}

pub(crate) fn package_reply(info: Option<&PackageInfo>) -> Vec<u8> {
    reply_with(|w| match info {
        Some(info) => {
            w.int(1);
            info.write(w);
        }
        None => w.int(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAPTURES: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/quickcore/r1-counter-captures.txt"
    ));

    fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
        line.split(' ')
            .find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
    }

    /// Reference replies of the package manager for one transaction code.
    fn replies(code: &str) -> Vec<Vec<u8>> {
        let mut wanted = Vec::new();
        let mut out = Vec::new();
        for line in CAPTURES.lines().filter(|l| !l.starts_with('#')) {
            let id = field(line, "id").unwrap();
            if field(line, "dir") == Some("request")
                && field(line, "interface") == Some("android.content.pm.IPackageManager")
                && field(line, "code") == Some(code)
            {
                wanted.push(id.to_owned());
            } else if field(line, "dir") == Some("reply") && wanted.iter().any(|w| w == id) {
                let hex = field(line, "hex").unwrap();
                out.push(
                    (0..hex.len())
                        .step_by(2)
                        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                        .collect(),
                );
            }
        }
        out
    }

    #[test]
    fn application_info_round_trips_the_reference_bytes() {
        let replies = replies("9");
        assert_eq!(replies.len(), 2);
        for reply in replies {
            let info = read_application_reply(&reply).unwrap().unwrap();
            assert_eq!(
                info.item.package_name.as_deref(),
                Some("dev.aether.probes.counter")
            );
            assert_eq!((info.uid, info.target_sdk_version), (10009, 35));
            assert_eq!(application_reply(Some(&info)), reply);
        }
    }

    #[test]
    fn package_info_round_trips_the_reference_bytes() {
        let replies = replies("3");
        assert_eq!(replies.len(), 1);
        let info = read_package_reply(&replies[0]).unwrap().unwrap();
        assert_eq!(info.version_name.as_deref(), Some("1.0"));
        assert!(info.application_info.is_some());
        assert_eq!(package_reply(Some(&info)), replies[0]);
    }

    #[test]
    fn two_answers_differ_only_in_the_creation_time() {
        let replies = replies("9");
        let [a, b] =
            [&replies[0], &replies[1]].map(|r| read_application_reply(r).unwrap().unwrap());
        assert_ne!(a.create_timestamp, b.create_timestamp);
        assert_eq!(
            ApplicationInfo {
                create_timestamp: 0,
                ..a
            },
            ApplicationInfo {
                create_timestamp: 0,
                ..b
            }
        );
    }

    #[test]
    fn null_results_and_unsupported_shapes() {
        assert_eq!(
            read_application_reply(&application_reply(None)).unwrap(),
            None
        );
        assert_eq!(read_package_reply(&package_reply(None)).unwrap(), None);
        let mut reply = replies("9").remove(0);
        // An exception status is not a value.
        reply[0] = 0xff;
        assert_eq!(
            read_application_reply(&reply).unwrap_err().kind(),
            ErrorKind::Unsupported
        );
        let mut truncated = replies("3").remove(0);
        truncated.truncate(truncated.len() - 4);
        assert!(read_package_reply(&truncated).is_err());
        let mut longer = replies("9").remove(0);
        longer.extend_from_slice(&[0; 4]);
        assert_eq!(
            read_application_reply(&longer).unwrap_err().kind(),
            ErrorKind::InvalidData
        );
    }

    #[test]
    fn permission_info_matches_android_15_wire_layout() {
        let info = PermissionInfo {
            item: ItemInfo {
                name: Some("android.permission.INTERNET".into()),
                package_name: Some("android".into()),
                ..Default::default()
            },
            protection_level: 0x0,
            flags: 0,
            group: Some("android.permission-group.UNDEFINED".into()),
            background: None,
            description_res: 0x0104_0002,
        };
        let mut w = Writer::default();
        info.write_to(&mut w);
        let mut r = In(&mut Reader::new(&w.bytes));
        let item = ItemInfo::read(&mut r).unwrap();
        assert_eq!(item.name.as_deref(), Some("android.permission.INTERNET"));
        assert_eq!(item.package_name.as_deref(), Some("android"));
        assert_eq!(r.int().unwrap(), 0); // protectionLevel
        assert_eq!(r.int().unwrap(), 0); // flags
        assert_eq!(r.s8().unwrap().as_deref(), Some("android.permission-group.UNDEFINED"));
        assert_eq!(r.s8().unwrap(), None); // backgroundPermission
        assert_eq!(r.int().unwrap(), 0x0104_0002); // descriptionRes
        assert_eq!(r.int().unwrap(), 0); // requestRes
        assert_eq!(r.int().unwrap(), 1); // TextUtils plain CharSequence
        assert_eq!(r.s8().unwrap(), None); // nonLocalizedDescription
        assert_eq!(r.int().unwrap(), -1); // knownCerts null StringSet
        assert!(r.0.is_empty());
    }
}
