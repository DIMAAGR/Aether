"""Replay the pinned Counter Q receipts and bounded buffer lifecycle."""
import csv
import json
from pathlib import Path
import re
import secrets
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "169"))
from counter_reference import ROOT, batch, schedule, suite_store, verify, verify_receipts
from counter_clicks import PACKAGE
from matriz_validacao import recorded_session

SOURCE = "20261221-033356-290d2b539d"
DIGEST = "bf7221f3bf119c82fd85c2ad30e76e71b0110527c878ba7fa250cad6697b074f"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def rows(text, pattern):
    return re.findall("^surfaceflinger: " + pattern + "$", text, re.M)


def correlate(text, preview, frames, pid, layer):
    count = len(frames)
    require(count > 1, "missing frames")
    identity = str(layer)
    numbers = [str(f["id"]) for f in frames]
    require(numbers == [str(n) for n in range(1, count + 1)], "unexpected frame sequence")
    canvas = rows(text, r"canvas layer=(\d+) frame=(\d+) buffer=(\d+) extent=(\d+x\d+)")
    require(len(canvas) == count, "canvas coverage")
    buffers = [buffer for _, _, buffer, _ in canvas]
    require(canvas == [(identity, n, b, "1080x2400") for n, b in zip(numbers, buffers)]
            and all(int(buffer) >> 32 == pid for buffer in buffers), "foreign canvas")
    accepted = rows(text, r"accepted layer=(\d+) generation=(-?\d+) pid=(\d+) frame=(\d+) format=(\d+) stride=(\d+) acquire=NO_FENCE")
    require(accepted == [(identity, "0", str(pid), n, "2", "1080") for n in numbers], "acceptance differs")
    queued = rows(text, r"queued layer=(\d+) number=(\d+) id=(\d+)")
    require(queued == [(identity, n, b) for n, b in zip(numbers, buffers)], "queue differs")
    visible = rows(text, r"visible package=(\S+) pid=(\d+) layer=(\d+) frame=(\d+)")
    require(visible == [(PACKAGE, str(pid), identity, n) for n in numbers], "visible owner differs")
    released = rows(text, r"released layer=(\d+) frame=(\d+) buffer=(\d+) latched=(\d+)")
    require(released == [(identity, n, b, successor) for n, b, successor
                         in zip(numbers[:-1], buffers[:-1], numbers[1:])], "release differs")
    presented = rows(text, r"presented layer=(\d+) frame=(\d+) buffer=(\d+) previous=(None|Some\(\(\d+, \d+\)\))")
    require(presented == [(identity, n, b, "None" if i == 0 else f"Some(({buffers[i-1]}, {numbers[i-1]}))")
                          for i, (n, b) in enumerate(zip(numbers[:-1], buffers[:-1]))], "broker ack differs")

    drawing = re.findall(r"^surfaceflinger: drawing layer=(\d+) changes=\S+ producer=(\d+) bytes=(Some\((\d+)\)|None) permitted=true\n"
                         r"surfaceflinger: canvas layer=(\d+) frame=(\d+) buffer=(\d+) extent=1080x2400$",
                         text, re.M)
    require(len(drawing) == count, "missing drawing provenance")
    known = set()
    for (l, producer, _, byte_count, canvas_layer, frame, buffer), n, b in zip(drawing, numbers, buffers):
        require((l, producer, canvas_layer, frame, buffer) == (identity, str(pid), identity, n, b), "foreign drawing")
        require((buffer in known and not byte_count) or (buffer not in known and byte_count == "10368000"),
                "cache transfer differs")
        known.add(buffer)

    timing = {}
    for kind, l, frame, value in rows(text, r"timing (queued|sent|receipt) layer=(\d+) frame=(\d+) ns=(\d+)"):
        key = (kind, frame)
        require(l == identity and key not in timing, "duplicate or foreign timing")
        timing[key] = int(value)
    expected = {(kind, n) for n in numbers for kind in ("queued", "sent")}
    expected |= {("receipt", n) for n in numbers[:-1]}
    require(timing.keys() == expected, "unexpected ack after retirement or incomplete timing")
    require(rows(text, r"retired layer=(\d+) generation=(-?\d+) last=(\d+) queued=(\d+) died=(true|false)")
            == [(identity, "0", numbers[-2], "1", "false")], "retirement differs")
    lines = preview.splitlines()
    revoke = f"revoked with frame={numbers[-1]} in flight"
    require(lines.count(revoke) == 1 and lines.count("close sent") == 1
            and lines.index("close sent") < lines.index(revoke)
            and lines[-1] == "revoked"
            and next(i for i, line in enumerate(lines) if line.startswith(f"frame id={numbers[-1]} "))
            > lines.index(revoke), "final host presentation was not after revocation")
    observations = []
    for frame, n, b, event in zip(frames, numbers, buffers, drawing):
        q, s = timing["queued", n], timing["sent", n]
        ack = timing.get(("receipt", n))
        require(q <= s and (ack is None or s <= ack), "unordered broker clock")
        observations.append(dict(layer=layer, generation=0, pid=pid, frame=int(n), buffer=int(b),
                                 extent="1080x2400", stride=1080, acquire="NO_FENCE",
                                 new_buffer_extent_bytes=int(event[3]) if event[3] else None,
                                 broker_queued_ns=q, broker_sent_ns=s, broker_ack_ns=ack,
                                 host_received_ns=frame["received_ns"], host_submit_ns=frame["submit_ns"],
                                 host_presented_ns=frame["presented_ns"], host_receipt_ns=frame["receipt_ns"],
                                 status="broker_confirmed" if ack is not None else "revoked_host_only"))
    return observations


def collect(path):
    batch_path = suite_store.ROOT / "suites/aet-169" / SOURCE
    events = [json.loads(line) for line in (batch_path / "events.jsonl").read_text().splitlines()]
    require(events[-1].get("done") is True and events[-1].get("exit") == 0
            and any(r.get("name") == "counter-q" and r.get("status") == "APPROVED"
                    and r.get("component") == "AET-169" for r in events), "original batch was not approved")
    source = batch_path / "counter-q"
    verified = verify(source, 95, DIGEST, schedule())
    require(verified == json.loads((source / "receipt-summary.json").read_text()), "original receipt summary differs")
    session = recorded_session(source)
    preview = (session / "preview.stdout").read_text()
    result = verify_receipts(session, schedule())
    result["pid"] = verified["app_pid"]
    text = (source / "stderr.log").read_text()
    visible = rows(text, r"visible package=(\S+) pid=(\d+) layer=(\d+) frame=(\d+)")
    layers = {int(row[2]) for row in visible}
    require(len(layers) == 1, "ambiguous local layer")
    layer, = layers
    result["layer"] = layer
    frames = correlate(text, preview, result["frames"], result["pid"], layer)
    allocations = re.findall(r"^allocator: allocated Layout \{ width: 1080, height: 2400, stride: 1080, format: 2, usage: 2355, size: 10368000 \}$",
                             (session / "graphics-allocator.stderr").read_text(), re.M)
    require(len(allocations) == len({f["buffer"] for f in frames}) == 3, "unexpected allocator count")
    path.mkdir(mode=0o700)
    with (path / "frames.tsv").open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=list(frames[0]), delimiter="\t")
        writer.writeheader()
        writer.writerows(frames)
    summary = dict(source=SOURCE, session=session.name, app_pid=result["pid"], layer=result["layer"],
                   allocations=len(allocations), logical_allocated_bytes=len(allocations) * 10368000,
                   frames=len(frames), broker_confirmed=len(frames)-1, revoked_host_only=1,
                   buffer_handles=len({f["buffer"] for f in frames}), copy_bytes=None,
                   gpu_completion_counter=None, gpu_memory_bytes=None)
    (path / "summary.json").write_text(json.dumps(summary) + "\n")
    print(json.dumps(summary))
    (path.parent / ".keep").write_text("AET-145 · Counter Q frame transport replay\n")


if __name__ == "__main__":
    directory = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    case = batch.Case("counter-q-transport", "AET-145", "Counter Q per-frame transport and cancellation", collect)
    sys.exit(batch.run([[case]], directory, workers=1))
