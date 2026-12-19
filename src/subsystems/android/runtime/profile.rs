//! Integration libraries per process role. This table is the single source of
//! their host files, guest paths and digests; the RX and RELRO admission of the
//! same digests lives in `linux::arch::aarch64_darwin` (`art-images.tsv`).

/// Host directory of the outputs of `native/build.sh`, relative to the root.
pub const HOST_DIRECTORY: &str = "target/android-runtime";

/// One integration library: verified host file published at a guest path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Integration {
    pub guest: &'static str,
    pub file: &'static str,
    pub sha256: &'static str,
}

/// The process role decides which bindings the process needs. A process has
/// exactly one role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// SystemServer and the package installer client: Binder pool as Zygote starts it.
    SystemServer,
    /// Application process with ActivityThread, surfaces and input.
    App,
    /// Application process of an admitted visual app, adding input and SQLite.
    VisualApp,
}

const BINDER: &str = "/system/lib64/libaether_framework_binder.so";

const SERVER: Integration = Integration {
    guest: BINDER,
    file: "libaether_runtime_server.so",
    sha256: "800ad25bdeefc6402733d644281d5d14d6a53ac92c3866778c8c14f6fd756c48",
};
const ACTIVITY: Integration = Integration {
    guest: BINDER,
    file: "libaether_runtime_activity.so",
    sha256: "aafe1973c14b2288c37ae3e270d57e9ced2e15b8efe7ce33479414bdfa626865",
};
const VISUAL: Integration = Integration {
    guest: BINDER,
    file: "libaether_runtime_visual.so",
    sha256: "994b6bb4271e2e19a58426005a29db2d74b7f153c073fcb1374a50b5e99be7ae",
};
/// android.os.MessageQueue.
pub const QUEUE: Integration = Integration {
    guest: "/system/lib64/libaether_framework_queue.so",
    file: "libaether_runtime_queue.so",
    sha256: "8ade824071f4d6ca9a8695d23578dd59e70f24d3b5de376e96c829c657875847",
};
/// AssetManager, ApkAssets, StringBlock, XmlBlock, Trace and OverlayConfig.
pub const ASSETS: Integration = Integration {
    guest: "/system/lib64/libaether_framework_asset_manager.so",
    file: "libaether_runtime_assets.so",
    sha256: "3ec5223074eb6fcfa05021b30a43412dd3a0ff2c2b2f9211b1c7572c5d0227d1",
};
/// com.android.internal.os.ClassLoaderFactory.
pub const CLASS_LOADER: Integration = Integration {
    guest: "/system/lib64/libaether_classloader.so",
    file: "libaether_runtime_classloader.so",
    sha256: "52792f3bf936f18f200b851c5d3b1e3d7577490a5ef7d86e09245504ad94e727",
};

impl Role {
    /// The library that binds the VM, registers Binder and Parcel and, for
    /// the roles that need it, starts the Binder thread pool.
    pub const fn binder(self) -> Integration {
        match self {
            Self::SystemServer => SERVER,
            Self::App => ACTIVITY,
            Self::VisualApp => VISUAL,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Integration; 6] = [SERVER, ACTIVITY, VISUAL, QUEUE, ASSETS, CLASS_LOADER];

    #[test]
    fn every_integration_has_a_digest_and_an_absolute_guest_path() {
        for integration in ALL {
            assert_eq!(integration.sha256.len(), 64, "{integration:?}");
            assert!(
                integration
                    .sha256
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
            );
            assert!(integration.guest.starts_with("/system/lib64/libaether_"));
            assert!(integration.file.starts_with("libaether_runtime_"));
        }
    }

    #[test]
    fn every_integration_is_admitted_with_its_relro() {
        for integration in ALL {
            let relro = crate::subsystems::execution::process::art_file_relro(integration.sha256);
            assert_eq!(relro, Some(0..0x4000), "{integration:?}");
        }
    }

    #[test]
    fn roles_share_one_binder_guest_path() {
        for role in [Role::SystemServer, Role::App, Role::VisualApp] {
            assert_eq!(role.binder().guest, BINDER);
        }
    }
}
