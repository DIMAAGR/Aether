//! Assemble package records only after admission. An update reuses prior
//! domain and installation state rather than allocating a fresh identity.
use super::*;
use crate::core::constants::android::identity::{SHELL_SHARED_USER, SYSTEM_SHARED_USER};
use crate::core::constants::android::identity::{SHELL_UID, SYSTEM_UID};

impl Product<'_> {
    pub(crate) fn files(
        mut self,
        app: Application<'_>,
        modified_ms: i64,
        installed_ms: i64,
        modules: impl Iterator<Item = &'static str> + Clone,
        read: impl FnMut(&str) -> io::Result<Option<String>>,
        inodes: impl FnOnce(&[crate::android::installd::DataRequest]) -> io::Result<Vec<[u64; 2]>>,
    ) -> io::Result<PackageFiles> {
        let bad = io::ErrorKind::InvalidData;
        let manifest = &app.inventory.manifest;
        let name = manifest.package.as_str();
        let version = manifest.version_code.ok_or(bad)?;
        let sdk = app_info::target_sdk(manifest)?;
        let target = u16::try_from(sdk).map_err(|_| bad)?;
        let scan = scan(self.system, manifest, || Ok(self.rules.take_splits()))?;
        check_external_certificate(
            app.signing.certificate,
            scan.entries.iter().map(|entry| entry.signing.certificate),
        )?;
        let packages = scan.fresh_document(
            read,
            self.system,
            &app,
            modules.clone(),
            InstallTimes {
                app: Stamp {
                    modified_ms,
                    updated_ms: installed_ms,
                },
                previous: None,
            },
        )?;
        use crate::android::installd::DataRequest;
        let mut requests = Vec::with_capacity(self.system.len());
        for ((apk, &uid), entry) in self.system.iter().zip(&scan.ids.system).zip(&scan.entries) {
            if apk.name() == self.profile.sdk_sandbox {
                continue;
            }
            let target = entry.info.target_sdk_version;
            let seinfo = super::system_se_info(
                apk.name(),
                self.profile.sdk_sandbox,
                entry.info.private_flags as u32,
                target as u32,
            );
            requests.push(DataRequest::new(apk.name(), uid, target, &seinfo)?);
        }
        requests.push(DataRequest::new(
            name,
            scan.ids.app,
            sdk,
            &app_info::default_se_info(sdk),
        )?);
        let pairs = inodes(&requests)?;
        if pairs.len() != requests.len() {
            return Err(bad.into());
        }
        let mut pairs = pairs.into_iter();
        let mut system = Vec::with_capacity(self.system.len() + modules.size_hint().0);
        for apk in self.system {
            let name = apk.name();
            let data = if name == self.profile.sdk_sandbox {
                None
            } else {
                Some(pairs.next().ok_or(bad)?)
            };
            system.push(Installed {
                name,
                first_install_ms: installed_ms,
                data,
            });
        }
        system.extend(modules.map(|name| Installed {
            name,
            first_install_ms: installed_ms,
            data: None,
        }));
        let installed_app = Installed {
            name,
            first_install_ms: installed_ms,
            data: Some(pairs.next().ok_or(bad)?),
        };
        let restrictions = restrictions(&system, &installed_app)?;
        // Reopen through the same parser used at launch before publication.
        let records = super::PackageRecords::read(&packages, name, version, target)?;
        let launch = records.state(&restrictions)?;
        if launch.data != installed_app.data
            || !launch.package.stopped
            || launch.package.app_id as u32 != scan.ids.app
            || launch.package.first_install_time != installed_ms
            || launch.package.last_update_time != installed_ms
        {
            return Err(bad.into());
        }
        let info = app_info::application_info_with_libraries(
            manifest,
            &launch.package,
            0,
            0,
            app.libraries.as_ref(),
        )?;
        let list = records.list(&info, self.profile, &self.rules)?;
        Ok(PackageFiles {
            packages,
            list,
            restrictions,
        })
    }
}

impl Product<'_> {
    /// The records after an update of the app of `before`. The packages of
    /// the image keep their times, and every package its uid and its domain.
    pub(crate) fn updated(
        mut self,
        app: &Application<'_>,
        modified_ms: i64,
        updated_ms: i64,
        modules: impl Iterator<Item = &'static str>,
        read: impl FnMut(&str) -> io::Result<Option<String>>,
        before: &[u8],
    ) -> io::Result<Vec<u8>> {
        let bad = io::ErrorKind::InvalidData;
        let manifest = &app.inventory.manifest;
        let scan = scan(self.system, manifest, || Ok(self.rules.take_splits()))?;
        check_external_certificate(
            app.signing.certificate,
            scan.entries.iter().map(|entry| entry.signing.certificate),
        )?;
        let old = super::named_records(before, b"package", Some(b"packages"))?;
        let domains = crate::android::binary_xml::domain_ids(before)?;
        let times = InstallTimes {
            app: Stamp {
                modified_ms,
                updated_ms,
            },
            previous: Some(old),
        };
        scan.document(
            version::start(read)?,
            self.system,
            app,
            modules,
            times,
            |name| domains.get(name.as_bytes()).copied().ok_or(bad.into()),
        )
    }
}

impl Scan<'_> {
    pub(super) fn fresh_document(
        &self,
        read: impl FnMut(&str) -> io::Result<Option<String>>,
        system: &[ImageApk],
        app: &Application<'_>,
        modules: impl Iterator<Item = &'static str>,
        times: impl PackageTimes,
    ) -> io::Result<Vec<u8>> {
        self.document(version::start(read)?, system, app, modules, times, |_| {
            uuid::random_bytes()
        })
    }

    // Keys are assigned in scan order. Settings writes packages in ArrayMap order.
    pub(super) fn document(
        &self,
        mut doc: Document,
        system: &[ImageApk],
        app: &Application<'_>,
        modules: impl Iterator<Item = &'static str>,
        mut times: impl PackageTimes,
        mut domain_id: impl FnMut(&str) -> io::Result<[u8; 16]>,
    ) -> io::Result<Vec<u8>> {
        let bad = io::ErrorKind::InvalidData;
        let m = &app.inventory.manifest;
        if system.len() != self.entries.len() {
            return Err(bad.into());
        }
        let identity = &app.signing;
        let abi = app.abi()?;
        entry::permissions(&mut doc, &self.registry)?;
        let mut tables = signing::Tables::default();
        let mut rows = BTreeMap::new();
        for (i, apk) in system.iter().enumerate() {
            tables.install(&self.entries[i].signing)?;
            if rows.insert(java_hash(apk.name()), Some(i)).is_some() {
                return Err(bad.into());
            }
        }
        tables.install(identity)?;
        if rows.insert(java_hash(&m.package), None).is_some() {
            return Err(bad.into());
        }
        let mut domains = Domains::default();
        for module in modules {
            domains.add(module, domain_id(module)?, true, false)?;
        }
        for index in rows.into_values() {
            let name = index.map_or(m.package.as_str(), |i| system[i].name());
            let auto_verify = index.is_none() && m.declared.auto_verify;
            let domain = domains.add(name, domain_id(name)?, false, auto_verify)?;
            let Stamp {
                modified_ms,
                updated_ms,
            } = times.stamp(name, index.map(|i| &system[i]))?;
            if let Some(i) = index {
                let e = &self.entries[i];
                entry::write_header(
                    &mut doc,
                    &Header {
                        name,
                        code: e.code,
                        lib: &e.lib,
                        abi: e.abi,
                        uid: self.ids.system[i],
                        modified_ms,
                        updated_ms,
                        domain,
                    },
                    &e.info,
                )?;
                tables.package(&mut doc, &e.signing)?;
            } else {
                let state = app_info::PackageState {
                    code_path: app.code.clone(),
                    app_id: self.ids.app as i32,
                    se_info: app_info::default_se_info(app_info::target_sdk(m)?),
                    primary_cpu_abi: abi.map(str::to_owned),
                    first_install_time: updated_ms,
                    last_update_time: updated_ms,
                    stopped: true,
                    splits: Vec::new(),
                };
                entry::start_package(
                    &mut doc,
                    m,
                    &state,
                    modified_ms,
                    domain,
                    app.libraries.as_ref(),
                )?;
                tables.package(&mut doc, identity)?;
            }
            doc.emit(0x33, b"package", &[])?;
        }
        for (uid, name) in [
            (SYSTEM_UID, SYSTEM_SHARED_USER),
            (SHELL_UID, SHELL_SHARED_USER),
        ] {
            let i = self.ids.system.iter().position(|v| *v == uid).ok_or(bad)?;
            doc.emit(0x32, b"shared-user", &[])?;
            doc.emit(0x2f, b"name", name.as_bytes())?;
            doc.emit(0x6f, b"userId", &uid.to_be_bytes())?;
            tables.signatures(&mut doc, &self.entries[i].signing)?;
            doc.emit(0x33, b"shared-user", &[])?;
        }
        domains.write(&mut doc)?;
        tables.finish(&mut doc)?;
        doc.emit(0x33, b"packages", &[])?;
        doc.bytes.push(0x11);
        Ok(doc.bytes)
    }
}
