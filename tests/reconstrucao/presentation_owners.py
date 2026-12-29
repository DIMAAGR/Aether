"""AET-250. Keep the frozen presentation cases and exercise receipt framing in isolation."""
import re
import unittest

from .selecao import ROOT, pilot

PARENT = ROOT / "src/subsystems/android/display/surface_flinger/presentation.rs"
FOLDER = PARENT.with_suffix("")
OWNERS = {
    "control": "resize covered admission next_serial release_hidden authorize check",
    "pacing": "shown_alone frames_ahead enable_backpressure enqueue_charged takes_next",
    "receipts": "confirm_frame drain_receipt message release release_id drain_offer",
    "metrics": "timing stats offer readable show_whole",
    "coordinator": "base_format release_retired_dialog present_visible present_next",
    "events": "keyboard gesture wheel",
}


def body(src, name):
    match = re.search(rf"^( *)[^\n]*?\bfn {name}\(.*?^\1}}", src, re.S | re.M)
    if not match:
        raise AssertionError(name)
    return match[0].lstrip().removeprefix("pub(super) ")


class PresentationOwners(unittest.TestCase):
    def test_boundaries(self):
        facade = PARENT.read_text()
        self.assertFalse((FOLDER / "mod.rs").exists())
        for child in ("input", "panel", *OWNERS):
            self.assertEqual(facade.count(f"mod {child};"), 1, child)
        texts = {key: (FOLDER / f"{key}.rs").read_text() for key in OWNERS}
        for key, names in OWNERS.items():
            for name in names.split():
                # The inline suite has its own message(q, value) fixture.
                regex = rf"\bfn {name}\(" + (r"&mut self," if name == "message" else "")
                self.assertIsNone(re.search(regex, facade), name)
                self.assertEqual([k for k, s in texts.items() if re.search(regex, s)], [key])
        for key, prefix in (("pacing", "super::super::SharedSlot"),
                            ("metrics", "super::super::app_layers::Message")):
            self.assertIn(prefix, texts[key])
        for key in ("metrics", "receipts"):
            self.assertIn("super::super::super::vsync::max_acquired_buffers", texts[key])
        for name in ("present_visible", "release_hidden", "enqueue_charged", "stats"):
            self.assertIn(f"pub(in super::super) fn {name}(", "\n".join(texts.values()))

    def test_frozen(self):
        ledger = ROOT / "docs/research/reconstrucao/legado.tsv"
        path = PARENT.relative_to(ROOT).as_posix()
        names = [row.split("\t")[2] for row in ledger.read_text().splitlines()
                 if row.startswith(path + "\t")]
        self.assertEqual(len(names), 41)
        parent = PARENT.read_text()
        found = re.findall(r"#\[test\]\s*fn (\w+)\(", parent)
        self.assertCountEqual(found, names)
        self.assertEqual(found[-1], "accents_repeats_and_the_wheel_use_android_events")
        self.assertEqual(parent.count("#[cfg(test)]\n    fn enqueue("), 1)
        # Keep every free test in the parent, also the ones preceding mod tests.
        frozen = parent[parent.index("#[test]"):]
        self.assertEqual(frozen.count("fn message(q: &mut Queue, value: i64)"), 1)
        self.assertIsNone(re.search(r"(?m)^impl |^fn (?:gesture|keyboard|wheel)\(", frozen))
        for key in OWNERS:
            self.assertNotIn("#[test]", (FOLDER / f"{key}.rs").read_text())

    def test_receipt(self):
        def load(key):
            path = FOLDER / (key + ".rs")
            return (path if path.exists() else PARENT).read_text()

        state = PARENT.read_text()
        control, receipts = load("control"), load("receipts")
        flags = "\n".join(next(line for line in state.splitlines()
                               if line.startswith("const " + key + ":")) for key in ("READ", "MIXES"))
        tag = next(line for line in (FOLDER / "panel/mod.rs").read_text().splitlines()
                   if "const TAG:" in line)
        pilot(r"""
use std::{collections::VecDeque, io::{self, Read, ErrorKind}};
struct UnixStream(VecDeque<u8>,bool);
impl Read for UnixStream {
    fn read(&mut self,out:&mut [u8])->io::Result<usize>{
        if self.0.is_empty() && !self.1 {return Err(ErrorKind::WouldBlock.into())}
        self.0.read(out)
    }
}
struct Ahead {serial:u32}
#[derive(Default)]
struct Queue {
    receipt:[u8;8], filled:usize, serial:u32, mixes:bool, in_flight:Option<i64>,
    redraw:bool, frames:Vec<u8>, ahead:Vec<Ahead>, forgotten:Vec<u32>,
}
""" + flags + "\nmod panel {" + tag + "}\n" + body(receipts, "read")
              + "\n" + body(control, "next_serial")
              + "\nimpl Queue {\n" + body(control, "offers_image")
              + "\n" + body(receipts, "message") + "\n" + body(receipts, "receipt") + r"""
}
fn main(){
    for split in 1..8{
        let old=41_i64.to_le_bytes();
        let mut q=Queue{serial:41,in_flight:Some(6),frames:vec![7],..Default::default()};
        let mut socket=UnixStream(old[..split].iter().copied().collect(),false);
        assert_eq!(q.receipt(&mut socket).unwrap(),None);assert_eq!(q.filled,split);
        q.serial=next_serial(q.serial,1).unwrap();assert_eq!(q.serial,42);
        socket.0.extend(&old[split..]);
        for value in [MIXES,panel::TAG|41,READ|42,42]{socket.0.extend(value.to_le_bytes());}
        assert_eq!(q.receipt(&mut socket).unwrap_err().kind(),ErrorKind::InvalidData);
        assert_eq!((q.filled,q.serial,q.in_flight),(0,42,Some(6)));
        assert_eq!(q.receipt(&mut socket).unwrap(),Some(panel::TAG|41));assert!(q.mixes);
        assert_eq!(q.receipt(&mut socket).unwrap(),Some(READ|42));
        assert_eq!(q.receipt(&mut socket).unwrap(),Some(42));
        assert_eq!(q.frames,[7]);assert_eq!(q.in_flight,Some(6));
        q.forgotten.push(41);
        socket.0.extend(old);
        assert_eq!(q.receipt(&mut socket).unwrap(),Some(41));
        socket.0.extend(&old[..split]);socket.1=true;
        assert_eq!(q.receipt(&mut socket).unwrap_err().kind(),ErrorKind::UnexpectedEof);
    }
    assert!(next_serial(u32::MAX,1).is_err());
    println!("7 splits, stale base rejected, panel and read distinct, EOF incomplete");
}
""")
        self.assertTrue((FOLDER / "receipts.rs").is_file())
