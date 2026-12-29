//! Package discovery. A provider hint never replaces admission of the APK.
use super::*;

fn hex_to_32(hex: &str) -> io::Result<[u8; 32]> {
    if hex.len() != 64 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut out = [0u8; 32];
    for (slot, pair) in out.iter_mut().zip(hex.as_bytes().chunks_exact(2)) {
        let s = std::str::from_utf8(pair).map_err(|_| io::ErrorKind::InvalidData)?;
        *slot = u8::from_str_radix(s, 16).map_err(|_| io::ErrorKind::InvalidData)?;
    }
    Ok(out)
}

impl Shared {
    /// The stored APK is read and verified once for each session.
    /// Service-only/companion `.aet` packages without an enabled launcher
    /// (e.g. `com.android.vending`) are still exposed as read-only package
    /// metadata when their sole incompatibility is the missing launcher, while
    /// runtime activation (`reach`) remains gated on `has_runtime`.
    pub(super) fn app(&self, package: &str) -> io::Result<Option<Arc<Known>>> {
        let known = self.state().known.get(package).cloned();
        let has_runtime = match known {
            // One that was still being prepared may be ready by now.
            Some(Some(app)) if !app.has_runtime && runtime(package)?.is_some() => {
                self.state().known.remove(package);
                true
            }
            Some(known) => return Ok(known),
            None => runtime(package)?.is_some(),
        };
        // The receipt names the installation. Its signed manifest must
        // agree before we expose certificate metadata or assign a UID.
        let check_name = |manifest: &package::Manifest| {
            if manifest.package == package {
                Ok(())
            } else {
                Err(io::Error::from(io::ErrorKind::InvalidData))
            }
        };
        let read = if has_runtime {
            Some(container::inspect_stored_base(package, |file, digest_hex| {
                let signature = package::signature::verify_file_with_digest(file, digest_hex)
                    .map_err(io::Error::other)?;
                if signature.signers.len() != 1 {
                    return Err(io::ErrorKind::Unsupported.into());
                }
                // The provider list is a hint from a different open. Even
                // resolved components cannot identify the signed APK here.
                let manifest = package::unverified_manifest(file).map_err(io::Error::other)?;
                check_name(&manifest)?;
                let signing = package::settings::verified_signing_info_from_file(
                    file,
                    &signature,
                    digest_hex,
                )
                .inspect_err(|e| eprintln!("neighbors: {package}: signature: {e}"))
                .ok();
                let digest = hex_to_32(digest_hex)?;
                Ok((manifest, signature, signing, digest))
            })?)
        } else {
            match container::stored_mapped_with_digest(package) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(e),
                Ok((_, bytes, digest_hex)) => {
                    let report = admission_check::preflight_bytes_with_digest(&bytes, &digest_hex)
                        .map_err(|(_, message)| io::Error::other(message))?;
                    check_name(&report.inventory.manifest)?;
                    let launcher_only = report
                        .incompatibilities
                        .iter()
                        .all(|item| item == "launcher MAIN/LAUNCHER habilitado ausente");
                    if !launcher_only || report.signature.signers.len() != 1 {
                        None
                    } else {
                        let signing = package::settings::verified_signing_info_with_digest(
                            &bytes,
                            &report.signature,
                            &digest_hex,
                        )
                        .inspect_err(|e| eprintln!("neighbors: {package}: signature: {e}"))
                        .ok();
                        let digest = hex_to_32(&digest_hex)?;
                        Some((report.inventory.manifest, report.signature, signing, digest))
                    }
                }
            }
        };
        let mut state = self.state();
        // Another lookup may have published while we were reading the APK.
        // Its result takes precedence even when it took the last free UID.
        if let Some(existing) = state.known.get(package) {
            return Ok(existing.clone());
        }
        let known = if let Some((manifest, mut signature, signing, digest)) = read {
            Some(Arc::new(Known {
                package: package.into(),
                manifest,
                signer: signature.signers.swap_remove(0),
                lineage: signature.lineage,
                signing,
                digest,
                has_runtime,
                uid: number(package, &state.known)?,
            }))
        } else {
            None
        };
        state.known.insert(package.into(), known.clone());
        Ok(known)
    }

    /// Whether the user switched on the provider of the Google services.
    pub(super) fn google_provider(&self) -> bool {
        *self.google_provider.get_or_init(|| {
            (std::env::home_dir()).is_some_and(|home| package::microg::load_enabled(&home))
        })
    }

    pub(super) fn sees(&self, own: &Known, other: &Known) -> io::Result<bool> {
        if package::seen_by_all(&other.manifest, &other.signer, self.google_provider()) {
            return Ok(true);
        }
        package::sees(&own.manifest, &other.manifest)
    }

    pub(super) fn own(&self) -> io::Result<Arc<Known>> {
        self.app(self.own.package())?
            .ok_or_else(|| unavailable("this app has no container"))
    }

}

impl Shared {
    /// The authenticators of every installed app, one for each type.
    pub(super) fn declared_authenticators(&self) -> io::Result<Vec<Authenticator>> {
        let installed: Vec<String> = (container::container_states()?.into_iter())
            .filter(|(_, state)| *state == Installation::Container)
            .map(|(name, _)| name)
            .collect();
        if let Some((names, found)) = &self.state().authenticators
            && *names == installed
        {
            return Ok(found.clone());
        }
        let mut found = Vec::new();
        for name in &installed {
            match self.declared_by(name) {
                Ok(Some((since, declared))) => {
                    found.extend(declared.into_iter().map(|one| (since, one)));
                }
                Ok(None) => {}
                // One app that cannot be read does not hide the others.
                Err(error) => eprintln!("accounts: authenticator of {name}: {error}"),
            }
        }
        // A type stays with the app that has accounts of it, and then with
        // the first one that was installed. A later app does not take it.
        let owners = crate::android::accounts::list_public(&container::home()?)?;
        found.sort_by_cached_key(|(since, one)| {
            let owns = (owners.iter()).any(|account| {
                account.account_type == one.account_type && account.owner_package == one.package
            });
            (one.account_type.clone(), !owns, *since, one.package.clone())
        });
        let mut found: Vec<_> = found.into_iter().map(|(_, one)| one).collect();
        found.dedup_by(|later, kept| later.account_type == kept.account_type);
        self.state().authenticators = Some((installed, found.clone()));
        Ok(found)
    }

    /// Only an app whose manifest names one is verified. With when it was
    /// installed.
    fn declared_by(&self, package: &str) -> io::Result<Option<(i64, Vec<Authenticator>)>> {
        let file = container::base_file(package)?;
        let light = package::unverified_manifest_light(&file)?;
        if app_info::described_services(&light, authenticator::ACTION)?.is_empty() {
            return Ok(None);
        }
        let Some(known) = self.app(package)? else {
            return Ok(None);
        };
        let (_, file, digest) = container::stored_file_and_digest(package)?;
        if hex_to_32(&digest)? != known.digest {
            return Err(unavailable("the app changed"));
        }
        let declared = authenticator::declared(&known.manifest, &mut |name, limit| {
            crate::shared::codecs::zip::ZipArchive::peek(&file, name, limit)
        })?;
        let since = recorded(&known).map_or(i64::MAX, |state| state.package.first_install_time);
        Ok(Some((since, declared)))
    }

    /// The app that may declare this authority, still to be verified.
    pub(super) fn owner_of(&self, authority: &str) -> io::Result<Option<String>> {
        let own = self.own()?;
        let mut state = self.state();
        if state.listed.is_none() {
            let names = match package::in_sight(&own.manifest)? {
                Some(names) => names.to_vec(),
                None => (container::container_states()?.into_iter())
                    .map(|(name, _)| name)
                    .collect(),
            };
            let listed = (names.into_iter().filter(|name| *name != own.package))
                .filter_map(|name| {
                    let read = container::base_file(&name)
                        .and_then(|file| package::unverified_manifest_for_providers(&file));
                    match read {
                        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                        Err(error) => {
                            eprintln!("neighbors: {name}: {error}");
                            None
                        }
                        Ok(manifest) if manifest.package == name => Some(manifest),
                        Ok(_) => None,
                    }
                })
                .collect();
            state.listed = Some(listed);
        }
        for manifest in state.listed.iter().flatten() {
            // One that cannot be read never hides the others.
            match app_info::provider_class(manifest, authority) {
                Ok(Some(_)) => return Ok(Some(manifest.package.clone())),
                Ok(None) => {}
                Err(error) => eprintln!("neighbors: {}: {error}", manifest.package),
            }
        }
        Ok(None)
    }
}
