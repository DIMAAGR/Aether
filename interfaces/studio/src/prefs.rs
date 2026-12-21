//! Interface preferences. They live outside the repository and the runtime.
use serde_json::{Value, json};
use std::{fs, io::Write, os::unix::fs::OpenOptionsExt, path::PathBuf};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Appearance {
    Auto,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    pub developer: bool,
    pub appearance: Appearance,
    pub roomy: bool,
    pub sidebar: bool,
    pub repository: Option<PathBuf>,
    pub github: bool,
    pub confirm: bool,
    /// Keep the journal of sessions opened from Studio.
    pub record: bool,
    pub notify_tests: bool,
    pub notify_sessions: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            developer: true,
            appearance: Appearance::Auto,
            roomy: false,
            sidebar: true,
            repository: None,
            github: false,
            confirm: true,
            record: true,
            notify_tests: true,
            notify_sessions: true,
        }
    }
}

fn file() -> Option<PathBuf> {
    if cfg!(test) {
        let name = format!("aether-studio-{}.json", std::process::id());
        return Some(std::env::temp_dir().join(name));
    }
    // Tests and screenshots point elsewhere, so they never touch real ones.
    if let Some(p) = std::env::var_os("AETHER_STUDIO_SETTINGS") {
        return Some(p.into());
    }
    Some(
        PathBuf::from(std::env::var_os("HOME")?)
            .join("Library/Application Support/Aether Studio/settings.json"),
    )
}

impl Prefs {
    pub fn load() -> Self {
        file()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .map(|v| Self::parse(&v))
            .unwrap_or_default()
    }
    fn parse(v: &Value) -> Self {
        let d = Self::default();
        let on = |key: &str, default| v[key].as_bool().unwrap_or(default);
        Self {
            developer: on("developer", d.developer),
            appearance: match v["appearance"].as_str() {
                Some("light") => Appearance::Light,
                Some("dark") => Appearance::Dark,
                _ => Appearance::Auto,
            },
            roomy: on("roomy", d.roomy),
            sidebar: on("sidebar", d.sidebar),
            repository: v["repository"].as_str().map(PathBuf::from),
            github: on("github", d.github),
            confirm: on("confirm", d.confirm),
            record: on("record", d.record),
            notify_tests: on("notify_tests", d.notify_tests),
            notify_sessions: on("notify_sessions", d.notify_sessions),
        }
    }
    fn value(&self) -> Value {
        json!({
            "developer": self.developer,
            "appearance": match self.appearance {
                Appearance::Auto => "auto",
                Appearance::Light => "light",
                Appearance::Dark => "dark",
            },
            "roomy": self.roomy, "sidebar": self.sidebar, "repository": self.repository,
            "github": self.github, "confirm": self.confirm, "record": self.record,
            "notify_tests": self.notify_tests, "notify_sessions": self.notify_sessions,
        })
    }
    /// Replaces the file in one step, so a crash never leaves half of it.
    pub fn save(&self) -> std::io::Result<()> {
        let path = file().ok_or_else(|| std::io::Error::other("no home directory"))?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let part = path.with_extension("part");
        fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&part)?
            .write_all(format!("{:#}\n", self.value()).as_bytes())?;
        fs::rename(part, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_or_missing_values_use_defaults() {
        assert_eq!(
            Prefs::parse(&json!({"appearance": 3, "x": 1})),
            Prefs::default()
        );
        let p = Prefs {
            developer: false,
            appearance: Appearance::Light,
            repository: Some("/a b".into()),
            ..Prefs::default()
        };
        assert_eq!(Prefs::parse(&p.value()), p);
    }
}
