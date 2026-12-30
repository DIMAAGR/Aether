//! Domínios usados pelas identidades Binder. O protocolo inclui o NUL final.

const fn domain(context: &[u8]) -> &str {
    let Some((&0, text)) = context.split_last() else {
        panic!("Binder context requires a trailing NUL")
    };
    match std::str::from_utf8(text) {
        Ok(domain) => domain,
        Err(_) => panic!("Binder context must be UTF-8"),
    }
}

pub(crate) const SHELL_CONTEXT: &[u8] = c"u:r:shell:s0".to_bytes_with_nul();
pub(crate) const SHELL: &str = domain(SHELL_CONTEXT);
pub(crate) const SYSTEM_APP_CONTEXT: &[u8] = c"u:r:system_app:s0".to_bytes_with_nul();
pub(crate) const SYSTEM_APP: &str = domain(SYSTEM_APP_CONTEXT);
pub(crate) const HOME_PROBE: &str = "u:r:untrusted_app:s0:c10,c256,c512,c768";
pub(crate) const SERVICEMANAGER: &str = "u:r:servicemanager:s0";
pub(crate) const SYSTEM_SERVER_CONTEXT: &[u8] = c"u:r:system_server:s0".to_bytes_with_nul();
pub(crate) const SYSTEM_SERVER: &str = domain(SYSTEM_SERVER_CONTEXT);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binder_contexts_match_their_text_with_one_terminal_nul() {
        for (text, wire) in [
            (SHELL, SHELL_CONTEXT),
            (SYSTEM_APP, SYSTEM_APP_CONTEXT),
            (SYSTEM_SERVER, SYSTEM_SERVER_CONTEXT),
        ] {
            assert_eq!(wire.strip_suffix(&[0]), Some(text.as_bytes()));
            assert!(!text.contains('\0'));
        }
    }
}
