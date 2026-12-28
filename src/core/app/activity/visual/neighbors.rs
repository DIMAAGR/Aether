//! The other installed apps, as one session knows them (AET-200, ADR 105).
//!
//! Each app has a session of its own. The one that calls finds the session of
//! the other by the directory that session has locked, starts it without a
//! window when it is not open, and gives it one stream for each thread of the
//! bridge. What an app may use is decided from the stored APK of both, on
//! both sides. A name that arrives in a greeting is only a name.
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
use crate::platforms::{directory_changes::DirectoryChanges, session_meeting, unix_rights};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Write},
    net::Shutdown,
    os::fd::{AsFd, OwnedFd},
    os::unix::net::UnixStream,
    process::Stdio,
    sync::{Arc, Mutex, MutexGuard, mpsc::Sender},
    time::Instant,
};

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
const LIBRARY_LIMIT: u64 = 64 * 1024 * 1024;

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
    listed: Option<Vec<(package::Manifest, bool)>>,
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
    /// Whether the installed WebView has the code of this version.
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
}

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

fn unavailable(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::NotConnected, what.to_owned())
}

/// Stable for an app, so that what an app remembers of another holds in the
/// next session. Two names that meet take the next number.
fn number(package: &str, known: &BTreeMap<String, Option<Arc<Known>>>) -> u32 {
    let hash = (package.bytes()).fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    let taken = |uid| known.values().flatten().any(|other| other.uid == uid);
    (0..UIDS)
        .map(|step| FIRST_UID + (hash % UIDS + step) % UIDS)
        .find(|uid| !taken(*uid))
        .unwrap_or(FIRST_UID)
}

/// Where the session of an installed app has its lock.
fn runtime(package: &str) -> io::Result<Option<PathBuf>> {
    let path = container::path_of(package)?.join("runtime");
    Ok((installation(&path)? == Installation::Installed).then_some(path))
}

/// Whether `caller` holds a permission that `owner` declares. The user has no
/// way yet to allow a runtime permission of an app, so that one is denied.
fn granted_by(caller: &Known, owner: &Known, permission: &str) -> io::Result<bool> {
    let Some(definition) = (permission_decl::definitions(&owner.manifest)?.into_iter())
        .find(|definition| definition.name == permission)
    else {
        return Ok(false);
    };
    Ok(caller.manifest.permissions.iter().any(|p| p == permission)
        && match definition.base() {
            permission_decl::PROTECTION_NORMAL => true,
            permission_decl::PROTECTION_SIGNATURE => {
                owner.who().shares(caller.who(), package::signature::PERMISSION)
            }
            _ => false,
        })
}

/// The platform permissions of an app that is not of this session.
fn permissions(app: &Known) -> io::Result<Permissions> {
    use std::sync::OnceLock;
    static BASE: OnceLock<Permissions> = OnceLock::new();
    static SPLITS: OnceLock<Vec<package::system_config::SplitPermission>> = OnceLock::new();
    let base = match BASE.get() {
        Some(base) => base,
        None => {
            let built = Permissions::new(&system_profile::platform_manifest()?)?;
            BASE.get_or_init(|| built)
        }
    };
    let mut registry = base.clone();
    registry.install(app.uid, &app.manifest, None, || {
        let splits = match SPLITS.get() {
            Some(splits) => splits,
            None => {
                let loaded = system_profile::platform_rules(false)?.take_splits();
                SPLITS.get_or_init(|| loaded)
            }
        };
        Ok(splits.clone())
    })?;
    let directory = container::located(&app.package)?;
    registry.apply(app.uid, &Decisions::load(&directory, &app.package)?)?;
    Ok(registry)
}

fn holds(app: &Known, permission: &str) -> io::Result<bool> {
    let answer = permissions(app)?.check(Some(permission), app.uid, 0, app.uid)?;
    Ok(answer == PERMISSION_GRANTED)
}

/// What the installation of another app recorded. Its session may be open,
/// so this reads what it last sealed and never takes its lock.
fn recorded(app: &Known) -> io::Result<package::settings::LaunchState> {
    let directory = container::located(&app.package)?;
    let version = app
        .manifest
        .version_code
        .ok_or(io::ErrorKind::InvalidData)?;
    let mut last = io::Error::from(io::ErrorKind::NotFound);
    for place in ["data", "runtime"] {
        let volume = private_files::open_directory(&directory, place.as_bytes())
            .and_then(|place| private_files::open_directory(&place, b"volume"));
        match volume {
            Ok(volume) => {
                return package_cache::state_of_another(
                    &volume,
                    identity(&volume)?,
                    &app.package,
                    version,
                    app_info::target_sdk(&app.manifest)?,
                );
            }
            Err(error) => last = error,
        }
    }
    Err(last)
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The stored APK is read and verified once for each session.
    /// Service-only/companion `.aet` packages without an enabled launcher
    /// (e.g. `com.android.vending`) are still exposed as read-only package
    /// metadata when their sole incompatibility is the missing launcher, while
    /// runtime activation (`reach`) remains gated on `has_runtime`.
    fn app(&self, package: &str) -> io::Result<Option<Arc<Known>>> {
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
        let read = if has_runtime {
            let (_, file, digest_hex) = container::stored_file_and_digest(package)?;
            let signature = package::signature::verify_file_with_digest(&file, &digest_hex)
                .map_err(io::Error::other)?;
            if signature.signers.len() != 1 {
                return Err(io::ErrorKind::Unsupported.into());
            }
            let manifest = {
                let cached = self
                    .state()
                    .listed
                    .as_ref()
                    .and_then(|listed| listed.iter().find(|(m, _)| m.package == package).cloned());
                match cached {
                    Some((manifest, true)) => manifest,
                    Some((mut manifest, false)) => {
                        package::resolve_manifest_components(&file, &mut manifest)
                            .map_err(io::Error::other)?;
                        if let Some(listed) = &mut self.state().listed
                            && let Some(entry) = listed.iter_mut().find(|(m, _)| m.package == package)
                        {
                            *entry = (manifest.clone(), true);
                        }
                        manifest
                    }
                    None => package::unverified_manifest(&file).map_err(io::Error::other)?,
                }
            };
            let signing = package::settings::verified_signing_info_from_file(
                &file,
                &signature,
                &digest_hex,
            )
            .inspect_err(|e| eprintln!("neighbors: {package}: signature: {e}"))
            .ok();
            let digest = hex_to_32(&digest_hex)?;
            Some((manifest, signature, signing, digest))
        } else {
            match container::stored_mapped_with_digest(package) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(e),
                Ok((_, bytes, digest_hex)) => {
                    let report = admission_check::preflight_bytes_with_digest(&bytes, &digest_hex)
                        .map_err(|(_, message)| io::Error::other(message))?;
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
        let known = read.map(|(manifest, mut signature, signing, digest)| {
            Arc::new(Known {
                package: package.into(),
                manifest,
                signer: signature.signers.swap_remove(0),
                lineage: signature.lineage,
                signing,
                digest,
                has_runtime,
                uid: number(package, &state.known),
            })
        });
        Ok((state.known.entry(package.into()).or_insert(known)).clone())
    }

    /// Whether the user switched on the provider of the Google services.
    fn google_provider(&self) -> bool {
        *self.google_provider.get_or_init(|| {
            (std::env::home_dir()).is_some_and(|home| package::microg::load_enabled(&home))
        })
    }

    fn sees(&self, own: &Known, other: &Known) -> io::Result<bool> {
        if package::seen_by_all(&other.manifest, &other.signer, self.google_provider()) {
            return Ok(true);
        }
        package::sees(&own.manifest, &other.manifest)
    }

    fn own(&self) -> io::Result<Arc<Known>> {
        self.app(self.own.package())?
            .ok_or_else(|| unavailable("this app has no container"))
    }

    /// Put the other app in the domain of this session.
    fn enter(&self, other: &Known) -> io::Result<(u64, Domain, u32)> {
        let role = FixturePrincipal::OtherApp(PeerIdentity::new(&other.package, other.uid)?);
        let (server, client) = UnixStream::pair()?;
        let FixturePrincipal::OtherApp(identity) = role else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        let entry = {
            let mut state = self.state();
            let arrivals = (state.arrivals.as_ref()).ok_or_else(|| unavailable("session ended"))?;
            (arrivals.send(Arrival::Neighbor(server, identity)))
                .map_err(|_| unavailable("the domain ended"))?;
            state.issued += 1;
            let entry = state.issued;
            state.channels.push((entry, client.try_clone()?));
            entry
        };
        let entered = Domain::remote(client, role)
            .and_then(|domain| HostClient::new(domain).into_service("activity"));
        match entered {
            Ok((domain, activity)) => Ok((entry, domain, activity)),
            Err(error) => {
                self.leave(entry);
                Err(error)
            }
        }
    }

    fn leave(&self, entry: u64) {
        let mut state = self.state();
        if let Some(at) = state.channels.iter().position(|(known, _)| *known == entry) {
            let _ = state.channels.swap_remove(at).1.shutdown(Shutdown::Both);
        }
    }

    /// Bring `other` here, and stay until its bridge ends.
    fn call(&self, other: &Known) -> io::Result<()> {
        let directory =
            package_cache::directory(&runtime(&other.package)?.ok_or(io::ErrorKind::NotFound)?)?;
        let limit = Instant::now() + OPENING;
        let (mut child, mut ended) = (None, 0);
        let streams = loop {
            if self.state().arrivals.is_none() {
                return Ok(());
            }
            let answer = match session_meeting::connect(&directory)? {
                Some(session) => greet(session, self.own.package()),
                None => {
                    if child.is_none() {
                        child = Some(open_without_window(&other.package, self.trace)?);
                    }
                    Err(io::ErrorKind::NotConnected.into())
                }
            };
            match answer {
                Ok(streams) => break streams,
                // It was ending. The next one takes its place.
                Err(error) if Instant::now() > limit => return Err(error),
                Err(_) => std::thread::sleep(POLL),
            }
            if let Some(session) = &mut child
                && session.try_wait()?.is_some()
            {
                child = None;
                ended += 1;
                if ended == OPENINGS {
                    return Err(unavailable("it ends while it opens"));
                }
                // Never faster than an app can open and end.
                std::thread::sleep(Duration::from_secs(1));
            }
        };
        let (entry, domain, activity) = self.enter(other)?;
        let result = bridge::offer(&domain, activity, LINK, ARRIVED)
            .and_then(|()| Bridge::new(domain, None, streams, true));
        let result = result.map(|bridge| bridge.run());
        self.leave(entry);
        // It ends by itself when nobody uses it. Only then is it collected.
        if let Some(mut session) = child {
            session.wait()?;
        }
        result
    }

    /// Serve one app that called, until its bridge ends.
    fn receive(&self, mut session: UnixStream) -> io::Result<()> {
        let (package, streams) = greeting(&mut session)?;
        let other = (self
            .app(&package)?
            .filter(|other| other.package != self.own.package()))
        .ok_or_else(|| unavailable("the app that called is not installed"))?;
        self.state().callers.insert(other.package.clone());
        let (entry, domain, activity) = self.enter(&other)?;
        let result = (session.write_all(&[WELCOME]))
            .and_then(|()| Bridge::new(domain, Some(activity), streams, false))
            .map(|bridge| bridge.run());
        self.leave(entry);
        result
    }
}

/// Say who calls and give one end of each stream. The other session attends
/// once the process of its app is ready, and nothing is sent before: macOS
/// empties a socket that travels to a connection that nobody accepted yet.
fn greet(mut session: UnixStream, own: &str) -> io::Result<Vec<UnixStream>> {
    let length = u8::try_from(own.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
    session.set_read_timeout(Some(OPENING))?;
    expect(&mut session, ATTENDED)?;
    session.write_all(&[length])?;
    session.write_all(own.as_bytes())?;
    let mut streams = Vec::new();
    for _ in 0..bridge::STREAMS {
        let (mine, theirs) = UnixStream::pair()?;
        unix_rights::send_marked_file(session.as_fd(), &File::from(OwnedFd::from(theirs)))?;
        streams.push(mine);
    }
    expect(&mut session, WELCOME)?;
    Ok(streams)
}

fn expect(session: &mut UnixStream, byte: u8) -> io::Result<()> {
    let mut answer = [0];
    session.read_exact(&mut answer)?;
    if answer != [byte] {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

fn greeting(session: &mut UnixStream) -> io::Result<(String, Vec<UnixStream>)> {
    session.write_all(&[ATTENDED])?;
    let mut length = [0];
    session.read_exact(&mut length)?;
    let mut name = vec![0; usize::from(length[0])];
    session.read_exact(&mut name)?;
    let name = String::from_utf8(name)
        .ok()
        .filter(|name| !name.is_empty() && name.len() <= NAME_LIMIT)
        .ok_or(io::ErrorKind::InvalidData)?;
    let streams = (0..bridge::STREAMS)
        .map(|_| {
            let file = unix_rights::receive_marked_descriptor(session.as_fd())?;
            let stream = UnixStream::from(OwnedFd::from(file));
            // Anything that is not a connected socket ends here.
            stream.peer_addr()?;
            Ok(stream)
        })
        .collect::<io::Result<_>>()?;
    Ok((name, streams))
}

/// It does not belong to the caller: others may be using it when this ends.
fn open_without_window(package: &str, trace: bool) -> io::Result<std::process::Child> {
    use std::os::unix::process::CommandExt;
    let mut command = crate::platforms::process::sealed(std::env::current_exe()?);
    command
        .args(["__hosted", "background-session", package])
        .args(trace.then_some("--trace"))
        .env_remove("AETHER_LAUNCHER_PACKAGE")
        .env_remove("AETHER_LAUNCHER_CONTROL")
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        // Detached shared neighbors write structured logs under target/differential
        // when --trace is set; never keep the caller's stderr pipe open.
        .stderr(Stdio::null());
    command.spawn()
}

/// Entry of the process above.
pub fn open_in_background(package: &str, trace: bool) -> io::Result<bool> {
    if runtime(package)?.is_none() {
        return Err(io::ErrorKind::NotFound.into());
    }
    let logs = if trace {
        LaunchLogs::Full
    } else {
        LaunchLogs::Off
    };
    launch(
        package,
        Environment::Installed,
        Environment::Installed.mode(false),
        Window::Background,
        logs,
        Regime::QuickCore,
    )
}

#[derive(Clone)]
pub(in crate::core::app::activity) struct CodeServer(Arc<Shared>);

impl CodeServer {
    /// Serves on-demand read-only requests for the verified `base.apk` of a
    /// visible neighbor, and for its libraries, until the worker closes its
    /// end of `stream`.
    pub(in crate::core::app::activity) fn serve(&self, mut stream: UnixStream) -> io::Result<()> {
        let shared = Arc::clone(&self.0);
        std::thread::Builder::new()
            .name("neighbor-code".into())
            .stack_size(256 * 1024)
            .spawn(move || {
                let mut len_buf = [0u8; 2];
                let mut path_buf = vec![0u8; 512];
                while stream.read_exact(&mut len_buf).is_ok() {
                    let len = u16::from_le_bytes(len_buf) as usize;
                    if len == 0 || len > path_buf.len() {
                        let _ = stream.write_all(&[0]);
                        continue;
                    }
                    if stream.read_exact(&mut path_buf[..len]).is_err() {
                        break;
                    }
                    let Ok(guest_path) = std::str::from_utf8(&path_buf[..len]) else {
                        let _ = stream.write_all(&[0]);
                        continue;
                    };
                    let opened = open_neighbor_node(&shared, guest_path);
                    match opened {
                        Ok(Some(node)) => {
                            let (file, late) = match &node {
                                Node::Plain(file) => (file, &[][..]),
                                Node::Library(library) => (&library.file, &library.late[..]),
                            };
                            if stream.write_all(&[1]).is_err()
                                || stream.write_all(late).is_err()
                                || unix_rights::send_marked_file(stream.as_fd(), file).is_err()
                            {
                                break;
                            }
                        }
                        Ok(None) => {
                            if stream.write_all(&[0]).is_err() {
                                break;
                            }
                        }
                        Err(error) => {
                            eprintln!("neighbors: code {guest_path}: {error}");
                            if stream.write_all(&[0]).is_err() {
                                break;
                            }
                        }
                    }
                }
            })?;
        Ok(())
    }
}

enum Node {
    Plain(File),
    Library(Arc<Library>),
}

/// `base.apk`, or what the installer of Android leaves in `lib` beside it.
fn open_neighbor_node(shared: &Arc<Shared>, path: &str) -> io::Result<Option<Node>> {
    let Some((directory, inside)) = (path.match_indices('/').nth(4))
        .map(|(at, _)| (&path[..at], &path[at + 1..]))
        .filter(|(_, inside)| *inside != "base.apk")
    else {
        return Ok(open_visible_neighbor_code(shared, path)?.map(Node::Plain));
    };
    let base = format!("{directory}/base.apk");
    let Some(package) = parse_neighbor_code_path(&base) else {
        return Ok(None);
    };
    if let "lib" | "lib/arm64" = inside {
        // The linker only looks for names in it, which come one by one.
        if visible_neighbor(shared, &base)?.is_none() {
            return Ok(None);
        }
        let parent = File::open(crate::platforms::memory::file::temporary_directory()?)?;
        let mut nonce = [0; 16];
        crate::platforms::process::entropy(&mut nonce)?;
        let name = format!("aether-{:032x}", u128::from_ne_bytes(nonce));
        private_files::make_directory(&parent, name.as_bytes())?;
        let empty = private_files::open_directory(&parent, name.as_bytes());
        private_files::remove_directory(&parent, name.as_bytes())?;
        return Ok(Some(Node::Plain(empty?)));
    }
    let Some(name) = inside.strip_prefix("lib/arm64/").filter(|name| {
        name.len() > 3
            && name.ends_with(".so")
            && (name.bytes()).all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
    }) else {
        return Ok(None);
    };
    // Whether the other is still seen is asked each time, and its file read
    // again only for a new library.
    let key = (package.to_owned(), name.to_owned());
    if visible_neighbor(shared, &base)?.is_none() {
        return Ok(None);
    }
    if let Some(known) = shared.state().libraries.get(&key) {
        return Ok(Some(Node::Library(known.clone())));
    }
    let Some(apk) = open_visible_neighbor_code(shared, &base)? else {
        return Ok(None);
    };
    let entry = format!("lib/arm64-v8a/{name}");
    let Some(library) = crate::shared::codecs::zip::ZipArchive::peek(&apk, &entry, LIBRARY_LIMIT)?
    else {
        return Ok(None);
    };
    let (library, late) = package::loadable_library(library);
    let mut place = [0; 24];
    if let Some(late) = late {
        for (at, value) in [late.offset, late.size, late.data].into_iter().enumerate() {
            place[at * 8..][..8].copy_from_slice(&value.to_le_bytes());
        }
    }
    let directory = File::open(crate::platforms::memory::file::temporary_directory()?)?;
    let library = Arc::new(Library {
        file: private_files::readonly_snapshot(&directory, &library)?,
        late: place,
    });
    let mut state = shared.state();
    Ok(Some(Node::Library(state.libraries.entry(key).or_insert(library).clone())))
}

fn parse_neighbor_code_path(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("/data/app/~~")?;
    let (outer, rest) = rest.split_once('/')?;
    if outer.is_empty() || outer.contains("..") {
        return None;
    }
    let (inner, tail) = rest.split_once('/')?;
    if tail != "base.apk" || inner.contains("..") {
        return None;
    }
    let (pkg, slot) = inner.split_once('-')?;
    if pkg.is_empty()
        || slot.is_empty()
        || !pkg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')
    {
        return None;
    }
    Some(pkg)
}

fn neighbor_code_dir(other: &Known) -> io::Result<String> {
    if other.has_runtime {
        Ok(recorded(other)?.package.code_path)
    } else {
        let first: &[u8; 16] = other.digest[..16].try_into().expect("32-byte digest");
        let second: &[u8; 16] = other.digest[16..].try_into().expect("32-byte digest");
        Ok(app_info::code_path(&other.package, first, second))
    }
}

/// The app whose `base.apk` this is, while the app of the session sees it.
fn visible_neighbor(shared: &Arc<Shared>, guest_path: &str) -> io::Result<Option<Arc<Known>>> {
    let Some(pkg) = parse_neighbor_code_path(guest_path) else {
        return Ok(None);
    };
    let own = shared.own()?;
    if pkg == own.package {
        return Ok(None);
    }
    let Some(other) = shared.app(pkg)? else {
        return Ok(None);
    };
    let allowed =
        shared.state().callers.contains(pkg) || shared.sees(&own, &other)?;
    if !allowed {
        return Ok(None);
    }
    let expected = format!("{}/base.apk", neighbor_code_dir(&other)?);
    Ok((guest_path == expected).then_some(other))
}

fn open_visible_neighbor_code(shared: &Arc<Shared>, guest_path: &str) -> io::Result<Option<File>> {
    use std::io::{Seek, SeekFrom};
    use std::os::unix::fs::MetadataExt;
    let Some(other) = visible_neighbor(shared, guest_path)? else {
        return Ok(None);
    };
    let mut file = container::base_file(&other.package)?;
    let before = file.metadata()?;
    if !before.is_file() || before.nlink() != 1 || before.len() > SOURCE_LIMIT {
        return Ok(None);
    }
    let actual = crate::shared::algorithms::digest::sha256_stream_hex(&file, SOURCE_LIMIT)?;
    file.seek(SeekFrom::Start(0))?;
    private_files::same_version(&before, &file.metadata()?)?;
    let expected_hex: String = other.digest.iter().map(|b| format!("{b:02x}")).collect();
    if actual != expected_hex {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(Some(file))
}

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

impl Shared {
    /// The authenticators of every installed app, one for each type.
    fn declared_authenticators(&self) -> io::Result<Vec<Authenticator>> {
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
    fn owner_of(&self, authority: &str) -> io::Result<Option<String>> {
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
                        Ok(entry) => Some(entry),
                    }
                })
                .collect();
            state.listed = Some(listed);
        }
        for (manifest, _) in state.listed.iter().flatten() {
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
        let admits = |permission: Option<&String>| match permission {
            None => io::Result::Ok(true),
            Some(name) => Ok(platform(name) || granted_by(&own, &other, name)?),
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
            let already = {
                let state = self.shared.state();
                state.known.contains_key(&name) || state.callers.contains(&name)
            };
            if !already {
                let light = container::base_file(&name)
                    .and_then(|file| package::unverified_manifest_light(&file));
                if !provider.contains(&name.as_str())
                    && let Ok(manifest) = light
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
        let read = |changes: &DirectoryChanges| -> io::Result<_> {
            let (apps, folders) = container::installed_now()?;
            for folder in &folders {
                changes.follow(folder)?;
            }
            Ok((apps, folders))
        };
        let mut found = Vec::new();
        match &mut self.watch {
            None => {
                let changes = DirectoryChanges::new()?;
                let (apps, folders) = read(&changes)?;
                let staged = Vec::new();
                self.watch = Some(Watch {
                    changes,
                    apps,
                    folders,
                    staged,
                });
            }
            Some(watch) if watch.changes.next().is_some() => {
                while watch.changes.next().is_some() {}
                // The new folders are followed before the old ones close.
                let (apps, folders) = read(&watch.changes)?;
                let before = std::mem::replace(&mut watch.apps, apps);
                watch.folders = folders;
                for (name, digest) in &watch.apps {
                    match before.get(name) {
                        None => found.push((name.clone(), Change::Added)),
                        Some(old) if old != digest => found.push((name.clone(), Change::Updated)),
                        Some(_) => {}
                    }
                }
                let gone = before.keys().filter(|name| !watch.apps.contains_key(*name));
                found.extend(gone.map(|name| (name.clone(), Change::Removed)));
            }
            Some(_) => {}
        }
        if let Some(watch) = &mut self.watch {
            watch.staged.retain(|(path, _)| staged.contains(path));
            for path in staged {
                if !watch.staged.iter().any(|(known, _)| known == path) {
                    let folder = File::open(path).ok();
                    if let Some(folder) = &folder {
                        watch.changes.follow(folder)?;
                    }
                    watch.staged.push((path.clone(), folder));
                }
            }
        }
        let own = self.shared.own.package().to_owned();
        found.retain(|(name, _)| *name != own);
        let mut told = Vec::new();
        for (package, change) in found {
            let old = {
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

fn attend(meeting: &session_meeting::Meeting, shared: &Arc<Shared>, stopped: &UnixStream) {
    loop {
        match meeting.next(stopped) {
            Ok(None) => return,
            Ok(Some(session)) => {
                let shared = shared.clone();
                let served = std::thread::Builder::new()
                    .name("neighbor".into())
                    .spawn(move || {
                        if let Err(error) = shared.receive(session) {
                            eprintln!("neighbors: a call from another app: {error}");
                        }
                    });
                if let Err(error) = served {
                    eprintln!("neighbors: {error}");
                }
            }
            Err(error) => {
                eprintln!("neighbors: {error}");
                // One that left early costs nothing. Any other error repeats.
                std::thread::sleep(POLL);
            }
        }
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
            let _ = channel.shutdown(Shutdown::Both);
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
