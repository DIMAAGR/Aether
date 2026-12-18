//! `aether list apps`: the admitted apps and whether each is installed.
//! A view over the Core registry and install records, for people and for
//! interfaces (Studio, launchers) that must not parse the locks themselves.
use aether::activity::Installation;
use aether::android::admission::AdmittedApp;

fn state(installation: Installation) -> &'static str {
    match installation {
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

fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// One JSON object per line, in registry order.
fn json(apps: &[(AdmittedApp, Installation)]) -> String {
    apps.iter()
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
        .collect()
}

fn table(apps: &[(AdmittedApp, Installation)]) -> String {
    let width = |f: fn(AdmittedApp) -> &'static str, title: &str| {
        apps.iter()
            .map(|&(a, _)| f(a).len())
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
                Installation::Installed => "instalado",
                Installation::Incomplete => "instalação incompleta",
                Installation::Absent => "não instalado",
            }
        ));
    }
    out
}

pub(super) fn run(args: &[String]) -> i32 {
    let as_json = match args {
        [] => false,
        [flag] if flag == "--json" => true,
        _ => return super::usage_error("aether list apps [--json]"),
    };
    match aether::activity::list_apps() {
        Ok(apps) => {
            print!("{}", if as_json { json(&apps) } else { table(&apps) });
            super::exit::OK
        }
        Err(error) => {
            eprintln!("list apps: {error}");
            super::exit::REJECTED
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_lists_every_admitted_app_once_with_escaped_fields() {
        let apps: Vec<_> = AdmittedApp::all()
            .map(|a| (a, Installation::Absent))
            .collect();
        let text = json(&apps);
        assert_eq!(text.lines().count(), apps.len());
        for (line, &(app, _)) in text.lines().zip(&apps) {
            assert!(line.starts_with('{') && line.ends_with('}'));
            assert!(line.contains(&format!("\"package\":\"{}\"", app.package())));
            assert!(line.contains("\"state\":\"absent\""));
        }
        assert_eq!(quoted("a\"b\\c\n"), "\"a\\\"b\\\\c\\u000a\"");
    }

    #[test]
    fn table_names_the_state_of_each_app() {
        let app = AdmittedApp::all().next().unwrap();
        let text = table(&[
            (app, Installation::Installed),
            (app, Installation::Incomplete),
        ]);
        assert!(text.starts_with("NOME"));
        assert!(text.contains("instalado\n") && text.contains("instalação incompleta\n"));
    }
}
