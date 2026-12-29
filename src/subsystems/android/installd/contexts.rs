//! Resolve policy input separately from Binder registration. Only initial
//! preparation may create the empty user layout.
use super::*;

#[cfg(feature = "keystore")]
pub(crate) fn session_contexts() -> std::path::PathBuf {
    let file = if cfg!(feature = "bundled-runtime") {
        "config/plat_seapp_contexts"
    } else {
        "tests/fixtures/installd/plat_seapp_contexts"
    };
    crate::platforms::runtime::root().join(file)
}

pub(crate) fn verify_contexts(bytes: &[u8]) -> io::Result<()> {
    if crate::shared::algorithms::digest::sha256_hex(bytes)
        != "1c11a3948878598e79a798fb2dec66e610fccb8e3d53082c40535ca2a97fefbf"
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

/// Bootstrap only a private, empty lease. Directory::root owns admission
/// for both bootstrap paths, so this caller needs no extra descriptor.
#[cfg(feature = "keystore")]
pub(crate) fn prepare_empty(storage: File) -> io::Result<()> {
    let data = layout::prepare(storage)?;
    if !layout::prepared_ce(&data)? {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}
