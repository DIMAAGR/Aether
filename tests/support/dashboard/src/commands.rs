use crate::{journal::*, sources::*};
use serde_json::json;
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
    process::{Command, Stdio},
};
pub fn publish(args: &[String]) -> io::Result<()> {
    let [action, task, opts @ ..] = args else {
        return Err(io::Error::other("task start|progress|finish AET-NNN"));
    };
    if !matches!(action.as_str(), "start" | "progress" | "finish")
        || !tasks().iter().any(|r| &r.key == task)
        || opts.len() % 2 != 0
    {
        return Err(io::Error::other("ação ou tarefa inválida"));
    }
    let mut event = json!({"task":task,"at":now(),"event":action,"agent":std::env::var("AETHER_AGENT").unwrap_or_else(|_|"local".into())});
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
