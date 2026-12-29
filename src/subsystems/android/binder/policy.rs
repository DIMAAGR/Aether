//! Consultas ao avaliador da política Android em um canal entregue pelo supervisor.

use std::{
    io::{ErrorKind, Read, Write},
    net::Shutdown,
    os::unix::net::UnixStream,
    time::Duration,
};

/// A escolha pertence ao compositor da prova, antes da entrada do convidado.
#[derive(Clone, Copy)]
pub enum FixturePrincipal {
    Shell,
    ServiceManager,
    SystemServer,
    /// Host endpoint of the activity and anonymous settings nodes. Never
    /// selected by an Android worker or by the reference adapter.
    HostedActivity(crate::android::admission::AdmittedApp),
    SystemUi,
    ActivityProbe,
    VisualProbe(crate::android::admission::AdmittedApp),
    HomeProbe,
    Artd,
    Apexd,
    Installd,
    Lmkd,
    Health,
    GraphicsAllocator,
    Vold,
    Storaged,
    Netd,
    AudioServer,
    MediaServer,
    Gatekeeper,
    Keystore,
    SurfaceFlinger,
    /// Another installed app, whose own session is on the other side of a
    /// bridge. Never selected by a worker.
    OtherApp(&'static PeerIdentity),
}

/// How a session sees another app. The UID follows from the package name.
#[derive(Debug, PartialEq, Eq)]
pub struct PeerIdentity {
    pub(crate) package: String,
    pub(crate) uid: u32,
    context: String,
}

impl PeerIdentity {
    /// Lives until the process ends, as every participant name does. Asking
    /// again for the same app returns the same one.
    pub(crate) fn new(package: &str, uid: u32) -> std::io::Result<&'static Self> {
        static KNOWN: std::sync::Mutex<Vec<&'static PeerIdentity>> =
            std::sync::Mutex::new(Vec::new());
        let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(peer) = known.iter().find(|p| p.uid == uid && p.package == package) {
            return Ok(peer);
        }
        // 10009 is the app of the session and 10010 the home screen.
        if !(10_011..20_000).contains(&uid) || known.len() >= 256 {
            return Err(ErrorKind::InvalidInput.into());
        }
        let app = uid - 10_000;
        // seapp_contexts gives an app levelFrom=all: two categories for the
        // app and two for the user.
        let context = format!(
            "u:r:untrusted_app:s0:c{},c{},c512,c768",
            app & 0xff,
            256 + (app >> 8 & 0xff)
        );
        let peer = Box::leak(Box::new(Self {
            package: package.into(),
            uid,
            context,
        }));
        known.push(peer);
        Ok(peer)
    }
}

impl FixturePrincipal {
    const VISUAL_CONTEXT: &'static str = "u:r:untrusted_app:s0:c9,c256,c512,c768";
    pub(crate) fn matches_visual_context(sid: &[u8]) -> bool {
        sid.strip_suffix(&[0]) == Some(Self::VISUAL_CONTEXT.as_bytes())
    }

    pub(super) fn context(self) -> &'static str {
        match self {
            Self::Shell => "u:r:shell:s0",
            Self::SystemUi => "u:r:system_app:s0",
            Self::ActivityProbe | Self::VisualProbe(_) => Self::VISUAL_CONTEXT,
            Self::HomeProbe => "u:r:untrusted_app:s0:c10,c256,c512,c768",
            Self::ServiceManager => "u:r:servicemanager:s0",
            Self::SystemServer | Self::HostedActivity(_) => "u:r:system_server:s0",
            Self::Artd => "u:r:artd:s0",
            Self::Apexd => "u:r:apexd:s0",
            Self::Installd => "u:r:installd:s0",
            Self::Lmkd => "u:r:lmkd:s0",
            Self::Netd => "u:r:netd:s0",
            Self::Keystore => "u:r:keystore:s0",
            Self::Gatekeeper => "u:r:gatekeeperd:s0",
            Self::AudioServer => "u:r:audioserver:s0",
            Self::MediaServer => "u:r:mediaserver:s0",
            Self::Vold => "u:r:vold:s0",
            Self::Storaged => "u:r:storaged:s0",
            Self::GraphicsAllocator => "u:r:hal_graphics_allocator_default:s0",
            Self::Health => "u:r:hal_health_default:s0",
            Self::SurfaceFlinger => "u:r:surfaceflinger:s0",
            Self::OtherApp(peer) => &peer.context,
        }
    }

    pub(crate) fn uid(self) -> u32 {
        match self {
            Self::Shell => 2000,
            Self::ActivityProbe | Self::VisualProbe(_) => 10009,
            Self::HomeProbe => 10010,
            Self::ServiceManager
            | Self::SystemServer
            | Self::HostedActivity(_)
            | Self::SystemUi
            | Self::Health
            | Self::GraphicsAllocator => 1000,
            Self::Apexd | Self::Installd | Self::Vold | Self::Storaged | Self::Netd => 0,
            Self::Artd => 1082,
            Self::Lmkd => 1069,
            Self::AudioServer => 1041,
            Self::MediaServer => 1013,
            Self::Keystore => 1017,
            Self::SurfaceFlinger | Self::Gatekeeper => 1000,
            Self::OtherApp(peer) => peer.uid,
        }
    }

    /// The Android domain, as the session names the process.
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Shell => "shell",
            Self::SystemUi => "android:ui",
            Self::ActivityProbe => "dev.aether.activityprobe",
            Self::VisualProbe(fixture) => fixture.package(),
            Self::HomeProbe => "dev.aether.home",
            Self::ServiceManager => "servicemanager",
            Self::SystemServer => "system_server",
            Self::HostedActivity(_) => "quickcore_activity",
            Self::Artd => "artd",
            Self::Apexd => "apexd",
            Self::Installd => "installd",
            Self::Lmkd => "lmkd",
            Self::Netd => "netd",
            Self::Gatekeeper => "gatekeeperd",
            Self::Keystore => "keystore",
            Self::AudioServer => "audioserver",
            Self::MediaServer => "mediaserver",
            Self::Vold => "vold",
            Self::Storaged => "storaged",
            Self::GraphicsAllocator => "hal_graphics_allocator_default",
            Self::Health => "hal_health_default",
            Self::SurfaceFlinger => "surfaceflinger",
            Self::OtherApp(peer) => &peer.package,
        }
    }

    /// Services of the host do not run Android code and are not its processes.
    pub(super) fn is_host_service(self) -> bool {
        matches!(
            self,
            Self::Netd
                | Self::HostedActivity(_)
                | Self::Gatekeeper
                | Self::Keystore
                | Self::AudioServer
                | Self::MediaServer
                | Self::Vold
                | Self::Storaged
                | Self::Installd
                | Self::Lmkd
                | Self::GraphicsAllocator
                | Self::Health
                | Self::SurfaceFlinger
                | Self::OtherApp(_)
        )
    }
}

pub(super) struct Policy {
    channel: UnixStream,
    usable: bool,
}

impl Policy {
    pub(super) fn new(channel: UnixStream) -> std::io::Result<Self> {
        channel.peer_addr()?;
        channel.set_nonblocking(false)?;
        let timeout = Some(Duration::from_secs(2));
        channel.set_read_timeout(timeout)?;
        channel.set_write_timeout(timeout)?;
        Ok(Self {
            channel,
            usable: true,
        })
    }

    pub(super) fn context_manager(&mut self, principal: FixturePrincipal) -> std::io::Result<bool> {
        let context = principal.context();
        self.query(format_args!("{context} {context} binder set_context_mgr"))
    }

    pub(super) fn manage_display(&mut self, principal: FixturePrincipal) -> std::io::Result<bool> {
        if !matches!(
            principal,
            FixturePrincipal::SystemServer | FixturePrincipal::HostedActivity(_)
        ) || principal.uid() != 1000
        {
            return Ok(false);
        }
        let caller = principal.context();
        for access in [
            "u:object_r:display_service:s0 service_manager add",
            "u:object_r:surfaceflinger_service:s0 service_manager find",
            "u:r:surfaceflinger:s0 binder call",
        ] {
            if !self.query(format_args!("{caller} {access}"))? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn enable_system_data_verity(
        &mut self,
        principal: FixturePrincipal,
    ) -> std::io::Result<bool> {
        if !matches!(principal, FixturePrincipal::SystemServer) {
            return Ok(false);
        }
        self.query(format_args!("enable-verity {}", principal.context()))
    }

    pub(super) fn suspend_blocker(&mut self, principal: FixturePrincipal) -> std::io::Result<bool> {
        if !matches!(principal, FixturePrincipal::SystemServer) || principal.uid() != 1000 {
            return Ok(false);
        }
        let caller = principal.context();
        for access in [
            "u:object_r:hal_system_suspend_service:s0 service_manager find",
            "u:r:system_suspend:s0 binder call",
            "u:r:system_suspend:s0 binder transfer",
        ] {
            if !self.query(format_args!("{caller} {access}"))? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn change_keystore_user(
        &mut self,
        caller: FixturePrincipal,
    ) -> std::io::Result<bool> {
        if !matches!(caller, FixturePrincipal::SystemServer) {
            return Ok(false);
        }
        self.query(format_args!(
            "{} {} keystore2 change_user",
            caller.context(),
            FixturePrincipal::Keystore.context()
        ))
    }

    pub(super) fn locksettings_key(
        &mut self,
        caller: FixturePrincipal,
        operation: &str,
    ) -> std::io::Result<bool> {
        if !matches!(caller, FixturePrincipal::SystemServer) {
            return Ok(false);
        }
        self.query(format_args!(
            "{} u:object_r:locksettings_key:s0 keystore2_key {operation}",
            caller.context()
        ))
    }

    pub(super) fn binder_call(
        &mut self,
        caller: FixturePrincipal,
        target: FixturePrincipal,
    ) -> std::io::Result<bool> {
        self.query(format_args!(
            "{} {} binder call",
            caller.context(),
            target.context()
        ))
    }

    pub(super) fn binder_transfer(
        &mut self,
        caller: FixturePrincipal,
        target: FixturePrincipal,
    ) -> std::io::Result<bool> {
        self.query(format_args!(
            "{} {} binder transfer",
            caller.context(),
            target.context()
        ))
    }

    pub(super) fn fd_use(
        &mut self,
        recipient: FixturePrincipal,
        opener: FixturePrincipal,
    ) -> std::io::Result<bool> {
        self.query(format_args!(
            "{} {} fd use",
            recipient.context(),
            opener.context()
        ))
    }

    pub(super) fn reach_zygote(&mut self) -> std::io::Result<bool> {
        let caller = FixturePrincipal::SystemServer.context();
        Ok(self.query(format_args!(
            "{caller} u:object_r:zygote_socket:s0 sock_file write"
        ))? && self.query(format_args!(
            "{caller} u:r:zygote:s0 unix_stream_socket connectto"
        ))?)
    }

    /// Whether the caller may connect to the lmkd socket.
    pub(super) fn reach_lmkd(&mut self, caller: FixturePrincipal) -> std::io::Result<bool> {
        let caller = caller.context();
        Ok(self.query(format_args!(
            "{caller} u:object_r:lmkd_socket:s0 sock_file write"
        ))? && self.query(format_args!(
            "{caller} u:r:lmkd:s0 unix_stream_socket connectto"
        ))?)
    }

    /// Whether lmkd may set the priority of a process and end it.
    pub(super) fn end_process(&mut self, target: FixturePrincipal) -> std::io::Result<bool> {
        let lmkd = FixturePrincipal::Lmkd.context();
        let target = target.context();
        Ok(self.query(format_args!("{lmkd} {target} file write"))?
            && self.query(format_args!("{lmkd} {target} process sigkill"))?)
    }

    pub(super) fn set_manager_readiness(
        &mut self,
        caller: FixturePrincipal,
    ) -> std::io::Result<bool> {
        self.set_property(caller, "u:object_r:servicemanager_prop:s0")
    }

    pub(super) fn set_property(
        &mut self,
        caller: FixturePrincipal,
        target: &str,
    ) -> std::io::Result<bool> {
        self.query(format_args!(
            "{} {target} property_service set",
            caller.context()
        ))
    }

    pub(super) fn access_vector(&mut self, query: &str) -> std::io::Result<Option<[u32; 6]>> {
        self.exchange(format_args!("{query}"), |channel, code| match code {
            2 => Ok(None),
            3 => {
                let mut payload = [0; 24];
                channel.read_exact(&mut payload)?;
                Ok(Some(std::array::from_fn(|i| {
                    let start = i * 4;
                    u32::from_le_bytes(payload[start..start + 4].try_into().expect("vetor SELinux"))
                })))
            }
            _ => Err(ErrorKind::InvalidData.into()),
        })
    }

    fn query(&mut self, query: std::fmt::Arguments<'_>) -> std::io::Result<bool> {
        self.exchange(query, |_, code| match code {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(ErrorKind::InvalidData.into()),
        })
    }

    fn exchange<T>(
        &mut self,
        query: std::fmt::Arguments<'_>,
        read_response: impl FnOnce(&mut UnixStream, u8) -> std::io::Result<T>,
    ) -> std::io::Result<T> {
        if !self.usable {
            return Err(ErrorKind::NotConnected.into());
        }
        // Endpoints share this channel under the broker's policy lock. Build
        // one length-prefixed request in place. Reject an oversized query
        // before sending any bytes, without poisoning subsequent decisions.
        const MAX_QUERY: usize = 1023;
        let mut frame = [0u8; 2 + MAX_QUERY];
        let mut output = &mut frame[2..];
        output
            .write_fmt(query)
            .map_err(|_| ErrorKind::InvalidInput)?;
        let len = MAX_QUERY - output.len();
        frame[..2].copy_from_slice(&(len as u16).to_le_bytes());
        let mut code = [0];
        let result = self.channel.write_all(&frame[..2 + len]).and_then(|()| {
            self.channel.read_exact(&mut code)?;
            read_response(&mut self.channel, code[0])
        });
        if result.is_err() {
            self.usable = false;
            let _ = self.channel.shutdown(Shutdown::Both);
        }
        result
    }
}

/// Check the property access required by the visual profile on the very
/// connection the broker will use. No synthetic reply substitutes for libsepol.
#[cfg(feature = "keystore")]
pub(crate) fn visual_property_policy(
    channel: UnixStream,
    install: bool,
) -> std::io::Result<UnixStream> {
    let mut policy = Policy::new(channel)?;
    let mut expect = |source: &str, label: &str, perm: &str, expected: bool| {
        let request = format_args!("u:r:{source}:s0 u:object_r:{label}:s0 file {perm}");
        if policy.query(request)? != expected {
            return Err(std::io::Error::new(
                ErrorKind::PermissionDenied,
                request.to_string(),
            ));
        }
        Ok(())
    };
    let primary = if install {
        "default_prop"
    } else {
        "init_service_status_private_prop"
    };
    expect("system_server", primary, "write", false)?;
    for permission in ["read", "open", "getattr", "map"] {
        expect("system_server", primary, permission, true)?;
        if !install {
            for label in ["default_prop", "camera_config_prop", "config_prop"] {
                expect("system_server", label, permission, true)?;
            }
            expect("system_app", "config_prop", permission, true)?;
        }
    }
    Ok(policy.channel)
}

#[cfg(all(test, feature = "keystore"))]
mod visual_tests {
    use super::*;
    #[test]
    fn visual_policy_requires_exact_responses() {
        for (install, fault) in [
            (true, None),
            (false, None),
            (true, Some((0, 1))),
            (false, Some((1, 0))),
            (false, Some((20, 2))),
        ] {
            let (client, mut service) = UnixStream::pair().unwrap();
            let peer = std::thread::spawn(move || {
                let mut seen = Vec::new();
                let mut size = [0; 2];
                while service.read_exact(&mut size).is_ok() {
                    let mut data = vec![0; u16::from_le_bytes(size) as usize];
                    service.read_exact(&mut data).unwrap();
                    let index = seen.len();
                    seen.push(String::from_utf8(data).unwrap());
                    let decision = fault
                        .filter(|(i, _)| *i == index)
                        .map_or(u8::from(index != 0), |(_, v)| v);
                    service.write_all(&[decision]).unwrap();
                }
                seen
            });
            let result = visual_property_policy(client, install);
            assert_eq!(result.is_ok(), fault.is_none());
            drop(result);
            let seen = peer.join().unwrap();
            let primary = if install {
                "default_prop"
            } else {
                "init_service_status_private_prop"
            };
            let mut expected = vec![format!(
                "u:r:system_server:s0 u:object_r:{primary}:s0 file write"
            )];
            for perm in ["read", "open", "getattr", "map"] {
                expected.push(format!(
                    "u:r:system_server:s0 u:object_r:{primary}:s0 file {perm}"
                ));
                if !install {
                    for (source, label) in [
                        ("system_server", "default_prop"),
                        ("system_server", "camera_config_prop"),
                        ("system_server", "config_prop"),
                        ("system_app", "config_prop"),
                    ] {
                        expected.push(format!("u:r:{source}:s0 u:object_r:{label}:s0 file {perm}"));
                    }
                }
            }
            if let Some((i, _)) = fault {
                expected.truncate(i + 1);
            }
            assert_eq!(seen, expected);
        }
    }
}
