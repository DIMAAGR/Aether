"""AET-183: plays Flutter McSweepy to a win, looking only at pictures of its own window.

sweepy_player.py <audit aether> [seconds]
The app places its mines at random, so a fixed script cannot win. This player reads each snapshot, compares the
cells with the pictures inside the APK, opens what the numbers prove safe and otherwise the least likely mine.
A lost game is followed by a new one, as a person would do. Uses a disposable HOME.
"""
from itertools import product
from pathlib import Path
import re
import subprocess
import sys
import time
import zipfile

root = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(root / p) for p in ("tests/differential", "tests/support", "tasks/evidencias/172")]
import container_campaign as campaign
import suite_store
import window_campaign as windows
from compat_sources import checked
from idle import window

APK = root / "target/compat/de.justquitstudios.fluttermcsweepy.apk"
COLUMNS, ROWS, LEFT, TOP, CELL, GRID = 10, 8, 42, 211, 99.7, 12
MINE_ODDS = 0.15 / 0.85


def bitmap(png, bmp):
    subprocess.run(["sips", "-s", "format", "bmp", png, "--out", bmp], check=True, capture_output=True)
    data = bmp.read_bytes()
    bmp.unlink()
    start, width, height, bits = (int.from_bytes(data[a:b], "little", signed=True) for a, b in ((10, 14), (18, 22), (22, 26), (28, 30)))
    step, pitch = bits // 8, (width * (bits // 8) + 3) & ~3

    def pixel(x, y):
        """Brightness over white, from the top left."""
        at = start + (y if height < 0 else height - 1 - y) * pitch + x * step
        value = sum(data[at:at + 3]) / 3
        return value if step < 4 else value * data[at + 3] / 255 + 255 - data[at + 3]
    return width, abs(height), pixel


def shape(pixel, x, y, w, h):
    """Mean darkness of a GRID by GRID division, 0 to 1."""
    out = []
    for j, i in product(range(GRID), range(GRID)):
        spots = [pixel(int(x + (i + a) * w / GRID), int(y + (j + b) * h / GRID)) for a, b in product((.17, .5, .83), repeat=2)]
        out.append(1 - sum(spots) / len(spots) / 255)
    return out


def pictures(work):
    with zipfile.ZipFile(APK) as apk:
        found = {}
        for name in [*"12345678", "bomb", "flag", "question"]:
            png = work / f"{name}.png"
            png.write_bytes(apk.read(f"assets/flutter_assets/assets/{name}.png"))
            width, height, pixel = bitmap(png, work / f"{name}.bmp")
            found[name] = shape(pixel, 0, 0, width, height)
    return found


def board(png, known, work):
    """The cells, or None and the end of the title when a dialog covers the board."""
    _, _, pixel = bitmap(png, work / "shot.bmp")
    if pixel(540, 2000) < 200:
        return None, max(x for x in range(230, 850) for y in range(1030, 1085, 3) if pixel(x, y) < 90)
    cells = {}
    for row, column in product(range(ROWS), range(COLUMNS)):
        x, y = LEFT + column * CELL, TOP + row * CELL
        if pixel(int(x + 6), int(y + 6)) < 220:
            cells[row, column] = None
            continue
        seen = shape(pixel, x + 3, y + 3, CELL - 6, CELL - 6)
        if max(seen) < .1:
            cells[row, column] = 0
            continue
        name = min(known, key=lambda k: sum((a - b) ** 2 for a, b in zip(known[k], seen)))
        checked(name.isdigit(), f"{name} at {row},{column}")
        cells[row, column] = int(name)
    return cells, None


def around(cell):
    return [(cell[0] + a, cell[1] + b) for a, b in product((-1, 0, 1), repeat=2)
            if (a or b) and 0 <= cell[0] + a < ROWS and 0 <= cell[1] + b < COLUMNS]


def choose(cells):
    """Cells to open now, and the chance that the first one is a mine."""
    closed = {c for c, value in cells.items() if value is None}
    rules = {(frozenset(n for n in around(c) if n in closed), value) for c, value in cells.items() if value is not None}
    rules = {(area, value) for area, value in rules if area}
    chance, left = {}, set().union(*(area for area, _ in rules)) if rules else set()
    while left:
        group, grew = {next(iter(left))}, True
        while grew:
            grew = False
            for area, _ in rules:
                if area & group and not area <= group:
                    group |= area
                    grew = True
        left -= group
        order = sorted(group)
        local = [(area, value) for area, value in rules if area <= group]
        weight, mines, budget = 0.0, dict.fromkeys(order, 0.0), [400000]

        def place(at, chosen):
            nonlocal weight
            budget[0] -= 1
            if budget[0] < 0:
                return
            decided = set(order[:at])
            for area, value in local:
                count = len(area & chosen)
                if count > value or count + len(area - decided) < value:
                    return
            if at == len(order):
                odds = MINE_ODDS ** len(chosen)
                weight += odds
                for cell in chosen:
                    mines[cell] += odds
                return
            place(at + 1, chosen)
            place(at + 1, chosen | {order[at]})
        place(0, frozenset())
        checked(weight, "the numbers contradict each other")
        # An unfinished count proves nothing.
        chance |= {c: mines[c] / weight if budget[0] >= 0 else max(mines[c] / weight, .01) for c in order}
    for cell in closed - set(chance):
        chance[cell] = 0.15
    safe = [c for c in chance if chance[c] == 0]
    if safe:
        return safe, 0.0
    cell = min(chance, key=lambda c: (chance[c], c not in ((0, 0), (0, COLUMNS - 1), (ROWS - 1, 0), (ROWS - 1, COLUMNS - 1)), c))
    return [cell], chance[cell]


def main():
    windows.CLI = campaign.CLI = Path(sys.argv[1]).resolve()
    limit = int(sys.argv[2]) if len(sys.argv) > 2 else 100
    out = root / "target/differential/suites/aet-183" / f"{time.strftime('%Y%m%d-%H%M%S')}-sweepy-player"
    suite_store.rotate(out)
    out.mkdir(parents=True)
    known = pictures(out)
    script = out / "play.script"
    script.write_text("wait 2500\nsnapshot s0\nmore\n")
    games = turn = 0
    won, taps = False, 0
    with campaign.home(out / "session") as user:
        user("install", "--yes", APK)
        with window(3, 900), open(out / "session.log", "w+") as log:
            child = subprocess.Popen([windows.CLI, "run", "de.justquitstudios.fluttermcsweepy", "--regime", "quickcore", "--hold", str(limit + 20), "-l"],
                                     env=user.env | {"AETHER_APP_SCRIPT": str(script)}, stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT, cwd=root)
            begin, logs = time.monotonic(), None
            while True:
                png = None
                while child.poll() is None and not png:
                    if not logs:
                        found = re.search(r"activity-[0-9a-f]{32}", (out / "session.log").read_text(errors="replace"))
                        logs = found and root / "target/differential" / found[0]
                    # Printed after the picture is complete.
                    if logs and (logs / "preview.stdout").exists() and f"snapshot=s{turn} " in (logs / "preview.stdout").read_text(errors="replace"):
                        png, = logs.glob(f"*-s{turn}.png")
                    time.sleep(.03)
                checked(png, "the session ended before its picture")
                cells, end = board(png, known, out)
                if cells is None:
                    games += 1
                    won = end > 480  # `You won!` ends at 486 and `You lost!` before it
                    print(f"game {games} {'won' if won else 'lost'} title_end={end}", flush=True)
                    steps = ["tap 735 1320", "wait 700"]
                    if won or time.monotonic() - begin > limit:
                        (out / f"play.script.{turn + 1}").write_text("\n".join([*steps, "snapshot again", "close"]) + "\n")
                        break
                else:
                    cells_to_open, risk = choose(cells)
                    steps = [s for r, c in cells_to_open for s in (f"tap {int(LEFT + (c + .5) * CELL)} {int(TOP + (r + .5) * CELL)}", "wait 60")]
                    steps[-1] = "wait 450"
                    taps += len(cells_to_open)
                    if risk > .3 or turn == 0:
                        print(f"turn {turn} risk {risk:.2f} open {sum(v is not None for v in cells.values())}", flush=True)
                turn += 1
                part = out / f"part-{turn}"
                part.write_text("\n".join([*steps, f"snapshot s{turn}", "more"]) + "\n")
                part.rename(out / f"play.script.{turn}")
            preview, logs = windows.finish(child, log)
    checked("script complete" in preview, preview[-300:])
    print(f"games={games} won={won} taps={taps} turns={turn} evidence={logs.name}")
    checked(won, "no game was won in the time given")
    print("approved", out)


if __name__ == "__main__":
    main()
