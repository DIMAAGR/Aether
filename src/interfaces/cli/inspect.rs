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
    use std::fmt::Write as _;

    let m = &inv.manifest;
    let mut out = String::new();
    // A CLI publica o inventário inteiro. Formatar no próprio String evita
    // uma cópia por item, e seu fmt::Write não retorna erro de escrita.
    macro_rules! line {
        ($($arg:tt)*) => {
            writeln!(out, $($arg)*).unwrap()
        };
    }

    line!("APK: {} ({} bytes)", path.display(), inv.size);
    line!("sha256: {}", inv.sha256);
    line!(
        "ZIP: {} entradas validadas (caminhos, duplicatas, sobreposição e limites)",
        inv.entries
    );
    line!("pacote: {}", m.package);
    const ABSENT: &str = "(ausente)";
    match m.version_code {
        Some(code) => write!(out, "versão: {code}").unwrap(),
        None => write!(out, "versão: {ABSENT}").unwrap(),
    }
    line!(" ({})", m.version_name.as_deref().unwrap_or(ABSENT));
    line!(
        "SDK: mínimo {}, alvo {}",
        m.min_sdk.as_deref().unwrap_or(ABSENT),
        m.target_sdk.as_deref().unwrap_or(ABSENT)
    );
    line!(
        "Activity inicial: {}",
        m.launcher_activity
            .as_deref()
            .unwrap_or("(nenhuma com MAIN e LAUNCHER)")
    );
    line!("Activities declaradas: {}", m.activities);
    for activity in &m.activity_declarations {
        let element = if activity.is_alias {
            "activity-alias"
        } else {
            "activity"
        };
        write!(out, "  {element}: {}", activity.name.escape_debug()).unwrap();
        if let Some(target) = &activity.target_activity {
            write!(out, " -> {}", target.escape_debug()).unwrap();
        }
        if !activity.enabled {
            out.push_str(" (desabilitada)");
        }
        out.push('\n');
    }
    line!(
        "componentes: {} service, {} provider, {} receiver",
        m.services, m.providers, m.receivers
    );
    for permission in &m.permissions {
        line!("  uses-permission: {}", permission.escape_debug());
    }
    if let Some(shared) = &m.shared_user_id {
        line!("sharedUserId: {}", shared.escape_debug());
    }
    for process in &m.processes {
        line!("android:process: {}", process.escape_debug());
    }

    if inv.dex.is_empty() {
        out.push_str("DEX: nenhum\n");
    }
    for dex in &inv.dex {
        line!(
            "DEX: {} ({} bytes, versão {}, {} classe(s), Adler-32 conferido)",
            dex.name, dex.header.file_size, dex.header.version, dex.header.class_defs
        );
    }

    let abis = inv.abis();
    out.push_str("ABIs nativas: ");
    if let Some((first, rest)) = abis.split_first() {
        out.push_str(first);
        for abi in rest {
            out.push_str(", ");
            out.push_str(abi);
        }
    } else {
        out.push_str("nenhuma");
    }
    out.push('\n');
    for lib in &inv.native {
        write!(out, "  {}: {} bytes, ", lib.path, lib.size).unwrap();
        if lib.page_aligned() {
            write!(
                out,
                "sem compressão, dados em {:#x} (alinhados a {} KiB)",
                lib.data_offset,
                LIBRARY_ALIGNMENT / 1024
            )
            .unwrap();
        } else if lib.stored {
            write!(
                out,
                "sem compressão, dados em {:#x} (não alinhados a 16 KiB)",
                lib.data_offset
            )
            .unwrap();
        } else {
            out.push_str("comprimida");
        }
        if !lib.known_abi {
            out.push_str(", ABI desconhecida");
        }
        out.push('\n');
        line!("    sha256: {}", lib.sha256);
    }
    out.push_str("inspeção estática: nenhum código do APK foi executado\n");
    out
}
