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
    let existing_fields = match &preview.existing {
        Some(ex) => {
            let ver = ex.version_name.as_deref().unwrap_or("—");
            let code = ex.version_code.to_string();
            let inst = match &ex.installer {
                Some(i) => quoted(i),
                None => "null".to_owned(),
            };
            format!(
                r#","existing_version":{},"existing_code":{},"same_signer":{},"downgrade":{},"existing_installer":{}"#,
                quoted(ver),
                quoted(&code),
                ex.same_signer,
                ex.downgrade,
                inst,
            )
        }
        None => String::new(),
    };
    let mut output = io::stdout().lock();
    writeln!(
        output,
        r#"{{"package":{},"label":{},"digest":{},"size":{},"version":{},"code":{},"minimum":{},"target":{},"abi":{},"scheme":{},"signer":{},"permissions":[{}]{}}}"#,
        quoted(&m.package),
        quoted(label),
        quoted(&preview.digest),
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
            .join(","),
        existing_fields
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
    // Install, loss and environment reset must never read an answer if
    // the terminal did not receive the full question.
    let mut out = io::stdout();
    write!(out, "{question} [s/N] ")?;
    out.flush()?;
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
    if !preview.splits.is_empty() {
        println!("partes: base, {}", text(&preview.splits.join(", ")));
    }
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
    let (prompt, allow_update) = match &preview.existing {
        Some(ex) => {
            println!(
                "instalado: {} ({})",
                text(ex.version_name.as_deref().unwrap_or("ausente")),
                ex.version_code
            );
            if !ex.same_signer {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "assinatura incompatível com o aplicativo já instalado; nada foi alterado",
                ));
            }
            if ex.downgrade {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "versão anterior à instalada; downgrade recusado",
                ));
            }
            ("Atualizar preservando dados?", true)
        }
        None => ("Instalar?", false),
    };
    if !confirm(prompt)? {
        println!("nada foi instalado");
        return Ok(true);
    }
    aether::activity::install_with_options(
        path,
        aether::activity::InstallOptions {
            confirmed: Some(preview.digest),
            allow_update,
            install_source: None,
        },
    )
}

/// The two operations that lose data. Both show what goes before asking.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Loss {
    Uninstall,
    Reset,
}

impl Loss {
    fn name(self) -> &'static str {
        match self {
            Self::Uninstall => "uninstall",
            Self::Reset => "reset",
        }
    }
}

pub(super) fn lose(loss: Loss, args: &[String]) -> i32 {
    let name = loss.name();
    let (package, flag) = match args {
        [package] if !package.starts_with('-') => (package, None),
        [flag, package] if matches!(flag.as_str(), "--yes" | "--preview") => {
            (package, Some(flag.as_str()))
        }
        _ => {
            return super::usage_error(&format!("aether {name} [--yes | --preview] <pacote>"));
        }
    };
    let run = || -> io::Result<()> {
        if flag == Some("--preview") {
            let app = aether::activity::installed_app(package)?;
            println!(
                r#"{{"schema":"1.0","operation":{},"package":{},"open":{},"loses":{{"app":{},"data":{}}}}}"#,
                quoted(name),
                quoted(package),
                app.open,
                match loss {
                    Loss::Uninstall => super::apps::usage(app.app),
                    Loss::Reset => "null".into(),
                },
                super::apps::usage(app.data)
            );
            return Ok(());
        }
        if flag.is_none() {
            let app = aether::activity::installed_app(package)?;
            let data = format!(
                "{} arquivos, {}",
                app.data.files,
                super::apps::size(app.data.bytes)
            );
            let question = match loss {
                Loss::Uninstall => format!("Remover {package} e apagar os dados dele ({data})?"),
                Loss::Reset => {
                    format!("Apagar os dados de {package} ({data})? O app continua instalado.")
                }
            };
            if !confirm(&question)? {
                println!("nada foi removido");
                return Ok(());
            }
        }
        match loss {
            Loss::Uninstall => aether::activity::uninstall(package).map(drop),
            Loss::Reset => {
                aether::activity::reset_app(package)?;
                println!("{package} redefinido");
                Ok(())
            }
        }
    };
    match run() {
        Ok(()) => super::exit::OK,
        Err(error) => {
            eprintln!("{name}: {error}");
            super::exit::REJECTED
        }
    }
}
