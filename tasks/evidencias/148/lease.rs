// Standalone macOS integration check. Use the same advisory directory lock
// as a pre-reservation client, without changing any installed contents.
use std::{
    fs::{self, File, TryLockError},
    io::{self, BufRead, BufReader},
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const CLI: &str = "target/release/aether";
fn resolve() -> io::Result<bool> {
    Ok(Command::new(CLI)
        .args(["resolve", "counter"])
        .status()?
        .success())
}
fn main() -> io::Result<()> {
    let root = PathBuf::from("target/differential").canonicalize()?;
    let volume = File::open("essentials/apps/installed-dev.aether.probes.counter/volume")?;
    assert!(resolve()?);
    volume.try_lock().unwrap();
    let blocked = !resolve()?;
    volume.unlock()?;
    assert!(blocked);
    assert!(resolve()?);
    let mut child = Command::new(CLI)
        .args(["run", "counter", "-l", "--hold", "4"])
        .stdout(Stdio::piped())
        .spawn()?;
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    let mut session = None;
    while output.read_line(&mut line)? > 0 {
        print!("{line}");
        if let Some(name) = line.trim_end().strip_prefix("evidência ") {
            let dir = PathBuf::from(name);
            if dir.parent() == Some(&root)
                && dir
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("activity-")
            {
                session = Some(dir);
                break;
            }
        }
        line.clear();
    }
    let drain = thread::spawn(move || io::copy(&mut output, &mut io::stdout()));
    let deadline = Instant::now() + Duration::from_secs(90);
    let mut visible = false;
    let mut probes = 0;
    let mut gaps = 0;
    let mut cli_blocked = false;
    if let Some(dir) = session {
        while Instant::now() < deadline && child.try_wait()?.is_none() {
            match volume.try_lock() {
                Err(TryLockError::WouldBlock) => probes += 1,
                Ok(()) => {
                    volume.unlock()?;
                    gaps += 1;
                }
                Err(TryLockError::Error(e)) => return Err(e),
            }
            if fs::read_to_string(dir.join("activity-probe.stdout"))
                .is_ok_and(|s| s.lines().any(|v| v.starts_with("visual: observing ")))
            {
                visible = true;
                cli_blocked = !resolve()?;
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
    let status = child.wait()?;
    drain.join().unwrap()?;
    volume.try_lock().unwrap();
    volume.unlock()?;
    let released = resolve()?;
    println!(
        r#"{{"legacy_blocked":{blocked},"samples":{probes},"gaps":{gaps},"visible":{visible},"cli_blocked":{cli_blocked},"released":{released}}}"#
    );
    assert!(status.success() && probes > 0 && gaps == 0 && visible && cli_blocked && released);
    Ok(())
}
