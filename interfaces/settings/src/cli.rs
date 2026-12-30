//! The only door to Aether. Every reading and every change is a command of the
//! CLI, which owns the records, their validation and their locks.
use crate::model::{
    Account, AccountIdentity, App, Decision, Environment, GraphicsEngine, Installation, Loss,
    Preview, ProfileAction, ProfileState, Usage, WindowShape,
};
use serde_json::Value;
use std::{
    ffi::OsStr,
    path::PathBuf,
    process::{Command, Stdio},
};

#[derive(Clone)]
pub struct Cli(pub PathBuf);

/// Everything one reading brings.
#[derive(Debug)]
pub struct Snapshot {
    pub version: String,
    pub apps: Vec<App>,
    pub environments: Vec<Environment>,
    pub accounts: Result<Vec<Account>, String>,
    pub zoom: Option<u32>,
    pub shape: Option<WindowShape>,
    pub graphics: Option<GraphicsEngine>,
    /// `None` when it could not be read, which is not the same as off.
    pub microg_enabled: Option<bool>,
}

impl Cli {
    fn run<S: AsRef<OsStr>>(&self, args: impl IntoIterator<Item = S>) -> Result<String, String> {
        let output = Command::new(&self.0)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("{}: {error}", self.0.display()))?;
        if output.status.success() {
            return String::from_utf8(output.stdout).map_err(|error| error.to_string());
        }
        let message = String::from_utf8_lossy(&output.stderr);
        // An older CLI answers an unknown command with its whole usage text.
        let line = message.lines().find(|line| !line.trim().is_empty());
        Err(line
            .map(str::to_owned)
            .unwrap_or_else(|| output.status.to_string()))
    }

    pub fn load(&self) -> Result<Snapshot, String> {
        let version = self.run(["--version"])?.trim().to_owned();
        let mut apps = parse(&self.run(["list", "permissions", "--json", "--icons"])?)?;
        for (package, installation) in
            parse_with(&self.run(["list", "installed", "--json"])?, installation)?
        {
            match apps.iter_mut().find(|app| app.package == package) {
                Some(app) => app.installation = Some(installation),
                None => apps.push(App {
                    package,
                    label: None,
                    version: None,
                    target_sdk: None,
                    apk_size: None,
                    icon: None,
                    notices_blocked: false,
                    permissions: Err("the installation is not complete".into()),
                    installation: Some(installation),
                }),
            }
        }
        apps.sort_by_cached_key(|app| (app.name().to_lowercase(), app.package.clone()));
        let environments = parse_with(&self.run(["env", "list", "--json"])?, environment)?;
        let microg_enabled = self
            .run(["microg", "status"])
            .ok()
            .and_then(|text| microg(&text));
        Ok(Snapshot {
            version,
            apps,
            environments,
            accounts: self.accounts(),
            zoom: self.run(["display", "zoom"]).ok().and_then(|s| s.trim().parse().ok()),
            shape: self
                .run(["display", "window"])
                .ok()
                .and_then(|s| WindowShape::parse(&s)),
            graphics: self
                .run(["display", "graphics"])
                .ok()
                .and_then(|s| GraphicsEngine::parse(&s)),
            microg_enabled,
        })
    }

    /// The command emits one fixed record. A lost reply may follow a committed
    /// change, so never repeat a mutation or guess the resulting state.
    pub fn profile_next(&self, package: &str, action: ProfileAction) -> Result<ProfileState, ()> {
        use ProfileAction::*;
        let verb = match action {
            Status => "status",
            Aggregate | Detailed => "arm",
            Cancel => "cancel",
        };
        let deep = (action == Detailed).then_some("--deep");
        let args = ["profile-next", verb, package].into_iter().chain(deep);
        match (action, self.run(args).map_err(|_| ())?.as_str()) {
            (Status | Cancel, "{\"state\":\"off\"}\n") => Ok(ProfileState::Off),
            (Status | Aggregate, "{\"state\":\"aggregate\"}\n") => Ok(ProfileState::Aggregate),
            (Status | Detailed, "{\"state\":\"detailed\"}\n") => Ok(ProfileState::Detailed),
            _ => Err(()),
        }
    }

    fn accounts(&self) -> Result<Vec<Account>, String> {
        let accounts = parse_with(&self.run(["accounts", "list", "--json"])?, account)?;
        let grants = parse_with(&self.run(["accounts", "allowed", "--json"])?, grant)?;
        Ok(with_grants(accounts, grants))
    }

    /// What an operation deletes. It changes nothing.
    pub fn preview(&self, loss: Loss, package: &str) -> Result<Preview, String> {
        let text = self.run([loss.command(), "--preview", package])?;
        preview(&text, loss, package).ok_or_else(|| UNEXPECTED.to_owned())
    }

    /// The question was answered in the window, so the command does not ask.
    pub fn lose(&self, loss: Loss, package: &str) -> Result<(), String> {
        self.run([loss.command(), "--yes", package]).map(drop)
    }

    pub fn stop(&self, package: &str) -> Result<(), String> {
        self.run(["stop", package]).map(drop)
    }

    pub fn reset_environment(&self, name: &str) -> Result<(), String> {
        self.run(["env", "reset", "--yes", name]).map(drop)
    }

    pub fn remove_account(&self, account_type: &str, name: &str) -> Result<(), String> {
        self.run(["accounts", "remove", account_type, name])
            .map(drop)
    }

    pub fn revoke_account(&self, account: &AccountIdentity, package: &str) -> Result<(), String> {
        let (kind, name) = (&*account.account_type, &*account.name);
        self.run(["accounts", "revoke", kind, name, package])
            .map(drop)
    }

    pub fn set_zoom(&self, percent: u32) -> Result<(), String> {
        self.run(["display", "zoom", &percent.to_string()]).map(drop)
    }

    pub fn set_shape(&self, shape: WindowShape) -> Result<(), String> {
        self.run(["display", "window", shape.as_str()]).map(drop)
    }

    pub fn reset_window(&self, package: &str) -> Result<(), String> {
        self.run(["display", "window", "reset", package]).map(drop)
    }

    pub fn set_graphics(&self, engine: GraphicsEngine) -> Result<(), String> {
        self.run(["display", "graphics", engine.as_str()]).map(drop)
    }

    pub fn set_microg(&self, enable: bool) -> Result<(), String> {
        if enable {
            self.run(["microg", "enable", "--accept-warning"]).map(drop)
        } else {
            self.run(["microg", "disable"]).map(drop)
        }
    }

    pub fn decide(
        &self,
        package: &str,
        permissions: &[String],
        decision: Option<Decision>,
    ) -> Result<(), String> {
        let action = match decision {
            Some(Decision::Allow) => "allow",
            Some(Decision::Deny) => "deny",
            None => "reset",
        };
        let args = ["permission", action, package].into_iter();
        self.run(args.chain(permissions.iter().map(String::as_str)))
            .map(drop)
    }
}

const UNEXPECTED: &str = "unexpected answer from aether";

fn parse_with<T>(text: &str, read: fn(&Value) -> Option<T>) -> Result<Vec<T>, String> {
    text.lines()
        .map(|line| {
            serde_json::from_str(line)
                .ok()
                .and_then(|value| read(&value))
                .ok_or_else(|| UNEXPECTED.to_owned())
        })
        .collect()
}

fn parse(text: &str) -> Result<Vec<App>, String> {
    parse_with(text, app)
}

fn account(value: &Value) -> Option<Account> {
    Some(Account {
        account_type: value.get("type")?.as_str()?.to_owned(),
        name: value.get("name")?.as_str()?.to_owned(),
        owner: value.get("owner")?.as_str()?.to_owned(),
        allowed: Vec::new(),
    })
}

/// The account, by type and name, and the app that may have a token of it.
type Grant = ((String, String), String);

fn grant(value: &Value) -> Option<Grant> {
    let text = |key: &str| Some(value.get(key)?.as_str()?.to_owned());
    text("token")?;
    Some(((text("type")?, text("name")?), text("package")?))
}

/// The user allows one kind of token at a time, and takes them back together.
fn with_grants(mut accounts: Vec<Account>, grants: Vec<Grant>) -> Vec<Account> {
    for ((account_type, name), package) in grants {
        let account = (accounts.iter_mut())
            .find(|account| account.account_type == account_type && account.name == name);
        if let Some(account) = account.filter(|account| !account.allowed.contains(&package)) {
            account.allowed.push(package);
        }
    }
    accounts
}

fn microg(status: &str) -> Option<bool> {
    let state = status.lines().next()?.split_once("(ADR 104): ")?.1;
    match state {
        "ativado" => Some(true),
        "desativado (padrão)" => Some(false),
        _ => None,
    }
}

/// Version 1 of the contract only gains fields.
fn version_1(value: &Value) -> Option<()> {
    (value.get("schema")?.as_str()? == "1.0").then_some(())
}

fn usage(value: &Value) -> Option<Usage> {
    Some(Usage {
        files: value.get("files")?.as_u64()?,
        bytes: value.get("bytes")?.as_u64()?,
    })
}

fn installation(value: &Value) -> Option<(String, Installation)> {
    version_1(value)?;
    let complete = match value.get("state")?.as_str()? {
        "ready" | "unprepared" => true,
        "incomplete" => false,
        _ => return None,
    };
    let signers = value.get("signers")?.as_array()?;
    Some((
        value.get("package")?.as_str()?.to_owned(),
        Installation {
            complete,
            open: value.get("open")?.as_bool()?,
            // Absent from the answer of an older runtime.
            serving: value
                .get("serving")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            app: usage(value.get("app")?)?,
            data: usage(value.get("data")?)?,
            installed_at: value.get("installed_at")?.as_u64(),
            opened_at: value.get("opened_at")?.as_u64(),
            // Absent from the answer of an older runtime.
            window: value.get("window").and_then(|size| {
                let [width, height] = size.as_array()?.as_slice() else {
                    return None;
                };
                Some([width.as_u64()?, height.as_u64()?])
            }),
            signers: signers
                .iter()
                .map(|signer| signer.as_str().map(str::to_owned))
                .collect::<Option<_>>()?,
            launcher: value
                .get("launcher")
                .and_then(Value::as_str)
                .map(str::to_owned),
        },
    ))
}

fn environment(value: &Value) -> Option<Environment> {
    version_1(value)?;
    Some(Environment {
        name: value.get("name")?.as_str()?.to_owned(),
        usage: usage(value)?,
    })
}

/// An answer about another package or operation is refused.
fn preview(text: &str, loss: Loss, package: &str) -> Option<Preview> {
    let value: Value = serde_json::from_str(text).ok()?;
    version_1(&value)?;
    let same = value.get("package")?.as_str()? == package
        && value.get("operation")?.as_str()? == loss.command();
    let loses = value.get("loses")?;
    let app = match loses.get("app")? {
        Value::Null => None,
        app => Some(usage(app)?),
    };
    (same && app.is_some() == (loss == Loss::Uninstall)).then_some(Preview {
        open: value.get("open")?.as_bool()?,
        app,
        data: usage(loses.get("data")?)?,
    })
}

/// `None` for a line this version does not understand. An unknown decision is
/// never read as "not decided".
fn app(value: &Value) -> Option<App> {
    let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
    let permissions = match (value.get("error"), value.get("permissions")) {
        (Some(error), None) => Err(error.as_str()?.to_owned()),
        (None, Some(rows)) => Ok(rows
            .as_array()?
            .iter()
            .map(|row| {
                let decision = match row.get("decision")? {
                    Value::Null => None,
                    Value::String(name) if name == "allow" => Some(Decision::Allow),
                    Value::String(name) if name == "deny" => Some(Decision::Deny),
                    _ => return None,
                };
                Some((row.get("name")?.as_str()?.to_owned(), decision))
            })
            .collect::<Option<_>>()?),
        _ => return None,
    };
    Some(App {
        package: text("package")?,
        label: text("label").filter(|label| !label.trim().is_empty()),
        version: text("version"),
        target_sdk: text("target_sdk"),
        apk_size: value.get("apk_size").and_then(Value::as_u64),
        icon: text("icon").and_then(|hex| bytes(&hex)),
        notices_blocked: value.get("notices_blocked").and_then(Value::as_bool) == Some(true),
        permissions,
        installation: None,
    })
}

fn bytes(hex: &str) -> Option<Vec<u8>> {
    let digit = |b: u8| char::from(b).to_digit(16);
    hex.as_bytes()
        .chunks(2)
        .map(|pair| match pair {
            &[a, b] => Some((digit(a)? * 16 + digit(b)?) as u8),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Category, Choice};

    #[test]
    fn reads_the_answer_of_the_cli() {
        let apps = parse(concat!(
            r#"{"package":"a.b","label":"A","version":"1","target_sdk":"34","apk_size":7,"icon":"890a","notices_blocked":true,"permissions":[{"name":"android.permission.CAMERA","decision":"deny"}]}"#,
            "\n",
            r#"{"package":"c.d","error":"damaged"}"#,
            "\n"
        ))
        .unwrap();
        assert_eq!(apps[0].icon.as_deref(), Some(&[0x89, 0x0a][..]));
        assert_eq!(apps[0].choice(Category::Camera), Some(Choice::Deny));
        assert!(apps[0].notices_blocked && !apps[1].notices_blocked);
        assert_eq!(apps[1].name(), "c.d");
        assert_eq!(apps[1].permissions, Err("damaged".into()));
        assert!(parse("").unwrap().is_empty());
    }

    #[test]
    fn an_answer_it_does_not_understand_is_an_error() {
        for line in [
            "nonsense",
            r#"{"package":"a.b"}"#,
            r#"{"package":"a.b","permissions":[],"error":"x"}"#,
            r#"{"permissions":[]}"#,
            r#"{"package":"a.b","permissions":[{"name":"p.q"}]}"#,
            r#"{"package":"a.b","permissions":[{"name":"p.q","decision":"always"}]}"#,
        ] {
            assert!(parse(line).is_err(), "{line}");
        }
        assert_eq!(bytes("8"), None);
        assert_eq!(bytes("zz"), None);
    }

    #[test]
    fn an_installation_is_read_whole_or_refused() {
        let line = r#"{"schema":"1.0","package":"a.b","state":"ready","open":true,"version_code":1,"version_name":null,"sha256":"00","signers":["ab"],"path":"/x","app":{"files":2,"bytes":30},"data":{"files":1,"bytes":4},"installed_at":7,"opened_at":null,"launcher":"/A/B.app"}"#;
        let (package, found) = parse_with(line, installation).unwrap().remove(0);
        assert_eq!(package, "a.b");
        assert!(found.complete && found.open);
        assert_eq!((found.app.bytes, found.data.bytes), (30, 4));
        assert_eq!((found.installed_at, found.opened_at), (Some(7), None));
        assert_eq!(found.window, None);
        let sized = line.replace("\"launcher\"", "\"window\":[980,551],\"launcher\"");
        assert_eq!(parse_with(&sized, installation).unwrap()[0].1.window, Some([980, 551]));
        assert_eq!(found.launcher.as_deref(), Some("/A/B.app"));
        for (from, to) in [
            (r#""schema":"1.0""#, r#""schema":"2.0""#),
            (r#""state":"ready""#, r#""state":"new""#),
            (r#""open":true"#, r#""open":"yes""#),
            (r#""bytes":4"#, r#""bytes":-4"#),
        ] {
            let changed = line.replace(from, to);
            assert_ne!(changed, line);
            assert!(parse_with(&changed, installation).is_err(), "{to}");
        }
    }

    #[test]
    fn a_preview_answers_only_what_was_asked() {
        let line = r#"{"schema":"1.0","operation":"uninstall","package":"a.b","open":false,"loses":{"app":{"files":2,"bytes":30},"data":{"files":1,"bytes":4}}}"#;
        let found = preview(line, Loss::Uninstall, "a.b").unwrap();
        assert_eq!((found.app.unwrap().bytes, found.data.bytes), (30, 4));
        assert_eq!(preview(line, Loss::Uninstall, "a.c"), None);
        assert_eq!(preview(line, Loss::ClearData, "a.b"), None);
        let clear = line
            .replace("uninstall", "reset")
            .replace(r#"{"files":2,"bytes":30}"#, "null");
        assert_eq!(preview(&clear, Loss::ClearData, "a.b").unwrap().app, None);
        assert_eq!(preview(&clear, Loss::Uninstall, "a.b"), None);
    }

    #[test]
    fn a_failing_cli_reports_its_first_line() {
        let error = Cli("/usr/bin/false".into()).load().unwrap_err();
        assert!(error.contains("exit status"), "{error}");
        assert!(Cli("/nonexistent/aether".into()).load().is_err());
    }

    #[test]
    fn parses_accounts_jsonl_and_refuses_incomplete_entries() {
        let line = r#"{"type":"com.example","name":"alice","owner":"com.example.app"}"#;
        let parsed = parse_with(line, account).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].account_type, "com.example");
        assert_eq!(parsed[0].name, "alice");
        assert_eq!(parsed[0].owner, "com.example.app");
        assert!(parse_with(r#"{"type":"com.example","name":"alice"}"#, account).is_err());
    }

    #[test]
    fn an_unknown_state_of_microg_is_not_off() {
        let line = |state: &str| format!("microG assinatura (ADR 104): {state}\npacotes: x");
        assert_eq!(microg(&line("ativado")), Some(true));
        assert_eq!(microg(&line("desativado (padrão)")), Some(false));
        assert_eq!(microg(&line("ativado?")), None);
        assert_eq!(microg(""), None);
    }

    #[test]
    fn each_account_shows_once_every_app_that_has_access() {
        let accounts = r#"{"type":"t","name":"a","owner":"o"}
{"type":"t2","name":"a","owner":"o"}"#;
        let grants = r#"{"type":"t","name":"a","package":"p","token":"mail"}
{"type":"t","name":"a","package":"p","token":"chat"}
{"type":"t","name":"a","package":"q","token":"mail"}
{"type":"t","name":"gone","package":"p","token":"mail"}"#;
        let found = with_grants(
            parse_with(accounts, account).unwrap(),
            parse_with(grants, grant).unwrap(),
        );
        assert_eq!(found[0].allowed, ["p", "q"]);
        assert!(found[1].allowed.is_empty());
        assert!(parse_with(r#"{"type":"t","name":"a","package":"p"}"#, grant).is_err());
    }
}
