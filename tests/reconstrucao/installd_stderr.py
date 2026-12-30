"""A closed diagnostics channel must not interrupt an installd transaction."""
import unittest

from .installd import protocol


class InstalldStderr(unittest.TestCase):
    def test_closed_stderr(self):
        protocol(r"""
fn main() {
    use std::{os::fd::OwnedFd, process::{Command, Stdio}};
    if let Some(case) = std::env::args().nth(1) {
        match case.as_str() {
            "create" | "delivery" => {
                let item = args("dev.fixture");
                let mut proof = if case == "delivery" {
                    let (peer, channel) = UnixStream::pair().unwrap();
                    drop(peer);
                    Some((item.package.clone(), channel))
                } else {
                    None
                };
                let result = create(&mut proof, &data(), &item);
                assert!(proof.is_none());
                result.status.unwrap();
                assert_eq!((result.ce_inode, result.de_inode), (55, 77));
            }
            "createUserData" | "destroyCeSnapshotsNotSpecified" => {
                let mut w = request();
                w.i32(-1).i32(0).i32(0);
                if case == "createUserData" { w.i32(2); }
                let reply = invoke(transaction(&case), AID_SYSTEM, &w, &[]);
                assert_eq!(reply, 0_i32.to_le_bytes());
            }
            _ => panic!("invalid case"),
        }
        return;
    }
    let mut failures = Vec::new();
    for case in ["create", "delivery", "createUserData", "destroyCeSnapshotsNotSpecified"] {
        let (peer, channel) = UnixStream::pair().unwrap();
        drop(peer);
        let status = Command::new(std::env::current_exe().unwrap())
            .arg(case).stderr(Stdio::from(OwnedFd::from(channel))).status().unwrap();
        if !status.success() { failures.push((case, status.code())); }
    }
    assert!(failures.is_empty(), "{failures:?}");
}
""")
