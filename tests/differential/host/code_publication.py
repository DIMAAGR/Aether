#!/usr/bin/env python3
"""AET-092: publish the Native Probe RX page by each macOS mechanism.

Each profile signs a temporary copy of `code_publication.c`. The production CLI,
its signature and its entitlements are not touched. Pass `--observe` to print
the matrix without comparing it with the recorded expectations.
"""

import argparse
import glob
import hashlib
import json
import os
import re
from pathlib import Path
import platform
import plistlib
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
import time


ROOT = Path(__file__).resolve().parents[3]
SOURCE = Path(__file__).with_name("code_publication.c")
FIXTURE = ROOT / "tests/fixtures/native-probe/build/libprobe.so"
PAGE = 16384
CARRIER_PAGES = 64
REPORTS = Path.home() / "Library/Logs/DiagnosticReports"

SANDBOX = "com.apple.security.app-sandbox"
JIT = "com.apple.security.cs.allow-jit"
ALLOWLIST = "com.apple.security.cs.jit-write-allowlist"
UNSIGNED = "com.apple.security.cs.allow-unsigned-executable-memory"
DLV = "com.apple.security.cs.disable-library-validation"

# (nome, Hardened Runtime, entitlements, bundle com App Sandbox)
PROFILES = (
    ("adhoc", False, (), False),
    ("runtime", True, (), False),
    ("runtime-jit", True, (JIT,), False),
    ("runtime-jit-allowlist", True, (JIT, ALLOWLIST), False),
    ("runtime-dlv", True, (DLV,), False),
    ("runtime-unsigned", True, (UNSIGNED,), False),
    ("sandbox-runtime", True, (SANDBOX,), True),
    ("sandbox-runtime-jit", True, (SANDBOX, JIT), True),
    ("sandbox-runtime-dlv", True, (SANDBOX, DLV), True),
)

MODES = (
    "anon", "jit", "jit-fixed", "jit-hint", "jit-carve", "jit-two", "jit-mprotect", "jit-thread",
    "jit-write-in-exec", "jit-exec-in-write", "jit-callback", "dual-shm",
    "dual-remap", "jit-remap", "file-raw", "carrier-nosig", "carrier", "dlopen",
)

BENCHES = (
    ("adhoc", "bench-anon"),
    ("runtime-unsigned", "bench-anon"),
    ("runtime-jit", "bench-jit"),
    ("adhoc", "bench-carrier"),
    ("runtime-dlv", "bench-carrier"),
)

# Resultado esperado por perfil e modo, com a classificação do relatório do
# macOS quando o processo termina por sinal. Registrado a partir da primeira
# observação em 5 dez. 2026 (macOS 27.0, 26A428, M3).
EXPECTED = Path(__file__).with_name("code_publication.tsv")


def elf_rx_page(data):
    """Return the RX page image, its offset in the ELF and the entry offset."""
    if data[:4] != b"\x7fELF" or data[4] != 2 or data[5] != 1:
        raise SystemExit("libprobe.so não é ELF64 little-endian")
    phoff, shoff = struct.unpack_from("<QQ", data, 0x20)
    phentsize, phnum, shentsize, shnum = struct.unpack_from("<HHHH", data, 0x36)
    loads = []
    for i in range(phnum):
        p_type, flags, offset, vaddr, _, filesz, memsz, _ = struct.unpack_from(
            "<IIQQQQQQ", data, phoff + i * phentsize)
        if p_type == 1 and flags & 1:
            loads.append((offset, vaddr, filesz))
    if len(loads) != 1:
        raise SystemExit("esperado um PT_LOAD executável")
    offset, vaddr, filesz = loads[0]
    page_vaddr = vaddr & ~(PAGE - 1)
    if vaddr + filesz > page_vaddr + PAGE:
        raise SystemExit("segmento RX maior que uma página")
    image = bytearray(PAGE)
    image[vaddr - page_vaddr:vaddr - page_vaddr + filesz] = data[offset:offset + filesz]
    sections = [struct.unpack_from("<IIQQQQIIQQ", data, shoff + i * shentsize)
                for i in range(shnum)]
    for _, sh_type, _, _, sym_off, sym_size, link, _, _, entsize in sections:
        if sh_type != 11:  # SHT_DYNSYM
            continue
        str_off = sections[link][4]
        for at in range(sym_off, sym_off + sym_size, entsize):
            name, _, _, _, value, _ = struct.unpack_from("<IBBHQQ", data, at)
            end = data.index(b"\0", str_off + name)
            if data[str_off + name:end] == b"aether_probe":
                return bytes(image), page_vaddr, value - page_vaddr
    raise SystemExit("símbolo aether_probe ausente")


def run(command, **kwargs):
    return subprocess.run(command, check=True, capture_output=True, text=True, **kwargs)


def sign(path, identifier, *, hardened=False, entitlements=None):
    command = ["codesign", "--force", "--sign", "-", "--identifier", identifier]
    if hardened:
        command += ["--options", "runtime"]
    if entitlements:
        command += ["--entitlements", entitlements]
    run([*command, path])


def signature(executable):
    result = run(["codesign", "--display", "--verbose=2", "--xml", "--entitlements", "-",
                  executable])
    flags = next((line.split("flags=")[1].split()[0] for line in result.stderr.splitlines()
                  if "flags=" in line), "?")
    entitlements = plistlib.loads(result.stdout.encode()) if result.stdout else {}
    return flags, sorted(entitlements)


def build_carrier(directory, page_file, pages=CARRIER_PAGES):
    source = directory / "carrier.s"
    source.write_text(
        ".section __TEXT,__aether,regular,pure_instructions\n"
        ".p2align 14\n.globl _aether_carrier\n_aether_carrier:\n"
        f".rept {pages}\n.incbin \"{page_file}\"\n.endr\n")
    carrier = directory / "libaether_carrier.dylib"
    run(["xcrun", "clang", "-dynamiclib", "-o", carrier, source,
         "-Wl,-install_name,@rpath/libaether_carrier.dylib"])
    sign(carrier, "dev.aether.aet092.carrier")
    return carrier


def prepare(directory, probe, name, hardened, entitlements, sandboxed, files):
    identifier = f"dev.aether.aet092.{name}"
    plist = None
    if entitlements:
        plist = directory / f"{name}.entitlements"
        plist.write_bytes(plistlib.dumps({key: True for key in entitlements}))
    if not sandboxed:
        own = directory / name
        own.mkdir()
        executable = Path(shutil.copy2(probe, own / f"aet092-{name}"))
        sign(executable, identifier, hardened=hardened, entitlements=plist)
        run(["codesign", "--verify", "--strict", executable])
        # Cópias próprias: uma assinatura registrada fica associada ao vnode.
        return executable, {
            "page": files["page"],
            "raw": Path(shutil.copyfile(files["raw"], own / "raw-code.bin")),
            "carrier": Path(shutil.copy2(files["carrier"], own / files["carrier"].name)),
        }
    contents = directory / name / "AetherCodePublication.app/Contents"
    executable = contents / "MacOS" / f"aet092-{name}"
    executable.parent.mkdir(parents=True)
    (contents / "Resources").mkdir()
    (contents / "Frameworks").mkdir()
    (contents / "Info.plist").write_bytes(plistlib.dumps({
        "CFBundleIdentifier": identifier,
        "CFBundleExecutable": executable.name,
        "CFBundleName": "AetherCodePublication",
        "CFBundlePackageType": "APPL",
        "CFBundleVersion": "1",
    }))
    shutil.copy2(probe, executable)
    inside = {
        "page": Path(shutil.copyfile(files["page"], contents / "Resources/page.bin")),
        "raw": Path(shutil.copyfile(files["raw"], contents / "Resources/raw-code.bin")),
        "carrier": Path(shutil.copy2(files["carrier"],
                                     contents / "Frameworks" / files["carrier"].name)),
    }
    app = contents.parent
    sign(app, identifier, hardened=hardened, entitlements=plist)
    run(["codesign", "--verify", "--strict", app])
    return executable, inside


def execute(executable, mode, files, entry, timeout=30):
    extra = {"file-raw": files["raw"]}.get(mode, files["carrier"])
    process = subprocess.Popen(
        [executable, mode, files["page"], hex(entry), extra],
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    output, _ = process.communicate(timeout=timeout)
    return process.pid, process.returncode, output


def outcome(status, output):
    if status < 0:
        return signal.Signals(-status).name
    if status == 0:
        returns = [line.split(": ")[1] for line in output.splitlines()
                   if line.startswith("retorno: ")]
        return "retorno " + "/".join(returns) if returns else "saída 0"
    failure = next((line for line in output.splitlines()
                    if line.startswith(("falha:", "dlopen:"))), "")
    library = re.search(r"not valid for use in process: (.*?)\)(?:,|$)", failure)
    reason = library.group(1) if library else failure.split(": ", 1)[-1]
    return f"saída {status}" + (f" ({reason})" if failure else "")


def crash_reports(pids, since):
    """Map PID to selected fields of the macOS crash reports."""
    found = {}
    deadline = time.time() + 20
    while time.time() < deadline:
        for path in glob.glob(str(REPORTS / "aet092-*.ips")):
            if os.path.getmtime(path) < since:
                continue
            with open(path, encoding="utf-8") as report:
                report.readline()
                try:
                    body = json.loads(report.read())
                except json.JSONDecodeError:
                    continue
            pid = body.get("pid")
            if pid in pids and pid not in found:
                termination = body.get("termination", {})
                images = body.get("usedImages", [])
                thread = body.get("threads", [{}])[body.get("faultingThread", 0)]
                frames = thread.get("frames", [{}])
                index = frames[0].get("imageIndex")
                image = images[index] if index is not None and index < len(images) else {}
                top = frames[0].get("symbol") or (
                    "página publicada" if not image.get("name") else image["name"])
                found[pid] = " | ".join(str(part) for part in (
                    termination.get("namespace"), termination.get("code"),
                    termination.get("indicator"), top) if part is not None)
        if set(pids) <= set(found):
            break
        time.sleep(1)
    return found


def differential_driver():
    rows = run(["cargo", "test", "--release", "--locked", "--test", "differential",
                "--no-run", "--message-format=json"], cwd=ROOT).stdout
    return next(Path(row["executable"]) for row in map(json.loads, rows.splitlines())
                if row.get("executable") and row["target"]["name"] == "differential")


# Controle com o runtime atual: cópias assinadas da CLI e do worker Bionic,
# sem alterar os binários de produção. (perfil, Hardened Runtime, entitlements)
CONTROL_PROFILES = (("adhoc", False, ()), ("runtime-jit", True, (JIT,)),
                    ("runtime-unsigned", True, (UNSIGNED,)))
WX = "W^X: nenhuma região gravável e executável"
BIONIC = ("processo: 664 acessos TLS adaptados na carga", "W^X verificado",
          "linux: exit_group=40")
# Por perfil: (caso, status esperado, trechos exigidos na saída)
CONTROLS = {
    "adhoc": (("probe", 0, (WX, "retorno: 42")), ("trap", 5, ("SIGTRAP",)),
              ("bionic", 40, BIONIC)),
    "runtime-jit": (("probe", 5, (WX, "SIGKILL")), ("trap", 5, ("SIGKILL",)),
                    ("bionic", -9, ())),
    "runtime-unsigned": (("probe", 0, (WX, "retorno: 42")), ("trap", 5, ("SIGTRAP",)),
                         ("bionic", 40, BIONIC)),
}


def controls(directory):
    run(["cargo", "build", "--locked", "--release", "--bin", "aether"], cwd=ROOT)
    driver = differential_driver()
    fixtures = ROOT / "tests/fixtures"
    commands = {
        "probe": ("aether", ["probe", FIXTURE]),
        "trap": ("aether", ["call", fixtures / "elf-minimal/build/libaether_fault.so",
                            "aether_fixture_trap"]),
        "bionic": ("worker", ["linux-worker", fixtures / "process-entry/build/bionic-entry",
                              "1", "AETHER_PROBE=5"]),
    }
    failures = []
    print("## Controle com a CLI e o worker Bionic do Aether\n")
    for name, hardened, entitlements in CONTROL_PROFILES:
        plist = None
        if entitlements:
            plist = directory / f"control-{name}.entitlements"
            plist.write_bytes(plistlib.dumps({key: True for key in entitlements}))
        binaries = {}
        for kind, source in (("aether", ROOT / "target/release/aether"), ("worker", driver)):
            copy = Path(shutil.copy2(source, directory / f"aet092-{kind}-{name}"))
            sign(copy, f"dev.aether.aet092.{kind}.{name}", hardened=hardened, entitlements=plist)
            binaries[kind] = copy
        flags, granted = signature(binaries["aether"])
        print(f"perfil {name}: flags {flags}, entitlements {granted}")
        for case, status, present in CONTROLS[name]:
            kind, arguments = commands[case]
            result = subprocess.run(
                [binaries[kind], *arguments], cwd=ROOT, capture_output=True, text=True,
                timeout=60, env={**os.environ, "AETHER_BIONIC_NO_TRACE": "1"})
            output = result.stdout + result.stderr
            lines = [line for line in output.splitlines() if any(
                key in line for key in ("retorno", "W^X", "encerrado", "exit_group",
                                        "acessos TLS", "carga do", "execução do"))]
            print(f"{name} · {case}: status {result.returncode}")
            print("\n".join(f"  {line}" for line in lines))
            if result.returncode != status or any(key not in output for key in present):
                failures.append(f"controle {name} {case}: status {result.returncode}")
    print()
    return failures


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--observe", action="store_true")
    parser.add_argument("--no-bench", action="store_true")
    args = parser.parse_args()
    if (platform.system(), platform.machine()) != ("Darwin", "arm64"):
        raise SystemExit("A prova requer macOS ARM64 nativo")
    for command in (("sw_vers",), ("csrutil", "status"), ("xcrun", "clang", "--version")):
        subprocess.run(command, check=True)
    subprocess.run([ROOT / "tests/fixtures/native-probe/build.sh"], cwd=ROOT, check=True)
    data = FIXTURE.read_bytes()
    image, page_vaddr, entry = elf_rx_page(data)
    print(f"libprobe.so sha256: {hashlib.sha256(data).hexdigest()}")
    print(f"página RX: vaddr 0x{page_vaddr:x}, aether_probe em +0x{entry:x}, "
          f"bytes {image[entry:entry + 8].hex()}")
    print(f"página publicada sha256: {hashlib.sha256(image).hexdigest()}", flush=True)

    mismatches = []
    with tempfile.TemporaryDirectory(prefix="aether-code-publication-", dir="/private/tmp") as path:
        directory = Path(path)
        page_file = directory / "page.bin"
        page_file.write_bytes(image)
        raw = Path(shutil.copyfile(page_file, directory / "raw-code.bin"))
        probe = directory / "code_publication"
        run(["xcrun", "clang", "-O2", "-Wall", "-Wextra", "-Werror", "-o", probe, SOURCE])
        carrier = build_carrier(directory, page_file)
        files = {"page": page_file, "raw": raw, "carrier": carrier}
        flags, _ = signature(carrier)
        print(f"Mach-O portador: {CARRIER_PAGES} páginas em __TEXT,__aether, assinatura {flags}")

        executables = {}
        for name, hardened, entitlements, sandboxed in PROFILES:
            executable, profile_files = prepare(
                directory, probe, name, hardened, entitlements, sandboxed, files)
            executables[name] = (executable, profile_files)
            flags, granted = signature(executable)
            print(f"perfil {name}: flags {flags}, entitlements {granted}", flush=True)

        started = time.time() - 1
        results, reports = {}, {}
        for name, *_ in PROFILES:
            executable, profile_files = executables[name]
            for mode in MODES:
                pid, status, output = execute(executable, mode, profile_files, entry)
                results[(name, mode)] = (pid, status, output)
                if status < 0:
                    # O ReportCrash descarta relatórios em rajada: aguardar cada um.
                    reports.update(crash_reports({pid}, started))


        expected = {}
        for line in EXPECTED.read_text(encoding="utf-8").splitlines()[1:]:
            name, mode, result, report = (line.split("\t") + [""])[:4]
            expected[(name, mode)] = (result, report)
        print("\n## Matriz\n")
        print("perfil\tmodo\tresultado\trelatório do macOS")
        missing = 0
        for (name, mode), (pid, status, output) in results.items():
            result, report = outcome(status, output), reports.get(pid, "")
            print(f"{name}\t{mode}\t{result}\t{report}")
            want = expected.get((name, mode), ("", ""))
            # A classificação do término é comparada; o frame é informativo.
            # O ReportCrash pode omitir relatórios de um mesmo processo em
            # sequência, e a ausência é contada à parte.
            termination = " | ".join(report.split(" | ")[:3])
            missing += status < 0 and not report
            if args.observe:
                continue
            if result != want[0] or (report and termination != want[1]):
                mismatches.append(f"{name} {mode}: esperado {want!r}, "
                                  f"observado {(result, termination)!r}")
        print(f"\n{len(results)} casos; {missing} término(s) por sinal sem relatório do macOS")

        print("\n## Saídas detalhadas\n")
        for (name, mode), (pid, status, output) in results.items():
            print(f"### {name} · {mode} · status {status}")
            print(output.replace(str(directory), "<tmp>"), end="")
            if pid in reports:
                print(f"relatório: {reports[pid]}")
            print()

        mismatches += controls(directory)

        if not args.no_bench:
            print("## Medições\n")
            for name, mode in BENCHES:
                executable, profile_files = executables[name]
                pid, status, output = execute(executable, mode, profile_files, entry, 300)
                print(f"### {name} · {mode} · status {status}")
                print(output.replace(str(directory), "<tmp>"), flush=True)
                if status != 0:
                    mismatches.append(f"medição {name} {mode}: status {status}")

    if mismatches:
        print("\n".join(mismatches), file=sys.stderr)
        raise SystemExit("observação diferente da registrada")


if __name__ == "__main__":
    main()
