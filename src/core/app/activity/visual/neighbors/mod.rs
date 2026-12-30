//! The other installed apps, as one session knows them (AET-200, ADR 105).
//!
//! Each app has a session of its own. The one that calls finds the session of
//! the other by the directory that session has locked, starts it without a
//! window when it is not open, and gives it one stream for each thread of the
//! bridge. What an app may use is decided from the stored APK of both, on
//! both sides. A name that arrives in a greeting is only a name.

use crate::core::constants::units::MIB;

use super::*;
use crate::admission_check;
use crate::android::{
    activity::authority::{ARRIVED, Change, ChangedPackage, FAILED, LINK, Occupied, OtherProvider, Others},
    binder::{
        Arrival, Domain, FixturePrincipal, PeerIdentity,
        bridge::{self, Bridge},
        host_service::HostClient,
    },
    intent::Intent,
    package::{
        app_info,
        authenticator::{self, Authenticator, Registered},
        authority::{Installed, Other, PLATFORM},
        parcel_info::SigningInfo,
        permission_decl,
    },
    permissions::{PERMISSION_GRANTED, Permissions, decisions::Decisions},
};
use crate::platforms::{directory_changes::DirectoryChanges, session_meeting, unix_rights, unix_stream};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Write},
    os::fd::{AsFd, OwnedFd},
    os::unix::net::UnixStream,
    process::Stdio,
    sync::{Arc, Mutex, MutexGuard, mpsc::Sender},
    time::Instant,
};

mod changes;
mod code;
mod connection;
mod discovery;
mod identity;

use code::neighbor_code_dir;
use connection::attend;
pub use connection::open_in_background;
use identity::{granted_among, granted_by, holds, number, permissions, recorded};

#[cfg(test)]
use code::parse_neighbor_code_path;
#[cfg(test)]
use connection::{expect, greet, greeting};

/// The app of the session is 10009. Android gives each app its own number.
const FIRST_UID: u32 = 10_100;
const UIDS: u32 = 9_900;
/// How many times it may end before it answers.
const OPENINGS: u32 = 2;
/// How long the caller looks for a session that is opening. The authority
/// asks again after 60 seconds.
const OPENING: Duration = Duration::from_secs(55);
const POLL: Duration = Duration::from_millis(50);
/// The other session attends this call.
const ATTENDED: u8 = b'A';
const WELCOME: u8 = b'Y';
const NAME_LIMIT: usize = 230;

const LIBRARY_LIMIT: u64 = 64 * MIB;

/// Facts of another app. This process never takes its identity, which stays
/// with the one session that runs it.
struct Known {
    package: String,
    manifest: package::Manifest,
    /// The digest of the certificate that signed it, and the ones before.
    signer: String,
    lineage: package::signature::Lineage,
    /// `None` for a certificate that no `PackageInfo` here can show.
    signing: Option<SigningInfo>,
    digest: [u8; 32],
    has_runtime: bool,
    uid: u32,
}

impl Known {
    fn who(&self) -> package::signature::Signers<'_> {
        package::signature::Signers {
            current: std::slice::from_ref(&self.signer),
            lineage: &self.lineage,
        }
    }
}

#[derive(Default)]
struct State {
    known: BTreeMap<String, Option<Arc<Known>>>,
    /// The manifests of the apps this one could see, read once and only to
    /// choose which one to verify.
    listed: Option<Vec<package::Manifest>>,
    /// What the installed apps declare, for the list of apps it was read from.
    authenticators: Option<(Vec<String>, Vec<Authenticator>)>,
    /// The way into the domain of this session, until it ends.
    arrivals: Option<Sender<Arrival>>,
    /// The channel of each participant that is another app.
    channels: Vec<(u64, UnixStream)>,
    /// The apps that called this one, which it sees since then.
    callers: BTreeSet<String>,
    /// The libraries of others that a process of this app opened, one file
    /// for all of them.
    libraries: BTreeMap<(String, String), Arc<Library>>,
    issued: u64,
}

/// A library of another app, as the linker of the guest can map it.
struct Library {
    file: File,
    /// Where its late page is: offset, size and headers, or zeros.
    late: [u8; 24],
}

struct Shared {
    own: AdmittedApp,
    trace: bool,
    /// Read once, when the first question needs it.
    google_provider: std::sync::OnceLock<bool>,
    state: Mutex<State>,
}

pub(in crate::core::app::activity) struct Neighbors {
    shared: Arc<Shared>,
    meeting: Option<session_meeting::Meeting>,
    stop: Option<UnixStream>,
    door: Option<std::thread::JoinHandle<()>>,
    /// Whether the installed WebView has the code of this version. Forgotten
    /// when that package changes, as the rest that was read from it.
    web_trusted: Option<bool>,
    /// The installed apps, while this one waits for a change of them.
    watch: Option<Watch>,
}

struct Watch {
    changes: DirectoryChanges,
    apps: BTreeMap<String, String>,
    /// The folders of the apps, followed while they are open.
    folders: Vec<File>,
    /// The files that the Aether Installer has.
    staged: Vec<(PathBuf, Option<File>)>,
    /// An earlier attempt consumed the signal but could not rebuild the map.
    retry: bool,
}

fn unavailable(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::NotConnected, what.to_owned())
}

/// Where the session of an installed app has its lock.
fn runtime(package: &str) -> io::Result<Option<PathBuf>> {
    let path = container::path_of(package)?.join("runtime");
    Ok((installation(&path)? == Installation::Installed).then_some(path))
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[derive(Clone)]
pub(in crate::core::app::activity) struct CodeServer(Arc<Shared>);

impl Neighbors {
    pub(in crate::core::app::activity) fn code_server(&self) -> CodeServer {
        CodeServer(Arc::clone(&self.shared))
    }

    /// `directory` is the one that this session has locked.
    pub(in crate::core::app::activity) fn open(
        own: AdmittedApp,
        directory: &File,
        trace: bool,
    ) -> io::Result<Self> {
        Ok(Self {
            shared: Arc::new(Shared {
                own,
                trace,
                google_provider: Default::default(),
                state: Mutex::default(),
            }),
            meeting: Some(session_meeting::Meeting::open(directory)?),
            stop: None,
            door: None,
            web_trusted: None,
            watch: None,
        })
    }

    pub(in crate::core::app::activity) fn attach(&mut self, arrivals: Sender<Arrival>) {
        self.shared.state().arrivals = Some(arrivals);
    }

    fn visible(&self, package: &str) -> io::Result<Option<Arc<Known>>> {
        let Some(other) = self.shared.app(package)? else {
            return Ok(None);
        };
        if self.shared.state().callers.contains(package) {
            return Ok(Some(other));
        }
        let own = self.shared.own()?;
        Ok(self.shared.sees(&own, &other)?.then_some(other))
    }
}

impl Others for Neighbors {
    fn provider(
        &mut self,
        authority: &str,
        platform: &dyn Fn(&str) -> bool,
    ) -> io::Result<Option<OtherProvider>> {
        let Some(package) = self.shared.owner_of(authority)? else {
            return Ok(None);
        };
        let Some(other) = self.visible(&package)? else {
            return Ok(None);
        };
        let libraries = system_profile::resolve_optional_libraries_cached(&other.manifest)?;
        let Some(info) = app_info::offered_provider_with_libraries(
            &other.manifest,
            other.uid,
            authority,
            libraries.as_ref(),
        )?
        else {
            return Ok(None);
        };
        let own = self.shared.own()?;
        // Read once for all the entries, and only when one asks for a
        // permission that is not of the platform.
        let mut declared = None;
        let mut admits = |permission: Option<&String>| match permission {
            None => io::Result::Ok(true),
            Some(name) if platform(name) => Ok(true),
            Some(name) => {
                let declared = match &declared {
                    Some(declared) => declared,
                    None => declared.insert(permission_decl::definitions(&other.manifest)?),
                };
                Ok(granted_among(declared, &own, &other, name))
            }
        };
        let class = info.component.item.name.as_deref().unwrap_or_default();
        let refusal = if !info.component.exported {
            Some(format!("{class} is not exported from UID {}", other.uid))
        } else {
            let paths = (info.path_permissions.iter().flatten())
                .flat_map(|path| [path.read.as_ref(), path.write.as_ref()])
                .flatten()
                .map(Some);
            let mut entries = [
                info.read_permission.as_ref(),
                info.write_permission.as_ref(),
            ]
            .into_iter()
            .chain(paths);
            let open =
                entries.try_fold(false, |open, name| io::Result::Ok(open || admits(name)?))?;
            (!open).then(|| {
                let name = |name: &Option<String>| name.clone().unwrap_or_default();
                let (read, write) = (name(&info.read_permission), name(&info.write_permission));
                format!("{class} requires {read} or {write}")
            })
        };
        Ok(Some(OtherProvider {
            package,
            uid: other.uid,
            info,
            refusal,
        }))
    }

    fn installed(&mut self, package: &str) -> io::Result<Option<Other>> {
        if package == PLATFORM {
            return system_profile::platform_package().map(Some);
        }
        let Some(other) = self.visible(package)? else {
            return Ok(None);
        };
        let mut state = if other.has_runtime {
            recorded(&other)?.package
        } else {
            let target = app_info::target_sdk(&other.manifest)?;
            app_info::PackageState {
                code_path: neighbor_code_dir(&other)?,
                app_id: i32::try_from(other.uid).map_err(|_| io::ErrorKind::InvalidData)?,
                se_info: app_info::default_se_info(target),
                primary_cpu_abi: None,
                first_install_time: 0,
                last_update_time: 0,
                stopped: true,
                splits: Vec::new(),
            }
        };
        // Every session keeps its own app as the first one of the device.
        state.app_id = i32::try_from(other.uid).map_err(|_| io::ErrorKind::InvalidData)?;
        let manifest = other.manifest.clone();
        let libraries = system_profile::resolve_optional_libraries_cached(&manifest)?;
        Ok(Some(Other {
            requested: permissions(&other)?.requested(other.uid),
            installed: Installed {
                manifest,
                state,
                libraries,
                signing: other.signing.clone(),
                install_source: container::install_source(&other.package),
            },
        }))
    }

    fn occupied(&mut self, package: &str) -> io::Result<Option<Occupied>> {
        if package == PLATFORM {
            // r1 does not count what is in the system image.
            return Ok(Some(Occupied::default()));
        }
        if package != self.shared.own.package() && self.visible(package)?.is_none() {
            return Ok(None);
        }
        super::administration::occupied(package).map(Some)
    }

    fn web_provider(&mut self) -> io::Result<Option<Other>> {
        use crate::android::web::provider::{PACKAGE, trusted};
        let known = self.web_trusted;
        let good = match known {
            Some(good) => good,
            None => match container::base_file(PACKAGE) {
                Ok(file) => trusted(&file)?,
                Err(error) if error.kind() == io::ErrorKind::NotFound => false,
                Err(error) => return Err(error),
            },
        };
        self.web_trusted = Some(good);
        if !good || self.shared.own.package() == PACKAGE {
            return Ok(None);
        }
        self.shared.state().callers.insert(PACKAGE.into());
        self.installed(PACKAGE)
    }

    fn visible_packages(&mut self) -> io::Result<Vec<String>> {
        let own = self.shared.own()?;
        let mut candidates: BTreeSet<String> = match package::in_sight(&own.manifest)? {
            Some(names) => names.iter().cloned().collect(),
            None => (container::container_states()?.into_iter())
                .map(|(name, _)| name)
                .collect(),
        };
        candidates.extend(self.shared.state().callers.iter().cloned());
        // Verified below, as any other.
        let provider = [package::microg::GMS_PACKAGE, package::microg::COMPANION_PACKAGE];
        if self.shared.google_provider() {
            candidates.extend(provider.map(String::from));
        }
        candidates.remove(&own.package);
        let mut visible = Vec::new();
        for name in candidates {
            // A light manifest cannot settle provider visibility. Skip only
            // this negative hint, never the authoritative lookup below.
            let skip_hint = provider.contains(&name.as_str()) || {
                let state = self.shared.state();
                state.known.contains_key(&name) || state.callers.contains(&name)
            };
            if !skip_hint {
                let light = container::base_file(&name)
                    .and_then(|file| package::unverified_manifest_light(&file));
                if let Ok(manifest) = light
                    && let Ok(false) = package::sees(&own.manifest, &manifest)
                {
                    continue;
                }
            }
            match self.visible(&name) {
                Ok(Some(_)) => visible.push(name),
                Ok(None) => {}
                Err(error) => eprintln!("neighbors: visibility of {name}: {error}"),
            }
        }
        Ok(visible)
    }

    fn changed_packages(
        &mut self,
        staged: Option<&[PathBuf]>,
    ) -> io::Result<Vec<ChangedPackage>> {
        let Some(staged) = staged else {
            self.watch = None;
            return Ok(Vec::new());
        };
        let Some(watch) = &mut self.watch else {
            let changes = DirectoryChanges::new()?;
            let (apps, folders) = container::installed_now(|dir| changes.follow(dir))?;
            let mut watch = Watch {
                changes,
                apps,
                folders,
                staged: Vec::new(),
                retry: false,
            };
            watch.follow_stages(staged)?;
            self.watch = Some(watch);
            return Ok(Vec::new());
        };
        watch.follow_stages(staged)?;
        if !watch.retry && watch.changes.next().is_none() {
            return Ok(Vec::new());
        }
        // Coalesce old signals without letting a busy writer hold the
        // dispatcher forever. Never drain a newly installed subscription.
        for _ in 0..watch.folders.len() + watch.staged.len() {
            if watch.changes.next().is_none() {
                break;
            }
        }
        watch.retry = true;
        let (apps, folders) = container::installed_now(|dir| watch.changes.follow(dir))?;
        let before = std::mem::replace(&mut watch.apps, apps);
        watch.folders = folders;
        watch.retry = false;
        let mut found = Vec::new();
        for (name, digest) in &watch.apps {
            match before.get(name) {
                None => found.push((name.clone(), Change::Added)),
                Some(old) if old != digest => found.push((name.clone(), Change::Updated)),
                Some(_) => {}
            }
        }
        let gone = before.keys().filter(|name| !watch.apps.contains_key(*name));
        found.extend(gone.map(|name| (name.clone(), Change::Removed)));
        let own = self.shared.own.package();
        found.retain(|(name, _)| name != own);
        let mut told = Vec::new();
        for (package, change) in found {
            let old = {
                if package == crate::android::web::provider::PACKAGE {
                    self.web_trusted = None;
                }
                let mut state = self.shared.state();
                state.listed = None;
                state.libraries.retain(|(owner, _), _| *owner != package);
                state.known.remove(&package).flatten()
            };
            let seen = if change == Change::Removed {
                // Nothing is left to read, so one that this app never met
                // stays unsaid.
                match &old {
                    Some(old) => self.shared.sees(&*self.shared.own()?, old)?.then_some(old.uid),
                    None => None,
                }
            } else {
                match self.visible(&package) {
                    Ok(other) => other.map(|other| other.uid),
                    Err(error) => {
                        eprintln!("neighbors: {package} changed: {error}");
                        None
                    }
                }
            };
            told.extend(seen.map(|uid| ChangedPackage {
                package,
                uid,
                change,
            }));
        }
        Ok(told)
    }

    fn packages_signal(&self) -> Option<std::os::fd::BorrowedFd<'_>> {
        self.watch.as_ref().map(|watch| watch.changes.as_fd())
    }

    fn has_apk(&self, digest: &str) -> bool {
        (self.watch.as_ref()).is_some_and(|watch| watch.apps.values().any(|have| have == digest))
    }

    fn authenticators(&mut self) -> io::Result<Arc<[Registered]>> {
        let declared = self.shared.declared_authenticators()?;
        if declared.is_empty() {
            return Ok(Default::default());
        }
        let own = self.shared.own()?;
        (declared.into_iter())
            .map(|authenticator| {
                let same = authenticator.package == own.package;
                let other = self.shared.app(&authenticator.package)?;
                Ok(Registered {
                    managed: same
                        || other.is_some_and(|other| {
                            other.who().serves(own.who(), package::signature::AUTH)
                        }),
                    // One that nobody can tell stays hidden, and only it.
                    visible: same
                        || (self.visible(&authenticator.package))
                            .inspect_err(|error| eprintln!("accounts: authenticators: {error}"))
                            .is_ok_and(|seen| seen.is_some()),
                    authenticator,
                })
            })
            .collect()
    }

    fn uid_of_any(&mut self, package: &str) -> io::Result<Option<u32>> {
        Ok(self.shared.app(package)?.map(|other| other.uid))
    }

    fn shares_signature(&mut self, uid: u32) -> bool {
        let Ok(own) = self.shared.own() else {
            return false;
        };
        let state = self.shared.state();
        (state.known.values().flatten())
            .find(|other| other.uid == uid)
            .is_some_and(|other| own.who().serves(other.who(), package::signature::AUTH))
    }

    fn package(&self, uid: u32) -> Option<String> {
        (self.shared.state().known.values().flatten())
            .find(|other| other.uid == uid && other.package != self.shared.own.package())
            .map(|other| other.package.clone())
    }

    fn uid(&mut self, package: &str) -> io::Result<Option<u32>> {
        Ok(self.visible(package)?.map(|other| other.uid))
    }

    fn service(
        &mut self,
        intent: &Intent,
        platform: &dyn Fn(&str) -> bool,
    ) -> io::Result<Option<Result<String, String>>> {
        let package = (intent.component.as_ref().map(|(package, _)| package))
            .or(intent.package.as_ref())
            .ok_or(io::ErrorKind::InvalidInput)?;
        let Some(other) = self.visible(package)? else {
            return Ok(None);
        };
        let class = match &intent.component {
            Some((_, class)) => Some(class.clone()),
            None => {
                let action = intent.action.as_deref();
                app_info::accepting_services(&other.manifest, action, &intent.categories)?
                    .into_iter()
                    .next()
            }
        };
        let Some(class) = class else { return Ok(None) };
        let libraries = system_profile::resolve_optional_libraries_cached(&other.manifest)?;
        let Some(offer) =
            app_info::offered_with_libraries(&other.manifest, &class, libraries.as_ref())?
        else {
            return Ok(None);
        };
        if !offer.exported {
            return Ok(Some(Err(format!("{class} is not exported"))));
        }
        Ok(Some(match offer.permission {
            Some(name) if !platform(&name) && !granted_by(&*self.shared.own()?, &other, &name)? => {
                Err(format!("{class} asks for {name}"))
            }
            _ => Ok(class),
        }))
    }

    fn activity(
        &mut self,
        package: &str,
        class: &str,
        platform: &dyn Fn(&str) -> bool,
    ) -> io::Result<Option<Result<(), String>>> {
        let Some(other) = self.visible(package)?.filter(|other| other.has_runtime) else {
            return Ok(None);
        };
        let libraries = system_profile::resolve_optional_libraries_cached(&other.manifest)?;
        let Some(offer) = app_info::offered_activity(&other.manifest, class, libraries.as_ref())?
        else {
            return Ok(None);
        };
        if !offer.exported {
            return Ok(Some(Err(format!("not exported from uid {}", other.uid))));
        }
        Ok(Some(match offer.permission {
            Some(name) if !platform(&name) && !granted_by(&*self.shared.own()?, &other, &name)? => {
                Err(format!("requires {name}"))
            }
            _ => Ok(()),
        }))
    }

    fn sees(&mut self, package: &str) -> bool {
        let seen = || -> io::Result<bool> {
            let Some(other) = self.shared.app(package)? else {
                return Ok(false);
            };
            self.shared.sees(&*self.shared.own()?, &other)
        };
        seen().unwrap_or(false)
    }

    fn reach(&mut self, package: &str) -> io::Result<()> {
        let other = (self.shared.app(package)?).ok_or(io::ErrorKind::NotFound)?;
        if !other.has_runtime {
            return Err(io::ErrorKind::NotFound.into());
        }
        let shared = self.shared.clone();
        std::thread::Builder::new()
            .name("neighbor".into())
            .spawn(move || {
                let Err(error) = shared.call(&other) else {
                    return;
                };
                eprintln!("neighbors: {}: {error}", other.package);
                // Who waits for it learns now, not when the wait is over.
                if let Ok((entry, domain, activity)) = shared.enter(&other) {
                    if let Err(error) = bridge::offer(&domain, activity, LINK, FAILED) {
                        eprintln!("neighbors: {}: {error}", other.package);
                    }
                    shared.leave(entry);
                }
            })?;
        Ok(())
    }

    fn ready(&mut self) {
        let Some(meeting) = self.meeting.take() else {
            return;
        };
        let open = || -> io::Result<_> {
            let (stop, stopped) = UnixStream::pair()?;
            let shared = self.shared.clone();
            let door = std::thread::Builder::new()
                .name("neighbors".into())
                .spawn(move || attend(&meeting, &shared, &stopped))?;
            Ok((stop, door))
        };
        match open() {
            Ok((stop, door)) => (self.stop, self.door) = (Some(stop), Some(door)),
            Err(error) => eprintln!("neighbors: {error}"),
        }
    }

    fn admits(&mut self, uid: u32, permission: Option<&str>) -> bool {
        let Some(permission) = permission else {
            return true;
        };
        let caller = (self.shared.state().known.values().flatten())
            .find(|other| other.uid == uid)
            .cloned();
        let Some(caller) = caller else { return false };
        let allowed = (self.shared.own()).and_then(|own| {
            Ok(granted_by(&caller, &own, permission)? || holds(&caller, permission)?)
        });
        allowed.unwrap_or_else(|error| {
            eprintln!("neighbors: {}: {permission}: {error}", caller.package);
            false
        })
    }

    fn silent_update(
        &mut self,
        apk_path: &std::path::Path,
        installer_package: &str,
        package_source: i32,
    ) -> io::Result<crate::android::activity::authority::SilentUpdateOutcome> {
        container::silent_update_from_store(apk_path, installer_package, package_source)
    }
}

impl Drop for Neighbors {
    /// The domain ends once nobody can enter it and every participant left.
    fn drop(&mut self) {
        let (arrivals, channels) = {
            let mut state = self.shared.state();
            (state.arrivals.take(), std::mem::take(&mut state.channels))
        };
        drop(arrivals);
        for (_, channel) in channels {
            unix_stream::retire(&channel);
        }
        self.stop = None;
        if let Some(door) = self.door.take() {
            let _ = door.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_waits_for_a_session_that_is_still_opening() -> io::Result<()> {
        let path = std::env::temp_dir().join(format!("aet-greet-{}", std::process::id()));
        fs::create_dir(&path)?;
        let directory = File::open(&path)?;
        let (_stop, stopped) = UnixStream::pair()?;
        let meeting = session_meeting::Meeting::open(&directory)?;
        let session = session_meeting::connect(&directory)?.unwrap();
        let call = std::thread::spawn(move || greet(session, "org.example.caller"));
        // Sockets that close here make macOS look for what nobody holds.
        for _ in 0..100 {
            let (carrier, _far) = UnixStream::pair()?;
            let (kept, sent) = UnixStream::pair()?;
            unix_rights::send_marked_file(carrier.as_fd(), &File::from(OwnedFd::from(sent)))?;
            drop((carrier, kept));
        }
        let mut session = meeting.next(&stopped)?.unwrap();
        let (name, theirs) = greeting(&mut session)?;
        session.write_all(&[WELCOME])?;
        let ours = call.join().unwrap()?;
        assert_eq!(
            (name.as_str(), ours.len()),
            ("org.example.caller", theirs.len())
        );
        for (mut one, mut other) in ours.into_iter().zip(theirs) {
            one.write_all(b"x")?;
            expect(&mut other, b'x')?;
        }
        drop(meeting);
        fs::remove_dir(path)
    }

    #[test]
    fn parse_neighbor_code_path_rejects_traversal_and_bad_shapes() {
        assert_eq!(
            parse_neighbor_code_path("/data/app/~~UNTslXZT696izwe2U-W_7A==/com.google.android.gms-1V94FdcPmEzJKa1GC-000w==/base.apk"),
            Some("com.google.android.gms")
        );
        for bad in [
            "/data/data/com.google.android.gms/base.apk",
            "/data/app/~~a/../com.google.android.gms-b/base.apk",
            "/data/app/~~a/com.google.android.gms-b/lib/arm64/libx.so",
            "/data/app/~~a/com.google.android.gms/base.apk",
            "/data/app/~~a/-b/base.apk",
            "/data/app/~~a/bad$pkg-b/base.apk",
            "/data/app/~~/pkg-b/base.apk",
            "/data/app/~~a/pkg-/base.apk",
            "/data/app/~~a/pkg-b/split.apk",
        ] {
            assert_eq!(parse_neighbor_code_path(bad), None, "{bad}");
        }
    }
}
