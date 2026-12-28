//! `aether list permissions` and `aether permission`: the runtime permissions
//! of each installed app and the user's answers. Aether Settings is a view over
//! these two commands and holds no copy of the record.
use super::apps::quoted;
use aether::activity::{AppPermissions, Decision};
use std::io;

const DECIDE: &str = "aether permission <allow|deny|reset> <pacote> <permissão...>";

const NOTICES: &str = "android.permission.POST_NOTIFICATIONS";

fn optional(text: Option<&str>) -> String {
    text.map_or_else(|| "null".into(), quoted)
}

/// One object per app. `permissions` is absent when `error` is present, and an
/// app whose container is unreadable has only `package` and `error`.
fn json(name: &str, app: &io::Result<AppPermissions>) -> String {
    use std::fmt::Write as _;
    let mut out = format!("{{\"package\":{}", quoted(name));
    let failed = |error: &io::Error| format!(",\"error\":{}}}", quoted(&error.to_string()));
    let app = match app {
        Ok(app) => app,
        Err(error) => return out + &failed(error),
    };
    write!(
        out,
        ",\"label\":{},\"version\":{},\"target_sdk\":{},\"apk_size\":{}",
        optional(app.label.as_deref()),
        optional(app.version.as_deref()),
        optional(app.target_sdk.as_deref()),
        app.apk_size,
    )
    .unwrap();
    if app.notices_blocked {
        out.push_str(",\"notices_blocked\":true");
    }
    if let Some(icon) = &app.icon {
        // Settings reads one JSON line per app. Append both hex digits
        // directly to that line, even for a multi-megabyte PNG. Reserve
        // room for the rows too, so the first one need not double a large
        // buffer. The estimate covers punctuation, the longest decision
        // and ordinary names. Escaped names may still grow the String.
        out.push_str(",\"icon\":\"");
        let mut line = out.into_bytes();
        let tail = app.requests.as_ref().map_or(0, |rows| {
            rows.iter().map(|(name, _)| name.len() + 40).sum::<usize>()
        });
        line.reserve(2 * icon.len() + 20 + tail);
        aether::append_hex(&mut line, icon);
        line.push(b'"');
        out = String::from_utf8(line).expect("hex digits preserve UTF-8");
    }
    let requests = match &app.requests {
        Ok(requests) => requests,
        Err(error) => return out + &failed(error),
    };
    out.push_str(",\"permissions\":[");
    for (index, (permission, decision)) in requests.iter().enumerate() {
        if index != 0 {
            out.push(',');
        }
        write!(
            out,
            "{{\"name\":{},\"decision\":{}}}",
            quoted(permission),
            optional(decision.map(Decision::answer))
        )
        .unwrap();
    }
    out.push_str("]}");
    out
}

fn text(name: &str, app: &io::Result<AppPermissions>) -> String {
    let blocked = app.as_ref().is_ok_and(|app| app.notices_blocked);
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
            let mac = if row.0 == NOTICES && blocked {
                "  (bloqueado nos Ajustes do macOS)"
            } else {
                ""
            };
            out + &format!("  {decision:11}  {}{mac}\n", row.0)
        }),
    }
}

pub(super) fn list(args: &[String]) -> i32 {
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let (as_json, icons, package_filter) = match args[..] {
        [] => (false, false, None),
        ["--json"] => (true, false, None),
        ["--json", "--icons"] => (true, true, None),
        ["--package", pkg] => (false, false, Some(pkg)),
        ["--package", pkg, "--json"] => (true, false, Some(pkg)),
        ["--package", pkg, "--json", "--icons"] => (true, true, Some(pkg)),
        _ => return super::usage_error("aether list permissions [--package <pacote>] [--json [--icons]]"),
    };
    let resolve_alias = |target: &str| {
        aether::android::admission::AdmittedApp::all()
            .find(|a| target == a.package() || target.eq_ignore_ascii_case(a.stem()))
            .map(|a| a.package().to_owned())
    };
    match aether::activity::list_permissions(icons) {
        Ok(apps) => {
            let wanted = package_filter.map(|p| resolve_alias(p).unwrap_or_else(|| p.to_owned()));
            let mut matched = 0usize;
            for (name, app) in &apps {
                if let Some(w) = wanted.as_deref()
                    && name != w
                    && !package_filter.is_some_and(|raw| name.eq_ignore_ascii_case(raw))
                {
                    continue;
                }
                matched += 1;
                if as_json {
                    println!("{}", json(name, app));
                } else {
                    print!("{}", text(name, app));
                }
            }
            if package_filter.is_some() && matched == 0 {
                eprintln!("list permissions: pacote não encontrado: {}", package_filter.unwrap_or_default());
                return super::exit::REJECTED;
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
            notices_blocked: false,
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
        assert!(!shown.contains("macOS"));
        assert!(text("o.e", &app(Ok(vec![]))).contains("nenhuma"));
        assert!(text("o.e", &app(Err(io::Error::other("x")))).contains("indisponível (x)"));
    }

    #[test]
    fn a_refusal_of_macos_shows_beside_the_choice() {
        let rows = vec![
            (NOTICES.to_owned(), Some(Decision::Allow)),
            ("a.X".into(), None),
        ];
        let mut blocked = app(Ok(rows)).unwrap();
        blocked.notices_blocked = true;
        let blocked = Ok(blocked);
        assert!(json("o.e", &blocked).contains(r#""notices_blocked":true"#));
        let shown = text("o.e", &blocked);
        assert_eq!(shown.matches("Ajustes do macOS").count(), 1, "{shown}");
        assert!(shown.contains("POST_NOTIFICATIONS  (bloqueado"), "{shown}");
    }
}
