"""Exact controls for the private R/D fixture, never a timing run."""
from dataclasses import replace
from pathlib import Path
import re
import tempfile
import unittest


class TracesReferenceContract(unittest.TestCase):
    def test_sources(self):
        from . import traces_reference as api
        files = api.sources()
        self.assertEqual(files, api.sources())
        self.assertEqual(files["stages.rs"], api.STAGES.read_bytes())
        self.assertIn(b"sid.strip_suffix(&[0])", files["decision.rs"])
        self.assertNotIn(b"PeerIdentity", files["decision.rs"])
        self.assertNotIn(b"static LOADS:", files["main.rs"])
        for name in files:
            with self.assertRaises(ValueError):
                api.validate({**files, name: files[name] + b"\n"})
        with self.assertRaises(ValueError):
            api.validate({**files, "other.rs": b""})

    def test_decisions(self):
        from . import traces_reference as api
        with tempfile.TemporaryDirectory() as tmp:
            for mode, loads in (("R", 0), ("D", 6)):
                self.assertEqual(api.sentinel(Path(tmp), mode),
                                 f"100000 calls=6 loads={loads}\n".encode())

    def test_artifacts(self):
        from . import traces_reference as api
        with tempfile.TemporaryDirectory() as tmp:
            reference, off = (api.artifact(Path(tmp), mode) for mode in ("R", "D"))
            self.assertEqual(reference.source, off.source)
            self.assertNotEqual(reference.binary, off.binary)
            api.inspect("R", reference)
            api.inspect("D", off)
            lines = off.code.splitlines()
            before = next(i for i, line in enumerate(lines) if "\tstrb\t" in line)
            load = next(i-1 for i, line in enumerate(lines)
                        if re.search(r"\tcmp\tx\d+, #0x2$", line) and "\tb.lo\t" in lines[i+1])
            # Simulate moving the actual load ahead of the store, retaining
            # its symbol, IR and other instructions as negative controls.
            lines.insert(before, lines.pop(load))
            hoisted = replace(off, code="\n".join(lines))
            for mode, fake in (("D", reference), ("R", off),
                               ("D", hoisted), ("D", replace(off, code=off.code.replace("tbnz", "tbz"))),
                               ("D", replace(off, code=reference.code)),
                               ("D", replace(off, ir=reference.ir)),
                               ("D", replace(off, symbols="")),
                               ("R", replace(reference, dependencies=off.dependencies)),
                               ("R", replace(reference, code=off.code))):
                with self.assertRaises(ValueError):
                    api.inspect(mode, fake)
