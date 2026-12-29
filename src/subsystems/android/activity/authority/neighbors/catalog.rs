use super::*;

/// The other installed apps, as the composition knows them.
pub(crate) trait Others: Send {
    /// The UID an app that this one may see has in this session.
    fn uid(&mut self, package: &str) -> io::Result<Option<u32>>;
    /// The class of the service an Intent names in another app, or why this
    /// app may not use it. `holds` answers for the permissions of this app.
    fn service(
        &mut self,
        intent: &Intent,
        holds: &dyn Fn(&str) -> bool,
    ) -> io::Result<Option<Result<String, String>>>;
    /// Whether another app that this one sees has this Activity, or why this
    /// app may not open it.
    fn activity(
        &mut self,
        _package: &str,
        _class: &str,
        _holds: &dyn Fn(&str) -> bool,
    ) -> io::Result<Option<Result<(), String>>> {
        Ok(None)
    }
    /// Whether the manifest of this app lets it see the other one.
    fn sees(&mut self, _package: &str) -> bool {
        false
    }
    /// The provider of an authority in another app that this one sees.
    fn provider(
        &mut self,
        authority: &str,
        holds: &dyn Fn(&str) -> bool,
    ) -> io::Result<Option<OtherProvider>>;
    /// What this app may read of another one that it sees.
    fn installed(&mut self, package: &str) -> io::Result<Option<Other>>;
    /// The room that this app, or another one that it sees, takes.
    fn occupied(&mut self, _package: &str) -> io::Result<Option<super::super::Occupied>> {
        Ok(None)
    }
    /// The WebView of the device, which this app sees from now on. Only a
    /// package with the code that this version of Aether knows.
    fn web_provider(&mut self) -> io::Result<Option<Other>> {
        Ok(None)
    }
    /// All other installed package names visible to this app under Android
    /// package visibility rules.
    fn visible_packages(&mut self) -> io::Result<Vec<String>> {
        Ok(Vec::new())
    }
    /// Attempts a verified silent in-place update when the caller satisfies
    /// Android 15 `UPDATE_PACKAGES_WITHOUT_USER_ACTION` rules. First installs
    /// always return `NeedsUserAction`.
    fn silent_update(
        &mut self,
        _apk_path: &std::path::Path,
        _installer_package: &str,
        _package_source: i32,
    ) -> io::Result<SilentUpdateOutcome> {
        Ok(SilentUpdateOutcome::NeedsUserAction)
    }
    /// What changed since the last call among the apps that this one sees.
    /// `None` stops following them, and the folders are followed as well.
    fn changed_packages(
        &mut self,
        _folders: Option<&[std::path::PathBuf]>,
    ) -> io::Result<Vec<super::super::ChangedPackage>> {
        Ok(Vec::new())
    }
    /// Readable once something may have changed.
    fn packages_signal(&self) -> Option<std::os::fd::BorrowedFd<'_>> {
        None
    }
    /// Whether the stored APK of an installed app has this SHA-256.
    fn has_apk(&self, _digest: &str) -> bool {
        false
    }
    /// The authenticators of every installed app, this one included. One
    /// type has one authenticator.
    fn authenticators(&mut self) -> io::Result<std::sync::Arc<[Registered]>> {
        Ok(Default::default())
    }
    /// The UID of another app, even one that this one may not see.
    fn uid_of_any(&mut self, package: &str) -> io::Result<Option<u32>> {
        self.uid(package)
    }
    /// Whether one certificate signed this app and the one with this UID.
    fn shares_signature(&mut self, _uid: u32) -> bool {
        false
    }
    /// The app that has this UID in this session.
    fn package(&self, uid: u32) -> Option<String>;
    /// Start bringing the other app in. It says `ARRIVED` when it is here.
    fn reach(&mut self, package: &str) -> io::Result<()>;
    /// The process of this app is ready, so others may come in.
    fn ready(&mut self);
    /// Whether the app with this UID may use a service of this one that asks
    /// for this permission.
    fn admits(&mut self, uid: u32, permission: Option<&str>) -> bool;
}
