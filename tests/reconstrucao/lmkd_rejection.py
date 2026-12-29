"""Exercise only LMKD dispatch and its real parser with synthetic packets."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from .selecao import ROOT


def program():
    owner = ROOT / "src/subsystems/android/lmkd"
    clients = (owner / "clients.rs").read_text()
    protocol = (owner / "protocol.rs").read_text()
    registry = (owner / "registry.rs").read_text()
    limits = "\n".join(line for line in registry.splitlines()
                       if line.startswith(("pub(super) const MIN_ADJ:", "pub(super) const MAX_ADJ:")))
    return r"""
#![allow(dead_code)]
use std::{collections::VecDeque, io};
mod protocol {
""" + limits + protocol[protocol.index("const TARGET:"):protocol.index("pub(super) fn killed(")] + r"""
}
use protocol::{BootStatus, Priority, Request};
struct Packet { count: usize }
struct Stream(VecDeque<io::Result<Option<Vec<u8>>>>);
impl Stream {
    fn receive(&mut self, buffer: &mut [u8], peek: bool) -> io::Result<Option<Packet>> {
        assert!(!peek);
        Ok(self.0.pop_front().unwrap()?.map(|bytes| {
            buffer[..bytes.len()].copy_from_slice(&bytes);
            Packet { count: bytes.len() }
        }))
    }
}
struct Client { pid: u32, events: u8, stream: Stream }
struct Registry;
impl Registry {
    fn remove(&self, _: i32, _: u32) -> Result<(), ()> { panic!() }
    fn purge(&self, _: u32) { panic!() }
    fn kill_count(&self, _: i32, _: i32) -> i32 { panic!() }
}
struct Service {
    clients: Vec<Client>, monitoring: bool, boot_handled: bool, registry: Registry,
    reader: Option<()>, domain: (), settings: (),
}
impl Service {
    fn shared(&self) -> &Self { self }
    fn drop_client(&mut self, index: usize) { self.clients.remove(index); }
    fn set_targets(&mut self, _: Vec<(i32,i32)>) { panic!() }
    fn prioritize(&mut self, _: Priority, _: u32) { panic!() }
    fn load_settings(_: &(), _: Option<&()>) { panic!() }
    fn booted(&self) -> bool { panic!() }
    fn reply(&self, _: usize, _: &[u8]) { panic!() }
""" + clients[clients.index("    pub(super) fn command("):clients.index("    pub(super) fn reply(")].replace(
        "pub(super) fn command", "fn command") + r"""
}
fn main() {
    let mut service = Service {
        clients: vec![Client { pid: 93571, events: 0, stream: Stream(VecDeque::from([
            Ok(Some(b"xyz".to_vec())),
            Ok(Some(vec![0xbd; protocol::MAX_REQUEST])),
            Ok(Some(vec![0,0,0,5,0,0,0,2])),
            Err(io::ErrorKind::WouldBlock.into()),
            Ok(Some(vec![0,0,0,5,0,0,0,1,0xfc])),
            Ok(None),
        ])) }],
        monitoring: false, boot_handled: false, registry: Registry, reader: None,
        domain: (), settings: (),
    };
    for events in [0,0,0,0,2] {
        service.command(0);
        assert_eq!(service.clients[0].events, events);
        assert!(!service.monitoring && !service.boot_handled);
    }
    service.command(0);
    assert!(service.clients.is_empty());
}
"""


class LmkdRejection(unittest.TestCase):
    def run_child(self, stderr):
        with tempfile.TemporaryDirectory() as directory:
            Path(directory, "main.rs").write_text(program())
            subprocess.run(["rustc", "--edition", "2024", "main.rs"], cwd=directory, check=True)
            child = subprocess.run(["./main"], cwd=directory, stdout=subprocess.PIPE, stderr=stderr)
            self.assertEqual(child.returncode, 0)
            self.assertEqual(child.stdout, b"")
            return child.stderr

    def test_invalid_packet(self):
        self.assertEqual(self.run_child(subprocess.PIPE),
                         b"level=WARN event=lmkd.ignored bytes=3\n"
                         b"level=WARN event=lmkd.ignored bytes=52\n"
                         b"level=WARN event=lmkd.ignored bytes=8\n")

    def test_closed_stderr(self):
        read, write = os.pipe()
        os.close(read)
        with os.fdopen(write, "wb") as broken:
            self.run_child(broken)
