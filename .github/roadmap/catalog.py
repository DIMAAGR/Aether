"""Build the public catalogue from the engineering task files and board."""

import argparse
from collections import Counter
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
CONFIG = json.loads((HERE / "config.json").read_text())
REPO = CONFIG["repository"]
GITHUB = f"https://github.com/{REPO}"
SOURCE = f"{GITHUB}/blob/main/"
TASK_ID = re.compile(r"\bAET-\d{3}\b")
STATUS = {
    "Concluída": "Completed",
    "Em andamento": "In progress",
    "Em investigação": "Investigating",
    "Planejada": "Planned",
    "Condicional": "Conditional",
    "Bloqueada": "Blocked",
    "Adiada": "Deferred",
}
AREAS = {
    "Primeiro marco": "Compatibility",
    "Ambiente de referência": "Compatibility",
    "Processo Android": "Compatibility",
    "APK, ART": "Android Runtime",
    "Framework": "Android Runtime",
    "Segurança": "Security",
    "Desempenho": "Performance",
    "CLI": "Developer Tools",
    "Instalação": "Desktop Integration",
    "Modos": "Developer Tools",
    "Expansão": "Desktop Integration",
    "Aether Probe": "Compatibility",
    "Interfaces administrativas": "Developer Tools",
    "Fluxos por aplicativo": "Compatibility",
    "Migração": "Architecture",
    "Pendência": "Security",
}
PERFORMANCE = {42, 43, 44, 64, 71, 86, 88, 90, 103, 115, 116, 132, 133, 136, 137, 141, 142, 143, 145, 146, 150, 151, 152, 155}
ADVANCED = {"Security", "Architecture", "Android Runtime"}
START = "<!-- aether-roadmap:start -->"
END = "<!-- aether-roadmap:end -->"
COMMUNITY = {
    "reference-admission-note": {
        "title": "Document a 16 KiB ELF preflight for contributors",
        "body": "Add a short CONTRIBUTING example using the existing NDK readelf to identify an ARM64 ELF's LOAD alignment. Show one valid and one rejected example from the existing fixtures, with exact commands and the relevant admission contract. The slice needs no loader changes or Android device.",
    },
    "upstream-case-inventory": {
        "title": "Inventory one upstream Bionic case for the differential suite",
        "body": f"For [AET-041]({SOURCE}tasks/041-conformance-upstream.md), identify one small Bionic test that covers a contract the current runner already exercises. Submit the upstream revision, license, harness prerequisites and matching Aether fixture. This starter slice is complete when the entry is documented; running or porting CTS is outside its scope.",
    },
}


def criteria(text, key):
    summaries = {
        "AET-022": "Pin matching ART, runtime and i18n artifacts and the boot class path. Verify the interpreted run and the expected Java exception with the locked hashes.",
        "AET-117": "Require SIGBUS in the publishing thread, verify all 500 corrected rounds and M00, and keep the historical normal exits documented as indeterminate.",
    }
    sections = re.split(r"(?m)^## +", text)
    for section in reversed(sections[1:]):
        heading, _, body = section.partition("\n")
        if re.match(r"(Critérios|Entrega e critérios|Matriz e aceite|Pendências de aceite|Aceite delimitado|Trabalho e aceite|Alternativas e matriz|Matriz comum)", heading, re.I):
            return {"heading": heading, "text": body.strip()}
    checks = [line for line in text.splitlines() if re.match(r"^\s*- \[[ xX]\]", line)]
    if checks:
        return {"heading": None, "text": "\n".join(checks)}
    return {"heading": None, "text": "", "summary": summaries.get(key)}


def load():
    titles = dict(line.split("\t", 1) for line in (HERE / "titles.tsv").read_text().splitlines())
    milestones = {}
    names = {}
    for line in (ROOT / "docs/roadmap/roadmap.md").read_text().splitlines():
        match = re.match(r"^\| \*\*(M\d+(?:\.\d+)?) · ([^*]+)\*\*", line)
        if match:
            milestone, name = match.groups()
            names[milestone] = name
            for number in re.findall(r"tasks/(\d{3})-[^ )]+\.md", line):
                milestones.setdefault(number, []).append(milestone)
    tasks = {}
    section = ""
    for line in (ROOT / "tasks/README.md").read_text().splitlines():
        if line.startswith("## "):
            section = line[3:]
        match = re.match(r"^\| (AET-(\d{3})) \| \[(.*?)\]\(([^)]+)\) \| (.*?) \| (.*?) \|$", line)
        if not match:
            if line.startswith("| AET-"):
                raise ValueError(f"Unrecognized task row: {line}")
            continue
        key, number, portuguese, filename, source_state, dependency_note = match.groups()
        if key in tasks:
            raise ValueError(f"Duplicate task {key}")
        component = next(value for prefix, value in AREAS.items() if section.startswith(prefix))
        if int(number) in PERFORMANCE:
            component = "Performance"
        if int(number) == 153:
            component = "Android Runtime"
        elif int(number) in {131, 147, 154}:
            component = "Developer Tools"
        elif int(number) in {138, 139, 149}:
            component = "Security"
        elif int(number) in {134, 135, 140, 144, 148, 156, 157, 168, 169}:
            component = "Architecture"
        state = next((value for prefix, value in STATUS.items() if source_state.startswith(prefix)), None)
        if state is None:
            raise ValueError(f"Unknown state for {key}: {source_state}")
        path = f"tasks/{filename}"
        text = (ROOT / path).read_text()
        if not re.match(rf"^# {key}\b", text):
            raise ValueError(f"Task heading disagrees with board: {path}")
        tasks[key] = {
            "id": key, "title": titles[number], "technical_title": portuguese, "path": path,
            "status": state, "technical_status": source_state,
            "dependencies": list(dict.fromkeys(TASK_ID.findall(dependency_note))),
            "dependency_note": dependency_note, "criteria": criteria(text, key),
            "milestones": list(dict.fromkeys(milestones.get(number, []))),
            "component": component, "priority": CONFIG["priorities"].get(key, "Unranked"),
            "difficulty": "Advanced" if component in ADVANCED or key in {"AET-096", "AET-097"} else "Intermediate",
        }
    actual = {p.relative_to(ROOT).as_posix() for p in (ROOT / "tasks").glob("[0-9][0-9][0-9]-*.md")}
    assert actual == {t["path"] for t in tasks.values()}, "Task board and files disagree"
    assert {key[4:] for key in tasks} == titles.keys(), "Missing or stale public English title"
    for task in tasks.values():
        if set(task["dependencies"]) - tasks.keys():
            raise ValueError(f"Unknown dependencies for {task['id']}")
    return dict(sorted(tasks.items())), names


def block(tasks, names, links):
    def progress(group):
        total = len(group)
        done = sum(task["status"] == "Completed" for task in group)
        percent = round(100 * done / total) if total else 0
        filled = round(percent / 5)
        return f"`{'█' * filled}{'░' * (20 - filled)}` {percent}% ({done}/{total})"

    counts = Counter(t["status"] for t in tasks.values())
    project = CONFIG["project_number"]
    owner = REPO.split("/")[0]
    project_url = f"https://github.com/users/{owner}/projects" + (f"/{project}" if project else "")
    result = [
        START, "### Task progress", "",
        "Percentages show the share of tracked roadmap tasks completed. They measure the planned work in this catalogue and do not measure product completion or Android compatibility coverage.", "",
        "| Total | Completed | In progress | Investigating | Planned | Conditional | Blocked | Deferred |",
        "| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
        "| " + " | ".join(str(n) for n in (len(tasks), *(counts[s] for s in dict.fromkeys(STATUS.values())))) + " |",
        "", "Overall " + progress(tasks.values()), "",
        f"[GitHub Issues]({GITHUB}/issues) · [GitHub Projects]({project_url}) · [Contributing](CONTRIBUTING.md)", "",
    ]
    if not project:
        result.extend(["The Projects link opens the owner’s Projects list until the public board is provisioned.", ""])
    result.extend(["| Milestone or area | Planned-task progress |", "| --- | --- |"])
    for key, name in names.items():
        result.append(f"| {key} · {name} | {progress([t for t in tasks.values() if key in t['milestones']])} |")
    for area in sorted({t["component"] for t in tasks.values()}):
        result.append(f"| {area} | {progress([t for t in tasks.values() if t['component'] == area])} |")
    result.append("")
    for area in sorted({t["component"] for t in tasks.values()}):
        entries = [t for t in tasks.values() if t["component"] == area]
        result.extend([f"<details>", f"<summary>{area} · {len(entries)} tasks</summary>", "",
                       "| AET | Scope | Status |", "| --- | --- | --- |"])
        for t in entries:
            key = t["id"]
            issue = f" · [#{links[key]}]({GITHUB}/issues/{links[key]})" if key in links else ""
            result.append(f"| [{key}]({t['path']}){issue} | {t['title']} | {t['status']} |")
        result.extend(["", "</details>", ""])
    result.append(END)
    return "\n".join(result)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--write", action="store_true")
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--inventory", action="store_true")
    args = parser.parse_args()
    tasks, names = load()
    if args.inventory:
        print(json.dumps(list(tasks.values()), indent=2, ensure_ascii=False))
        return
    link_file = HERE / "issue-links.json"
    links = json.loads(link_file.read_text()) if link_file.exists() else {}
    if set(links) - tasks.keys() or any(type(value) is not int or value < 1 for value in links.values()):
        raise SystemExit("Invalid Issue link map")
    readme = ROOT / "README.md"
    current = readme.read_text()
    if current.count(START) != 1 or current.count(END) != 1:
        raise SystemExit("Expected one managed README block")
    left, rest = current.split(START, 1)
    _, right = rest.split(END, 1)
    updated = left + block(tasks, names, links) + right
    if args.check:
        if updated != current:
            raise SystemExit("README catalogue differs. Run catalog.py --write.")
    else:
        readme.write_text(updated)


if __name__ == "__main__":
    main()
