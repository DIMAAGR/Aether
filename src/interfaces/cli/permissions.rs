//! `aether list permissions` and `aether permission`: the runtime permissions
//! of each installed app and the user's answers. Aether Settings is a view over
//! these two commands and holds no copy of the record.
use super::apps::quoted;
use aether::activity::{AppPermissions, Decision};
use std::io;

const DECIDE: &str = "aether permission <allow|deny|reset> <pacote> <permissão...>";

fn optional(text: Option<&str>) -> String {
    text.map_or_else(|| "null".into(), quoted)
}

/// One object per app. `permissions` is absent when `error` is present, and an
/// app whose container is unreadable has only `package` and `error`.
fn json(name: &str, app: &io::Result<AppPermissions>) -> String {
    let mut out = format!("{{\"package\":{}", quoted(name));
    let failed = |error: &io::Error| format!(",\"error\":{}}}", quoted(&error.to_string()));
    let app = match app {
        Ok(app) => app,
        Err(error) => return out + &failed(error),
    };
    out.push_str(&format!(
        ",\"label\":{},\"version\":{},\"target_sdk\":{},\"apk_size\":{}",
        optional(app.label.as_deref()),
        optional(app.version.as_deref()),
        optional(app.target_sdk.as_deref()),
        app.apk_size,
    ));
    if let Some(icon) = &app.icon {
        let hex: String = icon.iter().map(|byte| format!("{byte:02x}")).collect();
        out.push_str(&format!(",\"icon\":\"{hex}\""));
    }
    match &app.requests {
        Err(error) => out + &failed(error),
        Ok(requests) => {
            let rows: Vec<_> = requests
                .iter()
                .map(|(name, decision)| {
                    format!(
                        "{{\"name\":{},\"decision\":{}}}",
                        quoted(name),
                        optional(decision.map(Decision::answer))
                    )
                })
                .collect();
            out + &format!(",\"permissions\":[{}]}}", rows.join(","))
        }
    }
}

fn text(name: &str, app: &io::Result<AppPermissions>) -> String {
    match app.as_ref().map(|app| app.requests.as_ref()) {
        Err(error) | Ok(Err(error)) => format!("{name}  indisponível ({error})\n"),
        Ok(Ok(requests)) if requests.is_empty() => {
            format!("{name}  nenhuma permissão de runtime\n")
        }
        Ok(Ok(requests)) => requests.iter().fold(format!("{name}\n"), |out, row| {
            let decision = match row.1 {
                None => "sem escolha",
                Some(Decision::Allow) => "permitir",
                Some(Decision::Deny) => "negar",
                Some(Decision::DenyOnce) => "negar 1×",
            };
            out + &format!("  {decision:11}  {}\n", row.0)
        }),
    }
}

pub(super) fn list(args: &[String]) -> i32 {
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let (as_json, icons) = match args[..] {
        [] => (false, false),
        ["--json"] => (true, false),
        ["--json", "--icons"] => (true, true),
        _ => return super::usage_error("aether list permissions [--json [--icons]]"),
    };
    match aether::activity::list_permissions(icons) {
        Ok(apps) => {
            for (name, app) in &apps {
                if as_json {
                    println!("{}", json(name, app));
                } else {
                    print!("{}", text(name, app));
                }
            }
            super::exit::OK
        }
        Err(error) => {
            eprintln!("list permissions: {error}");
            super::exit::REJECTED
        }
    }
}

pub(super) fn decide(args: &[String]) -> i32 {
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let [action, package, permissions @ ..] = &args[..] else {
        return super::usage_error(DECIDE);
    };
    let decision = match *action {
        "allow" => Some(Decision::Allow),
        "deny" => Some(Decision::Deny),
        "reset" => None,
        _ => return super::usage_error(DECIDE),
    };
    if permissions.is_empty() {
        return super::usage_error(DECIDE);
    }
    match aether::activity::decide_permissions(package, permissions, decision) {
        Ok(()) => {
            println!(
                "{package} · escolha gravada. Um app aberto recebe o que foi permitido quando pedir de novo, e perde o que foi negado ao reabrir"
            );
            super::exit::OK
        }
        Err(error) => {
            eprintln!("permission: {error}");
            super::exit::REJECTED
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(requests: io::Result<Vec<(String, Option<Decision>)>>) -> io::Result<AppPermissions> {
        Ok(AppPermissions {
            label: Some("A \"b\"".into()),
            icon: Some(vec![0x89, 0x0a]),
            version: None,
            target_sdk: Some("34".into()),
            apk_size: 7,
            requests,
        })
    }

    #[test]
    fn json_separates_undecided_denied_and_unavailable() {
        let rows = vec![
            ("a.X".to_owned(), None),
            ("a.Y".to_owned(), Some(Decision::Deny)),
        ];
        assert_eq!(
            json("org.example", &app(Ok(rows))),
            r#"{"package":"org.example","label":"A \"b\"","version":null,"target_sdk":"34","apk_size":7,"icon":"890a","permissions":[{"name":"a.X","decision":null},{"name":"a.Y","decision":"deny"}]}"#
        );
        // A failed query must not look like an app that asks for nothing.
        let failed = json("org.example", &app(Err(io::Error::other("sdk 22"))));
        assert!(failed.ends_with(r#","error":"sdk 22"}"#) && !failed.contains("permissions"));
        assert_eq!(
            json("org.example", &Err(io::Error::other("x"))),
            r#"{"package":"org.example","error":"x"}"#
        );
    }

    #[test]
    fn text_names_every_state() {
        let rows = vec![
            ("a.X".to_owned(), None),
            ("a.Y".to_owned(), Some(Decision::Allow)),
            ("a.Z".to_owned(), Some(Decision::Deny)),
        ];
        let shown = text("org.example", &app(Ok(rows)));
        for expected in ["sem escolha  a.X", "permitir     a.Y", "negar        a.Z"] {
            assert!(shown.contains(expected), "{shown}");
        }
        assert!(text("o.e", &app(Ok(vec![]))).contains("nenhuma"));
        assert!(text("o.e", &app(Err(io::Error::other("x")))).contains("indisponível (x)"));
    }
}
