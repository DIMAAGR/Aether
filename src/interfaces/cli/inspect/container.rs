//! `inspect` of an AET container: a verified, incompatible or undetermined
//! result, without executing the app.
use super::exit;
use aether::environment::{self, Report, Rule};
use std::path::Path;

pub(super) fn selected(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "aet") || path.is_dir()
}

pub(super) fn run(path: &Path) -> i32 {
    match environment::validate(path) {
        Ok(report) => {
            print!("{}", render(path, &report));
            exit::OK
        }
        Err(failure) => {
            let (result, code) = if failure.rule == Rule::Unreadable {
                ("indeterminado", exit::INDETERMINATE)
            } else {
                ("incompatível", exit::REJECTED)
            };
            eprintln!("resultado: {result}\nregra: {failure}");
            code
        }
    }
}

fn render(path: &Path, report: &Report) -> String {
    let (manifest, apk) = (&report.manifest, &report.inventory.manifest);
    let list = |values: &[&str]| match values {
        [] => "nenhuma".to_owned(),
        values => values.join(", ").escape_debug().to_string(),
    };
    let mut out = format!(
        "resultado: verificado\ncontainer: {}\nschema: {}.{}\npacote: {}\nversão: {} ({})\ngeração: {}\nABIs: {}\nAPK: {}\nsha256: {} (conferido)\n",
        path.display(),
        manifest.schema.0,
        manifest.schema.1,
        manifest.package,
        apk.version_code.unwrap_or_default(),
        apk.version_name
            .as_deref()
            .unwrap_or("ausente")
            .escape_debug(),
        manifest.generation(),
        list(&report.inventory.abis()),
        manifest.base,
        manifest.sha256,
    );
    if let Some(details) = &manifest.details {
        out.push_str(&format!("instância: {}\n", details.instance));
        for signer in &details.signers {
            out.push_str(&format!("signatário declarado: {signer}\n"));
        }
    }
    if !manifest.unknown.is_empty() {
        out.push_str(&format!(
            "campos de versão mais nova, não interpretados: {}\n",
            manifest.unknown.join(", ").escape_debug()
        ));
    }
    out.push_str("inspeção estática: assinatura não conferida, nenhum código executado\n");
    out
}
