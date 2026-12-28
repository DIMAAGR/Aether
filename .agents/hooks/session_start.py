#!/usr/bin/env python3
"""Antigravity SessionStart hook for Aether: surfaces index status and mandatory tool workflow."""
import json
import subprocess
import sys
from pathlib import Path

AETHER_CONTEXT = Path.home() / ".local/share/aether-context-tools/bin/aether-context"


def main():
    try:
        payload = json.load(sys.stdin)
    except Exception:
        print("{}")
        return
    cwd = payload.get("cwd") or (payload.get("workspacePaths") or ["."])[0]
    summary = "indisponível"
    if AETHER_CONTEXT.is_file():
        try:
            proc = subprocess.run(
                [str(AETHER_CONTEXT), "status"],
                cwd=cwd,
                capture_output=True,
                text=True,
                timeout=4,
            )
            if proc.returncode == 0:
                data = json.loads(proc.stdout)
                summary = (
                    f"rev={str(data.get('revision', '?'))[:8]} "
                    f"cobertura={data.get('indexed', 0)}/{data.get('eligible', 0)} "
                    f"({data.get('coverage', 0)}%) stale={data.get('stale', 0)} "
                    f"prefix={data.get('prefix', '')}"
                )
        except Exception as err:
            summary = f"erro status ({err})"
    msg = (
        f"[Aether dev-tools hook] Context Mode ({summary}). "
        "Uso obrigatório: ctx_resume/ctx_search/ctx_execute via MCP nativo (`--agent antigravity`), "
        "GitNexus MCP (`impact`/`detect_changes`), RTK em comandos operacionais, `daily` e "
        "`evidence-run` (preservando `umask` do chamador) em builds/testes/benchmarks."
    )
    print(json.dumps({"injectSteps": [{"systemMessage": {"systemMessage": msg}}]}))


if __name__ == "__main__":
    main()
