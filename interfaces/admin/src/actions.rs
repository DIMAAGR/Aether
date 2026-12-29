//! Requests to contracts that already exist: the CLI, the executor and the
//! task journal. No request here signals or stops a process.
use crate::{
    board::Board,
    history::{Planned, parse_plan},
    journal::*,
    workspace::{CLI, unix},
};
use serde_json::json;
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::SystemTime,
};
pub fn publish(args: &[String]) -> io::Result<()> {
    let [action, task, opts @ ..] = args else {
        return Err(io::Error::other("task start|progress|finish AET-NNN"));
    };
    if !matches!(action.as_str(), "start" | "progress" | "finish")
        || Board::load().task(task).is_none()
        || opts.len() % 2 != 0
    {
        return Err(io::Error::other("ação ou tarefa inválida"));
    }
    let mut event = json!({"task":task,"at":unix(SystemTime::now()),"event":action,"agent":std::env::var("AETHER_AGENT").unwrap_or_else(|_|"local".into())});
    for pair in opts.as_chunks::<2>().0 {
        if !matches!(pair[0].as_str(), "--stage" | "--message" | "--agent") || pair[1].len() > 512 {
            return Err(io::Error::other("opção inválida"));
        }
        event[&pair[0][2..]] = clean(&pair[1]).into()
    }
    fs::create_dir_all("target/dashboard")?;
    let mut file = OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .open(TASKS)?;
    file.lock()?;
    writeln!(file, "{event}")?;
    file.sync_data()?;
    println!("{event}");
    Ok(())
}
pub fn repeat(names: &[String]) -> io::Result<String> {
    if names.is_empty() || !names.iter().all(|s| id(s)) {
        return Err(io::Error::other("sem caso autorizado"));
    }
    let out = Command::new("python3")
        .arg("tests/support/dashboard/request.py")
        .args(names)
        .output()?;
    if out.status.success() {
        Ok(clean(&String::from_utf8_lossy(&out.stdout)))
    } else {
        Err(io::Error::other(clean(
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .last()
                .unwrap_or("erro no executor"),
        )))
    }
}
pub fn open(path: &Path) -> io::Result<String> {
    if !safe(path)
        || !matches!(
            path.extension().and_then(|s| s.to_str()),
            Some("log" | "md" | "rs" | "py" | "png" | "jsonl")
        )
    {
        return Err(io::Error::other("sem arquivo autorizado"));
    }
    let mut cmd = Command::new("code");
    cmd.arg("--reuse-window").arg(path);
    if cmd.output().is_err() {
        let out = Command::new("open").args(["-t"]).arg(path).output()?;
        if !out.status.success() {
            return Err(io::Error::other("editor indisponível"));
        }
    }
    Ok(path.display().to_string())
}
pub fn copy(text: &str) -> io::Result<String> {
    let mut child = Command::new("pbcopy").stdin(Stdio::piped()).spawn()?;
    child.stdin.take().unwrap().write_all(text.as_bytes())?;
    if child.wait()?.success() {
        Ok("copiado".into())
    } else {
        Err(io::Error::other("clipboard indisponível"))
    }
}

/// Starts a command detached from the interface, so closing it stops nothing.
/// Output goes to a private log under `target/dashboard`.
fn detached(program: &Path, args: &[&str], label: &str) -> io::Result<(Child, PathBuf)> {
    let dir = Path::new("target/dashboard");
    fs::create_dir_all(dir)?;
    let at = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let path = dir.join(format!("{label}-{at}.log"));
    let log = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    Ok((spawn(program, args, log)?, path))
}
fn spawn(program: &Path, args: &[&str], log: fs::File) -> io::Result<Child> {
    use std::os::unix::process::CommandExt;
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        // A separate process group keeps terminal and app signals away.
        .process_group(0)
        .spawn()
}

fn cli() -> io::Result<PathBuf> {
    Path::new(CLI).canonicalize().map_err(|_| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "aether is not built in this workspace",
        )
    })
}

fn package(name: &str) -> bool {
    name.contains('.')
        && name.len() < 160
        && !name.starts_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._".contains(&b))
}

/// `journal` keeps the session directory after it ends (`aether run -l`).
pub fn launch(target: &str, journal: bool) -> io::Result<(Child, PathBuf)> {
    if !package(target) {
        return Err(io::Error::other("invalid package"));
    }
    let mut args = vec!["run", target];
    if journal {
        args.push("-l");
    }
    detached(&cli()?, &args, "studio-run")
}

/// Launches `target` `samples` times under one regime and keeps the original
/// output, valid or not, where [`crate::bench`] reads it.
pub fn measure(
    target: &str,
    regime: crate::sessions::Regime,
    samples: u32,
) -> io::Result<(Child, PathBuf)> {
    if !package(target) {
        return Err(io::Error::other("invalid package"));
    }
    if !(1..=50).contains(&samples) {
        return Err(io::Error::other("choose from 1 to 50 samples"));
    }
    let program = cli()?;
    let at = unix(SystemTime::now());
    let path = crate::bench::file(at)?;
    let mut log = OpenOptions::new()
        .append(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    log.write_all(crate::bench::title(target, regime, at).as_bytes())?;
    let repeat = samples.to_string();
    let mut args = vec!["run", target, "--bench", "--regime", regime.name()];
    if samples > 1 {
        args.extend(["--repeat", &repeat]);
    }
    Ok((spawn(&program, &args, log)?, path))
}

pub fn install(apk: &Path) -> io::Result<(Child, PathBuf)> {
    let apk = apk.canonicalize()?;
    let path = apk
        .to_str()
        .ok_or_else(|| io::Error::other("path is not UTF-8"))?;
    detached(&cli()?, &["install", path], "studio-install")
}

#[derive(Clone, Debug, PartialEq)]
pub struct Inspection {
    pub path: PathBuf,
    pub package: String,
    /// Lines printed by `aether doctor`, unchanged.
    pub checks: Vec<String>,
    pub signature: Vec<String>,
    /// Package recognised by `aether install --check`, or the refusal.
    pub admission: Result<String, String>,
}

fn capture(args: &[&str]) -> io::Result<(bool, Vec<String>)> {
    let out = Command::new(cli()?)
        .args(args)
        .stdin(Stdio::null())
        .output()?;
    let success = out.status.success();
    let mut text = String::from_utf8_lossy(&out.stdout);
    if !success && !out.stderr.is_empty() {
        text.to_mut().push_str(&String::from_utf8_lossy(&out.stderr));
    }
    Ok((
        success,
        text.lines()
            .map(clean)
            .filter(|l| !l.is_empty())
            .take(64)
            .collect(),
    ))
}

/// Static analysis only. Nothing from the APK runs.
pub fn inspect(apk: &Path) -> io::Result<Inspection> {
    let path = apk.canonicalize()?;
    if path
        .extension()
        .is_none_or(|e| !e.eq_ignore_ascii_case("apk"))
        || !path.is_file()
    {
        return Err(io::Error::other("choose an .apk file"));
    }
    let arg = path
        .to_str()
        .ok_or_else(|| io::Error::other("path is not UTF-8"))?;
    let (_, checks) = capture(&["doctor", arg])?;
    let (_, signature) = capture(&["inspect", "--signature", arg])?;
    let (admitted, reply) = capture(&["install", "--check", arg])?;
    let last = reply.into_iter().next_back().unwrap_or_default();
    Ok(Inspection {
        package: checks
            .iter()
            .find_map(|l| {
                l.split_once("pacote ")?
                    .1
                    .split(',')
                    .next()
                    .map(str::to_string)
            })
            .unwrap_or_default(),
        path,
        checks,
        signature,
        admission: if admitted { Ok(last) } else { Err(last) },
    })
}

/// Groups `aether test` accepts for the M05 executor.
pub const GROUPS: [&str; 8] = [
    "local",
    "baseline",
    "graphics",
    "visual-install",
    "sandbox",
    "reset",
    "pair",
    "custody",
];
pub fn run_group(group: &str) -> io::Result<(Child, PathBuf)> {
    if group != "m06" && !GROUPS.contains(&group) {
        return Err(io::Error::other("unknown group"));
    }
    detached(&cli()?, &["test", group], "studio-test")
}
pub fn plan() -> Vec<Planned> {
    capture_plan().unwrap_or_default()
}
fn capture_plan() -> io::Result<Vec<Planned>> {
    let out = Command::new(cli()?)
        .args(["test", "m06", "--list"])
        .stdin(Stdio::null())
        .output()?;
    Ok(parse_plan(&String::from_utf8_lossy(&out.stdout)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requests_reject_options_and_paths() {
        for bad in ["-l", "counter", "a.b;c", "../a.b", "a.b --hold"] {
            assert!(!package(bad), "{bad}");
        }
        assert!(package("dev.aether.probes.counter"));
        assert!(launch("--help", false).is_err());
        assert!(run_group("m06; rm").is_err());
        assert!(inspect(Path::new("/etc/hosts")).is_err());
    }
}
