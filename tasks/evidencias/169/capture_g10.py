#!/usr/bin/env python3
"""AET-169 G10.2: sessões de referência (regime SystemServer) da calculadora do
catálogo (org.fossify.math, já instalada) com o contador Binder, para achar e
capturar as chamadas do app às 12 fachadas da matriz B2 em uma interação.
Não é bateria de validação: é coleta de fixture (ADR 075).

- `discover`: uma sessão só com o contador. A tabela de saída lista as
  chamadas do app a qualquer serviço do system_server.
- `capture SPEC`: uma sessão com a captura dos códigos escolhidos
  (`descritor:código,código;...`, até 16 interfaces).

As duas sessões rodam o roteiro funcional da calculadora (7 + 8 = 15). Espera o
usuário ficar ocioso por pelo menos 60 s (até WAIT_MIN minutos), porque a sessão
tem janela; nunca captura a tela nem injeta eventos globais.

Uso: capture_g10.py BINÁRIO auto discover|capture [SPEC] [WAIT_MIN]
Para o áudio de clique, SPEC = android.media.IAudioService:182,51.
Use o binário counter-audit. O executor imprime o destino e verifica os logs.
"""
import json
import os
import secrets
import struct
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import measure  # noqa: E402

ROOT = Path(__file__).resolve().parents[3]
WORKSPACE = ROOT / "target/differential"
SCRIPT = ROOT / "tasks/evidencias/118/calculator-input-1080x2400.script"
sys.path.insert(0, str(ROOT / "tests/support"))
sys.path.insert(0, str(ROOT / "tests/differential"))
import batch
import binder_count
import suite_store

PACKAGE = "org.fossify.math"
CALCULATOR = ["run", PACKAGE, "--regime", "systemserver", "-l", "--hold", "60"]
AUDIO = "android.media.IAudioService"


def check_script(preview):
    markers = ["script steps=10 drawable=1080x2400", "script step=6 expect=7+8 ",
               "script step=8 match=d547d649bdf0d2c2 ", "script complete steps=10 "]
    if ("script failure=" in preview or preview.count(" tap x=") != 4
            or any(preview.count(marker) != 1 for marker in markers)
            or sorted(markers, key=preview.index) != markers):
        raise ValueError("incomplete AET-170 calculator script")


def check_audio(lines, calls):
    token = struct.pack("<II", 0x53595354, len(AUDIO)) + AUDIO.encode("utf-16le") + bytes(2)
    token += bytes(-len(token) % 4)
    requests, replies = {}, set()
    for line in lines:
        fields = dict(part.split("=", 1) for part in line.split()[1:])
        key = fields["id"]
        if fields["dir"] == "request":
            if (fields["sender"], fields["target"], fields["interface"]) != (PACKAGE, "system_server", AUDIO):
                continue
            if key in requests or fields["objects"] != "-":
                raise ValueError("ambiguous audio request")
            parcel = bytes.fromhex(fields["hex"])
            if not parcel[8:].startswith(token):
                raise ValueError("invalid audio interface")
            args = parcel[8 + len(token):]
            if fields["code"] == "51":
                if args not in (struct.pack("<ii", 0, 0), struct.pack("<ii", 0, -2)):
                    raise ValueError("unexpected click effect or user")
            elif fields["code"] != "182" or args:
                raise ValueError("unexpected audio operation")
            requests[key] = fields["code"]
        elif key in requests:
            if (fields["dir"] != "reply" or key in replies or requests[key] != "182"
                    or fields["status"] != "0" or fields["objects"] != "-"
                    or bytes.fromhex(fields["hex"]) != bytes(8)):
                raise ValueError("unexpected audio reply")
            replies.add(key)
    for code, direction in (("182", "0"), ("51", "1")):
        ids = {key for key, value in requests.items() if value == code}
        if not ids or len(ids) != calls.get((PACKAGE, "system_server", AUDIO, code, direction)):
            raise ValueError("incomplete audio capture")
        if code == "182" and ids != replies:
            raise ValueError("missing navigation repeat reply")


def session(binary, spec, out):
    out.mkdir(mode=0o700)
    if spec is not None and not spec:
        raise ValueError("empty selection")
    env = {k: v for k, v in os.environ.items() if not k.startswith("AETHER_")}
    env.update(AETHER_BINDER_COUNT="1", AETHER_APP_SCRIPT=str(SCRIPT))
    if spec:
        env["AETHER_BINDER_CAPTURE"] = spec
    meta = {"binary": binary, "command": CALCULATOR, "selection": spec,
            "idle_s": measure.idle(), "load": os.getloadavg(), "started_monotonic": time.monotonic()}
    if meta["idle_s"] < 60:
        raise batch.Blocked("host deixou de estar ocioso")
    with (out / "stdout.log").open("xb") as so, (out / "stderr.log").open("xb") as se:
        result = subprocess.run([binary, *CALCULATOR], cwd=ROOT, stdout=so, stderr=se, env=env)
    meta.update(ended_monotonic=time.monotonic(), exit=result.returncode)
    (out / "meta.json").write_text(json.dumps(meta, indent=1))
    (out / "exit.txt").write_text(f"{result.returncode}\n")
    result.check_returncode()
    _, folder = batch.sessions(out)
    if folder.parent != WORKSPACE or json.loads((folder / "regime.json").read_text())["regime"] != "systemserver":
        raise ValueError("missing SystemServer reference")
    check_script((folder / "preview.stdout").read_text())
    with (out.parent / "binder-count.tsv").open("xb") as table, (out / "count.stderr").open("xb") as err:
        counted = subprocess.run([sys.executable, ROOT / "tests/differential/binder_count.py", "--aidl",
                                  ROOT / "tests/differential/aidl/r1-transactions.tsv", folder],
                                 stdout=table, stderr=err)
    (out / "count.exit").write_text(f"{counted.returncode}\n")
    counted.check_returncode()
    if spec:
        with (folder / "authority.stderr").open(errors="replace") as stream:
            lines = [line for line in stream if line.startswith("binder-capture ")]
        if not any(f"dir=request sender={PACKAGE} " in line for line in lines):
            raise ValueError("no app request captured")
        if spec in (f"{AUDIO}:182,51", f"{AUDIO}:51,182"):
            check_audio(lines, binder_count.read(folder)[0])
        (out.parent / "captures.txt").write_text("".join(lines))
        (out.parent / ".keep").write_text("AET-169 G10.2: referência Binder\n")


def main(binary, outdir, mode, spec=None, wait_min=180):
    if outdir == "auto":
        folder = suite_store.destination(WORKSPACE, "aet-169", secrets.token_hex(5))
    else:
        folder = Path(outdir).absolute()
        if folder.parent != WORKSPACE / "suites/aet-169" or not suite_store.DATED.fullmatch(folder.name):
            raise ValueError("use auto ou um destino UTC canônico de aet-169")
        suite_store.folders(WORKSPACE)
    deadline = time.monotonic() + 60 * wait_min
    while measure.idle() < 60:
        if time.monotonic() >= deadline:
            return 3
        time.sleep(30)
    case = batch.Case(f"{mode}-00", "AET-169", "Referência Binder da calculadora",
                      lambda path: session(binary, spec, path))
    return batch.run([[case]], folder, workers=1)


if __name__ == "__main__":
    args = sys.argv[1:]
    if len(args) < 3 or args[2] not in ("discover", "capture") or (args[2] == "capture" and len(args) < 4):
        sys.exit(__doc__)
    spec, rest = (args[3], args[4:]) if args[2] == "capture" else (None, args[3:])
    sys.exit(main(args[0], args[1], args[2], spec, *(int(a) for a in rest)))
