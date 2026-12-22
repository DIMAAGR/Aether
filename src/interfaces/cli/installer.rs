//! Installation and removal confirmed on the terminal, and the local
//! installer protocol: one JSON line, then optional bounded PNG or
//! locally generated vector bytes. No file names from the APK are opened.
use super::apps::quoted;
use std::{
    io::{self, IsTerminal, Write},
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

/// Only a person at a terminal can answer. A script states its decision with
/// `--yes`, so an installation is never silent.
pub(super) fn confirm(question: &str) -> io::Result<bool> {
    if !io::stdin().is_terminal() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "sem terminal para confirmar. Use --yes para autorizar esta operação",
        ));
    }
    print!("{question} [s/N] ");
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(matches!(
        answer.trim().to_lowercase().as_str(),
        "s" | "sim" | "y" | "yes"
    ))
}

/// The answer is bound to the bytes that were shown.
pub(super) fn install(path: &Path) -> io::Result<bool> {
    let preview = aether::activity::preview_install(path)?;
    let (apk, m) = (&preview.inventory, &preview.inventory.manifest);
    let text = |s: &str| s.escape_debug().to_string();
    let abis = apk.abis().join(", ");
    println!(
        "aplicativo: {}",
        text(preview.label.as_deref().unwrap_or(&m.package))
    );
    println!("pacote: {}", text(&m.package));
    println!(
        "versão: {} ({})",
        text(m.version_name.as_deref().unwrap_or("ausente")),
        m.version_code.unwrap_or_default()
    );
    println!(
        "ABIs: {}",
        if abis.is_empty() {
            "nenhuma".into()
        } else {
            text(&abis)
        }
    );
    match &preview.signature {
        Some(s) => println!(
            "assinatura: {} · signatário {}",
            s.scheme,
            s.signers.join(", ")
        ),
        None => println!("assinatura: v1, sem signatário para execução"),
    }
    if preview.incompatibilities.is_empty() {
        println!(
            "compatibilidade: {}",
            if preview.registered {
                "verificada"
            } else {
                "indeterminada"
            }
        );
    } else {
        println!("compatibilidade: incompatível");
        for reason in &preview.incompatibilities {
            println!("  {}", text(reason));
        }
    }
    if !confirm("Instalar?")? {
        println!("nada foi instalado");
        return Ok(true);
    }
    aether::activity::install_confirmed(path, &apk.sha256)
}

pub(super) fn uninstall(package: &str, authorized: bool) -> i32 {
    let run = || -> io::Result<()> {
        if !authorized
            && !confirm(&format!(
                "Remover {} e apagar os dados dele?",
                package.escape_debug()
            ))?
        {
            println!("nada foi removido");
            return Ok(());
        }
        aether::activity::uninstall(package).map(|_| ())
    };
    match run() {
        Ok(()) => super::exit::OK,
        Err(error) => {
            eprintln!("uninstall: {error}");
            super::exit::REJECTED
        }
    }
}
