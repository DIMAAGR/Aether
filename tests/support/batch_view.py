"""Read-only projection of the batch journal. No runner imports."""
from collections import Counter

COLORS = dict(PENDING=90, RUNNING=36, APPROVED=32, FAILED=31, BLOCKED=33, SKIPPED=90, CANCELLED=33)
FINAL = set(COLORS) - {"PENDING", "RUNNING"}


def hyperlink(path, text="SHOW LOG"):
    return f"\033]8;;{path.absolute().as_uri()}\033\\{text}\033]8;;\033\\ "


class Tree:
    def __init__(self, root):
        self.root = root
        self.items = {}
        self.expanded = set()
        self.all_open = False
        self.done = False
        self.elapsed = 0
        self.selected = None
        self.failed = False
        self.query = ""
        self.summary = False

    def apply(self, event):
        self.elapsed = max(self.elapsed, event.get("elapsed", 0))
        if event.get("done"):
            for row in self.items.values():
                if row["status"] not in FINAL:
                    row["status"] = "CANCELLED"
            self.done = True
            return
        key = event["name"]
        row = self.items.setdefault(key, {})
        previous = row.get("status")
        row.update(event)
        if event["status"] == "RUNNING":
            row["start"] = self.elapsed
        if event["status"] == "FAILED" and previous != "FAILED":
            self.expanded.update(self.parents(row))

    @staticmethod
    def parents(row):
        parts = tuple(row["component"].split(" › "))
        return [parts[:n] for n in range(1, len(parts)+1)]

    def counts(self):
        return Counter(r["status"] for r in self.items.values())

    def rows(self):
        groups = {}
        for name, row in self.items.items():
            if self.failed and row["status"] != "FAILED":
                continue
            if self.query.casefold() not in (row["component"] + " " + row["contract"]).casefold():
                continue
            for group in self.parents(row):
                groups.setdefault(group, Counter())[row["status"]] += 1
        children = {}
        for group in groups:
            children.setdefault(group[:-1], []).append(group)
        for name, row in self.items.items():
            if (not self.failed or row["status"] == "FAILED") and self.query.casefold() in (
                    row["component"] + " " + row["contract"]).casefold():
                children.setdefault(self.parents(row)[-1], []).append(name)

        def walk(parent):
            for key in children.get(parent, ()):
                if isinstance(key, tuple):
                    yield key, groups[key]
                    if not self.summary and (key in self.expanded or self.query or self.failed):
                        yield from walk(key)
                else:
                    yield key, self.items[key]
        return list(walk(()))

    def move(self, key):
        rows = self.rows()
        ids = [k for k, _ in rows]
        if not ids:
            self.selected = None
            return
        index = ids.index(self.selected) if self.selected in ids else 0
        item = ids[index]
        if key in ("j", "k"):
            item = ids[max(0, min(len(ids)-1, index + (1 if key == "j" else -1)))]
        elif key in ("a", "z"):
            self.summary = False
            self.expanded = ({g for r in self.items.values() for g in self.parents(r)} if key == "a" else set())
            if key == "z":
                item = ids[0]
        elif key == "h" and (isinstance(item, str) or item not in self.expanded):
            item = self.parents(self.items[item])[-1] if isinstance(item, str) else item[:-1] or item
        elif isinstance(item, tuple) and key in (" ", "l", "h"):
            self.summary = False
            if key == "l" or (key == " " and item not in self.expanded):
                self.expanded.add(item)
            else:
                self.expanded.discard(item)
        self.selected = item

    def log(self, key):
        path = (self.root / self.items[key]["log"]).resolve()
        if not path.is_relative_to(self.root.resolve()):
            raise ValueError("log outside run")
        return path

    def details(self, key):
        row = self.items[key]
        path = self.log(key)
        lines = [str(path), f'{row["contract"]}  {row["status"]}  {row.get("seconds", "—")} s',
                 row.get("reason", "")]
        folder = path.parent if key.startswith("unit.") else path.parent / key
        if not folder.resolve().is_relative_to(self.root.resolve()):
            return lines
        for code in sorted(folder.rglob("exit.txt")):
            expected = code.with_name("expected.txt")
            if code.is_symlink() or expected.is_symlink():
                continue
            lines.append(f'{code.parent.name}  esperado {expected.read_text().strip() if expected.exists() else "—"}'
                         f'  obtido {code.read_text().strip()}')
        for file in [path, *sorted(folder.rglob("*.log"))]:
            if not file.is_file() or not file.resolve().is_relative_to(self.root.resolve()):
                continue
            lines.append(str(file))
            with file.open("rb") as stream:
                stream.seek(max(0, file.stat().st_size - 4096))
                lines.extend(stream.read().decode(errors="replace").splitlines()[-12:])
        return lines


def totals(counts):
    return (f'{counts["APPROVED"]} ok  {counts["FAILED"]} falhas  '
            f'{counts["PENDING"]} pend.  {counts["BLOCKED"]} bloq.  {counts["RUNNING"]} ativos')


def clean(text):
    return "".join(c if c.isprintable() else " " for c in text)


def frame(tree, width, height, now, message="", links=True, color=True):
    width = max(width - 1, 20)
    counts = tree.counts()
    n = sum(counts.values())
    done = sum(counts[k] for k in FINAL)
    elapsed = tree.elapsed if tree.done else now
    size = min(28, max(3, width - 48))
    blocks = size * done // max(1, n)
    bar = "━" * blocks + "·" * (size - blocks)
    header = f'Aether  {done}/{n}  {bar}  {elapsed:.1f}s  {counts["RUNNING"]} ativos'
    if tree.done:
        header += "  Finalizado"
    stats = "  ".join(f"{k} {counts[k]}" for k in COLORS)
    lines = [header[:width], stats[:width]]
    rows = tree.rows()
    keys = [key for key, _ in rows]
    if tree.selected not in keys:
        tree.selected = keys[0] if keys else None
    index = keys.index(tree.selected) if keys else 0
    limit = max(1, height - 4)
    first = max(0, min(index - limit // 2, len(rows) - limit))
    visible = rows[first:first+limit]
    for key, row in visible:
        prefix = "› " if key == tree.selected else "  "
        if isinstance(key, tuple):
            expanded = not tree.summary and (key in tree.expanded or tree.failed or tree.query)
            left = prefix + "  " * (len(key)-1) + ("▾ " if expanded else "▸ ") + key[-1]
            right = totals(row)
            if len(left) + len(right) + 2 > width:
                right = f'✓{row["APPROVED"]} ×{row["FAILED"]} …{row["PENDING"]} !{row["BLOCKED"]}'
            room = max(1, width - len(right) - 1)
            lines.append((clean(left)[:room].ljust(room) + " " + right)[:width])
            continue
        label = row["status"]
        duration = row.get("seconds")
        if label == "RUNNING":
            duration = max(0, now - row["start"])
        duration = "—" if duration is None else f"{duration:.2f}s"
        link = hyperlink(tree.log(key)) if links else "SHOW LOG "
        tag = f"\033[{COLORS[label]}m{label:>9}\033[0m" if color else label.rjust(9)
        prefix += f'{str(row["number"]).zfill(2)}  '
        title = clean(row["contract"])
        if width < 44:
            lines.append(prefix[:width-10].ljust(width-10) + tag)
            continue
        room = width - len(prefix) - 30
        lines.append(prefix + title[:room].ljust(room) + f" {duration:>9} {link}{tag}")
    if not rows:
        lines.append("Sem resultados")
    footer = message or f'Filtro {tree.query or "todos"}   f falhas   / pesquisar   a/z expandir/recolher   s resumo'
    lines.extend([clean(footer)[:width], "↑↓ navegar  ←→ grupo  Enter detalhes  o editor  c copiar  p caminho  q sair"[:width]])
    return lines[:height], [key for key, _ in visible]


def diff(old, new):
    return "".join(f"\033[{n+1};1H\033[2K{line}" for n, line in enumerate(
        new + [""] * max(0, len(old)-len(new))) if n >= len(old) or old[n] != line)
