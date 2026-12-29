//! Administrative commands expose CLI data and status without launching an app.
use super::{apps, usage_error};

pub(super) fn display_command(args: &[String]) -> i32 {
    let usage = "aether display <zoom [100|125|150|200] | graphics [legacy|zephyr] | window [16:9|9:16 | size PACKAGE | reset PACKAGE]>";
    match args {
        [verb] if verb == "zoom" => match aether::display::zoom() {
            Ok(percent) => { println!("{percent}"); 0 }
            Err(err) => { eprintln!("display zoom: {err}"); 1 }
        },
        [verb, value] if verb == "zoom" => {
            let Some(percent) = value.parse().ok().filter(|n| aether::display::ZOOM_LEVELS.contains(n)) else {
                return usage_error(usage);
            };
            match aether::display::set_zoom(percent) {
                Ok(()) => { println!("{percent}"); 0 }
                Err(err) => { eprintln!("display zoom: {err}"); 1 }
            }
        }
        [verb] if verb == "graphics" => match aether::display::graphics_engine() {
            Ok(engine) => { println!("{}", engine.as_str()); 0 }
            Err(err) => { eprintln!("display graphics: {err}"); 1 }
        },
        [verb, value] if verb == "graphics" => {
            let Some(engine) = aether::display::GraphicsEngine::parse(value) else {
                return usage_error(usage);
            };
            match aether::display::set_graphics_engine(engine) {
                Ok(()) => { println!("{}", engine.as_str()); 0 }
                Err(err) => { eprintln!("display graphics: {err}"); 1 }
            }
        }
        [verb] if verb == "window" => match aether::display::window_shape() {
            Ok(shape) => { println!("{}", shape.as_str()); 0 }
            Err(err) => { eprintln!("display window: {err}"); 1 }
        },
        [verb, op, package] if verb == "window" && op == "size" => match aether::activity::window_size(package) {
            Ok(Some([width, height])) => { println!("{width}x{height}"); 0 }
            Ok(None) => { println!("initial"); 0 }
            Err(err) => { eprintln!("display window: {package}: {err}"); 1 }
        },
        [verb, op, package] if verb == "window" && op == "reset" => match aether::activity::reset_window_size(package) {
            Ok(()) => { println!("initial"); 0 }
            Err(err) => { eprintln!("display window: {package}: {err}"); 1 }
        },
        [verb, value] if verb == "window" => {
            let Some(shape) = aether::display::WindowShape::parse(value) else {
                return usage_error(usage);
            };
            match aether::display::set_window_shape(shape) {
                Ok(()) => { println!("{}", shape.as_str()); 0 }
                Err(err) => { eprintln!("display window: {err}"); 1 }
            }
        }
        _ => usage_error(usage),
    }
}

pub(super) fn microg_command(args: &[String]) -> i32 {
    use aether::android::package::microg;
    let Some(home) = std::env::home_dir().filter(|p| p.is_absolute()) else {
        eprintln!("microg: HOME indisponível");
        return 4;
    };
    match args {
        [] | [_] if args.first().is_none_or(|verb| verb == "status") => {
            let enabled = microg::load_enabled(&home);
            println!(
                "microG assinatura (ADR 104): {}",
                if enabled { "ativado" } else { "desativado (padrão)" }
            );
            println!("pacotes: {}, {}", microg::GMS_PACKAGE, microg::COMPANION_PACKAGE);
            println!("SHA-256 microG oficial: {}", microg::MICROG_SIGNER_SHA256);
            println!("SHA-256 Google: {}", microg::GOOGLE_SIGNER_SHA256);
            0
        }
        [verb] if verb == "enable" => {
            eprintln!("{}", microg::WARNING_PT_BR);
            eprintln!("\nPara confirmar conscientemente, execute:");
            eprintln!("  aether microg enable --accept-warning");
            2
        }
        [verb, flag] if verb == "enable" && flag == "--accept-warning" => {
            println!("{}", microg::WARNING_PT_BR);
            match microg::save_enabled(&home, true) {
                Ok(()) => {
                    println!("microG assinatura (ADR 104): ativado.");
                    0
                }
                Err(e) => {
                    eprintln!("microg: falha ao salvar configuração: {e}");
                    4
                }
            }
        }
        [verb] if verb == "disable" => match microg::save_enabled(&home, false) {
            Ok(()) => {
                println!("microG assinatura (ADR 104): desativado.");
                0
            }
            Err(e) => {
                eprintln!("microg: falha ao salvar configuração: {e}");
                4
            }
        },
        _ => usage_error("aether microg <status | enable --accept-warning | disable>"),
    }
}

pub(super) fn accounts_command(args: &[String]) -> i32 {
    use aether::android::accounts;
    let Some(home) = std::env::home_dir().filter(|p| p.is_absolute()) else {
        eprintln!("accounts: HOME indisponível");
        return 4;
    };
    match args {
        [] | [_] if args.first().is_none_or(|verb| verb == "list") => {
            let list = match accounts::list_public(&home) {
                Ok(list) => list,
                Err(e) => {
                    eprintln!("accounts: falha ao ler as contas: {e}");
                    return 4;
                }
            };
            if list.is_empty() {
                println!("nenhuma conta registrada");
            } else {
                for a in list {
                    println!("{}\t{}\t{}", a.account_type, a.name, a.owner_package);
                }
            }
            0
        }
        [verb, flag] if verb == "list" && flag == "--json" => {
            let list = match accounts::list_public(&home) {
                Ok(list) => list,
                Err(e) => {
                    eprintln!("accounts: falha ao ler as contas: {e}");
                    return 4;
                }
            };
            for a in list {
                println!(
                    "{{\"type\":{},\"name\":{},\"owner\":{}}}",
                    apps::quoted(&a.account_type),
                    apps::quoted(&a.name),
                    apps::quoted(&a.owner_package)
                );
            }
            0
        }
        [verb, account_type, name] if verb == "remove" => {
            match accounts::remove_account(&home, account_type, name) {
                Ok(true) => {
                    println!("conta removida: {account_type} / {name}");
                    0
                }
                Ok(false) => {
                    eprintln!("conta não encontrada: {account_type} / {name}");
                    3
                }
                Err(e) => {
                    eprintln!("accounts: falha ao remover conta: {e}");
                    4
                }
            }
        }
        [verb, rest @ ..]
            if verb == "allowed"
                && (rest.is_empty() || matches!(rest, [flag] if flag == "--json")) =>
        match accounts::list_token_grants(&home) {
            Ok(grants) => {
                let json = !rest.is_empty();
                if grants.is_empty() && !json {
                    println!("nenhum app com acesso a contas de outro");
                }
                for grant in grants {
                    if json {
                        println!(
                            "{{\"type\":{},\"name\":{},\"package\":{},\"token\":{}}}",
                            apps::quoted(&grant.account_type),
                            apps::quoted(&grant.name),
                            apps::quoted(&grant.package),
                            apps::quoted(&grant.token_type)
                        );
                        continue;
                    }
                    println!(
                        "{}\t{}\t{}\t{}",
                        grant.account_type, grant.name, grant.package, grant.token_type
                    );
                }
                0
            }
            Err(e) => {
                eprintln!("accounts: falha ao ler as contas: {e}");
                4
            }
        },
        [verb, account_type, name, package] if matches!(verb.as_str(), "show" | "hide") => {
            let shown = verb == "show";
            match accounts::set_shown(&home, account_type, name, package, shown) {
                Ok(Some(())) if shown => {
                    println!("{package} agora vê a conta {account_type} / {name}");
                    0
                }
                Ok(Some(())) => {
                    println!("{package} não vê mais a conta {account_type} / {name}");
                    0
                }
                Ok(None) => {
                    eprintln!("conta não encontrada: {account_type} / {name}");
                    3
                }
                Err(e) => {
                    eprintln!("accounts: não foi possível mudar quem vê a conta: {e}");
                    4
                }
            }
        }
        [verb, account_type, name, package] if verb == "revoke" => {
            match accounts::revoke_tokens(&home, account_type, name, package) {
                Ok(0) => {
                    eprintln!("{package} não tem acesso à conta {account_type} / {name}");
                    3
                }
                Ok(_) => {
                    println!("acesso retirado: {package} à conta {account_type} / {name}");
                    0
                }
                Err(e) => {
                    eprintln!("accounts: falha ao retirar o acesso: {e}");
                    4
                }
            }
        }
        _ => usage_error(
            "aether accounts <list [--json] | remove <tipo> <nome> | show <tipo> <nome> <pacote> | hide <tipo> <nome> <pacote> | allowed [--json] | revoke <tipo> <nome> <pacote>>",
        ),
    }
}
