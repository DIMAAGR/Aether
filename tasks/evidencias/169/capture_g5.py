#!/usr/bin/env python3
"""AET-169 G5: uma sessão de referência (regime SystemServer) do Counter com o
contador Binder e a captura de parcels de referência, para as fixtures do G5 e a
contagem da A8. Não é bateria de validação: é coleta de fixture.

Espera o usuário ficar ocioso por pelo menos 60 s (até WAIT_MIN minutos) antes da
sessão com janela; nunca captura a tela nem injeta eventos globais.

Uso: capture_g5.py BINÁRIO OUTDIR [WAIT_MIN]
"""
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import measure  # noqa: E402

ROOT = Path(__file__).resolve().parents[3]
SPEC = ";".join([
    "android.content.pm.IPackageManager:3,9,20,104,145,209",
    "android.app.IActivityManager:25,26,30,257",
    "android.app.IActivityTaskManager:17",
    "android.view.IWindowManager:4,41,73",
    "android.hardware.display.IDisplayManager:1,5,41,55",
    "android.app.IApplicationThread:5,54",
    # G8: the settings provider call and the content observers.
    "android.content.IContentProvider:21",
    "android.content.IContentService:1,2,3",
])


def main(binary, outdir, wait_min=180):
    outdir = Path(outdir)
    deadline = time.monotonic() + 60 * wait_min
    while measure.idle() < 60:
        if time.monotonic() > deadline:
            print("usuário não ficou ocioso: captura não executada")
            return 3
        time.sleep(30)
    outdir.mkdir(parents=True)
    (outdir / ".keep").write_text("AET-169 G5: fixtures de referência fixadas\n")
    env = {"AETHER_BINDER_COUNT": "1", "AETHER_BINDER_CAPTURE": SPEC}
    code = measure.one(binary, 3, env, outdir / "capture-00")
    print(f"capture-00 exit={code}", flush=True)
    sessions = sorted((outdir / "capture-00").glob("activity-*"))
    if sessions:
        with (outdir / "binder-count.tsv").open("w") as out:
            counted = subprocess.run(
                [sys.executable, str(ROOT / "tests/differential/binder_count.py"), "--aidl",
                 str(ROOT / "tests/differential/aidl/r1-transactions.tsv"), *map(str, sessions)],
                stdout=out).returncode
        print(f"binder_count exit={counted}")
        lines = [l for l in (sessions[0] / "authority.stderr").read_text(errors="replace").splitlines()
                 if l.startswith("binder-capture ")]
        (outdir / "captures.txt").write_text("\n".join(lines) + "\n")
        print(f"captures={len(lines)}")
    return code


if __name__ == "__main__":
    if len(sys.argv) not in (3, 4):
        sys.exit(__doc__)
    sys.exit(main(sys.argv[1], sys.argv[2], *(int(a) for a in sys.argv[3:])))
