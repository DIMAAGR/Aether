//! Local installer protocol: one JSON line, then optional bounded PNG or
//! locally generated vector bytes. No file names from the APK are opened.
use super::apps::quoted;
use std::{
    io::{self, Write},
    path::Path,
};

pub(super) fn preview(path: &Path) -> io::Result<bool> {
    let preview = aether::activity::preview_install(path)?;
    let apk = preview.inventory;
    let m = &apk.manifest;
    let label = preview
        .label
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&m.package);
    let (scheme, signer) = match preview.signature {
        Some(s) => (s.scheme.to_string(), s.signers.join(", ")),
        None => ("v1".to_owned(), String::new()),
    };
    let mut output = io::stdout().lock();
    writeln!(
        output,
        r#"{{"package":{},"label":{},"digest":{},"size":{},"version":{},"code":{},"minimum":{},"target":{},"abi":{},"scheme":{},"signer":{},"permissions":[{}]}}"#,
        quoted(&m.package),
        quoted(label),
        quoted(&apk.sha256),
        apk.size,
        quoted(m.version_name.as_deref().unwrap_or("—")),
        quoted(&m.version_code.map(|v| v.to_string()).unwrap_or_default()),
        quoted(m.min_sdk.as_deref().unwrap_or("—")),
        quoted(m.target_sdk.as_deref().unwrap_or("—")),
        quoted(&apk.abis().join(", ")),
        quoted(&scheme),
        quoted(&signer),
        preview
            .permissions
            .iter()
            .map(|p| quoted(p))
            .collect::<Vec<_>>()
            .join(",")
    )?;
    if let Some(icon) = preview.icon {
        output.write_all(&icon)?;
    }
    Ok(true)
}
