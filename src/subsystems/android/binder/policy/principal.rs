//! Participant names live for the process. A UID alone never establishes the role.
use crate::core::constants::android::probe as probe_ids;
use std::io::ErrorKind;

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

    pub(in super::super) fn context(self) -> &'static str {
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
            Self::ActivityProbe | Self::VisualProbe(_) => probe_ids::APP_UID,
            Self::HomeProbe => probe_ids::HOME_UID,
            Self::ServiceManager
            | Self::SystemServer
            | Self::HostedActivity(_)
            | Self::SystemUi
            | Self::Health
            | Self::GraphicsAllocator => crate::core::constants::android::identity::SYSTEM_UID,
            Self::Apexd | Self::Installd | Self::Vold | Self::Storaged | Self::Netd => 0,
            Self::Artd => 1082,
            Self::Lmkd => 1069,
            Self::AudioServer => 1041,
            Self::MediaServer => 1013,
            Self::Keystore => 1017,
            Self::SurfaceFlinger | Self::Gatekeeper => crate::core::constants::android::identity::SYSTEM_UID,
            Self::OtherApp(peer) => peer.uid,
        }
    }

    /// The Android domain, as the session names the process.
    pub(in super::super) fn name(self) -> &'static str {
        match self {
            Self::Shell => "shell",
            Self::SystemUi => "android:ui",
            Self::ActivityProbe => probe_ids::ACTIVITY,
            Self::VisualProbe(fixture) => fixture.package(),
            Self::HomeProbe => probe_ids::HOME,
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
    pub(in super::super) fn is_host_service(self) -> bool {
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
