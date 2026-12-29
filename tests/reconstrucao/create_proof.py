"""Characterize the current installd evidence readers in isolation (f8e8c0ad)."""
import ast
import hashlib
from pathlib import Path
import re
import tempfile
import unittest
from unittest.mock import Mock

from .selecao import ROOT


def record(package="dev.synthetic", uid=10009, *, user=0, flags=3, sdk=35,
           status="Ok(())", volume="None"):
    return (f'installd: CreateArgs {{ uuid: {volume}, package: "{package}", user: {user}, '
            f'flags: {flags}, app: {uid}, previous_app: 0, seinfo: "default", target_sdk: {sdk} }} '
            f'-> Created {{ ce_inode: 11, de_inode: 22, status: {status} }}\n')


def readers():
    file = ROOT / "tools/android_session/session.py"
    names = {"activity_uid", "check_installd_boot", "check_package_settings"}
    bodies = [node for node in ast.parse(file.read_text()).body
              if isinstance(node, ast.FunctionDef) and node.name in names]
    if len(bodies) != len(names):
        raise AssertionError("missing session evidence reader")
    scope = dict(re=re, print=Mock(), HOME_PROFILE=False, USER_RECORDS=set(), PACKAGE_RECORDS=set(),
                 check_sealed_records=Mock(), installed_package=lambda _: "dev.synthetic",
                 inode_identity=Mock(side_effect=AssertionError("identity check reached")),
                 MODULE={"PACKAGE": "com.android.modulemetadata"},
                 HOME="dev.aether.home", FUSED={"PACKAGE": "com.android.location.fused"})
    exec(compile(ast.Module(bodies, []), str(file), "exec"), scope)
    return scope


class CreateProof(unittest.TestCase):
    def setUp(self):
        self.scope = readers()
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.service = self.root / "installd.stderr"

    def test_activity_uid(self):
        def read(text):
            return self.scope["activity_uid"](text, 3, "dev.synthetic")

        for uid in (10000, 10009, 19999):
            self.assertEqual(read(record(uid=uid) * 2), str(uid))
        for text in ("", record(uid=9999), record(uid=20000), record("devXsynthetic"),
                     record(user=2), record(volume='Some("external")'), record(flags=1),
                     record(flags=11), record(sdk=-1), record(status="Err(rejected)"),
                     record() + record(uid=10010)):
            with self.subTest(text=text):
                with self.assertRaisesRegex(RuntimeError, "missing or conflicting"):
                    read(text)
        self.assertEqual(self.scope["activity_uid"](record(flags=1), 1, "dev.synthetic"), "10009")

    def test_setup(self):
        entries = [
            ("android", 1000, "/data/system", "platform:privapp"),
            ("android.ext.services", 10001, "user", "default:privapp"),
            ("android.ext.shared", 10002, "user_de", "platform"),
            ("com.android.adservices.api", 10003, "user", "default:privapp"),
            ("com.android.packageinstaller", 10004, "user_de", "platform:privapp"),
            ("com.android.permissioncontroller", 10005, "user_de", "platform:privapp"),
            ("com.android.safetycenter.resources", 10006, "user_de", "default:privapp"),
            ("com.android.sdksandbox", 10007, "user", "sdk_sandbox"),
        ]
        listing = []
        service = []
        for package, uid, parent, label in entries:
            path = parent if package == "android" else f"/data/{parent}/0/{package}"
            listing.append(f"{package} {uid} 0 {path} {label}:targetSdkVersion=35:partition=system\n")
            if package != "com.android.sdksandbox":
                service.append(record(package, uid))
        target = self.root / "data/system/packages.list"
        target.parent.mkdir(parents=True)
        target.write_text("".join(listing))
        transcript = "\n".join(["StartPackageManagerService took to complete",
                                "StartUserManagerService took to complete",
                                "InitAttributerCache took to complete",
                                "SystemServerTiming: SetSystemProcess",
                                "Deferred reconcileAppsData finished 7 packages"])

        def check(first):
            self.service.write_text(first + "".join(service[1:]))
            self.scope["check_package_settings"](self.root, self.root, self.root, transcript,
                                                 False, False, False, False)

        check(service[0])
        mismatch = record("android", 1001)
        for first in ("", mismatch, service[0] + mismatch):
            with self.assertRaisesRegex(RuntimeError, "packages.list differs"):
                check(first)
        self.assertEqual(self.scope["check_sealed_records"].call_count, 4)

    def test_death(self):
        for providers, count in [(False, 5), (True, 7)]:
            markers = ["installd died; reconnecting", "installd not found; trying again",
                       f"reconcileAppsData finished {count} packages"]

            def check(lines, text=""):
                self.service.write_text(text)
                self.scope["check_installd_boot"](self.root, "\n".join(lines), True, providers, False)

            check(markers)
            for absent in range(3):
                with self.assertRaisesRegex(RuntimeError, "did not observe the death"):
                    check(markers[:absent] + markers[absent + 1:])
            for text in (record(), record(status="Err(rejected)"),
                         record(user=7, volume='Some("external")'), "CreateArgs"):
                with self.assertRaisesRegex(RuntimeError, "did not observe the death"):
                    check(markers, text)

    def test_live_inventory(self):
        for parent in ("data", "user_de/0", "misc/profiles/cur/0", "misc/profiles/ref"):
            for package in ("android", "android.ext.services", "android.ext.shared",
                            "com.android.permissioncontroller", "com.android.safetycenter.resources"):
                app = self.root / "installd-data" / parent / package
                app.mkdir(parents=True)
                if not parent.startswith("misc"):
                    (app / "cache").mkdir()
                    (app / "code_cache").mkdir()

        def check(text):
            self.service.write_text(text)
            self.scope["check_installd_boot"](self.root, "", False, False, False)

        for text in (record(status="Err(rejected)"), "level=WARN event=installd.failed"):
            with self.assertRaisesRegex(RuntimeError, "a call to installd failed"):
                check(text)
        self.scope["inode_identity"].assert_not_called()
        full = "".join(record(name, 1000 + index) for index, name in enumerate(
            ["android", "android.ext.services", "android.ext.shared",
             "com.android.permissioncontroller", "com.android.safetycenter.resources"]))
        with self.assertRaisesRegex(AssertionError, "identity check reached"):
            check(full)
        self.scope["inode_identity"].assert_called_once()

    def inventory(self, *, profiled=False):
        # Reference owners are fixture inputs, independent of CreateArgs.
        system = "system_app_data_file:s0"
        private = "privapp_data_file:s0:c512,c768"
        shared = "app_data_file:s0:c512,c768"
        packages = {
            "android": (1000, system),
            "android.ext.services": (10001, private),
            "android.ext.shared": (10002, shared),
            "com.android.permissioncontroller": (10003, "privapp_data_file:s0:c3,c256,c512,c768"),
            "com.android.safetycenter.resources": (10004, private),
        }
        data = self.root / "installd-data"
        home = self.scope["HOME"]
        deferred = ()
        activity = None
        if profiled:
            providers = ("com.android.providers.settings", "com.android.shell")
            deferred = ("com.android.adservices.api", "com.android.packageinstaller",
                        "com.android.connectivity.resources", self.scope["MODULE"]["PACKAGE"])
            packages.update({
                providers[0]: (1000, system),
                providers[1]: (2000, "shell_data_file:s0"),
                deferred[0]: (10005, private),
                deferred[1]: (10006, shared),
                deferred[2]: (10007, private),
                deferred[3]: (10008, "app_data_file:s0:c8,c256,c512,c768"),
                self.scope["FUSED"]["PACKAGE"]: (1000, system),
                "dev.synthetic": (10009, "app_data_file:s0:c9,c256,c512,c768"),
                home: (10010, "app_data_file:s0:c10,c256,c512,c768"),
            })
            self.scope.update(HOME_PROFILE=True, PROVIDER_PACKAGES=providers, hashlib=hashlib)
            for package in (home, "dev.synthetic"):
                raw = package.encode()
                apk = data / "app" / "~~fixture" / (package + "-test") / "base.apk"
                apk.parent.mkdir(parents=True)
                apk.write_bytes(raw)
                digest = hashlib.sha256(raw).hexdigest()
                if package == home:
                    self.scope["HOME_HASH"] = digest
                else:
                    activity = ("synthetic", digest)

        records, identities = {}, {}
        for package, (uid, label) in packages.items():
            records[package] = record(package, uid, flags=1 if package == home else 3)
            cache, group = (uid + 10000, uid + 40000) if uid >= 10000 else (uid, uid)
            profile = "u:object_r:user_profile_data_file:s0"
            identities[data / "misc/profiles/cur/0" / package] = f"{uid} {uid} 700 {profile}".encode()
            identities[data / "misc/profiles/ref" / package] = f"1000 {group} 770 {profile}".encode()
            for base in ("user_de/0", "data"):
                if package == home and base == "data":
                    continue
                app = data / base / package
                identities[app] = f"{uid} {uid} 700 u:object_r:{label}".encode()
                for child in ("cache", "code_cache"):
                    identities[app / child] = f"{uid} {cache} 2771 u:object_r:{label}".encode()
        for path in identities:
            path.mkdir(parents=True, exist_ok=True)
        if profiled:
            (data / "user_de/0/com.android.providers.settings/databases").mkdir()

        def verify(evidence):
            self.service.write_text(evidence)
            read_identity = self.scope["inode_identity"] = Mock(side_effect=identities.__getitem__)
            self.scope["check_installd_boot"](self.root, "", False, profiled, profiled,
                                               deferred=deferred, fused_location=profiled,
                                               activity=activity)
            return {call.args[0] for call in read_identity.call_args_list}

        return verify, records, set(identities)

    def test_missing_creation(self):
        check, records, paths = self.inventory()
        self.assertEqual(check("".join(records.values())), paths)
        for evidence in ("", records["android"], records["android"] * len(records)):
            with self.subTest(size=len(evidence)):
                with self.assertRaisesRegex(RuntimeError, "^incomplete installd creation evidence$"):
                    check(evidence)

    def test_profile_coverage(self):
        check, records, paths = self.inventory(profiled=True)
        self.assertEqual(check("".join(records.values())), paths)
        for omitted in ("com.android.adservices.api", "com.android.shell", self.scope["MODULE"]["PACKAGE"],
                        self.scope["FUSED"]["PACKAGE"]):
            with self.subTest(omitted=omitted):
                with self.assertRaisesRegex(RuntimeError, "^incomplete installd creation evidence$"):
                    check("".join(line for name, line in records.items() if name != omitted))
