"""Offline controls for the reference report and optional probe resources."""
from pathlib import Path
from tempfile import TemporaryDirectory
import hashlib
import json
import subprocess
import unittest
from unittest.mock import patch

from probe_apk import build, instrument
from search_reference import FIELDS, FINAL, NUMBERS, PACKAGE, PREFIX, SOURCE, load_prepared, validate


def sample(**changes):
    values = {name: "true" for name in FIELDS if name not in NUMBERS}
    values.update(package=PACKAGE, pid="27", uid="10012", contextUid="10012", attempts="1",
                  finalPid="27", finalUid="10012")
    values.update(changes)
    return PREFIX + "|".join(f"{key}={values[key]}" for key in FIELDS) + "\n" + FINAL + "\n"


class SearchReport(unittest.TestCase):
    def test_valid_and_observed_readiness(self):
        self.assertEqual(validate(sample()), 1)
        self.assertEqual(validate(sample(firstPositive="false", attempts="3")), 3)
        for bad in (sample(firstPositive="false"), sample(attempts="2"),
                    sample(firstPositive="false", attempts="0"),
                    sample(firstPositive="false", attempts="21"),
                    sample(firstPositive="false", attempts="20", positiveMatch="false")):
            with self.assertRaises(ValueError):
                validate(bad)

    def test_negatives_and_positive_controls(self):
        for key in set(FIELDS) - NUMBERS - {"package", "firstPositive"}:
            with self.subTest(key=key), self.assertRaises(ValueError):
                validate(sample(**{key: "false"}))

    def test_wrong_identity(self):
        cases = [dict(package="other.app"), dict(uid="2000", contextUid="2000", finalUid="2000"),
                 dict(uid="110012", contextUid="110012", finalUid="110012"), dict(contextUid="10013"),
                 dict(finalUid="10013"), dict(finalPid="28"), dict(pid="0", finalPid="0"),
                 dict(uid="10012.0"), dict(pid="²")]
        for case in cases:
            with self.subTest(case=case), self.assertRaises(ValueError):
                validate(sample(**case))

    def test_missing_duplicate_or_out_of_order_report(self):
        report = sample()
        for bad in (report.replace("|nullAfter=true", ""),
                    report.replace("|plainBefore=true", "|plainBefore=true|plainBefore=true"),
                    report.replace("plainBefore=true|noMetadataBefore=true", "noMetadataBefore=true|plainBefore=true"),
                    report.replace(FINAL, "INSTRUMENTATION_CODE: 0"),
                    report.replace(FINAL, ""), report + FINAL + "\n", report + report,
                    FINAL + "\n" + report.splitlines()[0] + "\n",
                    report.replace(PREFIX, "INSTRUMENTATION_RESULT: unrelated="),
                    report + "INSTRUMENTATION_RESULT: extra=value\n"):
            with self.assertRaises(ValueError):
                validate(bad)

    def test_fatal_or_failed_instrumentation_is_not_masked(self):
        for line in ("FATAL EXCEPTION: Binder", 'Exception in thread "main" java.lang.Error',
                     "INSTRUMENTATION_FAILED: short instrumentation", "INSTRUMENTATION_ABORTED:",
                     "INSTRUMENTATION_RESULT: shortMsg=Process crashed."):
            with self.assertRaises(ValueError):
                validate(sample() + line + "\n")


class BuildPlan(unittest.TestCase):
    def commands(self, resources):
        # A fake run records exactly the planned command arguments. The only
        # file the shared builder accesses itself is the dex timestamp.
        with TemporaryDirectory() as folder:
            base = Path(folder)
            source, output = base / "source", base / "output"
            source.mkdir()
            output.mkdir()
            if resources:
                (source / "res").mkdir()
            calls = {}

            def run(label, *args, env=None):
                calls[label] = tuple(map(str, args))
                if label == "dex":
                    (output / "dex/classes.dex").touch()

            build(run, output, source, "Probe", None)
            return calls, source, output

    def test_resource_opt_in_only(self):
        old, _, old_output = self.commands(False)
        new, source, output = self.commands(True)
        self.assertEqual(set(new) - set(old), {"compile-resources", "signed-identity"})
        self.assertIn(str(source / "res"), new["compile-resources"])
        self.assertEqual(new["resources"][-1], str(output / "resources.zip"))
        self.assertEqual(old["resources"][-1], str(old_output / "base.apk"))
        self.assertIn("--print-certs", new["verify"])
        self.assertNotIn("--print-certs", old["verify"])

    def test_prepared_identity_refuses_changed_apk_sources_and_evidence(self):
        with TemporaryDirectory() as folder:
            directory = Path(folder)
            apk = directory / "search-probe.apk"
            apk.write_bytes(b"fixture")
            digest = hashlib.sha256(apk.read_bytes()).hexdigest()
            signer = "a" * 64
            sources = {str(path.relative_to(SOURCE)): hashlib.sha256(path.read_bytes()).hexdigest()
                       for path in sorted(SOURCE.rglob("*")) if path.is_file()}
            meta = {"package": PACKAGE, "sha256": digest, "source": sources}
            metadata = directory / "prepared.json"
            metadata.write_text(json.dumps(meta))
            (directory / "signed-identity.stdout").write_text(digest + "  probe.apk\n")
            (directory / "verify.stdout").write_text(f"Signer #1 certificate SHA-256 digest: {signer}\n")
            for step in ("signed-identity", "verify"):
                (directory / (step + ".exit")).write_text("0\n")
            self.assertEqual(load_prepared(directory), (apk, digest, signer))
            for altered in (dict(meta, package="other.app"), dict(meta, source={}), dict(meta, sha256="0" * 64)):
                metadata.write_text(json.dumps(altered))
                with self.assertRaises(ValueError):
                    load_prepared(directory)
            metadata.write_text(json.dumps(meta))
            (directory / "verify.exit").write_text("1\n")
            with self.assertRaises(ValueError):
                load_prepared(directory)
            (directory / "verify.exit").write_text("0\n")
            (directory / "verify.stdout").write_text("missing signer\n")
            with self.assertRaises(ValueError):
                load_prepared(directory)
            (directory / "verify.stdout").write_text(f"Signer #1 certificate SHA-256 digest: {signer}\n")
            apk.write_bytes(b"modified")
            with self.assertRaises(ValueError):
                load_prepared(directory)

    def test_prepared_copy_is_verified_before_any_reference_operation(self):
        with TemporaryDirectory() as folder:
            directory = Path(folder)
            apk = directory / "probe.apk"
            apk.write_bytes(b"fixture")
            for index, (reported_digest, reported_signer, reported_package) in enumerate((
                ("b" * 64, "c" * 64, PACKAGE),
                ("a" * 64, "d" * 64, PACKAGE),
                ("a" * 64, "c" * 64, "other.app"),
            )):
                calls = []

                def run(command, *, cwd, env, stdout, stderr, timeout):
                    program = Path(command[0]).name
                    calls.append(program)
                    if program == "shasum":
                        stdout.write(f"{reported_digest}  probe.apk\n".encode())
                    elif program == "apksigner":
                        stdout.write(f"Signer #1 certificate SHA-256 digest: {reported_signer}\n".encode())
                    elif program == "aapt2":
                        stdout.write(f"package: name='{reported_package}'\n".encode())
                    else:
                        self.fail("reference operation must not run after identity failure")
                    return subprocess.CompletedProcess(command, 0)

                with patch("probe_apk.subprocess.run", side_effect=run), self.assertRaises(ValueError):
                    instrument(directory / f"case-{index}", SOURCE, PACKAGE, "SearchProbe", validate,
                               prepared=(apk, "a" * 64, "c" * 64))
                self.assertEqual(calls, ["shasum", "apksigner", "aapt2"][:index + 1])


if __name__ == "__main__":
    unittest.main()
