//! ABI Linux AArch64 da thread inicial do processo de prova.
//! Números Linux só são interpretados aqui. O backend fornece os efeitos no host.
use crate::platforms::process;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

mod arch;
mod ashmem;
mod binder;
mod binder_policy;
mod capabilities;
mod clock;
mod creation_label;
mod descriptors;
#[cfg(feature = "runner-diagnostics")]
mod diagnostics;
mod dispatch;
mod display;
mod epoll;
mod errno;
mod eventfd;
mod eventhub_wake;
mod fd_events;
mod file_syscalls;
mod inotify;
mod logger;
mod memory;
mod network_config;
mod procfs;
mod runtime;
mod scan_io;
mod signals;
mod sockets;
pub(crate) use sockets::ip_available;
mod streams;
mod suspend_blocker;
mod threads;
mod timerfd;
pub mod verity;
use descriptors::Descriptors;
pub use dispatch::syscall;
pub use threads::run as run_thread;

pub use memory::PAGE_SIZE;
use memory::{AddressSpace, MMAP, MPROTECT, MREMAP, MUNMAP, PRCTL};
pub(crate) use memory::{ImagePage, ImagePurpose};

const SET_TID_ADDRESS: u64 = 96;
/// # Safety
/// O dono mantém cada página válida e exclusiva pelo restante da sessão
/// descartável. O controle de proteção dessas páginas passa a AddressSpace.
pub(crate) unsafe fn publish_image(pages: Vec<ImagePage>, sp: usize) -> Result<(), Pending> {
    let mut space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    space.publish_image(pages, sp)
}

const GETPID: u64 = 172;
const GUEST_UID: u32 = 2000;
const GETTID: u64 = 178;

/// Syscall fora do contrato atendido. O worker para sem executá-la.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pending(pub &'static str);

impl std::fmt::Display for Pending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for Pending {}

// Um espaço de endereços por processo convidado; o worker tem uma thread.
static SPACE: Mutex<AddressSpace> = Mutex::new(AddressSpace::new());
static FILES: Mutex<Descriptors> = Mutex::new(Descriptors::new());
static TRACE: AtomicBool = AtomicBool::new(false);
static BOOTSTRAP_START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

pub(crate) fn start_bootstrap_timer() {
    #[cfg(feature = "runner-diagnostics")]
    diagnostics::mark("bootstrap");
    let _ = BOOTSTRAP_START.set(std::time::Instant::now());
}

pub(crate) fn set_trace(trace: bool) {
    TRACE.store(trace, Ordering::Relaxed);
}

fn trace_enabled() -> bool {
    TRACE.load(Ordering::Relaxed)
}

pub(crate) fn inherit_streams() -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .inherit_streams()
}

pub(crate) fn prepare_signals() {
    signals::worker();
}

pub(crate) fn set_guest_name(path: &str) {
    runtime::set_name(path.rsplit('/').next().unwrap_or(path).as_bytes());
}

pub(crate) fn set_guest_cwd(path: &str) -> Result<(), Pending> {
    runtime::set_cwd(path)
}

pub(crate) fn check_art_address_space() {
    SPACE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .check_art_address_space();
}

/// Publica as duas rotinas ARM64 próprias da prova diferencial de sinais.
///
/// # Safety
/// Exige um filho descartável dedicado à fixture, com as faixas RX
/// já verificadas e vivas até a saída. Nenhuma delas pode pertencer a outro
/// código que pudesse ser interrompido com o handler convidado instalado.
#[doc(hidden)]
pub unsafe fn signal_fixture(code: [std::ops::Range<usize>; 2]) -> Result<(), Pending> {
    signals::worker();
    crate::platforms::thread_pointer::reset_x18();
    let _space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    signals::add_codes(code.into_iter())
}

/// Admite a UAPI de bootstrap Binder no worker descartável da prova diferencial.
#[doc(hidden)]
pub fn admit_binder_bootstrap_fixture() {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .admit_binder();
}

#[doc(hidden)]
pub use crate::subsystems::android::binder::FixturePrincipal as BinderFixturePrincipal;

/// Admite um worker de prova com a identidade escolhida e o avaliador
/// fornecido pelo compositor confiável. O canal nunca vira descritor convidado.
#[doc(hidden)]
pub fn admit_binder_context_fixture(
    policy: std::os::unix::net::UnixStream,
    principal: BinderFixturePrincipal,
) -> std::io::Result<()> {
    let domain = crate::subsystems::android::binder::Domain::new(policy, principal)?;
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .attach_binder_domain(domain)
}

/// Binds one worker to the private context authority owned by its supervisor.
#[doc(hidden)]
pub fn admit_binder_remote_fixture(
    endpoint: std::os::unix::net::UnixStream,
    principal: BinderFixturePrincipal,
) -> std::io::Result<()> {
    let domain = crate::subsystems::android::binder::Domain::remote(endpoint, principal)?;
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .attach_binder_domain(domain)
}

#[doc(hidden)]
pub fn grant_binder_fixture_file(file: std::fs::File) -> std::io::Result<i32> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .grant_binder_file(file)
}

#[doc(hidden)]
pub fn attach_property_service_fixture(
    socket: std::os::unix::net::UnixStream,
) -> std::io::Result<()> {
    let stream = crate::platforms::unix_stream::Connected::new(socket)?;
    let endpoint = sockets::Endpoint::property_service(stream);
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .set_property_endpoint(endpoint);
    Ok(())
}

#[doc(hidden)]
pub fn supervise_binder_context_fixture(
    policy: std::os::unix::net::UnixStream,
    participants: Vec<(
        std::os::unix::net::UnixStream,
        BinderFixturePrincipal,
        Option<[std::os::fd::OwnedFd; 2]>,
    )>,
) -> std::io::Result<()> {
    crate::subsystems::android::binder::supervise(
        policy,
        participants,
        None,
        Vec::new(),
        None,
        None,
        None,
    )
}

#[doc(hidden)]
pub fn supervise_private_display(
    policy: std::os::unix::net::UnixStream,
    participants: Vec<(
        std::os::unix::net::UnixStream,
        BinderFixturePrincipal,
        Option<[std::os::fd::OwnedFd; 2]>,
    )>,
    owner: usize,
    display: crate::android::display::PrivateDisplay,
) -> std::io::Result<()> {
    crate::android::binder::supervise(
        policy,
        participants,
        None,
        Vec::new(),
        Some((owner, display)),
        None,
        None,
    )
}

/// Runs a scoped property endpoint for the first, admitted Service Manager.
#[doc(hidden)]
/// # Safety
/// The property areas are private to the fixture, retain their exact size, and
/// are published read-only to guest workers. The supervisor is their sole writer.
pub unsafe fn supervise_binder_readiness_fixture(
    policy: std::os::unix::net::UnixStream,
    participants: Vec<(
        std::os::unix::net::UnixStream,
        BinderFixturePrincipal,
        Option<[std::os::fd::OwnedFd; 2]>,
    )>,
    endpoint: std::os::unix::net::UnixStream,
    context: std::fs::File,
    serial: std::fs::File,
) -> std::io::Result<()> {
    use crate::subsystems::android::properties::Readiness;
    // SAFETY: the fixture supervisor owns these backings and grants only read-only views.
    let property = unsafe { Readiness::new(context, serial)? };
    crate::subsystems::android::binder::supervise(
        policy,
        participants,
        Some((
            crate::android::binder::ManagerChannel::new(endpoint),
            property,
        )),
        Vec::new(),
        None,
        None,
        None,
    )
}

/// # Safety
/// The supervisor supplies private backings, immutable in size, and admits
/// only read-only guest mappings. Channels and identities come from the compositor.
#[doc(hidden)]
pub unsafe fn supervise_session_properties_fixture(
    policy: std::os::unix::net::UnixStream,
    participants: Vec<(
        std::os::unix::net::UnixStream,
        BinderFixturePrincipal,
        Option<[std::os::fd::OwnedFd; 2]>,
    )>,
    readiness: (std::os::unix::net::UnixStream, std::fs::File, std::fs::File),
    areas: std::path::PathBuf,
    private_userdata: Option<std::path::PathBuf>,
    property_participants: Vec<(std::os::unix::net::UnixStream, BinderFixturePrincipal)>,
) -> std::io::Result<()> {
    // SAFETY: this entry preserves the caller's property-area invariants.
    unsafe {
        supervise_session_with_display(
            policy,
            participants,
            readiness,
            (areas, private_userdata, None, false),
            property_participants,
            None,
            None,
        )
    }
}

// This product has no camera provider. It is scoped to a single reviewed
// SDK fixture, never inferred from a shared UID or a missing Binder lookup.
fn visual_product(
    roles: impl Iterator<Item = BinderFixturePrincipal>,
) -> Option<crate::android::admission::AdmittedApp> {
    use BinderFixturePrincipal::*;
    let mut found = None;
    for role in roles {
        match role {
            // Every admitted app runs without a camera provider (AdmittedApp).
            VisualProbe(app) if found.is_none() => found = Some(app),
            VisualProbe(_) | ActivityProbe | HomeProbe | SystemUi => return None,
            _ => {}
        }
    }
    found
}

#[test]
fn visual_product_requires_one_reviewed_consumer() {
    use crate::android::admission::AdmittedApp;
    use BinderFixturePrincipal::*;
    assert_eq!(visual_product([SystemServer].into_iter()), None);
    for app in AdmittedApp::all() {
        let role = VisualProbe(app);
        assert_eq!(
            visual_product([SystemServer, role, Shell].into_iter()),
            Some(app)
        );
        for conflict in [ActivityProbe, HomeProbe, SystemUi, role] {
            assert_eq!(visual_product([role, conflict].into_iter()), None);
            assert_eq!(visual_product([conflict, role].into_iter()), None);
        }
    }
}

fn provisioning_roles(roles: impl Iterator<Item = BinderFixturePrincipal>) -> bool {
    use BinderFixturePrincipal::*;
    let mut server = false;
    let mut shell = false;
    for role in roles {
        match role {
            SystemServer if !server => server = true,
            Shell if !shell => shell = true,
            SystemServer | Shell | ActivityProbe | VisualProbe(_) | HomeProbe | SystemUi
            | GraphicsAllocator => return false,
            _ => {}
        }
    }
    server && shell
}

#[test]
fn provisioning_has_no_application_or_allocator() {
    use BinderFixturePrincipal::*;
    let valid = [ServiceManager, SystemServer, Shell];
    assert!(provisioning_roles(valid.into_iter()));
    for role in [
        SystemServer,
        Shell,
        ActivityProbe,
        HomeProbe,
        SystemUi,
        GraphicsAllocator,
        VisualProbe(crate::android::visual_fixture::VisualFixture::Counter.app()),
    ] {
        assert!(!provisioning_roles(valid.into_iter().chain([role])));
    }
    assert!(!provisioning_roles([Shell].into_iter()));
    assert!(!provisioning_roles([SystemServer].into_iter()));
}

/// The launch channel and product HOME policy are independent.
#[doc(hidden)]
pub enum ActivityLaunch {
    Direct(std::os::unix::net::UnixStream),
    Provision(
        std::os::unix::net::UnixStream,
        std::os::unix::net::UnixStream,
    ),
    Visual(
        std::os::unix::net::UnixStream,
        std::os::unix::net::UnixStream,
    ),
    SystemHome(std::os::unix::net::UnixStream),
}

/// # Safety
/// The caller owns the private fixed-size property areas for the entire session.
/// The optional display is moved exclusively to the compositor-selected participant.
#[doc(hidden)]
pub unsafe fn supervise_session_with_display(
    policy: std::os::unix::net::UnixStream,
    participants: Vec<(
        std::os::unix::net::UnixStream,
        BinderFixturePrincipal,
        Option<[std::os::fd::OwnedFd; 2]>,
    )>,
    readiness: (std::os::unix::net::UnixStream, std::fs::File, std::fs::File),
    storage: (
        std::path::PathBuf,
        Option<std::path::PathBuf>,
        Option<ActivityLaunch>,
        bool,
    ),
    property_participants: Vec<(std::os::unix::net::UnixStream, BinderFixturePrincipal)>,
    display: Option<(usize, crate::android::display::PrivateDisplay)>,
    artd: Option<std::os::unix::net::UnixStream>,
) -> std::io::Result<()> {
    // SAFETY: the caller owns the same fixed-size areas and exclusive display.
    unsafe {
        supervise_observed_session(
            policy,
            participants,
            readiness,
            storage,
            property_participants,
            display,
            artd,
            None,
        )
    }
}

/// # Safety
/// The caller owns the private fixed-size property areas for the entire session.
/// The optional display is moved exclusively to the compositor-selected participant.
/// The observer is borrowed only by scoped Binder workers.
pub(crate) unsafe fn supervise_observed_session(
    policy: std::os::unix::net::UnixStream,
    participants: Vec<(
        std::os::unix::net::UnixStream,
        BinderFixturePrincipal,
        Option<[std::os::fd::OwnedFd; 2]>,
    )>,
    readiness: (std::os::unix::net::UnixStream, std::fs::File, std::fs::File),
    storage: (
        std::path::PathBuf,
        Option<std::path::PathBuf>,
        Option<ActivityLaunch>,
        bool,
    ),
    property_participants: Vec<(std::os::unix::net::UnixStream, BinderFixturePrincipal)>,
    display: Option<(usize, crate::android::display::PrivateDisplay)>,
    artd: Option<std::os::unix::net::UnixStream>,
    observer: Option<
        &(dyn Fn(usize, u64, crate::subsystems::android::suspend_blocker::Observation) + Sync),
    >,
) -> std::io::Result<()> {
    use crate::subsystems::android::properties::{Readiness, SessionAreas, SessionProduct};
    let (areas, private_userdata, launch, no_metrics) = storage;
    let hosted = crate::android::binder::hosted_visual_app(
        participants.iter().map(|p| p.1),
        property_participants.iter().map(|p| p.1),
        display.as_ref(),
        launch.is_some(),
    )?;
    let (product, control) = match launch {
        None => (
            hosted.map_or(SessionProduct::Framework, SessionProduct::Visual),
            None,
        ),
        Some(ActivityLaunch::Provision(channel, offers)) => {
            if !provisioning_roles(participants.iter().map(|p| p.1)) {
                return Err(std::io::ErrorKind::PermissionDenied.into());
            }
            (SessionProduct::Provision, Some((channel, Some(offers))))
        }
        Some(ActivityLaunch::Visual(channel, offers)) => {
            let Some(app) =
                visual_product(participants.iter().map(|p| p.1)).filter(|_| display.is_some())
            else {
                return Err(std::io::ErrorKind::PermissionDenied.into());
            };
            (SessionProduct::Visual(app), Some((channel, Some(offers))))
        }
        Some(ActivityLaunch::Direct(channel)) => (SessionProduct::Direct, Some((channel, None))),
        Some(ActivityLaunch::SystemHome(channel)) => {
            (SessionProduct::SystemHome, Some((channel, None)))
        }
    };
    let areas = SessionAreas::open(areas)?;
    let (endpoint, context, serial) = readiness;
    // SAFETY: the supervisor owns the fixed-size mappings.
    let properties = unsafe { Readiness::new(context, serial)? }.with_session(
        areas,
        private_userdata,
        product,
        no_metrics,
    )?;
    crate::subsystems::android::binder::supervise_observed(
        policy,
        participants,
        Some((
            crate::android::binder::ManagerChannel::new(endpoint),
            properties,
        )),
        property_participants,
        display,
        artd,
        control.map(|(launch, offers)| {
            crate::android::binder::SessionControl::Adapter(launch, offers)
        }),
        observer,
    )
}

#[doc(hidden)]
pub fn attach_session_property_client_fixture(
    channel: std::os::unix::net::UnixStream,
) -> std::io::Result<()> {
    let client = crate::subsystems::android::properties::PropertyClient::new(channel)?;
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .set_property_client(client);
    Ok(())
}

/// Installs the manager admission only after its policy authority answers.
#[doc(hidden)]
pub fn admit_binder_service_manager_fixture(
    policy: std::os::unix::net::UnixStream,
    notification: Option<std::os::fd::OwnedFd>,
) -> std::io::Result<()> {
    use crate::subsystems::android::binder::Domain;
    let identity = BinderFixturePrincipal::ServiceManager;
    let domain = if notification.is_some() {
        Domain::remote(policy, identity)?
    } else {
        Domain::new(policy, identity)?
    };
    domain.require_manager_policy()?;
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    files.attach_binder_domain(domain)?;
    files.set_binder_notification(notification);
    Ok(())
}

/// Snapshot already published names for visual worker diagnostics only.
#[doc(hidden)]
pub fn observe_visual_files(closure: &str) {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .observe_visual_files(closure);
}

/// Admite o código nativo arm64 dos APKs do app, que o chamador já verificou pelo
/// digest admitido, antes de qualquer código do convidado. Só as faixas
/// executáveis lidas dos ELF do pacote passam a poder ser mapeadas RX, e
/// continuam sujeitas à reescrita de SVC e do registrador de thread.
/// Devolve cada arquivo admitido, pela entrada do ZIP e SHA-256.
pub fn admit_package_code(
    apks: &[(&std::fs::File, &str)],
) -> std::io::Result<Vec<(Option<String>, String)>> {
    let mut admitted = Vec::new();
    let mut code = Vec::new();
    for (apk, digest) in apks {
        for (entry, image) in package_code(apk, digest)? {
            admitted.push((entry, image.digest.clone()));
            code.push(image);
        }
    }
    if !code.is_empty() {
        crate::platforms::thread_pointer::admit_package_code(code)?;
    }
    Ok(admitted)
}

/// The native code in one APK, by its entry.
fn package_code(
    apk: &std::fs::File,
    digest: &str,
) -> std::io::Result<Vec<(Option<String>, crate::platforms::thread_pointer::CodeImage)>> {
    use crate::platforms::thread_pointer::CodeImage;
    use std::os::unix::fs::FileExt;
    use crate::platforms::stages::timed_bytes;
    let size = apk.metadata()?.len();
    let mut bytes = vec![0; usize::try_from(size).map_err(std::io::Error::other)?];
    timed_bytes("images.read", size, || apk.read_exact_at(&mut bytes, 0))?;
    // Keep this exact read borrowed through inspection. Direct loads can
    // reuse its digest without trusting the filename or reading the APK twice.
    let checked = timed_bytes("images.hash", size, || {
        crate::android::package::DigestCheckedApk::check(&bytes, digest)
    })
    .ok_or(std::io::ErrorKind::PermissionDenied)?;
    let images = timed_bytes("images.inspect", size, || checked.images())
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.message))?;
    images
        .into_iter()
        .map(|image| {
            let segments = image
                .ranges
                .into_iter()
                .map(code_segment)
                .collect::<std::io::Result<Vec<_>>>()?;
            let late = image.late.map(code_segment).transpose()?;
            let code = CodeImage {
                digest: image.digest,
                len: image.len,
                segments,
                late,
            };
            Ok((image.entry, code))
        })
        .collect()
}

fn code_segment(
    range: crate::subsystems::execution::elf::CodeRange,
) -> std::io::Result<crate::platforms::thread_pointer::CodeSegment> {
    let size = |value| usize::try_from(value).map_err(std::io::Error::other);
    Ok(crate::platforms::thread_pointer::CodeSegment {
        offset: size(range.offset)?,
        size: size(range.size)?,
        data: size(range.data)?,
    })
}

/// What may run of a library that the host read from the APK of another app.
fn neighbor_image(
    file: &std::fs::File,
    late: Option<crate::platforms::thread_pointer::CodeSegment>,
) -> std::io::Result<crate::platforms::thread_pointer::CodeImage> {
    let len = file.metadata()?.len();
    if len > crate::subsystems::execution::elf::MAX_FILE_SIZE {
        return Err(std::io::ErrorKind::FileTooLarge.into());
    }
    let mut bytes = vec![0; usize::try_from(len).map_err(std::io::Error::other)?];
    std::os::unix::fs::FileExt::read_exact_at(file, &mut bytes, 0)?;
    let segments = match crate::subsystems::execution::elf::executable_ranges(&bytes) {
        Ok(ranges) => ranges,
        // Seen by the guest as it is, and never run.
        Err(e) if e.kind == crate::subsystems::execution::elf::ErrorKind::Alignment => Vec::new(),
        Err(e) => return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, e.message)),
    };
    Ok(crate::platforms::thread_pointer::CodeImage {
        digest: crate::shared::algorithms::digest::sha256_hex(&bytes),
        len,
        segments: segments.into_iter().map(code_segment).collect::<std::io::Result<_>>()?,
        late,
    })
}

/// Names the late page of an installed library that `admit_package_code` has
/// already admitted by this digest. Without one, nothing changes.
#[doc(hidden)]
pub fn publish_library_code(path: &[u8], digest: &str) {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish_late_code(path, digest);
}

/// Publica um arquivo ou diretório já aberto sob um caminho explícito do convidado.
/// O compositor usa esta interface para fornecer recursos de uma sessão.
pub fn publish_readonly_file(path: &[u8], file: std::fs::File) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish(path, file, None)
}

/// Project the reference package manager configuration in the admitted SystemServer.
#[doc(hidden)]
pub fn publish_package_manager_properties(file: std::fs::File) -> std::io::Result<()> {
    use std::io::ErrorKind;
    const CONTEXT: &str = "u:object_r:exported_pm_prop:s0";
    // selinuxfs file class 6, read=2, getattr=5, map=11 and open=19.
    const REQUIRED: u32 = (1 << 1) | (1 << 4) | (1 << 10) | (1 << 18);
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let domain = files
        .binder_domain()
        .filter(|d| d.is_system_server())
        .ok_or(ErrorKind::PermissionDenied)?;
    domain.require_initial_access(CONTEXT, 6, REQUIRED)?;
    if !crate::platforms::unix_rights::read_only_regular(&file)? {
        return Err(ErrorKind::PermissionDenied.into());
    }
    files.publish(
        format!("/dev/__properties__/{CONTEXT}").as_bytes(),
        file,
        Some((0, 0)),
    )
}

/// Grant one immutable install-policy input to the admitted SystemServer.
#[doc(hidden)]
pub fn publish_package_install_policy(path: &[u8], file: std::fs::File) -> std::io::Result<()> {
    use std::io::ErrorKind;
    let label = match path {
        b"/system/etc/selinux/plat_mac_permissions.xml"
        | b"/data/local/tmp/aether-diff/art-root/etc/selinux/plat_mac_permissions.xml"
        | b"/system_ext/etc/selinux/system_ext_mac_permissions.xml" => {
            "u:object_r:mac_perms_file:s0"
        }
        b"/system/etc/selinux/plat_file_contexts"
        | b"/system_ext/etc/selinux/system_ext_file_contexts" => "u:object_r:file_contexts_file:s0",
        b"/vendor/etc/selinux/vendor_mac_permissions.xml"
        | b"/vendor/etc/selinux/vendor_file_contexts" => "u:object_r:vendor_configs_file:s0",
        _ => return Err(ErrorKind::PermissionDenied.into()),
    };
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let domain = files
        .binder_domain()
        .filter(|d| d.is_system_server())
        .ok_or(ErrorKind::PermissionDenied)?;
    domain.require_initial_access(label, 6, (1 << 1) | (1 << 4) | (1 << 18))?;
    if !crate::platforms::unix_rights::read_only_regular(&file)? {
        return Err(ErrorKind::PermissionDenied.into());
    }
    files.publish(path, file, Some((0, 0)))
}

/// Admit the exact reference platform package into the session's immutable system
/// projection. The scratch directory is private to this supervisor and worker.
#[doc(hidden)]
pub fn grant_platform_framework(
    directory: std::fs::File,
    archive: std::fs::File,
    expected: &str,
    reuse_metadata: bool,
    volume: [u8; 120],
) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .grant_platform_framework(directory, archive, expected, reuse_metadata, volume)
}

/// Grants a read-only regular file whose guest opens and closes are exclusively
/// mediated by this worker. The supervisor must keep it private to the session.
/// External host access and cross-worker opens are outside this grant.
#[doc(hidden)]
pub fn publish_private_observed_file(path: &[u8], file: std::fs::File) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish_observed(path, file)
}

/// Publishes a private system_data_file directory and its explicitly granted
/// children after authenticated admission. The trusted session builder opens
/// each handle under its private root and delegates exclusive mutation to this worker.
#[doc(hidden)]
pub fn publish_private_system_directory(
    path: &[u8],
    directory: std::fs::File,
    children: Vec<(Vec<u8>, std::fs::File)>,
) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish_system_directory(path, directory, children)
}

/// Allow the original DisplayManager AtomicFile to persist logical configuration
/// under the already projected, exclusively owned system directory.
#[doc(hidden)]
pub fn grant_private_display_state() -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .grant_system_state(false)
}

/// The same grant, plus the PackageManager settings. The user records must have
/// been granted first: their integrity store is the one that seals the settings.
#[doc(hidden)]
pub fn grant_private_package_state() -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .grant_system_state(true)
}

/// Hand the authenticated system_server an empty private state directory, at one
/// of the paths the reference prepares before it starts.
#[doc(hidden)]
pub fn grant_private_server_state(path: &[u8], directory: std::fs::File) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .grant_server_state(path, directory)
}

/// Project the session's private device directory into the admitted SystemServer.
/// The caller supplies a directory it created for this session.
#[doc(hidden)]
pub fn grant_private_device_root(directory: std::fs::File) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .grant_device_root(directory)
}

/// Allow the SystemServer to protect internal wake notifications from idle sleep.
#[doc(hidden)]
pub fn grant_eventhub_power() -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .grant_eventhub_power()
}

/// The session's private installd volume. Authenticated system_server
/// uses its normal policy. artd receives read-only APK lookup only.
#[doc(hidden)]
pub fn grant_data_volume(root: std::fs::File) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .grant_volume(root)
}

/// Managed AppSearch only. The first authorized mapping pins the writer.
#[doc(hidden)]
pub fn grant_search_index() -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .grant_search_index()
}

/// Opt in only after SystemServer admission on a disposable volume.
#[doc(hidden)]
pub fn grant_recovery_index() -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .grant_recovery_index()
}

/// Private, single-consumer link to the session's default display provider.
#[doc(hidden)]
pub fn grant_probe_display(stream: std::os::unix::net::UnixStream) -> std::io::Result<()> {
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    if !matches!(files.guest_uid(), 10009 | 10010) || files.egl_display.is_some() {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    files.egl_display = Some(stream);
    Ok(())
}

/// Before the streams are inherited: the app logs through logd, not on its
/// own standard error.
#[doc(hidden)]
pub fn admit_log(utc_offset: i64) {
    FILES.lock().unwrap_or_else(|e| e.into_inner()).log_offset = Some(utc_offset);
}

/// The INTERNET permission of the app: the channel that opens its
/// connections. Without it the process has no way to a network.
#[doc(hidden)]
pub fn grant_network(channel: std::os::unix::net::UnixStream) {
    let network = crate::subsystems::android::netd::Network::new(channel);
    FILES.lock().unwrap_or_else(|e| e.into_inner()).network = Some(std::sync::Arc::new(network));
}

/// On-demand read-only channel for verified visible neighbor `base.apk` files.
#[doc(hidden)]
pub fn grant_neighbor_code(channel: std::os::unix::net::UnixStream) {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .neighbor_code = Some(std::sync::Arc::new(std::sync::Mutex::new(channel)));
}

/// The admitted app's own credential and device private directories.
#[doc(hidden)]
pub fn grant_app_data(
    credential: std::fs::File,
    device: std::fs::File,
    filesystem: [u8; 120],
) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .grant_app_data(credential, device, filesystem)
}

/// The storage that the apps share, or only the app's own directories there.
#[doc(hidden)]
pub fn grant_shared_storage(
    root: &std::path::Path,
    everything: bool,
    later: Option<std::os::fd::OwnedFd>,
    filesystem: [u8; 120],
) -> std::io::Result<()> {
    let root = crate::platforms::private_files::open_search_root(root)?;
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .grant_shared_storage(root, everything, later.map(Into::into), filesystem)
}

#[doc(hidden)]
pub fn publish_probe_cache(dir: std::fs::File, path: &[u8]) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish_probe_cache(dir, path)
}

/// Give the worker the session's shared memory device. `boot` holds the
/// identifier every process of the session reads.
#[doc(hidden)]
pub fn grant_shared_memory(mut boot: std::fs::File) -> std::io::Result<()> {
    use std::io::{Read, Seek};
    // Keep the 64-byte ceiling, not just the UUID itself. Reading past
    // a valid prefix lets device_path reject trailing data, even when the
    // first read was short. Only the retained device path needs a Vec.
    let mut identifier = [0; 64];
    let mut used = 0;
    while used < identifier.len() {
        match boot.read(&mut identifier[used..]) {
            Ok(0) => break,
            Ok(n) => used += n,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    boot.rewind()?;
    let path = ashmem::device_path(&identifier[..used]).ok_or(std::io::ErrorKind::InvalidData)?;
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    files.publish(ashmem::BOOT_IDENTIFIER, boot, None)?;
    files.grant_shared_memory(path)
}

/// Install the trusted compositor's environment and fresh per-session directory.
pub fn grant_private_user_records(
    directory: std::fs::File,
    authority: verity::IntegrityEnvironment,
) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .grant_user_records(directory, authority)
}

/// Transfers an already connected and authorized Unix stream to the guest worker.
/// The trusted caller owns admission and peer authentication. The guest receives
/// a nonblocking descriptor with close-on-exec, and cannot select another endpoint.
#[doc(hidden)]
pub fn publish_connected_unix_stream(
    stream: std::os::unix::net::UnixStream,
) -> std::io::Result<i32> {
    publish_connected_unix_stream_with_files(stream, Vec::new())
}

/// Transfers a connection and pins the authorized read-only regular file identities.
/// The trusted caller must authenticate the peer and supply only session capabilities.
#[doc(hidden)]
pub fn publish_connected_unix_stream_with_files(
    stream: std::os::unix::net::UnixStream,
    files: Vec<std::fs::File>,
) -> std::io::Result<i32> {
    let stream = crate::platforms::unix_stream::Connected::new(stream)?;
    let stream = sockets::Endpoint::new(stream, files)?;
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish_unix_stream(stream)
}

/// Transfers a private listening Unix socket scoped to a live supervised peer.
/// The caller must keep the selected peer's process identity live during admission.
#[doc(hidden)]
pub fn publish_unix_listener(
    listener: std::os::unix::net::UnixListener,
    peer_pid: i32,
) -> std::io::Result<i32> {
    let listener = crate::platforms::unix_stream::Listener::new(listener, peer_pid)?;
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish_unix_listener(listener)
}

/// Publishes an admitted read-only resource with ownership from its guest namespace.
/// The trusted publisher supplies the Android IDs alongside the open file. These IDs
/// affect guest stat metadata only and grant no host or guest access by themselves.
#[doc(hidden)]
pub fn publish_readonly_file_with_owner(
    path: &[u8],
    file: std::fs::File,
    uid: u32,
    gid: u32,
) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish(path, file, Some((uid, gid)))
}

/// Publishes a node of an immutable system image, such as a verified APEX
/// payload, with the Android owner and permission bits the image records.
/// The trusted composer verifies the image before handing out the handle.
#[doc(hidden)]
pub fn publish_system_image_node(
    path: &[u8],
    file: std::fs::File,
    uid: u32,
    gid: u32,
    mode: u32,
) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish_system(path, file, (uid, gid), mode)
}

/// The same for a pinned file whose content is checked at its first guest open.
#[doc(hidden)]
pub fn publish_system_image_unverified(
    path: &[u8],
    file: std::fs::File,
    digest: &str,
    size: u64,
) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish_system_unverified(path, file, digest, size)
}

/// Let the admitted SystemServer list the directories of the verified system
/// images published to this session.
#[doc(hidden)]
pub fn grant_system_image_listing() -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .grant_image_listing()
}

/// Publica um alias interno. O alvo precisa existir no namespace convidado.
pub fn publish_file_alias(path: &[u8], target: &[u8]) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .alias(path, target)
}

/// Associa a visão do filesystem convidado a um recurso publicado.
pub fn publish_filesystem(path: &[u8], stat: [u8; 120]) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish_filesystem(path, stat)
}

/// Publica o deslocamento em páginas do PT_GNU_RELRO de um ELF identificado.
pub fn publish_file_relro(path: &[u8], span: std::ops::Range<u64>) -> std::io::Result<()> {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish_relro(path, span)
}

/// Proteção efetiva no host da página que contém `address`, no formato
/// `rwx` de `/proc/self/maps`, ou `None` se ela não estiver mapeada.
pub fn effective_protection(address: usize) -> std::io::Result<Option<String>> {
    Ok(crate::platforms::memory::protection_at(address)?.map(|p| p.to_string()))
}

// Diagnose a pending rt_tgsigqueueinfo(SIGABRT) on the syscall bridge,
// outside the signal handler. Only report offsets inside guest RX mappings.
fn report_abort(frame: usize) {
    use crate::platforms::memory::copy;
    eprintln!(
        "linux: SIGABRT thread={}",
        String::from_utf8_lossy(&runtime::name())
    );
    let Ok(space) = SPACE.try_lock() else { return };
    let Ok(maps) = space.views() else { return };
    // bridge_frame.S saves the guest frame pointer at sp + 688.
    let mut at = frame + 688;
    for _ in 0..24 {
        let mut record = [0; 16];
        if !matches!(space.accessible(at, 16, false), Ok(true)) || !copy::read(at, &mut record) {
            break;
        }
        let next = usize::from_le_bytes(record[..8].try_into().unwrap());
        let pc = usize::from_le_bytes(record[8..].try_into().unwrap()).saturating_sub(4);
        if let Some(map) = maps
            .iter()
            .find(|m| m.range.contains(&pc) && m.protection.contains('x'))
        {
            eprintln!(
                "linux: abort caller {}+{:#x}",
                String::from_utf8_lossy(&map.name),
                map.offset + (pc - map.range.start) as u64
            );
        }
        if next <= at || next % 16 != 0 || next - at > 1024 * 1024 {
            break;
        }
        at = next;
    }
}

// SAFETY: símbolo chamado exclusivamente pela ponte ARM64 com x0..x8 salvos
// numa pilha alinhada e válida, no filho dedicado ao bootstrap da imagem fixada.
#[unsafe(no_mangle)]
unsafe extern "C" fn aether_linux_svc(regs: *const [u64; 9]) -> i64 {
    // SAFETY: a cópia dos registradores vive até o retorno da ponte.
    let regs = unsafe { &*regs };
    let nr = regs[8];
    let args = regs[..6].try_into().expect("seis argumentos");
    threads::settle();
    if nr == 94 {
        #[cfg(feature = "runner-diagnostics")]
        diagnostics::mark("exit_group");
        let status = (regs[0] & 0xff) as i32;
        if let Some(start) = BOOTSTRAP_START.get() {
            eprintln!(
                "medição: execução do bootstrap ns {}",
                start.elapsed().as_nanos()
            );
        }
        #[cfg(feature = "runner-diagnostics")]
        diagnostics::report();
        eprintln!("linux: exit_group={status}");
        process::exit_worker(status);
    }
    #[cfg(feature = "runner-diagnostics")]
    let result = diagnostics::measure_syscall(nr, || syscall(nr, args));
    #[cfg(not(feature = "runner-diagnostics"))]
    let result = syscall(nr, args);
    match result {
        Ok(value) => {
            if trace_enabled() && nr != 227 {
                eprintln!("linux: nr={nr} retorno={value:#x}");
            }
            value
        }
        Err(Pending(why)) => {
            if nr == 240 && regs[2] == 6 {
                report_abort(regs.as_ptr() as usize);
            }
            eprintln!("linux: syscall pendente nr={nr} args={args:x?}: {why}");
            process::exit_worker(3)
        }
    }
}

// SAFETY: o stub auditado salva x0..x8 no mesmo frame da ponte genérica.
#[cfg(feature = "localized-clock-diagnostics")]
#[unsafe(no_mangle)]
unsafe extern "C" fn aether_diagnostic_clock(regs: *const [u64; 9]) -> i64 {
    // SAFETY: o frame pertence à thread chamadora pelo tempo desta chamada.
    let args: [u64; 6] = unsafe { &*regs }[..6].try_into().expect("seis argumentos");
    // SAFETY: x8 é o último registrador salvo no frame.
    let nr = unsafe { (*regs)[8] };
    let trace = trace_enabled();
    if trace {
        eprintln!("clock-diag: entrada localizada pelo Bionic");
    }
    if nr != 113 || trace {
        // SAFETY: conserva o frame e os contratos de diagnóstico da ponte.
        return unsafe { aether_linux_svc(regs) };
    }
    match diagnostics::measure_syscall(nr, || clock::clock_gettime(args)) {
        Ok(value) => value,
        Err(Pending(why)) => {
            eprintln!("linux: syscall pendente nr={nr} args={args:x?}: {why}");
            process::exit_worker(3)
        }
    }
}

#[cfg(feature = "vdso-clock-diagnostics")]
#[unsafe(no_mangle)]
unsafe extern "C" fn aether_diagnostic_vdso_clock(regs: *const [u64; 9]) -> i64 {
    if trace_enabled() {
        eprintln!("clock-diag: entrada pelo vDSO");
    }
    // SAFETY: a ponte vDSO conserva o layout e a duração do frame SVC.
    unsafe { aether_linux_svc(regs) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn aether_linux_clone(regs: *const [u64; 9], resume: usize) -> i64 {
    #[cfg(feature = "guest-memory-diagnostics")]
    let _service = crate::platforms::memory::diagnostics::enter(220);
    // SAFETY: cópia íntegra dos registradores feita pelo gate Bionic em RX.
    match threads::clone_bionic(unsafe { &*regs }, resume) {
        Ok(tid) => {
            if trace_enabled() {
                eprintln!("linux: clone retorno={tid}");
            }
            tid
        }
        Err(Pending(why)) => {
            eprintln!("linux: syscall pendente nr=220: {why}");
            process::exit_worker(3);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platforms::memory::copy;

    #[test]
    fn invalid_clock_ids_return_einval_before_touching_guest_memory() {
        for id in [10, i32::MAX as u64, u64::from(u32::MAX), u64::MAX] {
            assert_eq!(syscall(113, [id, 1, 0, 0, 0, 0]), Ok(-super::errno::EINVAL));
        }
        for id in [5, 8, 9, 11, u64::from((-2_i32) as u32)] {
            assert_eq!(
                syscall(113, [id, 1, 0, 0, 0, 0]),
                Err(Pending("clock_gettime fora dos relógios do perfil"))
            );
        }
    }

    #[test]
    fn real_clocks_write_arm64_timestamp_and_reject_invalid_destinations() {
        let address = syscall(MMAP, [0, PAGE_SIZE as u64, 3, 0x22, u64::MAX, 0]).unwrap();
        assert!(address > 0);
        let address = address as u64;
        let read_timestamp = || {
            let mut data = [0; 16];
            assert!(copy::read(address as usize, &mut data));
            (
                i64::from_le_bytes(data[..8].try_into().unwrap()),
                i64::from_le_bytes(data[8..].try_into().unwrap()),
            )
        };

        assert_eq!(syscall(113, [2, address, 0, 0, 0, 0]), Ok(0));
        let cpu_time = read_timestamp();
        assert!(cpu_time.0 >= 0 && (0..1_000_000_000).contains(&cpu_time.1));
        assert_eq!(syscall(113, [2, address, 0, 0, 0, 0]), Ok(0));
        assert!(read_timestamp() >= cpu_time);
        assert_eq!(syscall(113, [2, 1, 0, 0, 0, 0]), Ok(-14));
        assert_eq!(syscall(113, [0x1234_0000_0002, address, 0, 0, 0, 0]), Ok(0));

        assert_eq!(syscall(169, [address, 0, 0, 0, 0, 0]), Ok(0));
        let wall_time = read_timestamp();
        assert!(wall_time.0 > 0 && (0..1_000_000).contains(&wall_time.1));
        assert_eq!(syscall(169, [1, 0, 0, 0, 0, 0]), Ok(-14));
        assert_eq!(
            syscall(MUNMAP, [address, PAGE_SIZE as u64, 0, 0, 0, 0]),
            Ok(0)
        );
    }

    #[test]
    fn process_vm_readv_copies_own_memory_only() {
        let length = 2 * PAGE_SIZE as u64;
        let base = syscall(MMAP, [0, length, 3, 0x22, u64::MAX, 0]).unwrap() as u64;
        assert!(base > 0);
        let (source, target, vectors) = (base, base + 64, base + PAGE_SIZE as u64);
        // SAFETY: the first page is RW and mapped by this test.
        assert!(unsafe { copy::write(source as usize, b"aether-vm") });
        let iovec = |at: u64, (start, len): (u64, u64)| {
            let mut raw = start.to_le_bytes().to_vec();
            raw.extend_from_slice(&len.to_le_bytes());
            // SAFETY: the second page is RW and mapped by this test.
            assert!(unsafe { copy::write(at as usize, &raw) });
        };
        // Two local vectors split the six remote bytes, with an empty one between.
        iovec(vectors, (target, 2));
        iovec(vectors + 16, (target + 8, 0));
        iovec(vectors + 32, (target + 16, 4));
        iovec(vectors + 48, (source, 6));
        let pid = process::pid() as u64;
        assert_eq!(syscall(270, [pid, vectors, 3, vectors + 48, 1, 0]), Ok(6));
        let mut out = [0u8; 20];
        assert!(copy::read(target as usize, &mut out));
        assert_eq!(&out[..2], b"ae");
        assert_eq!(&out[16..20], b"ther");

        // Another process, flags, too many vectors and unmapped memory are refused.
        let other = u64::from(u32::MAX >> 1);
        assert_eq!(
            syscall(270, [other, vectors, 1, vectors + 48, 1, 0]),
            Ok(-3)
        );
        assert_eq!(syscall(270, [pid, vectors, 1, vectors + 48, 1, 1]), Ok(-22));
        assert_eq!(
            syscall(270, [pid, vectors, 1025, vectors + 48, 1, 0]),
            Ok(-22)
        );
        assert_eq!(syscall(270, [pid, 8, 1, vectors + 48, 1, 0]), Ok(-14));
        iovec(vectors + 64, (8, 6));
        assert_eq!(syscall(270, [pid, vectors, 1, vectors + 64, 1, 0]), Ok(-14));
        assert_eq!(syscall(MUNMAP, [base, length, 0, 0, 0, 0]), Ok(0));
    }
}
