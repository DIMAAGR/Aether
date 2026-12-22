//! The only door to Aether: `aether list permissions` to read and `aether
//! permission` to write. The CLI owns the record, its validation and its lock.
use crate::model::{App, Decision};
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
        apps.sort_by_key(|app| (app.name().to_lowercase(), app.package.clone()));
        Ok(Snapshot { version, apps })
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

fn parse(text: &str) -> Result<Vec<App>, String> {
    text.lines()
        .map(|line| app(line).ok_or_else(|| "unexpected answer from aether".to_owned()))
        .collect()
}

/// `None` for a line this version does not understand. An unknown decision is
/// never read as "not decided".
fn app(line: &str) -> Option<App> {
    let value: Value = serde_json::from_str(line).ok()?;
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
        permissions,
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
            r#"{"package":"a.b","label":"A","version":"1","target_sdk":"34","apk_size":7,"icon":"890a","permissions":[{"name":"android.permission.CAMERA","decision":"deny"}]}"#,
            "\n",
            r#"{"package":"c.d","error":"damaged"}"#,
            "\n"
        ))
        .unwrap();
        assert_eq!(apps[0].icon.as_deref(), Some(&[0x89, 0x0a][..]));
        assert_eq!(apps[0].choice(Category::Camera), Some(Choice::Deny));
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
    fn a_failing_cli_reports_its_first_line() {
        let error = Cli("/usr/bin/false".into()).load().unwrap_err();
        assert!(error.contains("exit status"), "{error}");
        assert!(Cli("/nonexistent/aether".into()).load().is_err());
    }
}
