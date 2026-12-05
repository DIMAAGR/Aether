#!/usr/bin/env python3
"""AET-037: test signing and App Sandbox on temporary copies of the CLI."""

import hashlib
from pathlib import Path
import platform
import plistlib
import shutil
import signal
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[3]
FIXTURES = ROOT / "tests/fixtures"
SANDBOX = "com.apple.security.app-sandbox"


def run_case(executable, directory, label, args, status, expected, absent=()):
    result = subprocess.run(
        [executable, *args], cwd=directory, capture_output=True, text=True, timeout=20
    )
    output = result.stdout + result.stderr
    print(f"\n{label} — status {result.returncode}", flush=True)
    print(output.replace(str(directory), "<tmp>"), end="", flush=True)
    if (result.returncode != status or any(line not in output for line in expected)
            or any(line in output for line in absent)):
        raise SystemExit(f"{label}: observação inesperada")


def sign(path, identifier, *, hardened=False, entitlements=None):
    command = ["codesign", "--force", "--sign", "-", "--identifier", identifier]
    if hardened:
        command += ["--options", "runtime"]
    if entitlements:
        command += ["--entitlements", entitlements]
    subprocess.run([*command, path], check=True, capture_output=True, text=True)


def describe(label, signed, executable, directory, *, sandboxed=False):
    subprocess.run(["codesign", "--verify", "--strict", signed], check=True)
    result = subprocess.run(
        ["codesign", "--display", "--verbose=2", "--xml", "--entitlements", "-", executable],
        check=True, text=True, capture_output=True,
    )
    print(f"\n{label} — assinatura", flush=True)
    print(result.stderr.replace(str(directory), "<tmp>"), end="", flush=True)
    entitlements = plistlib.loads(result.stdout.encode()) if result.stdout else {}
    print(f"Entitlements: {entitlements}", flush=True)
    if entitlements != ({SANDBOX: True} if sandboxed else {}):
        raise SystemExit(f"{label}: entitlements inesperados")


def bundle(directory, variant, cli, probe, trap, entitlements, *, hardened):
    identifier = f"dev.aether.aet037.resources-{variant}"
    app = directory / variant / "AetherRunnerProbe.app"
    contents = app / "Contents"
    executable = contents / "MacOS/aether-runner-probe"
    resources = contents / "Resources"
    executable.parent.mkdir(parents=True)
    resources.mkdir()
    (contents / "Info.plist").write_bytes(plistlib.dumps({
        "CFBundleIdentifier": identifier,
        "CFBundleExecutable": executable.name,
        "CFBundleName": "AetherRunnerProbe",
        "CFBundlePackageType": "APPL",
        "CFBundleVersion": "1",
    }))
    shutil.copy2(cli, executable)
    allowed_probe = Path(shutil.copyfile(probe, resources / probe.name))
    allowed_trap = Path(shutil.copyfile(trap, resources / trap.name))
    sign(app, identifier, hardened=hardened, entitlements=entitlements)
    describe(variant, app, executable, directory, sandboxed=True)
    return executable, allowed_probe, allowed_trap


def main():
    if (platform.system(), platform.machine()) != ("Darwin", "arm64"):
        raise SystemExit("A prova requer macOS ARM64 nativo")
    for command in (
        ("sw_vers",),
        ("csrutil", "status"),
        ("rustc", "--version"),
        ("xcrun", "clang", "--version"),
    ):
        subprocess.run(command, check=True)
    for fixture in ("native-probe", "elf-minimal"):
        subprocess.run([FIXTURES / fixture / "build.sh"], cwd=ROOT, check=True)
    subprocess.run(["cargo", "build", "--locked", "--release", "--bin", "aether"], cwd=ROOT, check=True)
    cli = ROOT / "target/release/aether"
    fixture = FIXTURES / "native-probe/build/libprobe.so"
    fault = FIXTURES / "elf-minimal/build/libaether_fault.so"
    probe_hash = f"sha256: {hashlib.sha256(fixture.read_bytes()).hexdigest()}"
    wx = "W^X: nenhuma região gravável e executável"
    success = (probe_hash, wx, "pilha: rw-", "retorno: 42",
               "mapeamentos liberados: 49152 bytes, nenhuma região restante no intervalo")
    killed = (probe_hash, wx, "chamada: aether_probe()", "encerrado por SIGKILL (9)")
    trapped = (wx, "chamada: aether_fixture_trap()", "encerrado por SIGTRAP (5)")
    no_return = ("retorno:",)

    with tempfile.TemporaryDirectory(prefix="aether-runner-profile-", dir="/private/tmp") as path:
        directory = Path(path)
        probe = Path(shutil.copyfile(fixture, directory / fixture.name))
        trap = Path(shutil.copyfile(fault, directory / fault.name))
        entitlements = directory / "entitlements.plist"
        entitlements.write_bytes(plistlib.dumps({SANDBOX: True}))

        plain = Path(shutil.copy2(cli, directory / "aether-plain"))
        describe("Ad hoc padrão", plain, plain, directory)
        run_case(plain, directory, "Ad hoc padrão, ELF do lado de fora", ["probe", probe], 0, success)
        run_case(plain, directory, "Ad hoc padrão, trap da fixture",
                 ["call", trap, "aether_fixture_trap"], 5, trapped, no_return)

        hardened = Path(shutil.copy2(cli, directory / "aether-hardened"))
        sign(hardened, "dev.aether.aet037.hardened", hardened=True)
        describe("Hardened Runtime", hardened, hardened, directory)
        run_case(hardened, directory, "Hardened Runtime, entrada no ELF",
                 ["probe", probe], 5, killed, no_return)

        bare = Path(shutil.copy2(cli, directory / "aether-bare-sandbox"))
        sign(bare, "dev.aether.aet037.sandbox", entitlements=entitlements)
        describe("App Sandbox, CLI avulsa", bare, bare, directory, sandboxed=True)
        run_case(bare, directory, "App Sandbox, CLI avulsa antes do comando",
                 [], -signal.SIGTRAP, (), ("uso: aether",))

        for variant, use_hardened in (("sandbox", False), ("sandbox-runtime", True)):
            executable, allowed_probe, allowed_trap = bundle(
                directory, variant, cli, probe, trap, entitlements, hardened=use_hardened
            )
            run_case(executable, directory, f"{variant}, ELF fora do bundle", ["probe", probe],
                     3, ("Operation not permitted (os error 1)", "saída 3"),
                     ("PT_LOAD", "chamada:", "retorno:"))
            run_case(executable, directory, f"{variant}, ELF em Resources", ["probe", allowed_probe],
                     5 if use_hardened else 0, killed if use_hardened else success,
                     no_return if use_hardened else ())
            if not use_hardened:
                run_case(executable, directory, f"{variant}, trap da fixture em Resources",
                         ["call", allowed_trap, "aether_fixture_trap"], 5, trapped, no_return)


if __name__ == "__main__":
    main()
