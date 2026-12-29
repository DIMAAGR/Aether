//! `aether list apps`: the admitted apps and whether each is installed.
//! A view over the Core registry and install records, for people and for
//! interfaces (Studio, launchers) that must not parse the locks themselves.
use aether::activity::{Installation, InstalledApp, PendingApp, Usage};
use aether::android::admission::AdmittedApp;
pub(super) use aether::quoted_json as quoted;

fn state(installation: Installation) -> &'static str {
    match installation {
        Installation::Container => "container-only",
        Installation::Installed => "installed",
        Installation::Incomplete => "incomplete",
        Installation::Absent => "absent",
    }
}

fn origin(app: AdmittedApp) -> &'static str {
    if app.fixture().is_some() {
        "fixture"
    } else {
        "third-party"
    }
}

/// One JSON object per line, in registry order.
fn json(apps: &[(AdmittedApp, Installation)], pending: &[PendingApp]) -> String {
    let mut out: String = apps.iter()
        .map(|&(app, installation)| {
            format!(
                "{{\"name\":{},\"package\":{},\"version\":{},\"target_sdk\":{},\"origin\":{},\"state\":{},\"sha256\":{},\"launcher\":{}}}\n",
                quoted(app.stem()),
                quoted(app.package()),
                app.version(),
                app.target_sdk(),
                quoted(origin(app)),
                quoted(state(installation)),
                quoted(app.digest()),
                quoted(app.launcher()),
            )
        })
        .collect();
    for app in pending {
        let package = quoted(&app.package);
        out.push_str(&format!(
            "{{\"name\":{package},\"package\":{package},\"version\":{},\"target_sdk\":{},\"origin\":\"third-party\",\"state\":\"installed-pending-admission\",\"sha256\":{},\"launcher\":{}}}\n",
            app.version, app.target_sdk, quoted(&app.digest), quoted(&app.launcher),
        ));
    }
    out
}

fn table(apps: &[(AdmittedApp, Installation)], pending: &[PendingApp]) -> String {
    let width = |f: fn(AdmittedApp) -> &'static str, title: &str| {
        apps.iter()
            .map(|&(a, _)| f(a).len())
            .chain(pending.iter().map(|app| app.package.len()))
            .chain([title.len()])
            .max()
            .unwrap_or(0)
    };
    let (name, package) = (
        width(AdmittedApp::stem, "NOME"),
        width(AdmittedApp::package, "PACOTE"),
    );
    let mut out = format!(
        "{:name$}  {:package$}  {:>6}  {:11}  ESTADO\n",
        "NOME", "PACOTE", "VERSÃO", "ORIGEM"
    );
    for &(app, installation) in apps {
        out.push_str(&format!(
            "{:name$}  {:package$}  {:>6}  {:11}  {}\n",
            app.stem(),
            app.package(),
            app.version(),
            origin(app),
            match installation {
                Installation::Container => "instalado em .aet",
                Installation::Installed => "instalado",
                Installation::Incomplete => "instalação incompleta",
                Installation::Absent => "não instalado",
            }
        ));
    }
    for app in pending {
        out.push_str(&format!(
            "{:name$}  {:package$}  {:>6}  {:11}  instalado, admissão pendente\n",
            app.package, app.package, app.version, "third-party",
        ));
    }
    out
}

/// The installed folder is what `run` resolves. An older laboratory record
/// of the same package must not hide it. Both searches in this listing
/// rely on Core's container_states sorting by package, including moved apps.
fn supersede(pending: &mut Vec<PendingApp>, containers: &[(String, Installation)]) {
    pending.retain(|app| {
        containers
            .binary_search_by(|(name, _)| name.cmp(&app.package))
            .is_err()
    });
}

pub(super) fn run(args: &[String]) -> i32 {
    let as_json = match args {
        [] => false,
        [flag] if flag == "--json" => true,
        _ => return super::usage_error("aether list apps [--json]"),
    };
    match aether::activity::list_apps().and_then(|apps| {
        Ok((
            apps,
            aether::activity::list_pending_apps()?,
            aether::activity::container_states()?,
        ))
    }) {
        Ok((mut apps, mut pending, containers)) => {
            supersede(&mut pending, &containers);
            // No remaining pending name can match. Mark *all* receipts for
            // admitted names, but only the first may supply an absent state.
            let mut represented = Vec::new();
            if !apps.is_empty() && !containers.is_empty() {
                represented.resize(containers.len(), false);
                for (app, state) in &mut apps {
                    let package = app.package();
                    let first = containers.partition_point(|(name, _)| name.as_str() < package);
                    for (index, (name, receipt)) in containers.iter().enumerate().skip(first) {
                        if name != package {
                            break;
                        }
                        if index == first && *state == Installation::Absent {
                            *state = *receipt;
                        }
                        if represented[index] {
                            break;
                        }
                        represented[index] = true;
                    }
                }
            }
            print!(
                "{}",
                if as_json {
                    json(&apps, &pending)
                } else {
                    table(&apps, &pending)
                }
            );
            for (i, (name, receipt)) in containers.into_iter().enumerate() {
                if represented.get(i) == Some(&true) {
                    continue;
                }
                if as_json {
                    let name = quoted(&name);
                    println!(
                        "{{\"name\":{name},\"package\":{name},\"state\":{}}}",
                        quoted(state(receipt))
                    );
                } else if receipt == Installation::Incomplete {
                    println!("{name}  instalação incompleta");
                } else {
                    println!("{name}  instalado em .aet");
                }
            }
            super::exit::OK
        }
        Err(error) => {
            eprintln!("list apps: {error}");
            super::exit::REJECTED
        }
    }
}

pub(super) fn size(bytes: u64) -> String {
    match bytes {
        0..1_000 => format!("{bytes} B"),
        1_000..1_000_000 => format!("{:.1} kB", bytes as f64 / 1e3),
        1_000_000..1_000_000_000 => format!("{:.1} MB", bytes as f64 / 1e6),
        _ => format!("{:.1} GB", bytes as f64 / 1e9),
    }
}

pub(super) fn usage(usage: Usage) -> String {
    format!(r#"{{"files":{},"bytes":{}}}"#, usage.files, usage.bytes)
}

/// The contract for interfaces. A field is only ever added in version 1.
fn installation(app: &InstalledApp) -> String {
    let text = |s: Option<&str>| s.map_or("null".into(), quoted);
    let number = |n: Option<String>| n.unwrap_or_else(|| "null".into());
    let details = app.details.as_ref();
    let signers: Vec<_> = details
        .map(|d| d.signers.iter().map(|s| quoted(s)).collect())
        .unwrap_or_default();
    format!(
        r#"{{"schema":"1.0","package":{},"state":{},"open":{},"serving":{},"version_code":{},"version_name":{},"sha256":{},"signers":[{}],"path":{},"app":{},"data":{},"installed_at":{},"opened_at":{},"window":{},"launcher":{}}}"#,
        quoted(&app.package),
        quoted(match app.state {
            Installation::Installed => "ready",
            Installation::Container => "unprepared",
            Installation::Incomplete | Installation::Absent => "incomplete",
        }),
        app.open,
        app.serving,
        number(details.map(|d| d.version_code.to_string())),
        text(details.and_then(|d| d.version_name.as_deref())),
        text(app.sha256.as_deref()),
        signers.join(","),
        quoted(&app.path.to_string_lossy()),
        usage(app.app),
        usage(app.data),
        number(details.map(|d| d.installed_at.to_string())),
        number(app.opened_at.map(|t| t.to_string())),
        number(app.window.map(|[w, h]| format!("[{w},{h}]"))),
        text(app.launcher.as_deref().and_then(|p| p.to_str())),
    )
}

pub(super) fn installed(args: &[String]) -> i32 {
    let as_json = match args {
        [] => false,
        [flag] if flag == "--json" => true,
        _ => return super::usage_error("aether list installed [--json]"),
    };
    let apps = match aether::activity::installed_apps() {
        Ok(apps) => apps,
        Err(error) => {
            eprintln!("list installed: {error}");
            return super::exit::REJECTED;
        }
    };
    for app in &apps {
        if as_json {
            println!("{}", installation(app));
            continue;
        }
        println!(
            "{}  {}  app {}  dados {}{}",
            app.package,
            app.details
                .as_ref()
                .and_then(|d| d.version_name.as_deref())
                .unwrap_or("—")
                .escape_debug(),
            size(app.app.bytes),
            size(app.data.bytes),
            match (app.state, app.open, app.serving) {
                (Installation::Incomplete, ..) => "  instalação incompleta",
                (_, true, _) => "  aberto",
                (_, _, true) => "  em uso por outro app",
                _ => "",
            }
        );
    }
    super::exit::OK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_lists_every_admitted_app_once_with_escaped_fields() {
        let apps: Vec<_> = AdmittedApp::all()
            .map(|a| (a, Installation::Absent))
            .collect();
        let text = json(&apps, &[]);
        assert_eq!(text.lines().count(), apps.len());
        for (line, &(app, _)) in text.lines().zip(&apps) {
            assert!(line.starts_with('{') && line.ends_with('}'));
            assert!(line.contains(&format!("\"package\":\"{}\"", app.package())));
            assert!(line.contains("\"state\":\"absent\""));
        }
        assert_eq!(quoted("a\"b\\c\n"), "\"a\\\"b\\\\c\\u000a\"");
    }

    #[test]
    fn pending_installations_have_a_distinct_state_without_a_registered_alias() {
        let app = PendingApp {
            package: "org.example.external".into(),
            version: 1,
            target_sdk: 35,
            digest: "a".repeat(64),
            launcher: "org.example.external.Main".into(),
        };
        let apps = [app];
        let text = json(&[], &apps);
        assert!(text.contains("\"name\":\"org.example.external\""));
        assert!(text.contains("\"state\":\"installed-pending-admission\""));
        assert!(table(&[], &apps).contains("instalado, admissão pendente"));
        let mut pending = Vec::from(apps);
        supersede(
            &mut pending,
            &[("org.example.other".into(), Installation::Container)],
        );
        assert_eq!(pending.len(), 1);
        for state in [Installation::Container, Installation::Incomplete] {
            let mut pending = pending.clone();
            supersede(&mut pending, &[("org.example.external".into(), state)]);
            assert!(pending.is_empty());
        }
    }

    #[test]
    fn table_names_the_state_of_each_app() {
        let app = AdmittedApp::all().next().unwrap();
        let text = table(
            &[
                (app, Installation::Installed),
                (app, Installation::Incomplete),
            ],
            &[],
        );
        assert!(text.starts_with("NOME"));
        assert!(text.contains("instalado\n") && text.contains("instalação incompleta\n"));
    }
}
