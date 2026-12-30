"""Activity launch process selection before shared-library projection."""

import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot


class LaunchProcess(unittest.TestCase):
    def test_process_and_providers(self):
        source = (ROOT / "src/subsystems/android/activity/authority/opening.rs").read_text()
        profile = source.index("        let profile = self.profile", source.index("fn serve_visual("))
        begin = source.index("\n", profile) + 1
        end = source.index("        if let Some(resolved)", begin)
        pilot(FRESH_COUNTER + r'''
use std::{cell::Cell, io};

struct Packages { calls: Cell<usize> }
impl Packages {
    fn providers_in(&self, app: &u32, process: &str) -> io::Result<u32> {
        assert_eq!(*app, 17);
        self.calls.set(self.calls.get() + 1);
        match process {
            "pkg:worker" | "pkg:longer_than_the_buffer_for_the_main_process" => Ok(23),
            "pkg:denied" => Err(io::ErrorKind::PermissionDenied.into()),
            _ => panic!("unexpected provider lookup"),
        }
    }
}
struct Component { process_name: Option<String> }
struct Info { component: Component }
struct Launch { info: Info }
struct Bind { info: u32, process_name: String, providers: u32 }
struct Start { packages: Option<Packages>, launch: Launch, bind: Bind }
impl Start {
    fn select(&mut self) -> io::Result<()> {
''' + source[begin:end] + r'''
        Ok(())
    }
}
fn run(name: Option<&str>, connected: bool, error: Option<io::ErrorKind>, calls: usize) -> usize {
    let mut process_name = String::with_capacity(16);
    process_name.push_str("pkg");
    let mut start = Start {
        bind: Bind { info: 17, process_name, providers: 11 },
        packages: connected.then(|| Packages { calls: Cell::new(0) }),
        launch: Launch { info: Info { component: Component { process_name: name.map(String::from) } } },
    };
    let buffer = start.bind.process_name.as_ptr();
    let before = FRESH.load(Relaxed);
    let result = start.select();
    let fresh = FRESH.load(Relaxed) - before;
    assert_eq!(result.err().map(|e| e.kind()), error);
    assert_eq!(start.launch.info.component.process_name.as_deref(), name);
    assert_eq!(start.packages.map_or(0, |p| p.calls.get()), calls);
    if error.is_none() {
        let expected = name.unwrap_or("pkg");
        assert_eq!(start.bind.process_name, expected);
        assert_eq!(start.bind.providers, if calls == 0 { 11 } else { 23 });
        if expected.len() <= 16 && fresh == 0 {
            assert_eq!(start.bind.process_name.as_ptr(), buffer);
        }
    }
    fresh
}
fn main() {
    for name in [None, Some("pkg"), Some("pkg:worker")] {
        run(name, false, Some(io::ErrorKind::NotConnected), 0);
    }
    run(Some("pkg:longer_than_the_buffer_for_the_main_process"), true, None, 1);
    let counts = [
        run(None, true, None, 0),
        run(Some("pkg"), true, None, 0),
        run(Some("pkg:worker"), true, None, 1),
        run(Some("pkg:denied"), true, Some(io::ErrorKind::PermissionDenied), 1),
    ];
    assert_eq!(counts, [0; 4]);
}
''')
