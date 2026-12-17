//! Workspace selection and the version facts derived from it.
use crate::journal::clean;
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub const CLI: &str = "target/release/aether";

/// A checkout is recognised by the files the interfaces read, not by its name.
pub fn is_checkout(path: &Path) -> bool {
    ["Cargo.toml", "tasks/README.md", "MARCOS.md"]
        .iter()
        .all(|file| path.join(file).is_file())
}

pub fn enter(path: &Path) -> io::Result<PathBuf> {
    let path = path.canonicalize()?;
    if !is_checkout(&path) {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "not an Aether checkout",
        ));
    }
    std::env::set_current_dir(&path)?;
    Ok(path)
}

pub(crate) fn output(cmd: &str, argv: &[&str]) -> Option<String> {
    Command::new(cmd)
        .args(argv)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

pub fn unix(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Build {
    /// `package.version` reported by the installed command, if it runs.
    pub installed: Option<String>,
    pub installed_at: Option<u64>,
    pub source: String,
    pub branch: String,
    pub revision: String,
    /// Commits made after the installed binary was produced.
    pub ahead: usize,
    pub modified: usize,
}

impl Build {
    pub fn read() -> Self {
        let installed_at = fs::metadata(CLI).and_then(|m| m.modified()).ok().map(unix);
        let source = fs::read_to_string("Cargo.toml")
            .unwrap_or_default()
            .lines()
            .find_map(|l| l.strip_prefix("version = \"")?.strip_suffix('"').map(clean))
            .unwrap_or_default();
        let ahead = installed_at
            .and_then(|at| {
                let since = format!("--since=@{at}");
                output("git", &["rev-list", "--count", &since, "HEAD"])
            })
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        Self {
            // "aether 0.6.2 (build 10)"
            installed: output(CLI, &["--version"])
                .and_then(|s| s.strip_prefix("aether ").map(clean)),
            installed_at,
            source,
            branch: output("git", &["branch", "--show-current"]).unwrap_or_default(),
            revision: output("git", &["rev-parse", "--short", "HEAD"]).unwrap_or_default(),
            ahead,
            modified: output("git", &["status", "--porcelain", "--untracked-files=no"])
                .map_or(0, |s| s.lines().filter(|l| !l.is_empty()).count()),
        }
    }
    /// Splits "0.6.2 (build 10)" into its two visible parts.
    pub fn installed_parts(&self) -> Option<(String, String)> {
        let (version, build) = self.installed.as_deref()?.split_once(" (build ")?;
        Some((version.into(), build.trim_end_matches(')').into()))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Commit {
    pub hash: String,
    pub at: u64,
    pub author: String,
    pub subject: String,
}

pub fn commits(limit: usize) -> Vec<Commit> {
    let n = format!("-{limit}");
    output("git", &["log", &n, "--format=%h%x1f%ct%x1f%an%x1f%s"])
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut p = l.split('\x1f');
            Some(Commit {
                hash: clean(p.next()?),
                at: p.next()?.parse().ok()?,
                author: clean(p.next()?),
                subject: clean(p.next()?),
            })
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub hash: String,
    pub at: u64,
}

/// Versions are read from the history of the root manifest (ADR 078).
pub fn releases() -> Vec<Release> {
    let text = output(
        "git",
        &[
            "log",
            "--format=\x1e%h\x1f%ct",
            "-p",
            "-U0",
            "-G^version = ",
            "--",
            "Cargo.toml",
        ],
    )
    .unwrap_or_default();
    parse_releases(&text)
}

fn parse_releases(text: &str) -> Vec<Release> {
    text.split('\x1e')
        .filter_map(|entry| {
            let (head, patch) = entry.split_once('\n')?;
            let (hash, at) = head.split_once('\x1f')?;
            let version = patch
                .lines()
                .find_map(|l| l.strip_prefix("+version = \"")?.strip_suffix('"'))?;
            Some(Release {
                version: clean(version),
                hash: clean(hash),
                at: at.trim().parse().ok()?,
            })
        })
        .collect()
}

/// SHA-256 of a local artifact, for identification only.
pub fn digest(path: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    let mut file = fs::File::open(path).ok()?;
    let mut buffer = vec![0; 1 << 16];
    loop {
        match io::Read::read(&mut file, &mut buffer).ok()? {
            0 => break,
            n => hash.update(&buffer[..n]),
        }
    }
    Some(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_come_from_added_lines() {
        let text = "\x1eabc1234\x1f1700\n\n-version = \"0.1.0\"\n+version = \"0.6.0+1\"\n\x1edef\x1f12\n\n+name = \"x\"\n";
        assert_eq!(
            parse_releases(text),
            [Release {
                version: "0.6.0+1".into(),
                hash: "abc1234".into(),
                at: 1700
            }]
        );
    }
    #[test]
    fn rejects_directories_that_are_not_a_checkout() {
        assert!(!is_checkout(Path::new("/")));
        assert!(enter(Path::new("/tmp")).is_err());
    }
    #[test]
    fn installed_label_is_split() {
        let b = Build {
            installed: Some("0.6.2 (build 10)".into()),
            ..Default::default()
        };
        assert_eq!(b.installed_parts(), Some(("0.6.2".into(), "10".into())));
    }
}
