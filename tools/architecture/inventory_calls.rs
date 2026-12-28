//! Physical coverage complements the feature-selected dependency graph.
//! The CLI, inactive alternatives and unreferenced source files also belong
//! in a review. Keep this separate from claims about reachable code.
use super::calls::Mode;
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

pub(super) fn run(root: &Path, mut out: impl Write, mode: Mode) -> io::Result<()> {
    let mut paths = Vec::new();
    let mut pending = vec![root.to_owned()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let path = entry.path();
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "rs") {
                paths.push(path);
            }
        }
    }
    paths.sort_unstable();
    for path in paths {
        let label = path
            .strip_prefix(root)
            .unwrap()
            .to_str()
            .filter(|s| !s.contains(['\n', '\r', '\t']))
            .ok_or(io::ErrorKind::InvalidData)?;
        let source = fs::read_to_string(&path)?;
        let file = syn::parse_file(&source)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("{label}: {e}")))?;
        writeln!(out, "{}-file\t{label}\t{}", mode.prefix(), source.len())?;
        for row in super::calls::report(label, &file, mode) {
            writeln!(out, "{row}")?;
        }
    }
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn includes_binary_and_unselected_files_without_following_links() -> io::Result<()> {
        use std::{fs, os::unix::fs::symlink};
        let root = std::env::temp_dir().join(format!("call-inventory-{}", std::process::id()));
        fs::create_dir(&root)?;
        struct Scratch(std::path::PathBuf);
        impl Drop for Scratch {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let dir = Scratch(root);
        let root = &dir.0;
        fs::create_dir(root.join("cold"))?;
        fs::write(root.join("lib.rs"), "fn read() { f(); f(); }")?;
        fs::write(root.join("main.rs"), "fn main() { bin(); }")?;
        fs::write(root.join("cold/path.rs"), "fn cold() {}")?;
        symlink(root, root.join("cycle"))?;
        let mut data = Vec::new();
        run(root, &mut data, Mode::Calls)?;
        let report = String::from_utf8(data).unwrap();
        assert_eq!(
            report
                .lines()
                .filter(|s| s.starts_with("call-function\t"))
                .count(),
            3
        );
        assert!(report.contains("call-repeat\tlib.rs\t"));
        assert!(report.contains("call-function\tmain.rs\t"));
        assert!(report.contains("call-function\tcold/path.rs\t"));
        fs::write(root.join("bad.rs"), "mod ??")?;
        assert!(run(root, io::sink(), Mode::Calls).is_err());
        Ok(())
    }
}
