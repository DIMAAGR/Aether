#!/bin/sh
# Sem argumentos, verifica os controles. --provisioned testa um perfil real da Apple.
set -eu
cd "$(dirname "$0")/../.."

mode=controls
if [ "$#" -eq 1 ] && [ "$1" = --provisioned ]; then
    mode=provisioned
elif [ "$#" -ne 0 ]; then
    echo "uso: $0 [--provisioned]" >&2
    exit 2
fi

src=tests/fixtures/dex-probe/layout_macos.c
out=target/differential/art/layout-macos
mkdir -p "$out"
sw_vers
sip=$(csrutil status)
printf '%s\n' "$sip"
test "$sip" = "System Integrity Protection status: enabled."
test "$(uname -m)" = arm64
case "$(sw_vers -productVersion)" in
    27.*) ;;
    *) echo "a prova requer macOS 27" >&2; exit 2 ;;
esac
printf 'SDK: %s\n' "$(xcrun --show-sdk-version)"
xcrun clang --version | head -1
xcrun clang -arch arm64 -mmacosx-version-min=27.0 -Wall -Wextra -Werror "$src" -o "$out/default"
xcrun clang -arch arm64 -mmacosx-version-min=27.0 -Wall -Wextra -Werror "$src" \
    -Wl,-segalign,0x4000,-pagezero_size,0x200000000,-x86_64_layout_emulation,-no_fixup_chains \
    -o "$out/layout"

python3 - "$out" "$mode" <<'PY'
from datetime import datetime, timezone
import os
from pathlib import Path
import plistlib
import re
import shutil
import subprocess
import sys
import tempfile


def command(*args):
    return subprocess.run(args, check=True, capture_output=True).stdout


def run_probe(label, binary, *args):
    result = subprocess.run([binary, *args], capture_output=True, text=True, timeout=30)
    print(f"\n{label}")
    print(result.stdout, end="")
    print(result.stderr, end="")
    print(f"processo: status={result.returncode}")
    return result


def check_pagezero(binary, expected):
    header = command("xcrun", "otool", "-l", binary).decode()
    match = re.search(r"segname __PAGEZERO\s+vmaddr (0x[\da-f]+)\s+vmsize (0x[\da-f]+)", header)
    if not match or int(match[1], 16) != 0 or int(match[2], 16) != expected:
        sys.exit("layout Mach-O divergente")
    print(f"{binary.name}: __PAGEZERO={expected // (1 << 30)} GiB")


def provisioning(app):
    profile = os.environ.get("AETHER_PROVISIONING_PROFILE")
    identity = os.environ.get("AETHER_CODESIGN_IDENTITY")
    if not profile or not identity or identity == "-":
        sys.exit("informe AETHER_PROVISIONING_PROFILE e uma AETHER_CODESIGN_IDENTITY Apple Development")
    bundle_id = os.environ.get("AETHER_PROBE_BUNDLE_ID", "dev.aether.low4gprobe")
    payload = plistlib.loads(command("security", "cms", "-D", "-i", profile))
    expiry = payload["ExpirationDate"]
    if expiry.replace(tzinfo=timezone.utc) <= datetime.now(timezone.utc):
        sys.exit("perfil expirado")
    allowed = payload["Entitlements"]
    app_id = allowed.get("com.apple.application-identifier", "")
    if app_id.partition(".")[2] != bundle_id:
        sys.exit("o perfil precisa conter o App ID exato da prova")
    names = ("com.apple.developer.cross-architecture-support",
             "com.apple.developer.cross-architecture-support-unmanaged")
    entitlement = next((name for name in names if allowed.get(name) is True), None)
    if entitlement is None:
        sys.exit("nenhum entitlement de compatibilidade autorizado no perfil")

    contents = app / "Contents"
    binary = contents / "MacOS" / "layout"
    binary.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(out / "layout", binary)
    shutil.copyfile(profile, contents / "embedded.provisionprofile")
    (contents / "Info.plist").write_bytes(plistlib.dumps({
        "CFBundleExecutable": binary.name,
        "CFBundleIdentifier": bundle_id,
        "CFBundleName": "Aether Low Address Probe",
        "CFBundlePackageType": "APPL",
        "CFBundleVersion": "1",
        "CFBundleShortVersionString": "1.0",
        "LSMinimumSystemVersion": "27.0",
    }))
    entitlements = {entitlement: True, "com.apple.application-identifier": app_id}
    if "com.apple.developer.team-identifier" in allowed:
        entitlements["com.apple.developer.team-identifier"] = allowed["com.apple.developer.team-identifier"]
    with tempfile.NamedTemporaryFile() as ent_file:
        ent_file.write(plistlib.dumps(entitlements))
        ent_file.flush()
        command("codesign", "--force", "--sign", identity,
                "--entitlements", ent_file.name, app)
    command("codesign", "--verify", "--strict", app)
    signed = plistlib.loads(command("codesign", "-d", "--entitlements", "-", app))
    if signed != entitlements:
        sys.exit("entitlements da assinatura divergentes")
    print(f"assinatura e perfil local verificados, entitlement={entitlement}")
    return binary


out = Path(sys.argv[1])
check_pagezero(out / "default", 1 << 32)
check_pagezero(out / "layout", 1 << 33)
for name in ("default", "layout"):
    command("codesign", "--verify", "--strict", out / name)
control = run_probe("controle de leitura, proteção e liberação", out / "default", "high")
if control.returncode or "heap: liberação confirmada" not in control.stdout:
    sys.exit("falha no controle alto")
for name in ("default", "layout"):
    control = run_probe(f"controle ad hoc {name}", out / name)
    if control.returncode != 3 or "mmap(MAP_FIXED): errno=12" not in control.stdout:
        sys.exit(f"mudança no controle ad hoc {name}, investigue antes de integrar")

if sys.argv[2] == "controls":
    print("\nprova provisionada pendente (--provisioned)")
else:
    # O perfil contém identificadores locais. O bundle temporário é removido ao sair.
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        app = Path(tmp) / "Low4GProbe.app"
        try:
            binary = provisioning(app)
        except subprocess.CalledProcessError as error:
            sys.exit(f"falha de provisionamento em {error.cmd[0]}, status {error.returncode}")
        result = run_probe("prova com provisionamento", binary)
        if result.returncode:
            sys.exit("layout provisionado não confirmado")
        print("layout provisionado confirmado")
PY
