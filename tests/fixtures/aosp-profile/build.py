#!/usr/bin/env python3
"""Build the experimental Android 15 fixture from pinned source, outside either guest."""
import argparse
import base64
import errno
import hashlib
import io
import os
from pathlib import Path
import re
import runpy
import secrets
import shutil
import ssl
import stat
import subprocess
import sys
import tarfile
import tempfile
import xml.etree.ElementTree as ET
import zipfile

ROOT = Path(__file__).resolve().parents[3]
BUILDS = ROOT / "target/m05-aosp-profile"
SDK = Path(os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT") or
           Path.home() / "Library/Android/sdk")
TOOLS = SDK / "build-tools/35.0.0"
TAG = "refs/tags/android-15.0.0_r1"
# Only these source modules and the upstream MAC generator enter this recipe.
SOURCES = {
    "framework-res-src.tar.gz": ("platform/frameworks/base", "core/res", "d25bd183c5f3af2f1b2bf45f1c4854faaf03b697ca7bcd9e5b86e7792f4d6e77"),
    "extshared-src.tar.gz": ("platform/frameworks/base", "packages/ExtShared", "3d9a7fba51b878d9be8ac5b95a2831aeba98d28bcb37bab2b3ddcfbe57161461"),
    "ap3a-flags.tar.gz": ("platform/build/release", "aconfig/ap3a", "66be289fc6764f239859f3fda2f49267e537e7ba5a78abbc69a9b3924484c366"),
    "root-flags.tar.gz": ("platform/build/release", "aconfig/root", "3fd2ce4627869bd86f9cd6b18e3a038e10dc8ed4400bdd2e5f16f3f439f7b7b7"),
    "privapp-platform.xml": ("platform/frameworks/base", "data/etc/privapp-permissions-platform.xml", "a1c5e0729f570d5ea234019446508133b96f167399081118b9db26eaec092955"),
    "mac-platform.xml": ("platform/system/sepolicy", "private/mac_permissions.xml", "b098d3d780cccce917fc7193a3d24e9927e200bd789949b0a6269f72ce8cb37e"),
    "insertkeys.py": ("platform/system/sepolicy", "tools/insertkeys.py", "84d0de744ba66685d4f39b5991449eb72981fe6ec2c40b35353eb94c12326457"),
}
INSTALLER_SOURCE = ("platform/frameworks/base", "packages/PackageInstaller",
                    "bc4366f4c561e554ae9af0c50ddd2b95824e0f51036a6d35ef664868cb65a549")
INSTALLER_UNSIGNED = "03fb196ace726a5f6e3ef18bf84157a6ec3a395d64fbc0578f999602f4f35702"
SETTINGS_SOURCE = ("platform/frameworks/base", "packages/SettingsProvider",
                   "34f61160aa5a4b9b58939045d3ac946e3b2cb21794f09880709b06c40c49292c")
SHELL_SOURCE = ("platform/frameworks/base", "packages/Shell",
                "6d69757fb81c245762ee280829e7537f204280c3cc17dd376d4a399ff4c86c89")
SHELL_NOTICE = ("platform/frameworks/base", "NOTICE",
                "cf4dd7cea5b6bcd2622ddd3529b3c74d16ba2b4db444575bc6f5c33f8a960530")
SHELL_UNSIGNED = "9b4d1960a9911b347340022075d02faa4c3ca333e1dadcddd326234cfaba4278"
SETTINGS_UNSIGNED = "2081e6bf3b97639e2e9828e675c76a17aff5b6c75a46ab94dbc3135b7ef3227a"
TOOLS_LOCK = {
    TOOLS / "aapt2": "729a6a8deba828992c50cb448d4ef3947003ec5a0d1deead7534897c8fc3486f",
    TOOLS / "zipalign": "ea862f622391afb05568179f5dbe941a6ecbc19238e9819d14747296190e8a44",
    TOOLS / "lib/apksigner.jar": "00ef9948f843fe395d2440ae3ef41405b8040a6d5d46493bd1902ac0ee6deae7",
    SDK / "build-tools/36.1.0/lib/d8.jar": "e0c2803fbf9a1258051c3202daad46a2e00f33a0eb91258ac9fd373df0a832ce",
    SDK / "platforms/android-35/android.jar": "4566663c3876e022b4fa4ced8c8697c4ab1688267f090114fd92d027b32e619b",
}
D8 = SDK / "build-tools/36.1.0/lib/d8.jar"
ROLES = ("platform", "sdk_sandbox", "bluetooth", "media", "network_stack", "nfc")
CONTRACT = runpy.run_path(str(Path(__file__).resolve().parent / "roles.py"))
ARTIFACTS = runpy.run_path(str(ROOT / "tests/support/artifacts.py"))
APP_ROLES = CONTRACT["APP_ROLES"]
COLAB = Path(__file__).resolve().parent / "colab"
APKSIGNER = ["java", "-jar", TOOLS / "lib/apksigner.jar"]


def require(condition, message):
    if not condition:
        raise ValueError(message)


def run(*args):
    subprocess.run(args, check=True, stdin=subprocess.DEVNULL)


def output(*args):
    return subprocess.check_output(args, stdin=subprocess.DEVNULL)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def sources(cache, work, inputs=SOURCES, *, resource_links=None):
    cache.mkdir(parents=True, exist_ok=True)
    for name, (repo, path, expected) in inputs.items():
        cached = cache / name
        archive = name.endswith(".tar.gz")
        if cached.exists():
            data = cached.read_bytes()
        else:
            route = f"+archive/{TAG}/{path}.tar.gz" if archive else f"+/{TAG}/{path}?format=TEXT"
            data = output("curl", "--fail", "--silent", "--show-error", "--location",
                          "--proto", "=https", "--proto-redir", "=https", "--max-time", "120",
                          "https://android.googlesource.com/" + repo + "/" + route)
            if not archive:
                data = base64.b64decode(data.strip(), validate=True)
        if archive:
            # Gitiles regenerates tar/gzip metadata. Authenticate paths, types, modes
            # and every file's contents before extracting anything.
            with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as tar:
                digest = hashlib.sha256()
                seen = set()
                for entry in sorted(tar, key=lambda e: e.name):
                    link = (entry.issym() and resource_links is not None
                            and resource_links.get(entry.name) == entry.linkname)
                    require(entry.name not in seen and (entry.isdir() or entry.isfile() or link),
                            f"unexpected archive member in {name}")
                    seen.add(entry.name)
                    kind = "l" if link else "d" if entry.isdir() else "f"
                    digest.update(f"{kind} {entry.mode & 0o777:o} {entry.name}".encode() + b"\0")
                    if link:
                        digest.update(entry.linkname.encode() + b"\0")
                    if entry.isfile():
                        digest.update(hashlib.sha256(tar.extractfile(entry).read()).digest())
                require(digest.hexdigest() == expected, f"source tree mismatch: {name}")
                tar.extractall(work / name.removesuffix(".tar.gz"), filter="data")
        else:
            require(sha(data) == expected, f"source digest mismatch: {name}")
            (work / name).write_bytes(data)
        if not cached.exists():
            with tempfile.NamedTemporaryFile(dir=cache, delete=False) as f:
                f.write(data)
            os.replace(f.name, cached)


def identity(apps=False):
    git_dir = Path(output("git", "-C", ROOT, "rev-parse", "--absolute-git-dir").decode().strip())
    # App-only roles live apart, so adding them never rotates the MAC authority.
    return git_dir / ("aether-m05-fixture-app-authority-v1" if apps else "aether-m05-fixture-authority-v1")


def init_authority(apps=False):
    auth = identity(apps)
    # Building never creates or rotates an identity. Concurrent initializers publish
    # a complete, non-empty directory: rename cannot replace a non-empty directory.
    require(not os.path.lexists(auth), "fixture authority already exists")
    with tempfile.TemporaryDirectory(dir=auth.parent) as tmp:
        staged = Path(tmp) / "authority"
        staged.mkdir(mode=0o700)
        (staged / "password").write_text(secrets.token_urlsafe(48) + "\n")
        for role in APP_ROLES if apps else ROLES:
            run("keytool", "-genkeypair", "-keystore", staged / "fixture.p12", "-storetype", "PKCS12",
                "-storepass:file", staged / "password", "-alias", role, "-keyalg", "RSA",
                "-keysize", "3072", "-validity", "3650", "-dname", f"CN=Aether M05 Fixture {role}")
        staged.rename(auth)


def aliases(keystore, password):
    listing = output("keytool", "-list", "-keystore", keystore, "-storetype", "PKCS12",
                     "-storepass:file", password, "-rfc").decode()
    return {line.split(":", 1)[1].strip() for line in listing.splitlines() if line.startswith("Alias name:")}


def add_app_roles():
    """Add the missing app-only roles without rotating the existing identities."""
    auth = check_authority(apps=True)
    present = aliases(auth / "fixture.p12", auth / "password")
    missing = [role for role in APP_ROLES if role not in present]
    require(present <= set(APP_ROLES), "unknown app authority alias")
    if not missing:
        return
    before = {role: certificate(auth, role) for role in present}
    with tempfile.TemporaryDirectory(dir=auth) as tmp:
        staged = Path(tmp) / "fixture.p12"
        shutil.copyfile(auth / "fixture.p12", staged)
        os.chmod(staged, 0o600)
        for role in missing:
            run("keytool", "-genkeypair", "-keystore", staged, "-storetype", "PKCS12",
                "-storepass:file", auth / "password", "-alias", role, "-keyalg", "RSA",
                "-keysize", "3072", "-validity", "3650", "-dname", f"CN=Aether M05 Fixture {role}")
        require(aliases(staged, auth / "password") == present | set(missing), "unexpected staged aliases")
        for role, der in before.items():
            exported = output("keytool", "-exportcert", "-keystore", staged,
                              "-storepass:file", auth / "password", "-alias", role)
            require(sha(exported) == der, f"rotated app identity: {role}")
        os.replace(staged, auth / "fixture.p12")
    check_authority(apps=True)


def check_authority(apps=False):
    auth = identity(apps)
    for path, mode in ((auth, stat.S_IFDIR | 0o700),
                       (auth / "password", stat.S_IFREG | 0o600),
                       (auth / "fixture.p12", stat.S_IFREG | 0o600)):
        info = path.lstat()
        require(info.st_uid == os.getuid() and info.st_mode == mode, f"unsafe authority: {path.name}")
    return auth


def mac_policy(auth, work, product):
    policy = work / "mac-platform.xml"
    nodes = ET.parse(policy).getroot().findall("signer")
    require({n.get("signature") for n in nodes} == {"@" + r.upper() for r in ROLES},
            "unbound upstream MAC signer")
    config = work / "keys.conf"
    subjects = {}
    for role in ROLES:
        der = output("keytool", "-exportcert", "-keystore", auth / "fixture.p12",
                     "-storepass:file", auth / "password", "-alias", role)
        (work / f"{role}.pem").write_text(ssl.DER_cert_to_PEM_cert(der))
        subjects[role] = der
    require(len(set(subjects.values())) == len(ROLES), "aliased MAC authorities")
    config.write_text("".join(f"[@{r.upper()}]\nALL: {r}.pem\n" for r in ROLES))
    target = product / "system/etc/selinux/plat_mac_permissions.xml"
    target.parent.mkdir(parents=True)
    run(sys.executable, "-I", work / "insertkeys.py", "-d", work, "-t", "user", "-o", target, config, policy)
    expected = {der: role for role, der in subjects.items()}
    actual = {bytes.fromhex(n.attrib["signature"]): n.find("seinfo").attrib["value"]
              for n in ET.parse(target).getroot().findall("signer")}
    require(actual == expected, "compiled MAC policy differs from upstream assignments")
    return sha(subjects["platform"])


def feature_flags(work, manifest):
    names = set(re.findall(r'android:featureFlag="([\w.]+)"', manifest.read_text()))
    # aconfig DEFAULT_FLAG_STATE is DISABLED. The AP3A release overlays root.
    flags = dict.fromkeys(names, "false")
    for directory in ("root-flags", "ap3a-flags"):
        seen = set()
        for entry in (work / directory).rglob("*.textproto"):
            for block in re.findall(r'flag_value\s*\{([^{}]*)\}', entry.read_text()):
                package = re.search(r'\bpackage:\s*"([^"]+)"', block)
                name = re.search(r'\bname:\s*"([^"]+)"', block)
                if package and name:
                    key = package[1] + "." + name[1]
                    if key in flags:
                        require(key not in seen, f"duplicate release flag: {key}")
                        seen.add(key)
                        state = re.search(r'\bstate:\s*(ENABLED|DISABLED)\b', block)
                        require(state is not None, f"missing release state: {key}")
                        flags[key] = str(state[1] == "ENABLED").lower()
    return ",".join(f"{k}={v}" for k, v in sorted(flags.items()))


def framework(work, *, no_wallpaper=False):
    src = work / "framework-res-src"
    aapt = TOOLS / "aapt2"
    for name in ("colors", "extra", "raw", "values"):
        (work / name).mkdir()
    for name in ("public.xml", "colors.xml"):
        run(aapt, "compile", src / "remote_color_resources_res/values" / name, "-o", work / "colors")
    run(aapt, "link", "--manifest", src / "RemoteThemeColorsAndroidManifest.xml", "-o", work / "colors.apk",
        *sorted((work / "colors").glob("*.flat")))
    with zipfile.ZipFile(work / "colors.apk") as archive:
        raw = work / "raw/remote_views_color_resources.arsc"
        raw.write_bytes(archive.read("resources.arsc"))
    symbols = work / "values/symbols.xml"
    shutil.copyfile(src / "remote_color_resources_res/symbols.xml", symbols)
    run(aapt, "compile", raw, symbols, "-o", work / "extra")
    run(aapt, "compile", "--dir", src / "res", "-o", work / "resources.zip")
    overlay = []
    if no_wallpaper:
        # Product resource only. Keep the platform's window/boot checks intact.
        config = work / "values/aether.xml"
        config.write_text('<resources><bool name="config_enableWallpaperService">false</bool></resources>')
        run(aapt, "compile", config, "-o", work)
        overlay = ["-R", work / "values_aether.arsc.flat"]
    apk = work / "framework.apk"
    manifest = src / "AndroidManifest.xml"
    run(aapt, "link", "--manifest", manifest, "--private-symbols", "com.android.internal",
        "--no-auto-version", "--auto-add-overlay", "--enable-sparse-encoding",
        "--min-sdk-version", "35", "--target-sdk-version", "35", "--version-code", "35",
        "--version-name", "15", "--feature-flags", feature_flags(work, manifest), "-A", src / "assets",
        "-o", apk, work / "resources.zip", *sorted((work / "extra").glob("*.flat")), *overlay)
    return apk


def extshared(work, platform):
    src = work / "extshared-src"
    apk = work / "shared.apk"
    run(TOOLS / "aapt2", "compile", "--dir", src / "res", "-o", work / "shared.zip")
    run(TOOLS / "aapt2", "link", "--shared-lib", "--min-sdk-version", "35", "--target-sdk-version",
        "35", "-I", platform, "--manifest", src / "AndroidManifest.xml", "-o", apk, work / "shared.zip")
    classes = work / "classes"
    classes.mkdir()
    run("javac", "--release", "11", "-d", classes, *sorted((src / "src").rglob("*.java")))
    run("java", "-cp", D8, "com.android.tools.r8.D8", "--release", "--min-api",
        "35", "--lib", SDK / "platforms/android-35/android.jar", "--output", work / "dex.zip",
        *sorted(classes.rglob("*.class")))
    with zipfile.ZipFile(work / "dex.zip") as dex, zipfile.ZipFile(apk, "a") as archive:
        archive.writestr(zipfile.ZipInfo("classes.dex"), dex.read("classes.dex"))
    return apk


def certificate(auth, role):
    der = output("keytool", "-exportcert", "-keystore", auth / "fixture.p12",
                 "-storepass:file", auth / "password", "-alias", role)
    return sha(der)


def admit_candidates(directories, work, aapt):
    """Copy each export once, inspect the copied bytes and check the reviewed role set."""
    sys.path.insert(0, str(COLAB))
    try:
        from export import inspect
    finally:
        sys.path.remove(str(COLAB))
    records = []
    for index, directory in enumerate(directories):
        staged = work / f"candidate-{index}"
        ARTIFACTS["clone"](directory, staged)
        require(all(p.is_file() and not p.is_symlink() for p in staged.iterdir()), "candidate is not a plain directory")
        record = inspect(staged, aapt)
        record["path"] = staged / "candidate.apk"
        records.append(record)
    return CONTRACT["plan"](records)


def sign(auth, role, unsigned, dest, work):
    aligned = work / "aligned.apk"
    run(TOOLS / "zipalign", "-f", "-P", "16", "4", unsigned, aligned)
    run(*APKSIGNER, "sign", "--ks", auth / "fixture.p12", "--ks-pass", "file:" + str(auth / "password"),
        "--ks-key-alias", role, "--min-sdk-version", "35", "--v2-signing-enabled", "true",
        "--v3-signing-enabled", "true", "--v4-signing-enabled", "false", "--out", dest, aligned)
    result = output(*APKSIGNER, "verify", "--min-sdk-version", "35", "--verbose", "--print-certs", dest)
    certs = re.findall(rb"^Signer #\d+ certificate SHA-256 digest: ([0-9a-f]+)$", result, re.M)
    require(certs == [certificate(auth, role).encode()] and b"(APK Signature Scheme v3): true" in result,
            "verified APK signer or scheme mismatch")
    run(TOOLS / "zipalign", "-c", "-P", "16", "4", dest)
    return sha(aligned.read_bytes())


def build(cache, installer, candidates=(), settings=None, shell=None, *, no_wallpaper=False):
    auth = check_authority()
    app_auth = check_authority(apps=True) if candidates else None
    for tool, digest in TOOLS_LOCK.items():
        require(sha(tool.read_bytes()) == digest, f"toolchain digest mismatch: {tool.name}")
    BUILDS.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=BUILDS) as tmp:
        work = Path(tmp)
        if installer:
            # Copy once and authenticate the very bytes that will be signed. The
            # signer accepts only the reviewed fixture built from the upstream source.
            binary = work / "PackageInstaller.apk"
            shutil.copyfile(installer, binary)
            require(sha(binary.read_bytes()) == INSTALLER_UNSIGNED, "unapproved installer artifact")
        if settings:
            provider = work / "SettingsProvider.apk"
            shutil.copyfile(settings, provider)
            require(sha(provider.read_bytes()) == SETTINGS_UNSIGNED, "unapproved settings artifact")
        if shell:
            tools = work / "Shell.apk"
            shutil.copyfile(shell, tools)
            require(sha(tools.read_bytes()) == SHELL_UNSIGNED, "unapproved shell artifact")
        sources(cache, work)
        product = work / "product"
        signer = mac_policy(auth, work, product)
        platform = framework(work, no_wallpaper=no_wallpaper)
        shared = extshared(work, platform)
        modules = [
            ("android", platform, "system/framework/framework-res.apk", "framework-res-src"),
            ("android.ext.shared", shared, "system/app/ExtShared/ExtShared.apk", "extshared-src"),
        ]
        if installer:
            sources(cache, work, {"installer-source.tar.gz": INSTALLER_SOURCE})
            modules.append(("com.android.packageinstaller", binary,
                            "system/priv-app/PackageInstaller/PackageInstaller.apk", "installer-source"))
            allowlist = product / "system/etc/permissions/privapp-permissions-platform.xml"
            allowlist.parent.mkdir(parents=True)
            shutil.copyfile(work / "privapp-platform.xml", allowlist)
        if settings:
            sources(cache, work, {"settings-source.tar.gz": SETTINGS_SOURCE})
            modules.append(("com.android.providers.settings", provider,
                            "system/priv-app/SettingsProvider/SettingsProvider.apk", "settings-source"))
        if shell:
            notices = work / "shell-notices"
            notices.mkdir()
            sources(cache, notices, {"shell-NOTICE": SHELL_NOTICE})
            (notices / "shell-NOTICE").rename(notices / "NOTICE")
            modules.append(("com.android.shell", tools, "system/priv-app/Shell/Shell.apk", "shell-notices"))
        for package, unsigned, rel, source in modules:
            require(output(TOOLS / "aapt2", "dump", "packagename", unsigned).decode().strip() == package,
                    f"unexpected manifest for {package}")
            dest = product / rel
            dest.parent.mkdir(parents=True)
            unsigned_sha = sign(auth, "platform", unsigned, dest, work)
            require(certificate(auth, "platform") == signer, "platform signer differs from MAC policy")
            notice = product / "notices" / package / "NOTICE"
            notice.parent.mkdir(parents=True)
            shutil.copyfile(work / source / "NOTICE", notice)
            print(f"apk={package} unsigned={unsigned_sha} signed={sha(dest.read_bytes())}")
        if candidates:
            # APEX content trees for the r1 role packages. Projecting them as mounted
            # APEXes in the session is a separate host contract.
            records = admit_candidates(candidates, work, TOOLS / "aapt2")
            sources(cache, work, CONTRACT["ROLE_SOURCES"])
            for record in records:
                module = record["module"]
                spec = CONTRACT["ROLE_PACKAGES"][module]
                keys = app_auth if spec["role"] in APP_ROLES else auth
                dest = product / CONTRACT["destination"](module)
                dest.parent.mkdir(parents=True)
                unsigned_sha = sign(keys, spec["role"], record["path"], dest, work)
                libs = CONTRACT["check_native"](dest, module)
                allowlist = CONTRACT["allowlist_destination"](module)
                if allowlist:
                    (product / allowlist).parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(work / spec["allowlist"], product / allowlist)
                notice = product / "apex" / spec["apex"] / "NOTICE"
                if not notice.exists():
                    shutil.copyfile(work / CONTRACT["NOTICES"][spec["apex"]], notice)
                print(f"apk={spec['package']} role={spec['role']} unsigned={unsigned_sha} "
                      f"signed={sha(dest.read_bytes())} jni={len(libs)}")
        # Content-addressed by both APKs and policy. Identical rebuilds reuse the complete publication.
        h = hashlib.sha256()
        for file in sorted(p for p in product.rglob("*") if p.is_file()):
            h.update(str(file.relative_to(product)).encode() + b"\0" + hashlib.sha256(file.read_bytes()).digest())
        final = BUILDS / h.hexdigest()
        try:
            product.rename(final)
        except OSError as error:
            if error.errno not in (errno.ENOTEMPTY, errno.EEXIST):
                raise
            expected = {p.relative_to(product): p.read_bytes() for p in product.rglob("*") if p.is_file()}
            actual = {p.relative_to(final): p.read_bytes() for p in final.rglob("*") if p.is_file()}
            require(actual == expected, "previously published fixture changed")
        print(f"platform_cert_sha256={signer}\nprofile={final.relative_to(ROOT)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    init_cmd = commands.add_parser("init-authority")
    init_cmd.add_argument("--apps", action="store_true", help="create the app-only role authority")
    commands.add_parser("add-app-roles", help="add missing app-only roles, keeping the others")
    build_cmd = commands.add_parser("build")
    build_cmd.add_argument("--no-wallpaper", action="store_true", help="headless product without WallpaperManagerService")
    build_cmd.add_argument("--cache", type=Path, default=BUILDS / "sources")
    build_cmd.add_argument("--installer", type=Path, help="exact reviewed unsigned upstream fixture")
    build_cmd.add_argument("--settings", type=Path, help="exact reviewed unsigned SettingsProvider")
    build_cmd.add_argument("--shell", type=Path, help="exact reviewed unsigned Shell")
    build_cmd.add_argument("--candidate", type=Path, action="append", default=[],
                           help="reviewed Colab export directory, once per role package")
    opts = parser.parse_args()
    os.umask(0o077)
    if opts.command == "init-authority":
        init_authority(opts.apps)
    elif opts.command == "add-app-roles":
        add_app_roles()
    else:
        require(not opts.candidate or opts.installer, "role packages require the installer")
        build(opts.cache.resolve(), opts.installer, [c.resolve() for c in opts.candidate],
              opts.settings, opts.shell, no_wallpaper=opts.no_wallpaper)


if __name__ == "__main__":
    main()
