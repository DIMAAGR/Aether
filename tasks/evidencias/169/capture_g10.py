#!/usr/bin/env python3
"""AET-169 G10.2: sessões de referência (regime SystemServer) da calculadora do
catálogo (org.fossify.math, já instalada) com o contador Binder, para achar e
capturar as chamadas do app às 12 fachadas da matriz B2 que o Counter não faz.
Não é bateria de validação: é coleta de fixture (ADR 075).

- `discover`: uma sessão só com o contador. A tabela de saída lista as
  chamadas do app a qualquer serviço do system_server.
- `capture SPEC`: uma sessão com a captura dos códigos escolhidos
  (`descritor:código,código;...`, até 16 interfaces).

As duas sessões rodam o roteiro funcional da calculadora (7 + 8 = 15). Espera o
usuário ficar ocioso por pelo menos 60 s (até WAIT_MIN minutos), porque a sessão
tem janela; nunca captura a tela nem injeta eventos globais.

Uso: capture_g10.py BINÁRIO OUTDIR discover|capture [SPEC] [WAIT_MIN]
"""
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import measure  # noqa: E402

ROOT = Path(__file__).resolve().parents[3]
WORKSPACE = ROOT / "target/differential"
SCRIPT = ROOT / "tasks/evidencias/118/calculator-input-1080x2400.script"
CALCULATOR = ["run", "org.fossify.math", "-l", "--hold", "60"]


def session(binary, env, out):
    out.mkdir(parents=True)
    before = set(WORKSPACE.glob("activity-*"))
    meta = {"binary": binary, "command": CALCULATOR, "env": env, "idle_s": measure.idle(),
            "load": os.getloadavg(), "started_monotonic": time.monotonic()}
    with (out / "run.stdout").open("wb") as so, (out / "run.stderr").open("wb") as se:
        code = subprocess.run([binary, *CALCULATOR], cwd=ROOT, stdout=so, stderr=se,
                              env={**os.environ, **env, "AETHER_APP_SCRIPT": str(SCRIPT)}).returncode
    meta["ended_monotonic"] = time.monotonic()
    meta["exit"] = code
    for moved in set(WORKSPACE.glob("activity-*")) - before:
        shutil.move(str(moved), str(out / moved.name))
    (out / "meta.json").write_text(json.dumps(meta, indent=1))
    return code


def main(binary, outdir, mode, spec=None, wait_min=180):
    outdir = Path(outdir)
    deadline = time.monotonic() + 60 * wait_min
    while measure.idle() < 60:
        if time.monotonic() > deadline:
            print("usuário não ficou ocioso: sessão não executada")
            return 3
        time.sleep(30)
    outdir.mkdir(parents=True)
    (outdir / ".keep").write_text("AET-169 G10.2: fixtures de referência fixadas\n")
    env = {"AETHER_BINDER_COUNT": "1"}
    if mode == "capture":
        env["AETHER_BINDER_CAPTURE"] = spec
    code = session(binary, env, outdir / f"{mode}-00")
    print(f"{mode}-00 exit={code}", flush=True)
    sessions = sorted((outdir / f"{mode}-00").glob("activity-*"))
    if sessions:
        with (outdir / "binder-count.tsv").open("w") as out:
            counted = subprocess.run(
                [sys.executable, str(ROOT / "tests/differential/binder_count.py"), "--aidl",
                 str(ROOT / "tests/differential/aidl/r1-transactions.tsv"), *map(str, sessions)],
                stdout=out).returncode
        print(f"binder_count exit={counted}")
        if mode == "capture":
            lines = [l for l in (sessions[0] / "authority.stderr").read_text(errors="replace").splitlines()
                     if l.startswith("binder-capture ")]
            (outdir / "captures.txt").write_text("\n".join(lines) + "\n")
            print(f"captures={len(lines)}")
    return code


if __name__ == "__main__":
    args = sys.argv[1:]
    if len(args) < 3 or args[2] not in ("discover", "capture") or (args[2] == "capture" and len(args) < 4):
        sys.exit(__doc__)
    spec, rest = (args[3], args[4:]) if args[2] == "capture" else (None, args[3:])
    sys.exit(main(args[0], args[1], args[2], spec, *(int(a) for a in rest)))
