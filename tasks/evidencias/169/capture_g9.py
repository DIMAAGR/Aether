#!/usr/bin/env python3
"""AET-169 G9/G10: uma sessão de referência (regime SystemServer) do Counter com
o contador Binder e a captura dos parcels que a do G5 não selecionou: o ciclo de
vida da atividade (IActivityClientController, IApplicationThread 41/44/54), a
sessão de janela e as fachadas do G10. Não é bateria de validação: é coleta de
fixture.

Espera o usuário ficar ocioso por pelo menos 60 s (até WAIT_MIN minutos) antes da
sessão com janela; nunca captura a tela nem injeta eventos globais.

Uso: capture_g9.py BINÁRIO OUTDIR [WAIT_MIN]
"""
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import measure  # noqa: E402

ROOT = Path(__file__).resolve().parents[3]
SPEC = ";".join([
    "android.app.IActivityManager:25,26,30,257",
    "android.app.IActivityTaskManager:17",
    "android.app.IActivityClientController:1,2,4,5,7,10,21,46",
    "android.app.IApplicationThread:5,41,44,54",
    "android.view.IWindowManager:4,41,73",
    "android.view.IWindowSession:2,4,6,10,40",
    "android.hardware.display.IDisplayManager:1,5,41,55",
    "android.content.pm.IPackageManager:3,9,20,104,145,209",
    "android.content.IContentProvider:21",
    # G10 facades.
    "android.view.accessibility.IAccessibilityManager:3,19,25,26",
    "com.android.internal.view.IInputMethodManager:1,13,25",
    "com.android.internal.inputmethod.IInputMethodClient:2",
    "android.net.IConnectivityManager:32",
    "android.os.INetworkManagementService:31",
    "com.android.internal.app.IVoiceInteractionManagerService:51",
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
    (outdir / ".keep").write_text("AET-169 G9/G10: fixtures de referência fixadas\n")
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
