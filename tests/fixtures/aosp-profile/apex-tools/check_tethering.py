"""Recheck the actual M05 container, including refusal after a valid outer re-sign."""
import json
from pathlib import Path
import runpy
import sys
import tempfile

HERE = Path(__file__).resolve().parent
T = runpy.run_path(str(HERE / "tethering.py"))
cases = runpy.run_path(str(HERE / "check_projection.py"))
P, A, module = cases["P"], cases["APEX"], T["MODULE"]


def check(tools, resolved, projection):
    rt = A["env"](tools, resolved)
    pins = P["load_pins"]()
    pin = pins[module]
    source = projection / "container.apex"
    record = json.loads((projection / "record.json").read_text())
    P["verify_existing"](projection, record, pins)
    apk = projection / "tree" / T["APK"]
    original = record["hashtree_root"] == T["PUBLISHED_ROOT"]
    compat = projection / "tree" / T["COMPAT"]
    if original:
        A["require"](not compat.exists(), "unexpected historic compat config")
    else:
        A["require"](A["sha"](compat) == T["COMPAT_SHA256"], "wrong compat config")
    cert = A["run"](A["APKSIGNER"], "verify", "-v", "--print-certs", apk)
    A["require"]("Signer #1 certificate SHA-256 digest: " + T["CERT"] in cert
                 and "(APK Signature Scheme v3): true" in cert, "wrong resource signer")
    A["run"](A["ZIPALIGN"], "-c", "-P", "16", "4", apk)
    A["require"](len({T["CERT"], pin["container_certificate"], pin["payload_key"]}) == 3, "identities")
    with tempfile.TemporaryDirectory(dir=A["ROOT"] / "target") as tmp:
        scratch = Path(tmp)
        out = scratch / "store"
        projected, actual, _ = P["project"](rt, source, module, out, pins)
        A["require"](actual == record and (projected / "entries.tsv").read_bytes()
                     == (projection / "entries.tsv").read_bytes(), "inconsistent second projection")
        print("verified APK, container, AVB, payload inventory and independent projection", flush=True)
        results = {}

        def reject(name, candidate, reason, policy=pins):
            cases["expect_refusal"](name, lambda: P["project"](rt, candidate, module, out, policy),
                                    reason, out, results)

        reject("revoked", source, "revogada", {**pins, module: {**pin, "state": "revoked"}})
        reject("rollback", source, "versão anterior", {**pins, module: {**pin, "version": T["VERSION"] + 1}})
        reject("wrong_signer", source, "certificado de contêiner",
               {**pins, module: {**pin, "container_certificate": T["CERT"]}})
        payload, key = cases["payload_of"](source)
        for name, part, data, reason in (
            ("changed_payload", "apex_payload.img", cases["flipped"](payload, 8192), "payload recusado"),
            ("changed_key", "apex_pubkey", cases["flipped"](key, -1), "chave do payload"),
        ):
            modified = cases["rebuild"](source, scratch / (name + ".apex"), A["check_authority"](),
                                        module, replace={part: data})
            reject(name, modified, reason)
            modified.unlink()
        # Tamper only with the scratch projection, after successful verification.
        modified = projected / "tree" / T["APK"]
        modified.chmod(0o600)
        modified.write_bytes(cases["flipped"](modified.read_bytes(), 100))
        cases["expect_refusal"]("changed_apk", lambda: P["verify_existing"](projected, actual, pins),
                                "projeção alterada", out, results)
        if not original:
            modified.write_bytes(apk.read_bytes())
            changed = projected / "tree" / T["COMPAT"]
            changed.chmod(0o600)
            changed.write_bytes(cases["flipped"](changed.read_bytes(), 100))
            cases["expect_refusal"]("changed_compat", lambda: P["verify_existing"](projected, actual, pins),
                                    "projeção alterada", out, results)
        A["require"](len(results) == (6 if original else 7) and all(r["ok"] for r in results.values()), "negative cases")
        P["writable"](projected)


if __name__ == "__main__":
    check(*(Path(arg).resolve() for arg in sys.argv[1:]))
