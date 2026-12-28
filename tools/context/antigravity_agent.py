"""Register `antigravity` as a first-class agent in local Context Mode 2.2.7.

Context Mode 2.2.7 hardcodes `AGENT_IDS` without `antigravity`, and Antigravity
launches global stdio MCP servers with `cwd = /`. Reusing another agent id
(`gemini`, `vscode`, `claude-code`) would falsify attribution in `ctx_stats`
and/or resolve the wrong project directory.

This script applies a minimal, version-pinned, reversible edit to `server.mjs`
only, preserving `.aether-original` untouched and leaving Claude Code, Codex,
Gemini CLI and OpenCode unchanged.
"""
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile

VERSION = "2.2.7"
PACKAGE = Path.home() / ".local/share/aether-context-tools/runtime/context-mode/node_modules/context-mode"

EDITS = [
    (
        'var AGENT_IDS = ["claude-code", "codex", "gemini", "qwen", "copilot-cli", "vscode", "kiro", "zcode", "pi", "opencode", "omp"];',
        'var AGENT_IDS = ["claude-code", "codex", "gemini", "qwen", "copilot-cli", "vscode", "kiro", "zcode", "pi", "opencode", "omp", "antigravity"];',
    ),
    (
        "  codex: [],\n  kiro: []\n});",
        "  codex: [],\n  kiro: [],\n  antigravity: READ_IMAGES_AND_PDF\n});",
    ),
    (
        '  opencode: [".config", "opencode"],\n  omp: [".omp"]',
        '  opencode: [".config", "opencode"],\n  omp: [".omp"],\n  antigravity: [".gemini", "config"]',
    ),
    (
        '  kiro: "npm i -g context-mode && context-mode setup --agents kiro",\n  zcode: "npm i -g context-mode && context-mode setup --agents zcode"\n});',
        '  kiro: "npm i -g context-mode && context-mode setup --agents kiro",\n  zcode: "npm i -g context-mode && context-mode setup --agents zcode",\n  antigravity: "aether-context sync"\n});',
    ),
    (
        '  kiro: ["npm i -g context-mode", "context-mode setup --agents kiro"],\n  zcode: ["zcode plugins marketplace add mksglu/context-mode", "zcode plugins install context-mode@context-mode"]\n});',
        '  kiro: ["npm i -g context-mode", "context-mode setup --agents kiro"],\n  zcode: ["zcode plugins marketplace add mksglu/context-mode", "zcode plugins install context-mode@context-mode"],\n  antigravity: ["aether-context sync"]\n});',
    ),
    (
        '    case "vscode":\n      return "arg:workspaceFolder";',
        '    case "vscode":\n    case "antigravity":\n      return "arg:workspaceFolder";',
    ),
    (
        '    case "arg:workspaceFolder": {\n      const i = src.argv.indexOf(WORKSPACE_FOLDER_FLAG);\n      return i < 0 ? void 0 : present(src.argv[i + 1]);\n    }',
        '    case "arg:workspaceFolder": {\n      const i = src.argv.indexOf(WORKSPACE_FOLDER_FLAG);\n      const argDir = i < 0 ? void 0 : present(src.argv[i + 1]);\n      if (argDir !== void 0) return argDir;\n      return src.cwd !== void 0 && src.cwd !== "/" ? present(src.cwd) : void 0;\n    }',
    ),
    (
        "  opencode: opencode_default,\n  omp: pi_default",
        "  opencode: opencode_default,\n  omp: pi_default,\n  antigravity: vscode_default",
    ),
    (
        '  opencode: "directory",\n  omp: "cwd"\n};',
        '  opencode: "directory",\n  omp: "cwd",\n  antigravity: "cwd"\n};',
    ),
    (
        'const fromRoots = agent === "vscode" && !hasWorkspaceFolder(argv) ? await workspaceFromRoots(server) : void 0;\n      const callArgv = fromRoots === void 0 ? argv : [...argv, WORKSPACE_FOLDER_FLAG, fromRoots];',
        'const fromRoots = agent === "antigravity" ? await workspaceFromRoots(server) : (agent === "vscode" && !hasWorkspaceFolder(argv) ? await workspaceFromRoots(server) : void 0);\n      const callArgv = fromRoots === void 0 ? argv : [WORKSPACE_FOLDER_FLAG, fromRoots, ...argv];',
    ),
]


def patched(text):
    if all(text.count(new) == 1 for _, new in EDITS):
        return None
    missing = [old[:60] for old, _ in EDITS if text.count(old) != 1]
    if missing:
        raise SystemExit(f"Unexpected Context Mode source (anchors mismatch: {missing}). Nothing changed.")
    for old, new in EDITS:
        text = text.replace(old, new, 1)
    return text


def unpatched(text):
    if all(text.count(old) == 1 for old, _ in EDITS):
        return None
    if any(text.count(new) != 1 for _, new in EDITS):
        raise SystemExit("Cannot cleanly revert antigravity patch; restore from server.mjs.aether-original.")
    for old, new in EDITS:
        text = text.replace(new, old, 1)
    return text


def write(path, text):
    with tempfile.NamedTemporaryFile(dir=path.parent, mode="w", delete=False) as temp:
        temp.write(text)
    shutil.copymode(path, temp.name)
    os.replace(temp.name, path)


def main(action, package=PACKAGE):
    version = json.loads((package / "package.json").read_text())["version"]
    if version != VERSION:
        raise SystemExit(f"Context Mode {version}: expected {VERSION} before patching.")
    target = package / "server.mjs"
    text = target.read_text()
    if action == "restore":
        reverted = unpatched(text)
        if reverted is not None:
            write(target, reverted)
        print("antigravity agent:", "reverted" if reverted else "absent")
        return
    updated = patched(text)
    if updated is not None:
        backup = package / "server.mjs.aether-original"
        if not backup.exists():
            shutil.copy2(target, backup)
        write(target, updated)
    print("antigravity agent:", "applied" if updated else "current")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "apply")
