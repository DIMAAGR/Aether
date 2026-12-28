#!/usr/bin/env python3
"""Antigravity PreToolUse hook for Aether: routes simple standalone git/ls reads through RTK."""
import json
import re
import sys
from pathlib import Path

RTK = str(Path.home() / ".local/share/aether-context-tools/bin/rtk")
SIMPLE_OP = re.compile(r"^\s*(git\s+(?:status|diff|log)\b|ls\b)")
SHELL_META = re.compile(r"[|&;<>`$\n]")


def main():
    try:
        payload = json.load(sys.stdin)
    except Exception:
        print('{"decision":"allow"}')
        return
    tool = payload.get("toolCall") or {}
    args = tool.get("args") or {}
    cmd = args.get("CommandLine") or ""
    if (
        isinstance(cmd, str)
        and SIMPLE_OP.match(cmd)
        and "rtk" not in cmd
        and "evidence-run" not in cmd
        and not SHELL_META.search(cmd)
    ):
        rewritten = f"{RTK} {cmd.strip()}"
        print(
            json.dumps(
                {
                    "decision": "allow",
                    "overwrite": {"CommandLine": rewritten},
                }
            )
        )
        return
    print('{"decision":"allow"}')


if __name__ == "__main__":
    main()
