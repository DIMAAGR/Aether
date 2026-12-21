"""Compare the approved slots, audit and regression controls without opening an APK."""

import csv
import json
import re
from pathlib import Path

audit = Path(__file__).resolve().parent
roadmap = audit.parents[3] / "docs/roadmap"
model = json.loads(Path("entrega/data.json").read_text())
rows = {row["n"]: row for row in model["rows"]}
initial = {rows[i]["id"] for i in range(1, 101)}
slots = []
for line in (roadmap / "coortes-pos-m06.md").read_text().splitlines():
    if line.startswith("## M"):
        milestone = line.split()[1]
    if not re.match(r"^\| \d+ \|", line):
        continue
    _, number, title, pkg, version, abi, route, _ = map(str.strip, line.split("|"))
    i = int(number)
    assert i == len(slots) + 1 and milestone == f"M{7 + (i - 1) // 10:02}"
    row = rows[model["changes"].get(number, [i])[0]]
    assert pkg.strip(chr(96)) == row["id"]
    assert title.startswith(f"[{row['name']}](https://f-droid.org/packages/{row['id']}/)")
    assert version == f"{row['version']} ({row['vc']})"
    assert abi == ("ARM64" if row["elf"] else "Sem indicação")
    assert ("[Flutter]" in title) == ("libflutter.so" in row["elf"])
    assert route
    slots.append((milestone, i, row, route))

current = {r["id"] for _, _, r, _ in slots}
assert len(slots) == len(current) == 100
assert len(current - initial) == len(initial - current) == 10
archive = (roadmap / "controles-regressao-coortes.md").read_text()
controls = [s.split("|")[3].strip(" "+chr(96)) for s in archive.splitlines() if s.startswith("| M")]
assert len(controls) == 10 and set(controls) == initial - current
ops, eligible = set(), set()
with Path("entrega/selecao-aprovada.csv").open("w", encoding="utf-8-sig", newline="") as out:
    writer = csv.writer(out, delimiter=";")
    writer.writerow(["Marco","Vaga","Aplicativo","ID","Versão","Código","Preflight","Binder","Δ Binder","Δ elegível","Roteiro","SHA-256"])
    for stage, position, r, route in slots:
        pairs = set(r["ops"])
        writer.writerow([stage,position,r["name"],r["id"],r["version"],r["vc"],r["gate"],len(pairs),len(pairs-ops),len(pairs-eligible) if r["passed"] else "—",route,r["sha"]])
        ops.update(pairs)
        if r["passed"]:
            eligible.update(pairs)
assert sum(r["passed"] for _, _, r, _ in slots) == 74
assert (len(ops), len(eligible)) == (675, 618)
print("100 distinct slots, 10 per milestone, 10 replacements, 10 controls, 74 preflights, 675 / 618 Binder pairs")
