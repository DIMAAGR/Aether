use super::*;

fn long_array(writer: &mut Writer, values: &[i64]) {
    writer.i32(values.len() as i32);
    for value in values {
        writer.i64(*value);
    }
}

impl BindApplication {
    pub(super) fn common_services(&self) -> io::Result<Vec<(&'static str, Binder)>> {
        let mut services = Vec::new();
        for &name in COMMON {
            let mut matches = self.services.iter().filter(|(key, _)| key == name);
            if let Some((_, handle)) = matches.next() {
                if matches!(handle, Binder::Null | Binder::Handle(0) | Binder::Local(0))
                    || matches.next().is_some()
                {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                services.push((name, *handle));
            }
        }
        Ok(services)
    }

    pub(crate) fn parcel(&self, fonts: Option<&(Arc<File>, u64)>) -> io::Result<Parcel> {
        let region = fonts
            .map(|(file, size)| SharedRegion::fonts(file, *size))
            .transpose()?;
        let (bytes, offsets) = self.write(region.is_some())?;
        let mut parcel = Parcel::new(bytes, offsets);
        parcel.file = fonts.map(|(file, _)| Arc::clone(file));
        parcel.region = region;
        Ok(parcel)
    }

    pub(super) fn write(&self, has_fonts: bool) -> io::Result<(Vec<u8>, Vec<u64>)> {
        // No admitted app needs a legacy serial. Never read a host identifier
        // or silently substitute UNKNOWN if a future app needs that contract.
        if self.info.needs_legacy_build_serial() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "legacy Build.SERIAL",
            ));
        }
        let mut writer = Writer::default();
        let mut offsets = Vec::new();
        writer
            .interface(DESCRIPTOR)
            .string(&self.process_name)
            .i32(1);
        self.info.write_to(&mut writer);
        // No sandbox client.
        writer.i32(-1).i32(-1).i32(0).i32(1);
        for provider in &self.providers {
            let component = &provider.component;
            if component.application != self.info
                || component.item.package_name != self.info.item.package_name
                || component.process_name.as_ref() != Some(&self.process_name)
                || !component.enabled
                || component.item.name.is_none()
                || component.item.metadata.is_some()
                || matches!(provider.authority.as_deref(), None | Some("" | "settings"))
            {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
        }
        if self.providers.is_empty() {
            writer.i32(-1);
        } else {
            // Checked above: every entry repeats this binding's application.
            ProviderInfo::write_list(&self.providers, &mut writer);
        }
        // testName, profilerInfo, testArguments.
        writer.i32(0).i32(0).i32(0);
        writer.null_binder();
        writer.null_binder();
        // debugMode, enableBinderTracking, trackAllocation,
        // restrictedBackupMode, persistent.
        writer.i32(0).i32(0).i32(0).i32(0).i32(0);
        writer.i32(1);
        self.config.write(&mut writer);
        writer.i32(1);
        self.compat.write(&mut writer);
        let services = self.common_services()?;
        writer.i32(services.len() as i32);
        for (name, handle) in services {
            writer.i32(VAL_STRING).string(name).i32(VAL_IBINDER);
            match handle {
                Binder::Local(node) => push_binder(&mut writer, &mut offsets, node),
                Binder::Handle(id) => writer.handle(&mut offsets, id),
                Binder::Null => return Err(io::ErrorKind::InvalidData.into()),
            }
        }
        writer.i32(1);
        let settings = self
            .core_settings
            .iter()
            .map(|(key, value)| {
                let value = match value {
                    CoreSetting::Integer(value) => Reply::Integer(*value),
                    CoreSetting::Float(value) => Reply::Float(*value),
                    CoreSetting::String(value) => Reply::String(Some(value)),
                };
                (key.as_str(), value)
            })
            .collect();
        bundle::write(&mut writer, settings);
        writer.string("unknown"); // android.os.Build.UNKNOWN
        // autofillOptions, contentCaptureOptions.
        writer.i32(0).i32(0);
        long_array(&mut writer, &self.changes.disabled);
        long_array(&mut writer, &self.changes.loggable);
        if has_fonts {
            writer.i32(1);
            offsets.push(writer.bytes.len() as u64);
            writer.i32(TYPE_FD as i32).i32(0).i64(0).i64(1);
        } else {
            writer.i32(0);
        }
        writer
            .i64(self.start_elapsed_millis)
            .i64(self.start_uptime_millis);
        Ok((writer.bytes, offsets))
    }
}
