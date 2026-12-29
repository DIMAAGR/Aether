"""T17. Feed typed observations to a fixed sink, never a live mapping."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot

SRC = ROOT / "src"
TEXT = SRC / "shared/protection_display.rs"


def run(main):
    elf = (SRC / "subsystems/execution/elf/mod.rs").read_text()
    host = (SRC / "platforms/macos/memory/protection.rs").read_text()
    elf = elf[elf.index("/// Permissões pedidas"):elf.index("/// Um `PT_LOAD` validado")]
    host = host[host.index("/// Proteção observada"):host.index("\n}\n", host.index("impl std::fmt::Display for Region"))+3]
    helper = f'mod shared {{ #[path="{TEXT}"] pub mod protection_display; }}' if TEXT.exists() else ""
    pilot(FRESH_COUNTER + helper + "\nuse std::{fmt::{self,Write},ops::Range};\n" +
          elf + host + r"""
#[derive(Default)]
struct Sink { buf:[u8;3], pos:usize, calls:usize, fail:bool }
impl Write for Sink {
    fn write_str(&mut self,s:&str)->fmt::Result {
        self.calls+=1;
        if self.fail { return Err(fmt::Error) }
        self.buf[self.pos..self.pos+s.len()].copy_from_slice(s.as_bytes());
        self.pos+=s.len();
        Ok(())
    }
}
fn check(value:impl fmt::Display, expected:&str) {
    let mut out=Sink::default();
    FRESH.store(0,Relaxed);
    write!(out,"{value}").unwrap();
    assert_eq!(FRESH.load(Relaxed),0);
    assert_eq!(out.buf,expected.as_bytes());
    assert_eq!(out.calls,1);
    out.calls=0;out.fail=true;
    assert!(write!(out,"{value}").is_err());
    assert_eq!(out.calls,1);
}
fn main(){
""" + main + "\n}")


class ProtectionDisplay(unittest.TestCase):
    def test_output(self):
        run(r"""
        for s in ["---","--x","-w-","-wx","r--","r-x","rw-","rwx"] {
            let [read,write,execute]=[s.contains('r'),s.contains('w'),s.contains('x')];
            check(ObservedProtection{read,write,execute},s);
            check(SegmentFlags{read,write,execute},s);
        }
        """)

    def test_effective(self):
        run(r"""
        let protection=ObservedProtection{read:true,write:true,execute:true};
        for (jit,text) in [(true,"r-x"),(false,"rwx")] {
            let region=Region{range:0..0x4000,protection,jit};
            assert!(region.protection.violates_wx());
            assert_eq!(region.effective_protection().violates_wx(),!jit);
            assert_eq!(region.protection.to_string(),"rwx");
            assert_eq!(region.to_string(),format!("+0x00000..+0x04000 {text}"));
        }
        """)

    def test_pure(self):
        source = TEXT.read_text()
        self.assertIn("const fn", source)
        for name in ("crate::", "unsafe", "impl From", "dyn ", "String", "Vec<"):
            self.assertNotIn(name, source)
        for path in ("subsystems/execution/elf/mod.rs", "platforms/macos/memory/protection.rs"):
            self.assertEqual((SRC / path).read_text().count("crate::shared::protection_display::"), 1)
