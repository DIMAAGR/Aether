"""AET-245. Binder owns the common exception suffix, never the refusal decision."""
import unittest
from .common_adapters import ANDROID, AUTHORITY, item
from .constant_modules import pilot


BINDER = ANDROID / "binder"
SOURCE = BINDER / "refusal.rs"


class BinderWriter(unittest.TestCase):
    def test_exception_header(self):
        wire = BINDER / "wire.rs"
        pilot(f'#[path="{wire}"] mod wire;\n' + r"""
const TYPE_FD: u32 = 0x66642a85;
fn main() {
    for (code, message) in [(-1i32, ""), (-5, "ab"), (-8, "é🙂"), (-9, "a\0b")] {
        let mut out = wire::Writer::default();
        out.i32(73).exception_header(code, message).i32(91);
        let units: Vec<u16> = message.encode_utf16().collect();
        let mut expected = 73i32.to_le_bytes().to_vec();
        expected.extend(code.to_le_bytes());
        expected.extend((units.len() as i32).to_le_bytes());
        for u in units { expected.extend(u.to_le_bytes()); }
        expected.extend([0, 0]);
        while expected.len() % 4 != 0 { expected.push(0); }
        expected.extend(0i32.to_le_bytes());
        expected.extend(91i32.to_le_bytes());
        assert_eq!(out.bytes, expected);
    }
}
""")

    def test_owner(self):
        self.assertIn("pub(crate) mod refusal;", (BINDER / "mod.rs").read_text())
        transport = (AUTHORITY / "transport.rs").read_text()
        self.assertNotIn("fn write_refusal(", transport)
        self.assertIn("crate::android::binder::refusal::", transport)
        for leaf in ("grants/prompt", "documents/permissions", "documents/protocol",
                     "package_installer/installer", "media/cursor"):
            source = (AUTHORITY / (leaf+".rs")).read_text()
            self.assertEqual(source.count("crate::android::binder::refusal::write_refusal("), 1, leaf)
        owner = SOURCE.read_text()
        self.assertNotIn("authority::", owner)
        self.assertNotIn("reason", item(owner, "report_refusal"))
        for name in ("write_refusal", "reject"):
            self.assertEqual(item(owner, name).count(".exception_header("), 1)
        header = item((BINDER / "wire.rs").read_text(), "exception_header")
        self.assertEqual(header.count("string(reason)"), 1)

    def test_io(self):
        self.assertTrue(SOURCE.is_file(), "missing common I/O diagnostic")
        source = SOURCE.read_text()
        self.assertNotIn("{error}", source)
        self.assertNotIn("{error:", source)
        self.assertEqual(item(source, "report_io").count(".kind()"), 1)
        self.assertNotIn("fn report_io(", (AUTHORITY / "transport.rs").read_text())

    def test_records(self):
        # The raw bytes and the two distinct diagnostics must agree even
        # when both writes fail. Use the production codec, no Android boot.
        self.assertTrue(SOURCE.is_file(), "missing shared writer")
        codec = (BINDER / "wire.rs").read_text().split("#[cfg(test)]")[0]
        source = SOURCE.read_text().replace("std::io::stderr()", "crate::Sink")
        pilot(r"""
const TYPE_FD:u32=0x66642a85;
mod wire {
""" + codec + r"""
}
use std::sync::{Mutex,atomic::{AtomicBool,Ordering::Relaxed}};
static LOG:Mutex<Vec<u8>>=Mutex::new(Vec::new());
static BROKEN:AtomicBool=AtomicBool::new(false);
struct Sink;
impl std::io::Write for Sink {
    fn write(&mut self,b:&[u8])->std::io::Result<usize>{
        if BROKEN.load(Relaxed){return Err(std::io::ErrorKind::BrokenPipe.into())}
        LOG.lock().unwrap().extend_from_slice(b);Ok(b.len())
    }
    fn flush(&mut self)->std::io::Result<()>{Ok(())}
}
mod refusal {
""" + source + r"""
}
fn main() {
    let io=std::io::Error::other("private\nsubject");
    refusal::report_io("media-watch",&io);
    refusal::report_io("window-first-draw",&io);
    refusal::report_io("untrusted\nvalue",&io);
    assert_eq!(std::mem::take(&mut *LOG.lock().unwrap()),concat!(
      "level=WARN event=activity.io operation=media-watch kind=Other\n",
      "level=WARN event=binder.io operation=window-first-draw kind=Other\n",
      "level=WARN event=binder.io operation=unknown kind=Other\n"
    ).as_bytes());
    for label in ["display-manager","window-manager","window-session","facades","package-authority",
                  "locale","media","document-grant","permissionmgr","documents","activity","installer",
                  "uimode","broadcast","provider","cover","bad\nfield"] {
        let event=match label {
            "display-manager"|"window-manager"|"window-session"|"facades"|"package-authority"=>"binder",
            _=>"activity",
        };
        let shown=if label.contains('\n') {"unknown"} else {label};
        for fail in [false,true] {
            BROKEN.store(fail,Relaxed);
            let mut w=wire::Writer::default();
            refusal::write_refusal(&mut w,label,321,-1,"a\nb");
            assert_eq!(w.bytes,[255,255,255,255,3,0,0,0,97,0,10,0,98,0,0,0,0,0,0,0]);
            refusal::notice(label,322);
            let mut expected=format!("level=WARN event={event}.refused service={shown} code=321 exception=-1\n");
            expected+=&format!("level=WARN event=binder.unanswered service={shown} code=322\n");
            if fail {expected.clear();}
            assert_eq!(std::mem::take(&mut *LOG.lock().unwrap()),expected.as_bytes());
        }
    }
}
""")
