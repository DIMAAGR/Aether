//! Domínios usados pelas identidades Binder. O protocolo inclui o NUL final.

macro_rules! binder_context {
    ($domain:ident, $wire:ident, $text:literal) => {
        pub(crate) const $domain: &str = $text;
        pub(crate) const $wire: &[u8] = concat!($text, "\0").as_bytes();
    };
}

binder_context!(SHELL, SHELL_CONTEXT, "u:r:shell:s0");
binder_context!(SYSTEM_APP, SYSTEM_APP_CONTEXT, "u:r:system_app:s0");
pub(crate) const HOME_PROBE: &str = "u:r:untrusted_app:s0:c10,c256,c512,c768";
pub(crate) const SERVICEMANAGER: &str = "u:r:servicemanager:s0";
binder_context!(SYSTEM_SERVER, SYSTEM_SERVER_CONTEXT, "u:r:system_server:s0");
pub(crate) const ARTD: &str = "u:r:artd:s0";
pub(crate) const APEXD: &str = "u:r:apexd:s0";
pub(crate) const INSTALLD: &str = "u:r:installd:s0";
pub(crate) const LMKD: &str = "u:r:lmkd:s0";
pub(crate) const NETD: &str = "u:r:netd:s0";
pub(crate) const KEYSTORE: &str = "u:r:keystore:s0";
pub(crate) const GATEKEEPERD: &str = "u:r:gatekeeperd:s0";
pub(crate) const AUDIOSERVER: &str = "u:r:audioserver:s0";
pub(crate) const MEDIASERVER: &str = "u:r:mediaserver:s0";
pub(crate) const VOLD: &str = "u:r:vold:s0";
pub(crate) const STORAGED: &str = "u:r:storaged:s0";
pub(crate) const HAL_GRAPHICS_ALLOCATOR_DEFAULT: &str = "u:r:hal_graphics_allocator_default:s0";
pub(crate) const HAL_HEALTH_DEFAULT: &str = "u:r:hal_health_default:s0";
pub(crate) const SURFACEFLINGER: &str = "u:r:surfaceflinger:s0";
