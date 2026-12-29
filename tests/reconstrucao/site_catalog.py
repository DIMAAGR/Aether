"""Synthetic receipts only, without reading a checkout or launching Cargo."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

from tools.architecture import governance


ROOTS = {"lib": "src/lib.rs", "bin": "src/main.rs", "admin": "interfaces/admin/src/lib.rs",
         "studio": "interfaces/studio/src/main.rs", "settings": "interfaces/settings/src/main.rs"}
TEXT = "/*é*/fn run(){mark();}\r\nfn empty(){}\r\n".encode()


def scan(target="lib", features=(), gap=False):
    path = ROOTS[target]
    rows = [f"site-run\t1\t{target}\t{','.join(features)}",
            f"site-file\t{path}\t{len(TEXT)}\t",
            f"site-body\t{path}\t1:9\trun\t1:22\tfn\t-",
            f"site-body\t{path}\t2:4\tempty\t2:12\tfn\t-",
            f"site-call\t{path}\t1:9\trun\t1:15\tmark\tprocess.main\tpoint\tdirect"]
    if gap:
        rows.append(f"site-gap\t{path}\t1:9\trun\t1:15\treceiver")
    return ("\n".join(rows) + f"\nsite-end\t{len(rows)}\n").encode()


class SiteCatalog(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        (self.root / "Cargo.toml").write_text("[features]\ntelemetry=[]\n")
        for file in ROOTS.values():
            path = self.root / file
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(TEXT)
        self.evidence = self.root / "proof"
        self.evidence.write_bytes(b"scope-control")

    def test_decisions(self):
        from tools.architecture import site_catalog as catalog
        sources = catalog.snapshot(self.root)
        def inspect(data=scan(), decisions=None, features=()):
            return catalog.inspect(sources, "lib", features, data, decisions)
        report = inspect()
        self.assertEqual(report["pending"], 2)
        self.assertFalse(report["complete"])
        self.assertEqual(len(report["bodies"]), 2)
        self.assertEqual(len(report["bodies"][0]["calls"]), 1)
        common = dict(operation="observed", frequency="once", volume="one", dependencies="local",
                      reason="fixture", proof="proof", proof_sha256=sha256(b"scope-control").hexdigest())
        rows = [dict(common, origin="1:9", file="src/lib.rs", owner="run", status="direct"),
                dict(common, origin="2:4", file="src/lib.rs", owner="empty", status="excluded",
                     alternative="boundary count", revisit="body changes")]
        variant = dict(target="lib", features=[], receipt=report["receipt"],
                       sources=report["sources"], decisions=rows)
        ledger = self.root / "decisions.json"
        def load(v):
            ledger.write_text(json.dumps(dict(version=1, variants=[v])))
            return catalog.load(ledger)[("lib", ())]
        self.assertTrue(inspect(decisions=load(variant))["complete"])
        partial = deepcopy(variant)
        partial["decisions"][0]["status"] = "partial"
        self.assertEqual(inspect(decisions=load(partial))["pending"], 1)
        missing = deepcopy(variant)
        missing["decisions"].pop()
        self.assertEqual(inspect(decisions=load(missing))["pending"], 1)
        for key, bad in [("reason", ""), ("alternative", " "), ("proof", "../proof"),
                         ("proof_sha256", "0"*64), ("owner", "changed"), ("origin", "1:9"),
                         ("status", "direct")]:
            edited = deepcopy(variant)
            edited["decisions"][1][key] = bad
            with self.subTest(key=key), self.assertRaises(ValueError):
                inspect(decisions=load(edited))
        duplicate = deepcopy(variant)
        duplicate["decisions"].append(rows[0])
        with self.assertRaises(ValueError):
            inspect(decisions=load(duplicate))
        for data in [scan()[:-1], scan().replace(b"1:9\trun\t1:15", b"1:8\trun\t1:15"),
                     scan().replace(b"1:22", b"1:23"), scan("bin"), scan(features=["telemetry"]),
                     scan().replace(b"site-end\t5", b"site-end\t6")]:
            with self.assertRaises(ValueError):
                inspect(data)
        with self.assertRaises(ValueError):
            inspect(scan(gap=True), load(variant))
        # An authorized mount is tied to its crate and logical module.
        for target, path, module in [
                ("admin", "src/release.rs", "release_label"),
                ("bin", "tests/differential/m03.rs", "hosted::m03")]:
            sources[path] = TEXT
            def mounted(name):
                row = f"site-file\t{path}\t{len(TEXT)}\t{name}\nsite-end\t6".encode()
                return scan(target).replace(b"site-end\t5", row)
            self.assertIn(path, catalog.inspect(sources, target, (), mounted(module))["files"])
            with self.assertRaises(ValueError):
                catalog.inspect(sources, target, (), mounted("other"))
        for invalid in [scan().replace(b"\tdirect\n", b"\tguessed\n"),
                        scan().replace(b"site-end\t5", b"site-forwarder\tsrc/lib.rs\t1:9\trun\t1:15\nsite-end\t6")]:
            with self.assertRaises(ValueError):
                inspect(invalid)
        edited = self.root / "src/lib.rs"
        edited.write_bytes(TEXT.replace(b"mark", b"work"))
        sources = catalog.snapshot(self.root)
        with self.assertRaises(ValueError):
            inspect(decisions=load(variant))

    def test_macro_pending(self):
        from tools.architecture import site_catalog as catalog
        sources = catalog.snapshot(self.root)
        for context in (b"macro-arg", b"closure,macro-arg,branch", b"macro-arg,macro-arg"):
            data = scan().replace(b"\tdirect\n", b"\t" + context + b"\n")
            report = catalog.inspect(sources, "lib", (), data)
            row = dict(file="src/lib.rs", origin="1:9", owner="run", status="direct",
                       operation="candidate", frequency="once", volume="one", dependencies="local",
                       reason="fixture", proof="proof", proof_sha256=sha256(b"scope-control").hexdigest())
            variant = dict(target="lib", features=[], receipt=report["receipt"],
                           sources=report["sources"], decisions=[row])
            def read():
                path = self.root / "ledger.json"
                path.write_text(json.dumps(dict(version=1, variants=[variant])))
                decision = catalog.load(path)[("lib", ())]
                return catalog.inspect(sources, "lib", (), data, decision)
            with self.subTest(context=context), self.assertRaises(ValueError):
                read()
            row["status"] = "partial"
            checked = read()
            self.assertEqual(checked["bodies"][0]["status"], "partial")
            self.assertEqual(checked["pending"], 2)
            self.assertEqual(checked["gaps"], 0)
            self.assertFalse(checked["complete"])

    def test_governance(self):
        def exercise(folder, fault="", strict=False, ledger=None):
            out = self.root / folder
            def run(cmd, *, cwd, stdout, stderr, check):
                code = 0
                if "--sites" in cmd:
                    self.assertEqual(cwd, self.root)
                    target, *features = cmd[2:]
                    data = scan(target, features, gap=ledger is None)
                    if target == "admin":
                        if fault == "missing":
                            raise FileNotFoundError()
                        if fault == "short":
                            data = data[:-4]
                        if fault == "profile":
                            data = scan("admin", ["telemetry"])
                        if fault == "mutate":
                            (self.root / ROOTS[target]).write_bytes(TEXT.replace(b"mark", b"work"))
                    stdout.write(data)
                elif any(str(p).endswith("review.py") for p in cmd):
                    stdout.write((governance.QUEUE_HEADER+"\nf\t1:1\ta\t1\t0\t0\t0\t0\t0\tkept\tproof\n").encode())
                elif cmd[0] == "cargo" and fault == "build":
                    code = 1
                return subprocess.CompletedProcess(cmd, code)
            status = governance.collect(self.root, out, run, require_sites=strict,
                                        site_decisions=ledger)
            records = [json.loads(r) for r in (out / "results.jsonl").read_text().splitlines()]
            scans = [r for r in records if "--sites" in r["argv"]]
            self.assertEqual(len(scans), 7)
            self.assertEqual(sum(r["argv"][2] == "lib" for r in scans), 2)
            self.assertEqual(sum(r["argv"][2] == "bin" for r in scans), 2)
            return status, {r["argv"][2]:r["status"] for r in scans}
        status, records = exercise("queue")
        self.assertEqual(status, 0)
        self.assertEqual(records["studio"], "passed")
        result = json.loads((self.root / "queue/sites-admin.json").read_text())
        self.assertEqual((result["gaps"], result["pending"]), (1, 2))
        self.assertFalse(result["complete"])
        self.assertNotEqual(exercise("strict", strict=True)[0], 0)
        ledger = self.root / "external.json"
        ledger.write_text('{"version": 0, "variants":[]}')
        self.assertNotEqual(exercise("stale", strict=True, ledger=ledger)[0], 0)
        # A complete synthetic review has one measured and one excluded
        # operation per variant. No production decisions are generated.
        variants = []
        for file in sorted((self.root / "stale").glob("sites-*.json")):
            report = json.loads(file.read_text())
            entry = {k: report[k] for k in ("target", "features", "receipt", "sources")}
            entry["decisions"] = []
            for body in report["bodies"]:
                row = dict(file=body["file"], origin=body["origin"], owner=body["owner"],
                           operation=body["owner"], frequency="once", volume="one", dependencies="local",
                           reason="fixture", proof="proof", proof_sha256=sha256(b"scope-control").hexdigest())
                if body["owner"] == "run":
                    row.update(status="direct")
                else:
                    row.update(status="excluded", alternative="boundary", revisit="scope changes")
                entry["decisions"].append(row)
            variants.append(entry)
        ledger.write_text(json.dumps(dict(version=1, variants=variants)))
        self.assertEqual(exercise("reviewed", strict=True, ledger=ledger)[0], 0)
        variants.pop()
        ledger.write_text(json.dumps(dict(version=1, variants=variants)))
        self.assertNotEqual(exercise("one_missing", strict=True, ledger=ledger)[0], 0)
        for fault in ("missing", "short", "profile", "build", "mutate"):
            status, records = exercise(fault, fault)
            self.assertNotEqual(status, 0)
            if fault == "build":
                self.assertEqual(set(records.values()), {"blocked"})
            elif fault != "mutate":
                self.assertEqual(records["studio"], "passed")
                self.assertNotEqual(records["admin"], "passed")
