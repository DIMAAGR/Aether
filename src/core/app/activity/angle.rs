//! ANGLE provider of one admitted producer. The host only peeks at its
//! initial display request. All EGL operations remain with angle_display.
use super::*;
use crate::core::contracts::graphics::{GraphicsComponent, LifecycleState};
use crate::platforms::unix_stream;
use crate::subsystems::zephyr::GraphicsSession;
use std::ffi::OsString;
use std::os::fd::AsRawFd;
use std::os::unix::{ffi::OsStringExt, fs::OpenOptionsExt};

const LIBRARIES: [(&str, &str); 2] = [
    (
        "libEGL.dylib",
        "8cfac25908b0b6e0a708a4fbd3500243c08c8ade3af776ea74b03542d558eee2",
    ),
    (
        "libGLESv2.dylib",
        "6793f51493ba9482014a1a6138e14ee2610a3f72944abd12aeb09d1c9234856d",
    ),
];

fn requested(socket: &UnixStream) -> io::Result<bool> {
    match unix_stream::first_byte(socket)? {
        None => Ok(false),
        Some(b'D') => Ok(true),
        Some(_) => Err(io::ErrorKind::InvalidData.into()),
    }
}

/// The linked programs of one installed app, beside its volume and out of its
/// reach. They outlive the opening and go away with the installation.
fn programs(store: &Path) -> io::Result<OsString> {
    let store = File::open(store)?;
    match private_files::make_directory(&store, b"graphics-programs") {
        Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
        _ => {}
    }
    let directory = private_files::open_directory(&store, b"graphics-programs")?;
    private_files::path_of(&directory).map(OsString::from_vec)
}

enum AngleProc {
    Std(Running),
    Posix(crate::platforms::iosurface_hub::SpawnedProc),
}

/// The running provider with the graphics session it serves. The session ends
/// when the process does.
pub(super) struct Provider {
    process: AngleProc,
    session: GraphicsSession,
}

impl Provider {
    pub(super) fn wait_success(mut self, name: &str, timeout: Duration) -> io::Result<()> {
        match self.process {
            AngleProc::Std(child) => child.wait_success(name, timeout),
            AngleProc::Posix(child) => child.wait_success(name, timeout),
        }?;
        Ok(self.session.release()?)
    }
}

pub(super) fn acquire(
    socket: UnixStream,
    logs: &Path,
    store: &Path,
    trace: bool,
    iosurface_port: Option<u32>,
) -> io::Result<Option<Provider>> {
    let want_angle = requested(&socket)?;
    // A producer may close without asking for EGL. Pressure and presenter
    // selection belong to an admitted display request, not to the socket.
    if !want_angle {
        return Ok(None);
    }
    let mut session = crate::core::app::graphics::session_for_current_pressure(
        crate::core::app::graphics::backend_for_angle_request(want_angle),
    );
    let cache_enabled = session.descriptor().capabilities.shader_cache_bytes_limit > 0;
    let components = [
        Some(GraphicsComponent::AngleProvider),
        cache_enabled.then_some(GraphicsComponent::ShaderCache),
    ];
    session.begin_init()?;
    for component in components.into_iter().flatten() {
        session.transition_component(component, LifecycleState::Initializing)?;
    }
    #[cfg(feature = "bundled-runtime")]
    let angle = runtime_root().join("host/angle").canonicalize()?;
    #[cfg(not(feature = "bundled-runtime"))]
    let sdk = std::env::var_os("ANDROID_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::home_dir().map(|home| home.join("Library/Android/sdk")))
        .ok_or(io::ErrorKind::NotFound)?;
    #[cfg(not(feature = "bundled-runtime"))]
    let angle = sdk.join("emulator/lib64/gles_angle").canonicalize()?;
    std::thread::scope(|scope| {
        let checks: Vec<_> = LIBRARIES
            .into_iter()
            .map(|(name, hash)| {
                let angle = &angle;
                scope.spawn(move || -> io::Result<()> {
                    let path = angle.join(name);
                    let file = File::options()
                        .read(true)
                        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                        .open(&path)?;
                    let before = file.metadata()?;
                    if !before.is_file() || !sha256_matches(file, 1..=before.len(), hash)? {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("ANGLE: {name}"),
                        ));
                    }
                    private_files::same_version(&before, &path.symlink_metadata()?)?;
                    Ok(())
                })
            })
            .collect();
        for check in checks {
            check.join().expect("ANGLE verification thread")?;
        }
        Ok::<(), io::Error>(())
    })?;
    let binary = crate::platforms::runtime::root().join("essentials/graphics/angle_display");
    let is_zephyr = crate::core::app::graphics::configured_engine()
        == crate::core::contracts::graphics::GraphicsEngine::Zephyr;
    let mut command = crate::platforms::process::sealed(binary);
    command.env_clear().current_dir(angle);
    command.arg(socket.as_raw_fd().to_string());
    if cache_enabled {
        command.arg(programs(store)?);
    }
    if is_zephyr {
        command.arg(crate::core::app::graphics::zephyr_angle_arg());
    }
    if trace {
        command.arg("--stats");
    }
    let process = match iosurface_port.filter(|_| is_zephyr) {
        // Only posix_spawn carries the port of the shared pictures.
        Some(port) => {
            command.arg("--iosurface");
            let input = File::open("/dev/null")?;
            let output = log(logs, "angle-display.stdout")?;
            let errors = log(logs, "angle-display.stderr")?;
            AngleProc::Posix(crate::platforms::iosurface_hub::spawn_sealed_with_port(
                &command,
                [&input, &output, &errors].map(|file| file.as_raw_fd()),
                &[socket.as_raw_fd()],
                port,
            )?)
        }
        None => {
            command.stdin(Stdio::null());
            process::inherit_private_fd(&mut command, socket.into());
            AngleProc::Std(app_worker::start_service(command, logs, "angle-display")?)
        }
    };
    session.activate()?;
    for component in components.into_iter().flatten() {
        session.transition_component(component, LifecycleState::Active)?;
    }
    Ok(Some(Provider { process, session }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn withdrawal_and_invalid_requests_never_start_angle() -> io::Result<()> {
        let (client, server) = UnixStream::pair()?;
        drop(client);
        assert!(
            acquire(
                server,
                Path::new("/absent"),
                Path::new("/absent"),
                false,
                None
            )?
            .is_none()
        );
        let (mut client, server) = UnixStream::pair()?;
        client.write_all(b"X")?;
        assert!(
            matches!(acquire(server, Path::new("/absent"), Path::new("/absent"), false, None),Err(e) if e.kind()==io::ErrorKind::InvalidData)
        );
        Ok(())
    }

    #[test]
    fn programs_stay_in_the_store_and_never_follow_a_link() -> io::Result<()> {
        let store = std::env::temp_dir().join(format!("aether-programs-{}", std::process::id()));
        std::fs::create_dir(&store)?;
        let store = store.canonicalize()?;
        let place = store.join("graphics-programs");
        assert_eq!(Path::new(&programs(&store)?), place);
        assert_eq!(Path::new(&programs(&store)?), place);
        std::fs::remove_dir(&place)?;
        std::os::unix::fs::symlink("/tmp", &place)?;
        assert!(programs(&store).is_err());
        std::fs::remove_dir_all(&store)
    }

    #[test]
    fn provider_receives_the_original_display_request() -> io::Result<()> {
        let (mut client, mut server) = UnixStream::pair()?;
        client.write_all(b"DX")?;
        assert!(requested(&server)?);
        let mut protocol = [0; 2];
        server.read_exact(&mut protocol)?;
        assert_eq!(&protocol, b"DX");
        Ok(())
    }
}
