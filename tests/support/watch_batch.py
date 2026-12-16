"""Read-only terminal for Aether. Closing it never signals the runner."""
from contextlib import ExitStack, closing, contextmanager
import json
import os
from pathlib import Path
import re
import select
import shutil
import subprocess
import signal
import sys
import termios
import time
import tty

from batch_events import read_events
from batch_view import Tree, clean, diff, frame

ROOT = Path(__file__).resolve().parents[2] / "target/differential"
KEYS = {"\033[A": "k", "\033[B": "j", "\033[C": "l", "\033[D": "h", "\r": " "}


def watch(queue, fd):
    event = select.kevent(fd, filter=select.KQ_FILTER_VNODE,
                          flags=select.KQ_EV_ADD | select.KQ_EV_CLEAR,
                          fflags=select.KQ_NOTE_WRITE | select.KQ_NOTE_RENAME | select.KQ_NOTE_DELETE)
    queue.control([event], 0, 0)


@contextmanager
def screen(enabled):
    if not enabled:
        yield
        return
    old = termios.tcgetattr(0)
    try:
        tty.setcbreak(0)
        print("\033[?1049h\033[?25l\033[?1000h\033[?1006h", end="", flush=True)
        yield
    finally:
        termios.tcsetattr(0, termios.TCSADRAIN, old)
        print("\033[?1006l\033[?1000l\033[?25h\033[?1049l", end="", flush=True)


class Panel:
    def __init__(self, root):
        self.tree = Tree(root)
        self.previous = []
        self.visible = []
        self.search = False
        self.message = ""
        self.detail = []
        self.offset = 0
        self.origin = time.monotonic()

    def event(self, event):
        if "test" in event:
            event = dict(name=f'unit.{event["number"]}', number=f'R{event["number"]:03}',
                         component="Rust › " + event["group"], contract=event["test"].replace("_", " "),
                         status=event["status"], log="unit/stdout.log")
        if "status" in event:
            event["status"] = {"RECUSED": "FAILED", "IGNORED": "SKIPPED"}.get(event["status"], event["status"])
        self.tree.apply(event)
        if "elapsed" in event:
            self.origin = min(self.origin, time.monotonic() - event["elapsed"])

    def key(self, data):
        key = KEYS.get(data, data)
        tree = self.tree
        if self.search:
            if data in ("\r", "\033"):
                self.search = False
                if data == "\033":
                    tree.query = ""
            elif data in ("\x7f", "\b"):
                tree.query = tree.query[:-1]
            elif data.isprintable():
                tree.query += data
            return
        click = re.fullmatch(r"\033\[<(\d+);(\d+);(\d+)M", data)
        if click:
            button, _, y = map(int, click.groups())
            if button in (64, 65):
                key = "k" if button == 64 else "j"
            elif button == 0 and 3 <= y < 3 + len(self.visible) and not self.detail:
                tree.selected = self.visible[y-3]
                key = " "
            else:
                return
        if self.detail:
            if key in ("q", "\033", " "):
                self.detail = []
            elif key in ("j", "k"):
                self.offset = min(len(self.detail)-1, max(0, self.offset + (1 if key == "j" else -1)))
            return
        self.message = ""
        if key == "q":
            return False
        if key == "/":
            tree.query = ""
            self.search = True
        elif key == "s":
            tree.summary = not tree.summary
        elif key == "f":
            tree.failed = not tree.failed
            tree.summary = False
        elif key == "\033":
            tree.failed = False
            tree.query = ""
        elif isinstance(tree.selected, str) and key in (" ", "o", "c", "p"):
            path = tree.log(tree.selected)
            if key == " ":
                self.detail = tree.details(tree.selected)
                self.offset = 0
            elif key == "o" and path.exists() and shutil.which("code"):
                subprocess.Popen(["code", "--reuse-window", str(path)], stdin=subprocess.DEVNULL,
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            elif key == "c" and shutil.which("pbcopy"):
                result = subprocess.run(["pbcopy"], input=str(path).encode(), stderr=subprocess.DEVNULL)
                self.message = "Caminho copiado" if not result.returncode else str(path)
            else:
                self.detail = [str(path)]
                self.offset = 0
        else:
            tree.move(key)

    def paint(self):
        width, height = shutil.get_terminal_size()
        if self.detail:
            import textwrap
            content = [part for line in self.detail[self.offset:]
                       for part in textwrap.wrap(clean(line), max(1, width-1))]
            lines = ["Detalhes   ↑↓ linhas   Esc voltar", *content[:height-2]]
        else:
            message = ("/" + self.tree.query) if self.search else self.message
            lines, self.visible = frame(self.tree, width, height,
                                        max(self.tree.elapsed, time.monotonic()-self.origin), message,
                                        links=os.getenv("TERM_PROGRAM") in ("vscode", "iTerm.app", "WezTerm"),
                                        color="NO_COLOR" not in os.environ)
        print(diff(self.previous, lines), end="", flush=True)
        self.previous = lines


def follow():
    ROOT.mkdir(parents=True, exist_ok=True)
    interactive = sys.stdin.isatty() and sys.stdout.isatty() and os.getenv("TERM") != "dumb"
    with closing(select.kqueue()) as queue, ExitStack() as stack, screen(interactive):
        fd = os.open(ROOT, os.O_RDONLY | os.O_DIRECTORY)
        stack.callback(os.close, fd)
        watch(queue, fd)
        if interactive:
            queue.control([select.kevent(0, filter=select.KQ_FILTER_READ, flags=select.KQ_EV_ADD),
                           select.kevent(signal.SIGWINCH, filter=select.KQ_FILTER_SIGNAL,
                                         flags=select.KQ_EV_ADD)], 0, 0)
        panel = None
        streams = stack.enter_context(ExitStack())
        changed = True
        active = True
        while True:
            if changed:
                changed = False
                current = max((p for p in ROOT.glob("m05-suite-*") if re.fullmatch("m05-suite-[a-f0-9]{10}", p.name)
                               and not p.is_symlink() and p.is_dir()), key=lambda p: p.stat().st_birthtime, default=None)
                if current and (not panel or current != panel.tree.root):
                    streams.close()
                    old = panel.previous if panel else []
                    panel = Panel(current)
                    panel.previous = old
                    files = {}
                    active = True
                    directory = os.open(current, os.O_RDONLY | os.O_DIRECTORY)
                    streams.callback(os.close, directory)
                    watch(queue, directory)
            if panel:
                for name in ("events.jsonl", "unit/tests.jsonl"):
                    path = panel.tree.root / name
                    if name not in files and path.is_file() and not path.is_symlink():
                        stream = streams.enter_context(path.open())
                        watch(queue, stream)
                        files[name] = stream
                    if name in files:
                        for row in read_events(files[name]):
                            panel.event(row)
                            if not interactive:
                                print(json.dumps(row, ensure_ascii=False), flush=True)
                if interactive:
                    panel.paint()
                active = not panel.tree.done
            elif interactive:
                print("\033[HAether · aguardando bateria   q sair", end="", flush=True)
            for event in queue.control([], 16, 0.5 if active and interactive else None):
                if event.filter == select.KQ_FILTER_SIGNAL:
                    if panel:
                        panel.previous = []
                elif event.ident == fd:
                    changed = True
                elif event.ident == 0:
                    data = os.read(0, 256).decode(errors="replace")
                    if not data or (panel and panel.key(data) is False) or (not panel and data == "q"):
                        return


if __name__ == "__main__":
    try:
        follow()
    except KeyboardInterrupt:
        pass
