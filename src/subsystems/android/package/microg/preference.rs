use super::*;

pub fn settings_path(home: &Path) -> PathBuf {
    home.join(crate::core::constants::paths::APPLICATION_SUPPORT)
        .join("microg-signature-compatibility")
}

/// Fail-closed loader: missing, malformed or unexpected content always reads `false`.
pub fn load_enabled(home: &Path) -> bool {
    let Ok(text) = fs::read_to_string(settings_path(home)) else {
        return false;
    };
    text.trim() == "adr=104\nenabled=true"
}

/// Saves the explicit user choice using atomic write-then-rename.
pub fn save_enabled(home: &Path, enabled: bool) -> io::Result<()> {
    let path = settings_path(home);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    let body = format!("adr=104\nenabled={enabled}\n");
    fs::write(&tmp, body.as_bytes())?;
    fs::rename(&tmp, &path)
}
