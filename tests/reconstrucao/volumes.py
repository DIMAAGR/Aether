"""Observe ownership transitions in the real environment traversal."""
import unittest

from .selecao import ROOT, function, pilot


class Volumes(unittest.TestCase):
    def test_hold_once_and_release_on_error(self):
        source = (ROOT / "src/core/app/activity/visual/environment.rs").read_text()
        pilot(r"""
use std::{io::{self, ErrorKind}, sync::atomic::{AtomicUsize, Ordering::SeqCst}};
static CLONES: AtomicUsize = AtomicUsize::new(0);
static HELD: AtomicUsize = AtomicUsize::new(0);
static OPENED: AtomicUsize = AtomicUsize::new(0);
static MODE: AtomicUsize = AtomicUsize::new(0);
#[derive(Debug)]
struct File(String);
impl File {
    fn try_clone(&self) -> io::Result<Self> {
        CLONES.fetch_add(1, SeqCst);
        Ok(File(self.0.clone()))
    }
}
#[derive(Debug)]
struct Held(File);
impl Held {
    fn exclusive(file: File) -> io::Result<Self> {
        if MODE.load(SeqCst) == 2 && file.0 == "/data/volume" {
            return Err(ErrorKind::WouldBlock.into());
        }
        HELD.fetch_add(1, SeqCst);
        Ok(Self(file))
    }
}
impl Drop for Held {
    fn drop(&mut self) { HELD.fetch_sub(1, SeqCst); }
}
mod files {
    use super::*;
    pub fn open_directory(parent: &File, child: &[u8]) -> io::Result<File> {
        OPENED.fetch_add(1, SeqCst);
        let name = format!("{}/{}", parent.0, std::str::from_utf8(child).unwrap());
        match (MODE.load(SeqCst), name.as_str()) {
            (1, "/runtime") | (3, _) => Err(ErrorKind::NotFound.into()),
            (4, "/runtime/volume") => Err(ErrorKind::PermissionDenied.into()),
            _ => Ok(File(name)),
        }
    }
}
mod environment {
    use super::*;
""" + function(source, "hold_app") + r"""
}
fn main() {
    let root = File(String::new());
    let mut copies = Vec::new();
    for mode in 0..5 {
        MODE.store(mode, SeqCst);
        let result = environment::hold_app(&root);
        match mode {
            2 => assert_eq!(result.unwrap_err().kind(), ErrorKind::WouldBlock),
            4 => assert_eq!(result.unwrap_err().kind(), ErrorKind::PermissionDenied),
            _ => {
                let held = result.unwrap();
                let names: Vec<_> = held.iter().map(|entry| entry.0.0.as_str()).collect();
                let expected = match mode {
                    0 => vec!["/volume", "/runtime", "/runtime/volume", "/data", "/data/volume"],
                    1 => vec!["/volume", "/data", "/data/volume"],
                    _ => vec![],
                };
                assert_eq!(names, expected);
                assert_eq!(HELD.load(SeqCst), expected.len());
            }
        }
        assert_eq!(OPENED.swap(0, SeqCst), [5, 4, 5, 3, 3][mode]);
        assert_eq!(HELD.load(SeqCst), 0);
        copies.push(CLONES.swap(0, SeqCst));
    }
    println!("copies {copies:?}");
    assert_eq!(copies, [0; 5]);
}
""")
