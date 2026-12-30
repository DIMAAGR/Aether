//! Identidades das fixtures visuais admitidas no perfil da sessão.

pub(crate) const APP_UID: u32 = 10_009;
pub(crate) const HOME_UID: u32 = 10_010;

pub(crate) const ACTIVITY: &str = "dev.aether.activityprobe";
pub(crate) const HOME: &str = "dev.aether.home";
pub(crate) const HELLO: &str = "dev.aether.probes.hello";
pub(crate) const COUNTER: &str = "dev.aether.probes.counter";
pub(crate) const INPUT: &str = "dev.aether.probes.input";
pub(crate) const LAYOUT: &str = "dev.aether.probes.layout";
pub(crate) const ISOLATION: &str = "dev.aether.probes.isolation";
pub(crate) const MEDIA: &str = "dev.aether.probes.media";

/// O protocolo Binder inclui o NUL final.
pub(crate) const APP_CONTEXT: &[u8] = b"u:r:untrusted_app:s0:c9,c256,c512,c768\0";
pub(crate) const HOME_CONTEXT: &[u8] = b"u:r:untrusted_app:s0:c10,c256,c512,c768\0";
