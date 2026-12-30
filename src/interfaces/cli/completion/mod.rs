//! Shell completion generation, explicit idempotent install/uninstall/status,
//! and the fast hidden `aether __complete` contextual engine.

use crate::interfaces::cli::exit;
use std::path::{Path, PathBuf};

mod bash;
pub(crate) mod context;
mod fish;
mod zsh;

const BEGIN: &str = "# >>> aether completion >>>";
const END: &str = "# <<< aether completion <<<";

pub(crate) fn run(args: &[String]) -> i32 {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["zsh"] => { print!("{}", zsh::SCRIPT); exit::OK }
        ["bash"] => { print!("{}", bash::SCRIPT); exit::OK }
        ["fish"] => { print!("{}", fish::SCRIPT); exit::OK }
        ["status"] => { show_status(); exit::OK }
        ["install", shell] => match install(shell) {
            Ok(path) => { println!("completion installed for {shell}: {}", path.display()); exit::OK }
            Err(e) => { eprintln!("completion install: {e}"); exit::USAGE }
        },
        ["uninstall", shell] => match uninstall(shell) {
            Ok(msg) => { println!("{msg}"); exit::OK }
            Err(e) => { eprintln!("completion uninstall: {e}"); exit::USAGE }
        },
        _ => {
            eprintln!("usage: aether completion <zsh|bash|fish> | install <shell> | uninstall <shell> | status");
            exit::USAGE
        }
    }
}

pub(crate) fn complete_command(args: &[String]) -> i32 {
    for cand in context::complete(args) {
        if cand.description.is_empty() {
            println!("{}", cand.value);
        } else {
            println!("{}\t{}", cand.value, cand.description);
        }
    }
    exit::OK
}

fn target_path(shell: &str) -> Result<(PathBuf, bool), String> {
    let home = std::env::home_dir()
        .filter(|p| p.is_absolute())
        .ok_or("HOME unavailable")?;
    match shell {
        "zsh" => Ok((home.join(".zshrc"), false)),
        "bash" => Ok((home.join(".bashrc"), false)),
        "fish" => Ok((home.join(".config/fish/completions/aether.fish"), true)),
        other => Err(format!("unsupported shell `{other}` (expected zsh, bash, or fish)")),
    }
}

fn install(shell: &str) -> Result<PathBuf, String> {
    let (path, dedicated) = target_path(shell)?;
    let script = match shell {
        "zsh" => zsh::SCRIPT,
        "bash" => bash::SCRIPT,
        "fish" => fish::SCRIPT,
        _ => unreachable!(),
    };
    if dedicated {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&path, format!("{BEGIN}\n{script}{END}\n")).map_err(|e| e.to_string())?;
        return Ok(path);
    }
    update_profile(&path, &format!("{BEGIN}\n{script}{END}\n")).map_err(|e| e.to_string())?;
    Ok(path)
}

fn update_profile(path: &Path, block: &str) -> std::io::Result<()> {
    use std::io::Write;
    match open_profile(path) {
        Ok(file) => rewrite_profile(file, path, |existing| replace_block(existing, block)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // NotFound may also mean a dangling symlink. Never create its target.
            std::fs::File::create_new(path)?.write_all(block.as_bytes())
        }
        Err(e) => Err(e),
    }
}

fn open_profile(path: &Path) -> std::io::Result<std::fs::File> {
    std::fs::File::options().read(true).write(true).open(path)
}

/// Bash and Zsh profiles may be symlinks managed by the user. Keep the
/// descriptor we read so a path replacement cannot redirect the write.
fn rewrite_profile(
    mut file: std::fs::File,
    path: &Path,
    edit: impl FnOnce(&str) -> String,
) -> std::io::Result<()> {
    use std::io::{self, Read, Seek, Write};
    use std::os::unix::fs::MetadataExt;
    let before = file.metadata()?;
    if !before.is_file() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut existing = String::new();
    file.read_to_string(&mut existing)?;
    let updated = edit(&existing);
    // Detect changes during preparation. This is not a lock against a
    // concurrent editor writing the same inode after this observation.
    let version = |m: &std::fs::Metadata| {
        (
            m.dev(), m.ino(), m.len(), m.mtime(), m.mtime_nsec(), m.ctime(), m.ctime_nsec(),
        )
    };
    if version(&before) != version(&path.metadata()?) {
        return Err(io::Error::other("shell profile changed while it was being edited"));
    }
    if existing != updated {
        file.rewind()?;
        file.write_all(updated.as_bytes())?;
        file.set_len(updated.len() as u64)?;
    }
    Ok(())
}

fn uninstall(shell: &str) -> Result<String, String> {
    let (path, dedicated) = target_path(shell)?;
    if !path.exists() {
        return Ok(format!("completion not installed for {shell}"));
    }
    if dedicated {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
        return Ok(format!("completion removed for {shell}: {}", path.display()));
    }
    let existing = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    // A profile without the block may be read-only. Only a removal opens it
    // to write, and reads it again through the descriptor that it writes.
    if strip_block(&existing).is_none() {
        return Ok(format!("no managed completion block found in {}", path.display()));
    }
    open_profile(&path)
        .and_then(|file| {
            rewrite_profile(file, &path, |text| {
                strip_block(text).unwrap_or_else(|| text.to_owned())
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(format!("completion removed for {shell}: {}", path.display()))
}

fn show_status() {
    for shell in ["zsh", "bash", "fish"] {
        let Ok((path, dedicated)) = target_path(shell) else {
            println!("{shell}: unavailable");
            continue;
        };
        let installed = if dedicated {
            path.is_file()
        } else {
            std::fs::read_to_string(&path)
                .ok()
                .is_some_and(|text| text.contains(BEGIN) && text.contains(END))
        };
        println!(
            "{shell}: {} ({})",
            if installed { "installed" } else { "not installed" },
            path.display()
        );
    }
}

fn replace_block(existing: &str, block: &str) -> String {
    if let Some(stripped) = strip_block(existing) {
        let sep = if stripped.is_empty() || stripped.ends_with('\n') { "" } else { "\n" };
        format!("{stripped}{sep}{block}")
    } else {
        let sep = if existing.is_empty() || existing.ends_with('\n') { "" } else { "\n" };
        format!("{existing}{sep}{block}")
    }
}

fn strip_block(existing: &str) -> Option<String> {
    let start = existing.find(BEGIN)?;
    let rest = &existing[start..];
    let end_rel = rest.find(END)?;
    let end = start + end_rel + END.len();
    let end = if existing.as_bytes().get(end) == Some(&b'\n') { end + 1 } else { end };
    let mut out = String::with_capacity(existing.len());
    out.push_str(&existing[..start]);
    out.push_str(&existing[end..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn managed_block_install_is_idempotent_and_reversible() {
        let orig = "export PATH=/opt/bin:$PATH\n";
        let block = format!("{BEGIN}\n# body\n{END}\n");
        let once = replace_block(orig, &block);
        let twice = replace_block(&once, &block);
        assert_eq!(once, twice);
        assert_eq!(strip_block(&twice).as_deref(), Some(orig));
    }

    #[test]
    fn completion_context_suggests_valid_continuations() {
        let top = context::complete(&["".into()]);
        assert!(top.iter().any(|c| c.value == "run"));
        assert!(top.iter().any(|c| c.value == "profile"));
        assert!(top.iter().any(|c| c.value == "benchmark"));

        let regimes = context::complete(&["run".into(), "uptodown".into(), "on".into(), "q".into()]);
        assert_eq!(regimes.iter().map(|c| c.value.as_str()).collect::<Vec<_>>(), vec!["quickcore"]);

        let after_with = context::complete(&["run".into(), "uptodown".into(), "with".into(), "mem".into()]);
        assert!(after_with.iter().any(|c| c.value == "memory profiling"));
        assert!(after_with.iter().any(|c| c.value == "memory mapping profiling"));

        let after_and = context::complete(&["run".into(), "uptodown".into(), "with".into(), "memory profiling".into(), "and".into(), "ex".into()]);
        assert!(after_and.iter().any(|c| c.value == "export as html"));
        assert!(after_and.iter().any(|c| c.value == "export as json"));
    }
}
