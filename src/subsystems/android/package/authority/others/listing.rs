use super::*;

impl PackageAuthority {
    /// `IPackageManager.getInstalledPackages` (`36`) and
    /// `getInstalledApplications` (`39`), returning a `ParceledListSlice`
    /// restricted to the caller's own package and the installed apps admitted
    /// under Android package visibility (`Neighbors::visible_packages`).
    pub(in super::super) fn installed_list(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        use std::io::Write;

        let flags = request.i64().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        finish(request)?;
        if user != 0 {
            return Err(unanswered(format!("installed list for user {user}")));
        }
        let flags = own_user_only(call.uid, user, flags, self.store)?;
        let own = (self.packages.iter())
            .find(|p| p.state.app_id as u32 == call.uid)
            .ok_or_else(|| unanswered(format!("installed list for uid {}", call.uid)))?;
        let refused = |error: io::Error| unanswered(error.to_string());
        let now = (self.uptime_millis)().map_err(refused)?;
        if call.code == GET_INSTALLED_APPLICATIONS {
            if flags & !app_info::ANSWERED_FLAGS != 0 {
                return Err(unanswered(format!(
                    "installed applications flags {flags:#x}"
                )));
            }
            let first = own.application_info(flags, now).map_err(refused)?;
            let others = self.others.iter().filter_map(|other| {
                other
                    .installed
                    .application_info(flags, now)
                    .inspect_err(|error| {
                        let _ = writeln!(
                            io::stderr(),
                            "package-authority: skipped {} in getInstalledApplications: {error}",
                            other.installed.manifest.package
                        );
                    })
                    .ok()
            });
            reply.inline_list(
                "android.content.pm.ApplicationInfo",
                std::iter::once(first).chain(others),
                |w, app| app.write_to(w),
            );
            return Ok(());
        }
        // `ComputerEngine.getInstalledPackagesBody`: the factory version of the
        // system packages, and APEX packages too. No app installed here was in
        // the system image, and the modules of the image are not listed yet.
        let only_system = flags & MATCH_FACTORY_ONLY != 0;
        if flags & MATCH_APEX != 0 {
            let _ = writeln!(
                io::stderr(),
                "package-authority: APEX packages left out of getInstalledPackages"
            );
        }
        let flags = flags & !(MATCH_FACTORY_ONLY | MATCH_APEX);
        if flags & !(app_info::ANSWERED_FLAGS | app_info::PARTS) != 0 {
            return Err(unanswered(format!("installed packages flags {flags:#x}")));
        }
        let build_pkg = |pkg: &Installed, requested: &[(String, i32)]| -> io::Result<_> {
            let mut info = pkg.package_info(flags & !app_info::PARTS, now)?;
            let effective = pkg.reported_signing(flags, self.microg_compat_enabled);
            app_info::complete(
                &mut info,
                &pkg.manifest,
                effective.as_deref(),
                requested,
                self.low_ram,
                flags,
            )?;
            Ok(info)
        };
        // Resolve the caller before writing any reply. A malformed neighbor
        // is skipped, so the remaining records can stream directly into it.
        let first = build_pkg(own, &self.requested).map_err(refused)?;
        let others = self.others.iter().filter_map(|other| {
            build_pkg(&other.installed, &other.requested)
                .inspect_err(|error| {
                    let _ = writeln!(
                        io::stderr(),
                        "package-authority: skipped {} in getInstalledPackages: {error}",
                        other.installed.manifest.package
                    );
                })
                .ok()
        });
        let visible = std::iter::once(first).chain(others).filter(|info| {
            !only_system
                || info
                    .application_info
                    .as_ref()
                    .is_some_and(|app| app.flags & app_info::FLAG_SYSTEM != 0)
        });
        reply.inline_list("android.content.pm.PackageInfo", visible, |w, info| {
            info.write_to(w)
        });
        Ok(())
    }
}
