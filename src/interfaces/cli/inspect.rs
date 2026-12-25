//! Comando `inspect`: inventário estático de um APK.

use std::path::Path;

use aether::android::package::{Inventory, LIBRARY_ALIGNMENT};

use super::exit;

mod container;
pub(super) mod signature;

pub(super) fn run(path: &Path) -> i32 {
    if container::selected(path) {
        return container::run(path);
    }
    match aether::doctor::inspect_file(path) {
        Ok(inventory) => {
            print!("{}", render(path, &inventory));
            exit::OK
        }
        Err(e) => {
            eprintln!("erro: {e}");
            exit::REJECTED
        }
    }
}

fn render(path: &Path, inv: &Inventory) -> String {
    let m = &inv.manifest;
    let mut out = String::new();
    let mut line = |text: String| {
        out.push_str(&text);
        out.push('\n');
    };
    let or_absent = |value: Option<String>| value.unwrap_or_else(|| "(ausente)".into());

    line(format!("APK: {} ({} bytes)", path.display(), inv.size));
    line(format!("sha256: {}", inv.sha256));
    line(format!(
        "ZIP: {} entradas validadas (caminhos, duplicatas, sobreposição e limites)",
        inv.entries
    ));
    line(format!("pacote: {}", m.package));
    line(format!(
        "versão: {} ({})",
        or_absent(m.version_code.map(|v| v.to_string())),
        or_absent(m.version_name.clone())
    ));
    line(format!(
        "SDK: mínimo {}, alvo {}",
        or_absent(m.min_sdk.clone()),
        or_absent(m.target_sdk.clone())
    ));
    line(format!(
        "Activity inicial: {}",
        m.launcher_activity
            .as_deref()
            .unwrap_or("(nenhuma com MAIN e LAUNCHER)")
    ));
    line(format!("Activities declaradas: {}", m.activities));
    for activity in &m.activity_declarations {
        let element = if activity.is_alias {
            "activity-alias"
        } else {
            "activity"
        };
        let target = activity
            .target_activity
            .as_deref()
            .map(|t| format!(" -> {}", t.escape_debug()))
            .unwrap_or_default();
        let disabled = if activity.enabled {
            ""
        } else {
            " (desabilitada)"
        };
        line(format!(
            "  {}: {}{target}{disabled}",
            element,
            activity.name.escape_debug()
        ));
    }
    line(format!(
        "componentes: {} service, {} provider, {} receiver",
        m.services, m.providers, m.receivers
    ));
    for permission in &m.permissions {
        line(format!("  uses-permission: {}", permission.escape_debug()));
    }
    if let Some(shared) = &m.shared_user_id {
        line(format!("sharedUserId: {}", shared.escape_debug()));
    }
    for process in &m.processes {
        line(format!("android:process: {}", process.escape_debug()));
    }

    if inv.dex.is_empty() {
        line("DEX: nenhum".into());
    }
    for dex in &inv.dex {
        line(format!(
            "DEX: {} ({} bytes, versão {}, {} classe(s), Adler-32 conferido)",
            dex.name, dex.header.file_size, dex.header.version, dex.header.class_defs
        ));
    }

    let abis = inv.abis();
    line(format!(
        "ABIs nativas: {}",
        if abis.is_empty() {
            "nenhuma".into()
        } else {
            abis.join(", ")
        }
    ));
    for lib in &inv.native {
        let storage = if lib.page_aligned() {
            format!(
                "sem compressão, dados em {:#x} (alinhados a {} KiB)",
                lib.data_offset,
                LIBRARY_ALIGNMENT / 1024
            )
        } else if lib.stored {
            format!(
                "sem compressão, dados em {:#x} (não alinhados a 16 KiB)",
                lib.data_offset
            )
        } else {
            "comprimida".into()
        };
        let abi_note = if lib.known_abi {
            ""
        } else {
            ", ABI desconhecida"
        };
        line(format!(
            "  {}: {} bytes, {storage}{abi_note}",
            lib.path, lib.size
        ));
        line(format!("    sha256: {}", lib.sha256));
    }
    line("inspeção estática: nenhum código do APK foi executado".into());
    out
}
