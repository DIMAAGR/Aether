"""AET-241. Keep the Mac resolver path fixed and return the unparsed read result."""
import unittest

from .selecao import ROOT, function, pilot


class HostResolver(unittest.TestCase):
    def test_fixed_source(self):
        inet = (ROOT / "src/platforms/macos/inet.rs").read_text()
        method = function(inet, "resolver_config")
        pilot(r'''
use std::cell::Cell;
use std::io;

thread_local! {
    static CALLS: Cell<usize> = const { Cell::new(0) };
    static ERROR: Cell<i32> = const { Cell::new(0) };
}
const TEXT: &str = "# fixture\r\n  nameserver 127.0.0.1\nsearch example.invalid\n";

mod host {
    use super::*;
    mod std {
        pub mod fs {
            use super::super::*;
            pub fn read_to_string(path: &str) -> io::Result<String> {
                assert_eq!(path, "/etc/resolv.conf");
                CALLS.set(CALLS.get() + 1);
                match ERROR.get() {
                    0 => Ok(TEXT.into()),
                    -1 => Err(io::ErrorKind::InvalidData.into()),
                    code => Err(io::Error::from_raw_os_error(code)),
                }
            }
        }
    }
''' + method + r'''
}

fn main() {
    for code in [0, 2, 13, -1, 0] {
        ERROR.set(code);
        let answer = host::resolver_config();
        match code {
            0 => assert_eq!(answer.unwrap(), TEXT),
            -1 => assert_eq!(answer.unwrap_err().kind(), io::ErrorKind::InvalidData),
            _ => assert_eq!(answer.unwrap_err().raw_os_error(), Some(code)),
        }
        assert_eq!(CALLS.replace(0), 1);
    }
}
''')
