"""Private Health coordinator. Importing or building cannot execute a slot."""
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

from . import bench_capture as capture, bench_receipts as receipts, gate_cycle, health_cost
from .bench_receipts import digest, require
from .observation_controls import once
from .selecao import ROOT, function


def _packages():
    # Keep exact registry records including checksums. Ambiguous package
    # names must fail rather than silently changing the resolved graph.
    lock = (ROOT / "Cargo.lock").read_text()
    sections = lock.split("[[package]]")
    packages = {}
    for section in sections[1:]:
        entry = tomllib.loads(section)
        packages.setdefault(entry["name"], []).append((entry, section))
    selected = {"health_capture": '\nname = "health_capture"\nversion = "0.0.0"\n'
                                   'dependencies = ["libc", "sha2"]\n\n'}
    pending = ["libc", "sha2"]
    while pending:
        name = pending.pop()
        if name not in selected:
            (entry, section), = packages[name]
            require("checksum" in entry, "unlocked package")
            selected[name] = section
            pending.extend(entry.get("dependencies", []))
    closure = sections[0] + "".join("[[package]]"+section for _, section in sorted(selected.items()))
    deps = "\n".join(f'{key} = "={packages[key][0][0]["version"]}"' for key in ("libc", "sha2"))
    manifest = ('[workspace]\n[package]\nname="health_capture"\nversion="0.0.0"\nedition="2024"\n'
                '[[bin]]\nname="health_capture"\npath="main.rs"\n'
                '[features]\ndefault=["keystore"]\nkeystore=[]\ntracking=[]\n'
                '[profile.release]\ndebug=0\nincremental=false\n[dependencies]\n'+deps+'\n')
    return {"Cargo.toml": manifest.encode(), "Cargo.lock": closure.encode()}


def _between(source, start, end):
    require(source.count(start) == 1, "ambiguous source start")
    return source[source.index(start):source.index(end, source.index(start))]


def sources():
    mac = ROOT / "src/platforms/macos"
    events = (mac / "fd_events.rs").read_text()
    usage = (mac / "process/session_usage.rs").read_text()
    process = (mac / "process/mod.rs").read_text()
    # HREG already selects the real dispatch, parcel, observer and writer.
    # Undo its sample counter before compilation. Use none of the Work mocks.
    owner = once(health_cost.instrument(False), "SAMPLES.set(SAMPLES.get()+1);", "")
    harness = health_cost.HARNESS.split("#[derive(Debug, PartialEq, Default)]")[0]
    harness = once(harness, "Readable(&'a Notification)", "Readable(BorrowedFd<'a>)")
    notify = events[events.index("pub(crate) struct Notification {"):]
    owner += "\n" + harness + "\n".join((
        _between(notify, "pub(crate) struct Notification {", "    pub(crate) fn watch_clock("),
        notify[notify.index("    pub(crate) fn subscribe("):],
        function(events, "set_nonblocking"), function(events, "read_pipe"),
        _between(usage, "const MAX_FD_TABLE_SLOTS:", "fn process("),
        _between(process, "#[allow(deprecated)] // libc points to mach2", "/// Convert a time in Mach units"),
        _between(process, "pub(crate) enum Clock {", "#[cfg(test)]"),
        _between(process, "pub(crate) struct ChildUsage {", "#[cfg(feature"),
        _between(process, "pub(crate) fn current_usage(", "#[cfg(test)]"),
    ))
    tree = _packages()
    tree["owner.rs"] = owner.encode()
    tree["main.rs"] = Path(__file__).with_suffix(".rs").read_bytes()
    tree["digest.rs"] = (ROOT / "src/shared/algorithms/digest.rs").read_bytes()
    for module in ("mod", "records", "report"):
        name = f"alloc_profile/{module}.rs"
        tree[name] = (mac / name).read_bytes()
    return tree


def fixture(tree):
    hashes = {name: digest(data) for name, data in tree.items()}
    hashes["health.jsonl"] = digest((Path(__file__).parent/"fixtures/health.jsonl").read_bytes())
    hashes["coordinator"] = digest(Path(__file__).read_bytes())
    hashes["gate_cycle.py"] = digest(Path(gate_cycle.__file__).read_bytes())
    return digest(capture.canonical(hashes))


def private(path):
    with receipts.directory(path) as fd:
        meta = os.fstat(fd)
        require(meta.st_uid == os.geteuid() and meta.st_mode & 0o077 == 0, "expected private root")


def build(root):
    """Create two private release builds only. Never use the product target."""
    private(root)
    require(not os.listdir(root), "private build directory must be empty")
    for name, data in sources().items():
        path = root/name
        path.parent.mkdir(exist_ok=True)
        with path.open("xb") as stream:
            stream.write(data)
    hashes = {}
    with tempfile.TemporaryDirectory(dir=root, prefix="target-") as scratch:
        for lane in ("timing", "allocations"):
            command = ["cargo","build","--offline","--locked","-j1","--release","--target-dir",scratch]
            if lane=="allocations":
                command.extend(["--features","tracking"])
            subprocess.run(command, cwd=root, check=True, timeout=180,
                           env={**os.environ, "CARGO_INCREMENTAL":"0", "CARGO_PROFILE_RELEASE_DEBUG":"0"})
            binary = root/lane
            with (Path(scratch)/"release/health_capture").open("rb") as src, binary.open("xb") as dest:
                shutil.copyfileobj(src, dest)
            binary.chmod(0o500)
            hashes[lane] = digest(binary.read_bytes())
    hashes["memory"] = hashes["timing"]
    return hashes


def configuration(builds, origin, environment, blocks, seed, *, variant="O3"):
    # Two watches, release by death, duplicate notification (ack only),
    # last death, fresh watch and unregister. Four complete OK replies.
    actions = bytes([1,7,1,8,2,7,1,3,7,2,8,1,1,9,2,9,0])
    require(builds["timing"] == builds["memory"] != builds["allocations"], "wrong build pair")
    require(variant in ("O1", "O2", "O3"), "unsupported local observation")
    cfg = dict(scope="gate", variant=variant, reference="available-off",
               operation="health-reactivation", population="local-fixed-power",
               process="owner", cache="cold", iterations=1, clock="uptime_ns",
               peak="footprint_sampled", blocks=blocks, seed=seed,
               fixture=origin, environment=environment, expected=digest(actions + bytes(16)),
               builds={lane: {"R": h, variant: h} for lane, h in builds.items()})
    receipts.validate_config(cfg)
    return cfg


def preflight(root, pin, builds, origin, environment):
    private(root)
    plan = capture.load(root, pin)
    cfg = plan.config
    require(cfg == configuration(builds, origin, environment, cfg["blocks"], cfg["seed"],
                                 variant=cfg["variant"]),
            "not the declared local owner")
    return plan


def job(plan, lane, block, slot, identifier):
    require(lane in receipts.LANES and 0 <= block < len(plan.orders) and 0 <= slot < 4,
            "invalid job")
    mode = "R" if plan.orders[block][slot] == "R" else plan.config["variant"]
    return dict(intent=plan.pin, id=identifier, lane=lane, block=block, slot=slot, mode=mode,
                build=plan.config["builds"][lane][mode])


def _allocation(profile):
    require(isinstance(profile, bytes) and len(profile) <= 4 << 20 and profile.endswith(b"\n"),
            "missing allocation record")
    rows = [json.loads(line, object_pairs_hook=receipts.unique) for line in profile.splitlines()]
    require(len(rows) >= 2 and all(isinstance(row, dict) for row in rows), "invalid allocator stream")
    require(all(row.get("ev") in ("sample", "stack", "alloc", "free", "survivor")
                for row in rows[1:-1]), "unexpected allocator record")
    return rows[0], rows[-1]


def complete(plan, ticket, *, pid, status, native, stderr, journal, profile):
    """Accept only a complete, single native slot. Never patch a missing endpoint."""
    require(status == 0 and len(native) <= 65536 and native.endswith(b"\n")
            and native.count(b"\n")==1 and not receipts.FATAL.search(native), "bad worker output")
    data = json.loads(native, object_pairs_hook=receipts.unique)
    receipts.keys(data, ["run","samples"])
    run, pair = data["run"], data["samples"]
    receipts.keys(run, capture.RUN)
    require(run["pid"]==pid and all(run[k]==v for k,v in ticket.items()), "wrong worker")
    require(isinstance(pair,list) and len(pair)==2, "missing native endpoints")
    gate_cycle._callbacks(run, stderr, status)
    require(run["mode"] in ("R", plan.config["variant"]), "wrong observation")
    if run["lane"]=="allocations":
        # Preserve PID and birth identity from the same process bracketing
        # the allocator lifetime, not a PID lookup after process exit.
        capture.cpu(run, pair)
        first, last = _allocation(profile)
        start, = capture.numbers(first, "t0_ns")
        end, = capture.numbers(last, "t_ns")
        require(run["started"] <= start < end <= run["ended"], "unbound allocator lifetime")
        run.update(started=start, ended=end)
        pair = [first, last]
    else:
        require(profile is None, "unexpected allocator input")
    # A validated nested interval implies the process interval. Parse and
    # compare the raw journal once, against the narrower interval if present.
    gate_cycle._journal(run, journal)
    out = io.BytesIO()
    capture.emit(plan, run, pair, out)
    return out.getvalue()


def _binary_hash(path):
    with receipts.directory(path.parent) as fd:
        return digest(receipts.read(fd, path.name, 64 << 20))


def _slot(work, binary, plan, ticket):
    """One fresh supervised process, retaining the raw files even on rejection."""
    require(_binary_hash(binary) == ticket["build"], "worker replaced")
    work.mkdir(mode=0o700)
    tracking = ticket["lane"] == "allocations"
    args = [str(ticket[k]) for k in ("id","intent","block","slot","mode","lane","build")]
    env = {"AETHER_ALLOC_PROFILE":"allocator.jsonl"} if tracking else {}
    with (work/"stdout").open("xb") as out, (work/"stderr").open("xb") as err:
        worker = subprocess.Popen([binary, "--slot", *args], cwd=work, stdin=subprocess.DEVNULL,
                                  stdout=out, stderr=err, env=env, umask=0o077)
        try:
            status = worker.wait(timeout=30)
        except BaseException:
            worker.kill()
            worker.wait()
            raise
        finally:
            (work/"pid").write_text(f"{worker.pid}\n")
            (work/"status").write_text(f"{worker.returncode}\n")
    require(_binary_hash(binary) == ticket["build"], "worker changed")
    with receipts.directory(work) as fd:
        stderr = receipts.read(fd, "stderr", 65536)
        require(tracking or "allocator.jsonl" not in os.listdir(fd), "unexpected allocation file")
        profile = receipts.read(fd, "allocator.jsonl", 4 << 20) if tracking else None
        marker = complete(plan, ticket, pid=worker.pid, status=status,
                          native=receipts.read(fd,"stdout",65536), stderr=stderr,
                          journal=receipts.read(fd,"health.jsonl",7*384), profile=profile)
    return marker, stderr


def collect(root, pin, environment):
    """Future phase-4 entry only. Require private trusted builds and a precommitted plan."""
    private(root)
    project, series = root/"project", root/"series"
    private(project)
    tree = sources()
    for name, source in tree.items():
        path = project/name
        with receipts.directory(path.parent) as fd:
            require(receipts.read(fd,path.name,4<<20)==source, "source changed")
    binaries = {lane: project/("allocations" if lane=="allocations" else "timing")
                for lane in receipts.LANES}
    builds = {lane:_binary_hash(binary) for lane,binary in binaries.items()}
    plan = preflight(series, pin, builds, fixture(tree), environment)
    require(set(os.listdir(series))=={"config.json","plan.tsv"}, "nonempty series")
    raw = root/"raw"
    raw.mkdir(mode=0o700)
    failed = []
    for lane, binary in binaries.items():
        for block in range(len(plan.orders)):
            for slot in range(4):
                identifier = os.urandom(16).hex()
                ticket = job(plan, lane, block, slot, identifier)
                work = raw/f"{lane}-{block}-{slot}-{identifier}"
                try:
                    marker, stderr = _slot(work, binary, plan, ticket)
                except (ValueError, OSError, subprocess.TimeoutExpired) as error:
                    failed.append(work.name)
                    print(work.name, type(error).__name__, flush=True)
                    continue
                with receipts.directory(series) as fd:
                    for ext, data in ((".out",marker),(".err",stderr),(".exit",b"0\n")):
                        capture._publish(fd,identifier+ext,data)
    require(not failed, "invalid slots retained, no report")
    return capture.seal(series,pin)
