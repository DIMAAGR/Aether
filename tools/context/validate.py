"""Exercise the installed stdio server in an isolated, disposable local Git project."""
import json
from pathlib import Path
import os
import runpy
import subprocess
import tempfile
import time

cli = Path(__file__).resolve().with_name("aether-context")
module = runpy.run_path(str(cli))
Client = module["Client"]


def command(*args):
    return subprocess.check_output(args, text=True).strip()


def git(*args):
    return command("git", *args)


def sync(*args):
    return json.loads(command(cli, "sync", *args))


def search(source, word):
    return command(cli, "search", word, "--source", source)


def query(client, label, word):
    output = client.call("ctx_search", source=label, scope="worktree", queries=[word])
    return any(word in line for line in output.splitlines() if line.startswith(label + " #"))


def commit():
    git("add", "-A")
    git("-c", "user.name=Aether", "-c", "user.email=test@localhost", "commit", "-qm", "fixture")


def after_hook():
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline:
        check = subprocess.run([cli, "verify"], capture_output=True, text=True)
        if check.returncode == 0:
            return
        time.sleep(.2)
    raise AssertionError("hook did not sync")


def test(folder):
    root = folder / "primary"
    root.mkdir()
    os.chdir(root)
    git("init", "-q", "-b", "first")
    file = Path("fixture.rs")
    file.write_text("FirstGenerationAether\n")
    commit()
    first = sync()
    assert first["eligible"] == first["indexed"] == 1
    assert sync()["last_sync_metrics"]["updated"] == 0
    prefix = first["prefix"]
    file.write_text("NextGenerationAether\n")
    assert json.loads(command(cli, "status"))["stale"] == 1
    assert sync()["last_sync_metrics"]["updated"] == 1
    with Client() as other:
        assert query(other, prefix + str(file), "NextGenerationAether")
        assert not query(other, prefix + str(file), "FirstGenerationAether")
    print("create, idempotent sync, dirty edit, new session and stale removal passed", flush=True)
    assert "NextGenerationAether" in command(cli, "search", "NextGenerationAether", "--source", str(file), "--exact")
    assert not command(cli, "search", "FirstGenerationAether", "--source", str(file), "--exact")
    file.rename("renamed.swift")
    result = sync()
    assert result["indexed"] == 1 and result["last_sync_metrics"]["removed"] == 1
    assert "NextGenerationAether" in search("renamed.swift", "NextGenerationAether")
    Path("renamed.swift").unlink()
    assert sync()["indexed"] == 0
    git("restore", "--", str(file))
    command("python3", str(cli.with_name("install.py")), "--hooks-only")
    git("switch", "-qc", "second")
    file.write_text("SecondBranchAether\n")
    commit()
    after_hook()
    git("switch", "-q", "first")
    after_hook()
    print("automatic post-commit and post-checkout passed", flush=True)
    adjacent = folder / "secondary"
    git("worktree", "add", "-q", str(adjacent), "second")
    os.chdir(adjacent)
    second = sync()
    assert second["prefix"] != prefix
    with Client() as other:
        assert query(other, second["prefix"] + str(file), "SecondBranchAether")
    os.chdir(root)
    with Client() as other:
        assert query(other, prefix + str(file), "FirstGenerationAether")
        assert not query(other, prefix + str(file), "SecondBranchAether")
    print("rename, delete, branch switch and concurrent worktree isolation passed", flush=True)
    Path("target").mkdir()
    Path("target/hidden.md").write_text("Excluded")
    Path("password.txt").write_text("Excluded")
    Path("test.py").write_text("pass" + "word='exampleSynthetic12345'")
    Path("link.java").symlink_to("fixture.rs")
    Path("sample.json").write_bytes(b"\x00binary")
    Path("new.md").write_text("StaticReferenceAether\n" + "https" + "://invalid.example")
    writers = [subprocess.Popen([cli, "sync"], stdout=subprocess.DEVNULL) for _ in range(2)]
    assert [p.wait(timeout=90) for p in writers] == [0, 0]
    assert sync()["indexed"] == 2
    assert "invalid.example" not in search("new.md", "StaticReferenceAether")
    print("concurrent writers, privacy, links, binary and target exclusions passed", flush=True)
    for n in range(90):
        Path(f"copy{n}.md").write_text(f"InterruptedFixture{n}")
    project = module["sha"](os.fsencode(root / ".git"))[:16]
    tree = module["sha"](os.fsencode(root))[:16]
    journal = module["BASE"] / "indexes" / project / tree / "pending.jsonl"
    writer = subprocess.Popen([cli, "sync"], stdout=subprocess.DEVNULL)
    deadline = time.monotonic() + 60
    while time.monotonic() < deadline and writer.poll() is None:
        if journal.is_file() and len(journal.read_bytes().splitlines()) >= 5:
            writer.kill()
            break
        time.sleep(.01)
    assert writer.wait() != 0
    resumed = sync()
    assert resumed["indexed"] == 92 and resumed["last_sync_metrics"]["updated"] < 90
    assert json.loads(command(cli, "verify"))["coverage"] == 100
    print("interruption, checkpoint recovery and full verification passed", flush=True)
    for worktree in (root, adjacent):
        os.chdir(worktree)
        for source in list(worktree.glob("*.md")) + [worktree / file]:
            source.unlink()
        assert json.loads(command(cli, "prune"))["indexed"] == 0


with tempfile.TemporaryDirectory(prefix="aether-context-", dir="/tmp") as temp:
    test(Path(temp).resolve())
